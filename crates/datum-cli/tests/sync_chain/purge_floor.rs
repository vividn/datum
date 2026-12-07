//! A purge order's taken seqs held as one floor per endpoint (da-ub1p8), not
//! one stub row per seq: on a newcomer to a chain with wipes in its past,
//! and on a member once every live member is past its own stubs.
use super::*;

fn fields(copy: &Copy) -> String {
    copy.query(
        "SELECT group_concat(field, ' ') FROM
           (SELECT field FROM entries WHERE deleted_at IS NULL ORDER BY field)",
    )
}

/// The stub rows `copy` holds, of `endpoint` or of every endpoint.
fn stubs(copy: &Copy, endpoint: Option<&str>) -> i64 {
    let of = endpoint.map_or(String::new(), |e| format!(" AND endpoint = '{e}'"));
    let sql = format!("SELECT COUNT(*) FROM ops WHERE applied = 3{of}");
    copy.query(&sql).parse().unwrap()
}

/// `copy`'s floor of `endpoint`, 0 for none.
fn floor_of(copy: &Copy, endpoint: &str) -> i64 {
    let sql =
        format!("SELECT COALESCE((SELECT seq FROM purge_floors WHERE endpoint = '{endpoint}'), 0)");
    copy.query(&sql).parse().unwrap()
}

/// vividn, 2026-12-07: several purges and restores before going live, so a
/// device joining later was sent each scrubbed op as a stub row, and wrote
/// hundreds of thousands of rows before any data. A newcomer after a purge
/// and a chain restore holds one floor an endpoint and no stub row, and the
/// data after them.
#[test]
fn a_newcomer_after_stacked_wipes_holds_one_floor_an_endpoint() {
    let (a, b) = chained();
    for i in 0..8 {
        a.ok(&["occur", &format!("mine{i}")]);
        b.ok(&["occur", &format!("early{i}")]);
    }
    assert!(b.send(&a).0);
    a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    assert!(a.send(&b).0);
    for i in 0..8 {
        b.ok(&["occur", &format!("middle{i}")]);
    }
    assert!(b.send(&a).0);
    let backup = a.key("good.jsonl");
    a.ok(&["db", "backup", &backup]);
    a.ok(&["db", "restore", &backup, "--hard", "--chain", "--yes"]);
    assert!(a.send(&b).0);
    b.ok(&["occur", "after"]);
    assert!(b.send(&a).0);
    assert!(
        stubs(&a, Some(&b.id())) >= 16,
        "a holds b's scrubbed ops as stubs"
    );

    let c = Copy::new();
    admit(&a, &c, "c", None);
    assert_eq!(stubs(&c, None), 0, "no stub row on the newcomer");
    assert!(
        floor_of(&c, &b.id()) >= 16,
        "one floor over b's scrubbed ops"
    );
    assert_eq!(
        c.query("SELECT COUNT(*) FROM purge_floors WHERE seq > 0"),
        "2"
    );
    assert_eq!(fields(&c), fields(&a));
    assert!(c.has("after") && c.has("middle0") && !c.has("early0") && !c.has("mine0"));
    assert_eq!(a.hash(), c.hash());

    // Ops above the floor go on applying.
    b.ok(&["occur", "later"]);
    assert!(b.send(&a).0 && a.send(&c).0);
    assert!(c.has("later"));
    assert_eq!(a.hash(), c.hash());
}

/// A `purged` word on a copy holding no wipe order is no floor (da-u98ad):
/// the gap it names still waits on the signed op.
#[test]
fn a_purged_word_with_no_order_held_raises_no_floor() {
    let (a, b) = chained();
    assert!(a.send(&b).0);
    let head: i64 = b
        .query(&format!(
            "SELECT MAX(seq) FROM ops WHERE endpoint = '{}'",
            a.id()
        ))
        .parse()
        .unwrap();
    a.ok(&["occur", "first"]);
    a.ok(&["occur", "second"]);
    let ops: Vec<String> = a
        .ops_for(&b)
        .lines()
        .filter(|l| json(l)["seq"].as_i64().is_some_and(|n| n > head))
        .map(str::to_owned)
        .collect();
    assert_eq!(ops.len(), 4, "two entries and their specs: {ops:?}");
    let word = serde_json::json!({ "purged": { a.id(): [[head + 1, head + 2]] } }).to_string();
    b.ok_in(
        &["sync", "pipe", "apply"],
        &format!("{}\n{}\n{word}\n", ops[2], ops[3]),
    );
    assert_eq!(floor_of(&b, &a.id()), 0);
    assert!(!b.has("second"), "the forged word filled nothing");
    assert!(b.send(&a).0 && a.send(&b).0);
    assert!(b.has("first") && b.has("second"));
    assert_eq!(a.hash(), b.hash());
}

/// vividn, 2026-12-07: «remove old purges eventually once all non revoked
/// members are past the purge». A member's own stubs fold into a floor once
/// every live member's last vector is past them; one lagging below holds
/// them back. Collapsed, the member still serves a newcomer the purge.
#[test]
fn stubs_collapse_once_every_live_member_is_past_them() {
    let (a, b) = chained();
    let c = Copy::new();
    admit(&a, &c, "c", None);
    for i in 0..10 {
        b.ok(&["occur", &format!("old{i}")]);
    }
    assert!(b.send(&a).0);
    let lagging = c.ok(&["sync", "pipe", "vector"]);
    a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    b.ok(&["occur", "new"]);
    let held = stubs(&a, Some(&b.id()));
    assert!(held >= 20, "b's old ops and their specs: {held}");

    // c's vector is not known here yet: nothing folds.
    session(&a, &b);
    assert_eq!(stubs(&a, Some(&b.id())), held);
    // c is known, but lagging below b's stubs: they stay.
    a.ok(&[
        "sync",
        "record-session",
        &c.id(),
        "--vector",
        lagging.trim(),
    ]);
    assert_eq!(stubs(&a, Some(&b.id())), held);
    assert_eq!(floor_of(&a, &b.id()), 0);

    // Every live member past them: they fold into one floor.
    session(&a, &c);
    assert_eq!(stubs(&a, Some(&b.id())), 0);
    let b_head: i64 = a
        .query(&format!(
            "SELECT MAX(seq) FROM ops WHERE endpoint = '{}'",
            b.id()
        ))
        .parse()
        .unwrap();
    assert!((held..b_head).contains(&floor_of(&a, &b.id())));
    assert_eq!(a.hash(), b.hash());

    // A newcomer is sent the purge from the floor.
    let d = Copy::new();
    admit(&a, &d, "d", None);
    assert_eq!(stubs(&d, None), 0);
    assert!(d.has("new") && !d.has("old0"));
    assert_eq!(a.hash(), d.hash());
    // The members go on syncing with it.
    b.ok(&["occur", "newer"]);
    assert!(b.send(&a).0 && a.send(&c).0 && a.send(&d).0);
    assert!(c.has("newer") && d.has("newer"));
    assert_eq!(a.hash(), c.hash());
}

/// The copies that joined before purge floors hold a stub row a seq, every
/// one provisional (vremya on #2430). Once every live member is past them
/// they fold into a provisional purge floor, still asked for, never settled:
/// the signed op at one of them would still be sent and taken.
#[test]
fn an_older_builds_provisional_stubs_fold_into_a_provisional_floor() {
    let (a, b) = chained();
    for i in 0..10 {
        a.ok(&["occur", &format!("old{i}")]);
    }
    a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    assert!(a.send(&b).0);
    let c = Copy::new();
    admit(&a, &c, "c", None);
    let aid = a.id();
    let floor = floor_of(&c, &aid);
    assert!(floor >= 20, "{floor}");
    // As an older build held it: a provisional stub at every seq up to the
    // floor that no row holds, and no purge floor.
    c.exec(&format!(
        "WITH RECURSIVE s(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM s WHERE n < {floor})
         INSERT OR IGNORE INTO ops (endpoint, seq, hlc, hid, slug, kind, applied, body)
         SELECT '{aid}', n, '', '~purged', '', 'purged', 3, '' FROM s;
         DELETE FROM purge_floors;"
    ));
    let held = stubs(&c, Some(&aid));
    assert!(held >= 20, "{held}");
    let asked = |copy: &Copy| {
        let v = json(&copy.ok(&["sync", "pipe", "vector", "--provisional"]));
        v["provisional"][aid.as_str()].clone()
    };
    let before = asked(&c);
    assert!(before.as_array().is_some_and(|r| !r.is_empty()), "{before}");

    session(&c, &a);
    session(&c, &b);
    assert_eq!(stubs(&c, Some(&aid)), 0, "every stub folded");
    assert_eq!(floor_of(&c, &aid), floor);
    let settled = format!("SELECT settled FROM purge_floors WHERE endpoint = '{aid}'");
    let first = before[0][0].as_i64().unwrap();
    let settled: i64 = c.query(&settled).parse().unwrap();
    assert!(
        settled < first,
        "settled {settled} stops below the first stub, {first}"
    );
    assert_eq!(asked(&c), before, "the same seqs still asked for");
    assert_eq!(a.hash(), c.hash());
}
