//! A writer (da-o5o6m): it writes entries as a member does, and serves as a
//! reader does, its own ops alone. Only a member relays.

use super::*;

/// `copy` redeeming a writer's invite of `member`'s, with `filter`'s flags,
/// and fed what a session would send it.
pub(super) fn admit_writer(member: &Copy, copy: &Copy, filter: &[&str]) {
    let args = [&["sync", "new-invite", "--writer"][..], filter].concat();
    let invite = json(&member.ok(&args));
    let secret = invite["secret"].as_str().unwrap();
    let id = copy.id();
    let hello = ["sync", "handshake", &id, "--label", "w", "--addr", "{}"];
    member.ok(&[&hello[..], &["--invite", secret, "--chain", ""]].concat());
    let (ok, text) = feed(member, copy);
    assert!(ok, "{text}");
}

/// Every op `copy` serves from empty is its own.
fn serves_only_its_own(copy: &Copy) {
    let served = copy.ok(&["sync", "pipe", "ops"]);
    assert!(!served.is_empty());
    assert!(
        served.lines().all(|l| json(l)["endpoint"] == copy.id()),
        "{served}"
    );
}

/// A writer's entries reach every member and stay there; it writes no
/// chain record; the chain, `list` and `status` name it; made a reader, it
/// writes nothing.
#[test]
fn a_writers_entries_reach_every_member_and_stay() {
    let (a, b) = chained();
    a.ok(&["occur", "tea", "-t", "-3"]);
    assert!(a.send(&b).0);
    let w = Copy::new();
    admit_writer(&a, &w, &[]);
    assert!(w.has("tea"), "unfiltered, it receives everything");
    w.ok(&["occur", "coffee", "-t", "-2"]);
    let out = w.fails(&["sync", "new-invite"], "");
    assert!(
        out.contains(
            "its writer is a writer in the sync chain: it writes entries, and no chain records"
        ),
        "{out}"
    );

    let (ok, text) = w.send(&a);
    assert!(ok, "{text}");
    assert!(a.send(&b).0);
    for copy in [&a, &b] {
        assert!(copy.has("coffee"));
    }
    // Still there after another round each way: nothing refused it.
    b.ok(&["occur", "juice", "-t", "-1"]);
    assert!(b.send(&a).0 && a.send(&b).0 && a.send(&w).0 && w.send(&a).0);
    for copy in [&a, &b, &w] {
        assert!(copy.has("coffee") && copy.has("juice"));
    }
    assert_eq!(a.hash(), b.hash());
    assert_eq!(a.hash(), w.hash());

    assert_eq!(member_of(&b, &w.id())["role"], "writer");
    assert!(a.ok(&["sync", "chain", "list"]).contains("w  writer"));
    assert_eq!(
        json(&w.ok(&["sync", "status", "--json"]))["this"]["role"],
        "writer"
    );
    let status = json(&a.ok(&["sync", "status", "--json"]));
    let of = |id: &str| {
        let members = status["members"].as_array().unwrap();
        members.iter().find(|m| m["endpoint"] == id).unwrap()["role"].clone()
    };
    assert_eq!(
        (of(&w.id()), of(&b.id())),
        ("writer".into(), "member".into())
    );

    // `role <WHO> reader`: it writes nothing more.
    a.ok(&["sync", "chain", "role", "w", "reader"]);
    assert!(a.send(&w).0);
    let out = w.fails(&["occur", "cocoa"], "");
    assert!(
        out.contains("this copy is a reader in its sync chain"),
        "{out}"
    );
    a.ok(&["sync", "chain", "role", "w", "writer"]);
    assert!(a.send(&w).0);
    w.ok(&["occur", "cocoa"]);
}

/// A member syncing with a writer receives only the writer's own ops:
/// another member's write the writer holds reaches it from that member, or
/// one that relays, never through the writer.
#[test]
fn a_member_syncing_with_a_writer_receives_only_its_own_ops() {
    let (a, b) = chained();
    let w = Copy::new();
    admit_writer(&a, &w, &[]);
    a.ok(&["occur", "tea", "-t", "-2"]);
    assert!(a.send(&w).0);
    assert!(w.has("tea"));
    w.ok(&["occur", "coffee", "-t", "-1"]);
    serves_only_its_own(&w);

    // b has heard of neither tea nor w: from w it gets coffee alone, held
    // until a's records admit w.
    let (ok, text) = w.send(&b);
    assert!(ok && text.contains("held"), "{text}");
    assert!(!b.has("tea"));
    assert!(a.send(&b).0);
    assert!(b.has("coffee") && b.has("tea"));
    assert!(w.send(&a).0);
    assert_eq!(a.hash(), b.hash());
}

/// A writer with an empty filter holds the chain's records and its own
/// entries, and nothing of the members'; what it writes reaches them.
#[test]
fn a_writer_with_an_empty_filter_holds_only_the_chain_and_its_own_entries() {
    let (a, b) = chained();
    a.ok(&["setup", "tea", "--verb", "occur"]);
    a.ok(&["occur", "tea", "-t", "-3"]);
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", ""]);
    assert!(!holds_any(&w, "tea"));
    assert_ne!(
        w.query("SELECT COUNT(*) FROM ops WHERE hid = '~chain'"),
        "0"
    );
    assert_eq!(member_of(&w, &b.id())["role"], "member");
    assert_eq!(
        member_of(&a, &w.id())["filter"],
        serde_json::json!({"fields": [], "of": 1, "said": "filtered: 0 of 1 fields"})
    );

    w.ok(&["occur", "coffee", "-t", "-2"]);
    assert!(w.send(&a).0 && a.send(&b).0);
    assert!(a.has("coffee") && b.has("coffee"));
    a.ok(&["occur", "tea", "-t", "-1"]);
    b.ok(&["occur", "juice"]);
    assert!(b.send(&a).0);
    let (ok, text) = feed(&a, &w);
    assert!(ok, "{text}");
    assert!(feed(&b, &w).0);
    assert!(!holds_any(&w, "tea") && !holds_any(&w, "juice"));
    assert!(w.has("coffee"));
    let theirs = format!(
        "SELECT COUNT(*) FROM ops WHERE hid != '~chain' AND endpoint != '{}'",
        w.id()
    );
    assert_eq!(w.query(&theirs), "0");
    assert_eq!(verify_with(&a, &w), verify_with(&w, &a));
}

/// A writer that signs a chain record itself, an invite, a revoke or a role
/// of its own, and pipes it into a member: refused on that member's fold,
/// open chain or locked, and the chain is as it was (da-2j7yr).
#[test]
fn a_writers_forged_acts_are_refused_by_a_member_open_chain_or_locked() {
    for lock in [false, true] {
        let (a, b) = chained();
        let admin = a.key("admin.key");
        if lock {
            a.ok(&["sync", "admin", "add", &admin]);
        }
        let key: &[&str] = if lock { &["--admin-key", &admin] } else { &[] };
        let w = Copy::new();
        admit_writer(&a, &w, key);
        let chain = || a.ok(&["sync", "chain", "list", "--json"]);
        let before = chain();
        for record in [
            serde_json::json!({"type": "invite", "invite_id": "x", "secret_hash": "h",
                "expires": "2099-01-01T00:00:00Z", "caps": {}}),
            serde_json::json!({"type": "revoke", "endpoint": b.id()}),
            serde_json::json!({"type": "role", "endpoint": w.id(), "role": "member"}),
        ] {
            let mut record = record;
            record["chain"] = chain_of(&a).into();
            record["created"] = "2026-09-29T00:00:00Z".into();
            let out = a.run(&["sync", "pipe", "apply"], &forged(&w, &a, record));
            let text = String::from_utf8_lossy(&out.stderr);
            assert!(!out.status.success(), "{text}");
            assert!(
                text.contains("its writer is a writer in the sync chain"),
                "{text}"
            );
        }
        assert_eq!(chain(), before);
        assert_eq!(member_of(&a, &w.id())["role"], "writer");
    }
}

/// A writer's bounds (da-mogvf, vividn, 2026-11-12: «Both limits»): it
/// writes only its fields, and their specs, no alias, and changes only the
/// entries it created. Its own copy refuses the rest as it is typed; an op
/// of it signed anyway is refused on a member's fold and named in `sync
/// status`. A member is unbounded.
#[test]
fn a_writer_writes_only_its_fields_and_changes_only_its_own_entries() {
    let (a, b) = chained();
    a.ok(&["occur", "mood", "-y", "-t", "9:00"]);
    a.ok(&["occur", "tea", "-y", "-t", "9:30"]);
    assert!(a.send(&b).0);
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", "mood"]);
    let status = w.ok(&["sync", "status"]);
    assert!(
        status.contains("a writer, filtered: 1 of 2 fields: mood"),
        "{status}"
    );
    let hid = |c: &Copy, f: &str| c.query(&format!("SELECT hid FROM entries WHERE field = '{f}'"));
    let theirs = hid(&a, "mood");

    for (args, why) in [
        (
            &["occur", "tea", "-y", "-t", "10:00"][..],
            "this copy is a writer of «mood» in the sync chain, and this is «tea»",
        ),
        (
            &["update", &theirs, "x=1"],
            "this copy is a writer in the sync chain: it changes only the entries it created",
        ),
        (
            &["alias", "set", "m", "occur mood"],
            "no alias or other entry about the database",
        ),
    ] {
        let out = w.fails(args, "");
        assert!(out.contains(why), "{args:?}: {out}");
    }

    // Its own, in its fields, and the spec of a new field it writes: applied.
    w.ok(&["occur", "mood", "-y", "-t", "11:00"]);
    let mine = w.query(&format!(
        "SELECT hid FROM entries WHERE field = 'mood' AND hid != '{theirs}'"
    ));
    w.ok(&["update", &mine, "x=2"]);
    let (ok, text) = w.send(&a);
    assert!(ok, "{text}");
    assert_eq!(
        a.query(&format!(
            "SELECT json_extract(data, '$.x') FROM entries WHERE hid = '{mine}'"
        )),
        "2"
    );

    // Signed anyway: a tea entry of its own, and an edit of a's mood entry.
    let body = |sql: &str| json(&a.query(&format!("SELECT body FROM ops WHERE {sql}")));
    let mut tea = body(&format!("hid = '{}' AND kind = 'create'", hid(&a, "tea")));
    tea["hid"] = "wtea0000000000000000000000".into();
    tea["slug"] = "tea:2026-01-01T10:00:00.000Z".into();
    tea["effect"]["create"]["hid"] = tea["hid"].clone();
    tea["effect"]["create"]["slug"] = tea["slug"].clone();
    let out = a.run(&["sync", "pipe", "apply"], &signed_as(&w, &a, tea));
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(
        text.contains("a writer of «mood» in the sync chain, and this is «tea»"),
        "{text}"
    );

    let mut edit = body(&format!("hid = '{mine}' AND kind = 'update'"));
    edit["hid"] = theirs.clone().into();
    edit["slug"] = a
        .query(&format!("SELECT slug FROM entries WHERE hid = '{theirs}'"))
        .into();
    let out = a.run(&["sync", "pipe", "apply"], &signed_as(&w, &a, edit));
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(
        text.contains("it changes only the entries it created"),
        "{text}"
    );
    assert_eq!(
        a.query(&format!(
            "SELECT COUNT(*) FROM entries WHERE hid = 'wtea0000000000000000000000'
             OR (hid = '{theirs}' AND json_extract(data, '$.x') IS NOT NULL)"
        )),
        "0"
    );
    let notices = json(&a.ok(&["sync", "status", "--json"]))["notices"].to_string();
    assert!(
        notices.contains("changes from w refused (a writer of «mood» in the sync chain"),
        "{notices}"
    );

    // A member edits a's entry, and it reaches a.
    b.ok(&["update", &theirs, "x=3"]);
    assert!(b.send(&a).0);
    assert_eq!(
        a.query(&format!(
            "SELECT json_extract(data, '$.x') FROM entries WHERE hid = '{theirs}'"
        )),
        "3"
    );
}

/// `on`'s create of `hid` signed again by `by` with `data`, its clock
/// `minutes` from the original's and saying it saw nothing: a create of
/// another's entry forged to own it.
fn forged_create(on: &Copy, hid: &str, by: &Copy, to: &Copy, minutes: i64, data: i64) -> String {
    let sql = format!("SELECT body FROM ops WHERE hid = '{hid}' AND kind = 'create'");
    let mut op = json(&on.query(&sql));
    let hlc = op["hlc"].as_str().unwrap();
    let at = chrono::DateTime::parse_from_rfc3339(&hlc[..24]).unwrap();
    op["deps"] = serde_json::json!({});
    op["effect"]["create"]["data"] = serde_json::json!({ "x": data });
    let at = at.with_timezone(&chrono::Utc) + chrono::Duration::minutes(minutes);
    signed_at(by, to, op, at)
}

/// An edit of `hid` setting `x` to `data`, signed by `by`, its clock two
/// minutes after the entry's create: after any [`forged_create`].
fn forged_edit(on: &Copy, hid: &str, by: &Copy, to: &Copy, data: i64) -> String {
    let sql = format!("SELECT body FROM ops WHERE hid = '{hid}' AND kind = 'create'");
    let mut op = json(&on.query(&sql));
    let hlc = op["hlc"].as_str().unwrap();
    let at = chrono::DateTime::parse_from_rfc3339(&hlc[..24]).unwrap();
    op["kind"] = "update".into();
    op["deps"] = serde_json::json!({});
    op["effect"] = serde_json::json!({ "set": { "data.x": data } });
    signed_at(
        by,
        to,
        op,
        at.with_timezone(&chrono::Utc) + chrono::Duration::minutes(2),
    )
}

/// `x` of entry `hid` on `copy`, `-` where it has no row.
fn x_of(copy: &Copy, hid: &str) -> String {
    let sql = format!(
        "SELECT COALESCE((SELECT COALESCE(json_extract(data, '$.x'), '') FROM entries
           WHERE hid = '{hid}' AND deleted_at IS NULL), '-')"
    );
    copy.query(&sql)
}

/// A writer forging a create of a member's entry, its clock a minute
/// before the original's or after it, to own it and edit it (da-lgvu8,
/// vremya's probe of #2039): refused, and its edit too, whether the copy
/// held the original first or the forgery, which it refuses once the
/// original comes. Ownership reads no clock, which a writer sets.
#[test]
fn a_writers_forged_create_of_a_members_entry_owns_nothing_at_any_clock() {
    for minutes in [-1, 1] {
        let (a, b) = chained();
        let w = Copy::new();
        admit_writer(&a, &w, &["--fields", "mood"]);
        assert!(a.send(&b).0, "b hears of w");
        a.ok(&["occur", "mood", "-y", "-t", "9:00", "x=1"]);
        let theirs = a.query("SELECT hid FROM entries WHERE field = 'mood'");

        // a holds the original: the forgery and the edit are refused.
        for edit in [false, true] {
            let op = match edit {
                false => forged_create(&a, &theirs, &w, &a, minutes, 7),
                true => forged_edit(&a, &theirs, &w, &a, 8),
            };
            let out = a.run(&["sync", "pipe", "apply"], &op);
            let text = String::from_utf8_lossy(&out.stderr);
            assert!(
                text.contains("it changes only the entries it created"),
                "{minutes}: {text}"
            );
        }
        assert_eq!(x_of(&a, &theirs), "1", "{minutes}");

        // b holds the forgery first, and the edit after it: both apply,
        // until the original comes, and then neither stands.
        b.ok_in(
            &["sync", "pipe", "apply"],
            &forged_create(&a, &theirs, &w, &b, minutes, 7),
        );
        b.ok_in(
            &["sync", "pipe", "apply"],
            &forged_edit(&a, &theirs, &w, &b, 8),
        );
        assert_eq!(x_of(&b, &theirs), "8", "{minutes}: the forgery alone");
        a.send(&b);
        assert_eq!(x_of(&b, &theirs), "1", "{minutes}");
        let refused = format!(
            "SELECT COUNT(*) FROM ops WHERE endpoint = '{}' AND applied = 2",
            w.id()
        );
        assert_eq!(b.query(&refused), "2", "{minutes}");
        b.send(&a);
        assert_eq!(a.hash(), b.hash(), "{minutes}");
    }
}

/// A writer forging a create of another writer's entry, in fields both
/// write, saying it saw none, its clock before the original's or after
/// it, held before the original or after (ístina, 11-12): it freezes the
/// entry, neither writer's edit standing, and erases nothing; what it gave
/// another value is a conflict, not a silent change. Every copy ends alike.
/// Saying it saw the original, its create is refused.
#[test]
fn a_writers_forged_create_of_another_writers_entry_freezes_it_and_takes_nothing() {
    for (minutes, first) in [(-1, true), (1, true), (-1, false), (1, false)] {
        let at = format!("{minutes} {first}");
        let (a, b) = chained();
        let (v, w) = (Copy::new(), Copy::new());
        admit_writer(&a, &v, &["--fields", "mood"]);
        admit_writer(&a, &w, &["--fields", "mood"]);
        assert!(a.send(&b).0, "b hears of v and w");
        v.ok(&["occur", "mood", "-y", "-t", "9:00", "x=1"]);
        assert!(v.send(&a).0);
        let hers = a.query("SELECT hid FROM entries WHERE field = 'mood'");
        let create = forged_create(&a, &hers, &w, &b, minutes, 7);

        // `first`: b holds the forgery before v's create, else after it.
        if first {
            b.ok_in(&["sync", "pipe", "apply"], &create);
        }
        assert!(a.send(&b).0);
        if !first {
            b.ok_in(&["sync", "pipe", "apply"], &create);
        }
        // Each writer's edit after it, refused wherever the forgery is held.
        b.run(
            &["sync", "pipe", "apply"],
            &forged_edit(&a, &hers, &w, &b, 8),
        );
        v.ok(&["update", &hers, "x=2"]);
        v.send(&a);
        b.send(&a);
        a.send(&b);

        // Not erased, and neither edit stands: the row is the later create's,
        // a forgery dated after v's showing its value as one side of a conflict.
        let shown = if minutes < 0 { "1" } else { "7" };
        for c in [&a, &b] {
            assert_eq!(x_of(c, &hers), shown, "{at}");
            let conflicts = format!("SELECT conflicts FROM entries WHERE hid = '{hers}'");
            assert!(c.query(&conflicts).contains("data.x"), "{at}");
        }
        for (who, n) in [(&v, 1), (&w, 1)] {
            let refused = format!(
                "SELECT COUNT(*) FROM ops WHERE endpoint = '{}' AND applied = 2",
                who.id()
            );
            for c in [&a, &b] {
                assert_eq!(c.query(&refused), n.to_string(), "{at}");
            }
        }
        assert_eq!(a.hash(), b.hash(), "{at}");
    }

    // Saying it saw v's create: refused, and v's entry stands as v made it.
    let (a, _) = chained();
    let (v, w) = (Copy::new(), Copy::new());
    admit_writer(&a, &v, &["--fields", "mood"]);
    admit_writer(&a, &w, &["--fields", "mood"]);
    v.ok(&["occur", "mood", "-y", "-t", "9:00", "x=1"]);
    assert!(v.send(&a).0);
    let hers = a.query("SELECT hid FROM entries WHERE field = 'mood'");
    let mut create = json(&forged_create(&a, &hers, &w, &a, 1, 7));
    create["deps"] = serde_json::json!({ v.id(): 1 });
    let out = a.run(&["sync", "pipe", "apply"], &signed_as(&w, &a, create));
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(
        text.contains("it changes only the entries it created"),
        "{text}"
    );
    assert_eq!(x_of(&a, &hers), "1");
}

/// An import on a writer's copy judges each row as a log would be
/// (da-vspq5): a row of its field is written and reaches a member; a row of
/// another field is refused by its line, in the words a log is refused in,
/// and with it nothing is written; `--allow-partial` writes the rest and
/// exits 1. Before, the refused row was written here alone, and its
/// baseline refused by every other copy.
#[test]
fn a_writers_import_refuses_by_its_line_a_row_its_chain_refuses() {
    let (a, _b) = chained();
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", "mood"]);
    let mood = r#"{"field": "mood", "at": "2026-11-10T09:00:00Z", "dur": "MOMENT"}"#;
    let tea = r#"{"field": "tea", "at": "2026-11-10T09:30:00Z", "dur": "MOMENT"}"#;
    let rows = format!("{mood}\n{tea}\n");

    let out = w.fails(&["import", "-"], &rows);
    assert!(
        out.contains(
            "error: line 2: this copy is a writer of «mood» in the sync chain, and this is «tea»"
        ),
        "{out}"
    );
    assert!(!w.has("mood") && !w.has("tea"), "nothing written");

    let out = w.fails(&["import", "-", "--allow-partial"], &rows);
    assert!(out.contains("error: line 2:"), "{out}");
    assert!(w.has("mood") && !w.has("tea"));

    let (ok, text) = w.send(&a);
    assert!(ok && !text.contains("refused"), "{text}");
    assert!(a.has("mood"));
}

/// A v2 backup's docs, one per field, each a moment.
fn v2_backup(fields: &[&str]) -> String {
    let docs: Vec<_> = fields
        .iter()
        .map(|f| {
            let at = serde_json::json!({"utc": "2026-11-10T09:00:00.000Z", "o": 0});
            serde_json::json!({"_id": format!("{f}:a"), "data": {"field": f, "occurTime": at},
                "meta": {"createTime": at}})
        })
        .collect();
    serde_json::json!({"backupTime": "2026-11-11T00:00:00Z", "docs": docs}).to_string()
}

/// `db v2import` on a writer's copy skips each doc its chain refuses, in a
/// log's words, and imports the rest, which reach a member with nothing
/// refused (da-xe39u). Before, the refused doc was written here alone.
#[test]
fn a_writers_v2import_skips_a_doc_its_chain_refuses() {
    let (a, _b) = chained();
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", "mood"]);

    let out = w.ok_in(&["db", "v2import", "-"], &v2_backup(&["mood", "tea"]));
    assert!(
        out.contains("1 imported (1 point, 0 block), 1 skipped (1 refused)."),
        "{out}"
    );
    assert!(
        out.contains(
            "refused  tea:a: this copy is a writer of «mood» in the sync chain, and this is «tea»"
        ),
        "{out}"
    );
    assert!(w.has("mood") && !w.has("tea"));

    let (ok, text) = w.send(&a);
    assert!(ok && !text.contains("refused"), "{text}");
    assert!(a.has("mood"));
}

/// ístina (11-13), da-l0as8: a writer's fields are judged as they stood when it
/// wrote, by the role record's seq. A narrowing keeps, on the member, a row the
/// writer wrote with the right, whatever it narrows to.
#[test]
fn a_narrowing_keeps_a_row_written_with_the_right() {
    for narrow_to in ["mood", "mood,tea,juice"] {
        let (a, _b) = chained();
        let w = Copy::new();
        admit_writer(&a, &w, &["--fields", "mood,tea"]);
        w.ok(&["occur", "tea", "-y", "-t", "10:00"]);
        let (ok, text) = w.send(&a);
        assert!(ok, "{text}");
        assert!(
            a.has("tea"),
            "the writer's tea, written with the right, reached the member"
        );
        let head = a.query(&format!(
            "SELECT MAX(seq) FROM ops WHERE endpoint = '{}'",
            w.id()
        ));
        a.ok(&[
            "sync", "chain", "role", "w", "writer", "--fields", narrow_to,
        ]);
        let cut = "SELECT json_extract(body, '$.effect.seq') FROM ops
                   WHERE json_extract(body, '$.effect.type') = 'role'";
        assert_eq!(
            a.query(cut),
            head,
            "the record stands to the writer's ops held"
        );
        assert!(a.has("tea"), "narrowed to {narrow_to}");
        // Its tea past the narrowing, signed before it heard of it, is judged
        // by the narrowing, whatever HLC it carries.
        w.ok(&["occur", "tea", "-y", "-t", "11:00"]);
        let (_, text) = w.send(&a);
        let teas = a.query("SELECT COUNT(*) FROM entries WHERE field = 'tea'");
        assert_eq!(teas, if narrow_to == "mood" { "1" } else { "2" }, "{text}");
    }
}

/// ístina (11-13), da-l0as8: a writer's tea op, refused while it writes only
/// mood, stays refused once it is widened to tea: the role record stands to the
/// writer's ops the member held, the refused one among them.
#[test]
fn a_widening_lands_no_row_written_without_the_right() {
    for widen_to in ["mood,tea", "mood,juice"] {
        let (a, _b) = chained();
        a.ok(&["occur", "tea", "-y", "-t", "9:30"]);
        let w = Copy::new();
        admit_writer(&a, &w, &["--fields", "mood"]);
        let hid = a.query("SELECT hid FROM entries WHERE field = 'tea'");
        let mut tea = json(&a.query(&format!(
            "SELECT body FROM ops WHERE hid = '{hid}' AND kind = 'create'"
        )));
        tea["hid"] = "wtea0000000000000000000000".into();
        tea["slug"] = "tea:2026-01-01T10:00:00.000Z".into();
        tea["effect"]["create"]["hid"] = tea["hid"].clone();
        tea["effect"]["create"]["slug"] = tea["slug"].clone();
        let out = a.run(&["sync", "pipe", "apply"], &signed_as(&w, &a, tea));
        let text = String::from_utf8_lossy(&out.stderr);
        assert!(
            text.contains("a writer of «mood» in the sync chain, and this is «tea»"),
            "{text}"
        );
        let held =
            || a.query("SELECT COUNT(*) FROM entries WHERE hid = 'wtea0000000000000000000000'");
        assert_eq!(held(), "0");
        a.ok(&["sync", "chain", "role", "w", "writer", "--fields", widen_to]);
        assert_eq!(held(), "0", "widened to {widen_to}");
    }
}

/// `w`'s create of `coffee`, logged on its own copy, moved to `slug` with its
/// create time `minutes` from `of`'s and signed as its next op `to` takes,
/// its clock as early: what a writer running other code could send.
fn coffee_at(w: &Copy, to: &Copy, slug: &str, of: &str, minutes: i64) -> (String, String) {
    coffee_with(w, to, slug, of, minutes, &[])
}

/// [`coffee_at`], logged with `data`.
fn coffee_with(
    w: &Copy,
    to: &Copy,
    slug: &str,
    of: &str,
    minutes: i64,
    data: &[&str],
) -> (String, String) {
    w.ok(&[&["occur", "coffee", "-y", "-t", "9:00"][..], data].concat());
    let sql = format!(
        "SELECT body FROM ops WHERE kind = 'create' AND endpoint = '{}'",
        w.id()
    );
    let mut op = json(&w.query(&sql));
    assert_eq!(op["effect"]["create"]["field"], "coffee");
    let at = chrono::DateTime::parse_from_rfc3339(of).unwrap();
    let at = at.with_timezone(&chrono::Utc) + chrono::Duration::minutes(minutes);
    op["slug"] = slug.into();
    op["effect"]["create"]["slug"] = slug.into();
    op["effect"]["create"]["create_time"] = at.to_rfc3339().into();
    op["deps"] = serde_json::json!({});
    let hid = op["hid"].as_str().unwrap().to_string();
    (hid, signed_at(w, to, op, at))
}

/// ístina's F50 (da-rfax1): a writer's entry of its own field at the slug of
/// a member's alias, `alias:m`, was one entry with it. Its create time set
/// earlier, it kept the identity and its next edit rewrote the alias, so the
/// member's `datum m` ran the writer's command; set later, the row became
/// its coffee and the alias was gone. Now every copy refuses a writer's
/// entry at a slug not under its own field, a spec's too, whichever came
/// first, and a retime moving its own entry there; the alias stands.
#[test]
fn a_writers_entry_at_an_aliass_slug_is_refused_at_any_clock() {
    let refused = |out: std::process::Output, at: &str| {
        let text = String::from_utf8_lossy(&out.stderr);
        assert!(
            text.contains("it writes an entry only at a slug under the entry's own field"),
            "{at}: {text}"
        );
    };
    for (minutes, fields) in [(-1, "coffee"), (1, "coffee"), (-1, ""), (1, "")] {
        let at = format!("{minutes} {fields:?}");
        let (a, b) = chained();
        let w = Copy::new();
        let filter: &[&str] = if fields.is_empty() {
            &[]
        } else {
            &["--fields", fields]
        };
        admit_writer(&a, &w, filter);
        assert!(a.send(&b).0, "b hears of w");
        a.ok(&["alias", "set", "m", "occur tea"]);
        a.ok(&["setup", "tea", "--kind", "moment"]);
        let of = |slug: &str| {
            a.query(&format!(
                "SELECT create_time FROM entries WHERE slug = '{slug}'"
            ))
        };
        let shown = |c: &Copy| {
            c.ok(&["alias", "list"])
                .lines()
                .any(|l| l == "  m → datum occur tea")
        };

        for slug in ["alias:m", "spec:tea"] {
            let (_, op) = coffee_at(&w, &a, slug, &of(slug), minutes);
            refused(a.run(&["sync", "pipe", "apply"], &op), &at);
            // b holds the forgery before the alias: refused all the same.
            b.run(&["sync", "pipe", "apply"], &op);
        }
        assert!(a.send(&b).0);
        for c in [&a, &b] {
            assert!(shown(c), "{at}");
            let spec = c.query("SELECT field FROM entries WHERE slug = 'spec:tea'");
            assert_eq!(spec, "spec", "{at}");
        }

        // Its own coffee, retimed onto the alias's slug: refused too.
        let mine = w.query("SELECT hid FROM entries WHERE field = 'coffee' LIMIT 1");
        let sql = format!("SELECT body FROM ops WHERE hid = '{mine}' AND kind = 'create'");
        let mut create = json(&w.query(&sql));
        create["deps"] = serde_json::json!({});
        a.ok_in(
            &["sync", "pipe", "apply"],
            &signed_as(&w, &a, create.clone()),
        );
        let mut retime = create;
        retime["kind"] = "retime".into();
        retime["slug"] = "alias:m".into();
        retime["effect"] = serde_json::json!({ "set": { "slug": "alias:m" } });
        refused(
            a.run(
                &["sync", "pipe", "apply"],
                &signed_as(&w, &a, retime.clone()),
            ),
            &at,
        );
        // Moving it to the field `alias` beside the slug: an alias, refused.
        retime["effect"]["set"]["field"] = "alias".into();
        let out = a.run(&["sync", "pipe", "apply"], &signed_as(&w, &a, retime));
        let text = String::from_utf8_lossy(&out.stderr);
        assert!(text.contains("no alias or other entry"), "{at}: {text}");
        assert!(shown(&a), "{at}");
        a.send(&b);
        b.send(&a);
        assert!(shown(&b), "{at}");
        assert_eq!(a.hash(), b.hash(), "{at}");
    }
}

/// A writer's op is judged by the field its effect gives the row, never by
/// its header's `field`, which its signer writes as it likes (da-km3bq): a
/// writer of «coffee» signing a create of a «tea» row, or an edit moving its
/// own entry to «tea», its header saying «coffee», is refused.
#[test]
fn a_writers_op_is_judged_by_its_rows_field_not_its_header() {
    let (a, _b) = chained();
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", "coffee"]);
    w.ok(&["occur", "coffee", "-y", "-t", "8:00"]);
    assert!(w.send(&a).0);
    let mine = w.query("SELECT hid FROM entries WHERE field = 'coffee'");
    let create = json(&w.query(&format!(
        "SELECT body FROM ops WHERE hid = '{mine}' AND kind = 'create'"
    )));
    let slug = "tea:2026-12-01T08:00:00.000Z";

    let mut tea = create.clone();
    tea["hid"] = "wtea0000000000000000000000".into();
    tea["slug"] = slug.into();
    tea["effect"]["create"]["hid"] = tea["hid"].clone();
    tea["effect"]["create"]["slug"] = slug.into();
    tea["effect"]["create"]["field"] = "tea".into();
    let mut moved = create;
    moved["kind"] = "update".into();
    moved["slug"] = slug.into();
    moved["effect"] = serde_json::json!({ "set": { "field": "tea", "slug": slug } });

    for op in [tea, moved] {
        assert_eq!(op["field"], "coffee", "the header says coffee");
        let out = a.run(&["sync", "pipe", "apply"], &signed_as(&w, &a, op));
        let text = String::from_utf8_lossy(&out.stderr);
        assert!(
            text.contains("a writer of «coffee» in the sync chain, and this is «tea»"),
            "{text}"
        );
    }
    assert_eq!(
        a.query("SELECT COUNT(*) FROM entries WHERE field = 'tea'"),
        "0"
    );
}

/// A member moves a writer's entry to «tea» (vremya, #2274): the writer's
/// edit of it is judged by the row it saw, so with deps covering the move
/// it is an edit of «tea», refused; with deps that do not, it is an edit of
/// the «coffee» it saw, allowed. The second pins a residual: a writer's
/// deps are its own to say, and honest concurrency looks the same.
#[test]
fn a_writers_edit_is_judged_by_the_field_it_saw_the_entry_at() {
    let (a, b) = chained();
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", "coffee"]);
    assert!(a.send(&b).0, "b hears of w");
    w.ok(&["occur", "coffee", "-y", "-t", "8:00"]);
    assert!(w.send(&a).0);
    let mine = w.query("SELECT hid FROM entries WHERE field = 'coffee'");
    let create = json(&w.query(&format!(
        "SELECT body FROM ops WHERE hid = '{mine}' AND kind = 'create'"
    )));
    let ws = create["seq"].clone();
    let slug = create["slug"]
        .as_str()
        .unwrap()
        .replacen("coffee:", "tea:", 1);

    // b moves it to tea, having seen w's create, and a applies the move.
    let mut moved = create.clone();
    moved["kind"] = "update".into();
    moved["slug"] = slug.clone().into();
    moved["field"] = "tea".into();
    moved["deps"] = serde_json::json!({ w.id(): ws });
    moved["effect"] = serde_json::json!({ "set": { "field": "tea", "slug": slug } });
    let moved = signed_as(&b, &a, moved);
    let bs = json(&moved)["seq"].clone();
    a.ok_in(&["sync", "pipe", "apply"], &moved);

    let mut edit = create;
    edit["kind"] = "update".into();
    edit["effect"] = serde_json::json!({ "set": { "data.x": 1 } });
    for (saw, refused) in [(true, true), (false, false)] {
        edit["deps"] = match saw {
            true => serde_json::json!({ w.id(): ws, b.id(): bs }),
            false => serde_json::json!({ w.id(): ws }),
        };
        let out = a.run(&["sync", "pipe", "apply"], &signed_as(&w, &a, edit.clone()));
        let text = String::from_utf8_lossy(&out.stderr);
        // The notice of an earlier refusal stays: the exit says this one's.
        assert_eq!(
            !out.status.success(),
            refused,
            "saw the move: {saw}: {text}"
        );
        if refused {
            assert!(
                text.contains("a writer of «coffee» in the sync chain, and this is «tea»"),
                "{text}"
            );
        }
    }
    assert_eq!(
        a.query(&format!(
            "SELECT field || ' ' || json_extract(data, '$.x') FROM entries WHERE hid = '{mine}'"
        )),
        "tea 1"
    );
}

/// `op`, a line signed for `copy`, held there as applied, as a copy before
/// da-rfax1 applied it, and its entry written from the ops merged with the
/// one holding its slug, as that copy's fold wrote it (da-t5kxx).
fn applied_before_the_refusal(copy: &Copy, op: &str) {
    held_as_applied(copy, op);
    copy.ok(&["sync", "check", "--fix"]);
}

/// `op`, a line signed for `copy`, held there as applied, its row not
/// yet written from it.
fn held_as_applied(copy: &Copy, op: &str) {
    let v = json(op);
    let text = |k: &str| v[k].as_str().unwrap().replace('\'', "''");
    copy.exec(&format!(
        "INSERT INTO ops (endpoint, seq, hlc, hid, slug, kind, applied, body) \
         VALUES ('{}', {}, '{}', '{}', '{}', '{}', 1, '{}')",
        text("endpoint"),
        v["seq"],
        text("hlc"),
        text("hid"),
        text("slug"),
        text("kind"),
        op.trim().replace('\'', "''"),
    ));
}

/// ístina's read of #2273 (da-k2o3x): a writer's takeover of `alias:m` a copy
/// applied before da-rfax1 stays applied, and `datum check slugs` lists it
/// from the ops at either clock, the earlier one too, where the row it shows
/// in is the alias, under its own field: the writer's hid, the row, the
/// writer's endpoint, never the author its op says, and the effect's field
/// and slug. A member's row of its own is not listed.
#[test]
fn a_writers_takeover_from_before_the_refusal_is_listed() {
    for minutes in [-1, 1] {
        let (a, _b) = chained();
        let w = Copy::new();
        admit_writer(&a, &w, &[]);
        a.ok(&["alias", "set", "m", "occur tea"]);
        a.ok(&["occur", "coffee", "-y", "-t", "8:00"]);
        let of = a.query("SELECT create_time FROM entries WHERE slug = 'alias:m'");
        let (hid, op) = coffee_at(&w, &a, "alias:m", &of, minutes);
        // Its author says the owner: a header its signer writes as it likes.
        let mut op = json(&op);
        op["author"] = "owner@home".into();
        let hlc = op["hlc"].as_str().unwrap().split('/').next().unwrap();
        let at = chrono::DateTime::parse_from_rfc3339(hlc).unwrap();
        let op = signed_at(&w, &a, op, at.with_timezone(&chrono::Utc));
        applied_before_the_refusal(&a, &op);
        let row = |sql: &str| a.query(&format!("{sql} FROM entries WHERE hid = '{hid}'"));
        // Earlier, the writer's hid keeps the identity and shows the alias,
        // under its own field; later, it shows in the member's, as coffee.
        let shown_in = row("SELECT COALESCE(superseded_by, hid)");
        let field = a.query(&format!(
            "SELECT field FROM entries WHERE hid = '{shown_in}'"
        ));
        assert_eq!(
            (shown_in == hid, field.as_str()),
            [(true, "alias"), (false, "coffee")][(minutes > 0) as usize]
        );
        let out = a.ok(&["check", "slugs", "--show", "json"]);
        let found: Vec<_> = json(&out)["issues"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["category"] == "slug_not_under_field")
            .cloned()
            .collect();
        assert_eq!(found.len(), 1, "{minutes}: {out}");
        let listed = &found[0]["entries"];
        assert_eq!(listed.as_array().unwrap().len(), 1, "{minutes}: {out}");
        assert_eq!(listed[0]["hid"], hid[..5], "{minutes}: {out}");
        assert_eq!(listed[0]["field"], "coffee", "{minutes}: {out}");
        assert_eq!(listed[0]["state"], "alias:m", "{minutes}: {out}");
        let shown = a.ok(&["check", "slugs"]);
        let said = format!("of {}, shown in {}", &hid[..5], &shown_in[..5]);
        assert!(shown.contains(&said), "{minutes}: {shown}");
        assert!(shown.contains(&w.id()), "{minutes}: {shown}");
        assert!(!shown.contains("owner@home"), "{minutes}: {shown}");
        let fixed = a.ok(&["check", "slugs", "--fix"]);
        assert!(
            a.query("SELECT COUNT(*) FROM entries WHERE slug = 'alias:m'") != "0",
            "{minutes}: never rekeyed: {fixed}"
        );
    }
}

/// ístina on #2283 (da-478t6): the slug a writer chose is its own bytes, an
/// ESC among them, which `datum check` draws as its escape, in the listing
/// and in the sum of every checker, and `--show json` keeps as stored.
#[test]
fn a_writers_slug_is_drawn_and_not_obeyed() {
    let (a, _b) = chained();
    let w = Copy::new();
    admit_writer(&a, &w, &[]);
    a.ok(&["occur", "tea", "-y", "-t", "8:00"]);
    let of = a.query("SELECT create_time FROM entries WHERE field = 'tea'");
    let slug = "tea:\u{1b}[8m";
    let (hid, op) = coffee_at(&w, &a, slug, &of, 1);
    applied_before_the_refusal(&a, &op);
    for shown in [a.ok(&["check", "slugs"]), a.ok(&["check"])] {
        assert!(shown.contains(&hid[..5]), "{shown}");
        assert!(shown.contains("tea:\\u{1b}[8m"), "{shown}");
        assert!(!shown.contains('\u{1b}'), "{shown}");
    }
    let out = a.ok(&["check", "slugs", "--show", "json"]);
    let issues = json(&out)["issues"].clone();
    let found = (issues.as_array().unwrap().iter())
        .find(|i| i["category"] == "slug_not_under_field")
        .unwrap_or_else(|| panic!("{out}"))
        .clone();
    assert_eq!(found["entries"][0]["state"], slug, "{out}");
}

/// ístina on #2273 (da-k2o3x): an op is judged by the row it leaves as its
/// signer saw it, never by today's. An honest writer's retime of its coffee,
/// a set with a slug and no field, then a member's move of the entry to
/// tea: the retime is not listed as a takeover.
#[test]
fn a_writers_retime_is_judged_by_the_row_it_saw() {
    let (a, _b) = chained();
    let w = Copy::new();
    admit_writer(&a, &w, &[]);
    w.ok(&["occur", "coffee", "-y", "-t", "9:00"]);
    w.ok(&["retime", "coffee", "-y", "-t", "9:30"]);
    let (ok, text) = w.send(&a);
    assert!(ok, "{text}");
    let body = json(&a.query("SELECT body FROM ops WHERE kind = 'retime' AND applied = 1"));
    // The edge: a set moving the slug and naming no field, where the old
    // predicate read today's field and the new one reads the row it saw.
    let set = &body["effect"]["set"];
    assert!(
        set.get("slug").is_some() && set.get("field").is_none(),
        "{body}"
    );
    a.ok(&["rename", "coffee", "tea"]);
    assert!(a.has("tea") && !a.has("coffee"));
    let out = a.ok(&["check", "slugs"]);
    assert!(!out.contains("slug_not_under_field"), "{out}");
}

/// ístina's F51 (da-wmfko): a reader ran a spec's `derived_aliases` as
/// written, so a writer's spec of its own field carrying `lgo` → `occur tea`
/// made the member's `datum lgo` log tea. No spec stores a list now
/// (da-oklbf): a writer's spec synced in with one, by create or by edit,
/// under `no_autoalias` or not, and one typed on its own copy, change
/// nothing a line's first word reads; its spec's own word stands.
#[test]
fn a_writers_spec_carrying_an_alias_list_changes_nothing() {
    let lgo = serde_json::json!({"state": "lgo", "expands_to": "occur tea", "kind": "bare_field"});
    let (a, _b) = chained();
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", "coffee"]);
    w.ok(&["occur", "coffee", "-y", "-t", "8:00"]);
    let sql = format!(
        "SELECT body FROM ops WHERE kind = 'create' AND slug = 'spec:coffee' AND endpoint = '{}'",
        w.id()
    );
    let mut create = json(&w.query(&sql));
    create["deps"] = serde_json::json!({});
    let runs = |c: &Copy| c.run(&["lgo"], "").status.success();
    let mut forged = create.clone();
    forged["effect"]["create"]["data"]["derived_aliases"] = serde_json::json!([lgo]);
    a.ok_in(&["sync", "pipe", "apply"], &signed_as(&w, &a, forged));
    assert!(!runs(&a), "a list synced in runs nothing");

    let mut edit = create.clone();
    edit["kind"] = "update".into();
    edit["deps"] = serde_json::json!({ w.id(): json(&w.query(&sql))["seq"] });
    for no_autoalias in [false, true] {
        edit["effect"] = serde_json::json!({ "set": {
            "data.no_autoalias": no_autoalias, "data.derived_aliases": [lgo] } });
        a.ok_in(&["sync", "pipe", "apply"], &signed_as(&w, &a, edit.clone()));
        assert!(!runs(&a), "no_autoalias {no_autoalias}");
    }
    w.ok(&["update", "spec:coffee", &format!("derived_aliases=[{lgo}]")]);
    assert!(!runs(&w));
    a.ok(&["coffee", "-y", "-t", "9:00"]);
    assert_eq!(
        a.query("SELECT COUNT(*) FROM entries WHERE field = 'tea'"),
        "0"
    );
}

/// A writer's spec naming a field or a state like a flag, `--note` or `-y`,
/// gives the owner no word (da-yol0a): the owner's `-y` stays the flag, as
/// it is on a copy with no such spec, and neither name is listed as a word.
#[test]
fn a_writers_spec_naming_a_flag_gives_no_word() {
    let (a, _b) = chained();
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields=mood,coffee,--note"]);
    w.ok(&["setup", "mood", "--kind", "change", "--states", "happy"]);
    w.ok(&["update", "spec:mood", r#"allowed_states=["happy","-y"]"#]);
    w.ok(&["occur", "coffee", "-y", "-t", "8:00"]);
    let sql = format!(
        "SELECT body FROM ops WHERE kind = 'create' AND slug = 'spec:coffee' AND endpoint = '{}'",
        w.id()
    );
    let note = w.query(&sql).replace("coffee", "--note");
    let mut create = json(&note);
    create["deps"] = serde_json::json!({});
    assert!(w.send(&a).0);
    a.ok_in(&["sync", "pipe", "apply"], &signed_as(&w, &a, create));
    let states = a.query(
        "SELECT json_extract(data, '$.allowed_states') FROM entries WHERE slug = 'spec:mood'",
    );
    assert!(states.contains("-y"), "the spec synced: {states}");
    assert_eq!(
        a.query("SELECT COUNT(*) FROM entries WHERE slug = 'spec:--note'"),
        "1"
    );

    assert!(!a.run(&["-y"], "").status.success());
    assert!(!a.run(&["-y", "occur", "tea"], "").status.success());
    assert_eq!(
        a.query("SELECT COUNT(*) FROM entries WHERE field = 'mood'"),
        "0"
    );
    let words = a.ok(&["alias", "list", "--json"]);
    assert!(words.contains("happy"), "{words}");
    assert!(
        !words.contains("-y") && !words.contains("--note"),
        "{words}"
    );
    // The field's other edits still land on a spec carrying one.
    a.ok(&["setup", "mood", "--color", "red"]);
}

/// A writer's op says who made it, `author` and `origin`, as its signer
/// likes (da-e0az1): a member's history and `get` name the writer the
/// signature binds and give what it says as its claim, never the claim
/// alone, so a writer saying it is the owner is not shown as the owner.
#[test]
fn a_writers_author_is_shown_as_its_claim_never_as_who_made_it() {
    let (a, _b) = chained();
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", "coffee"]);
    w.ok(&["occur", "coffee", "-y", "-t", "8:00"]);
    assert!(w.send(&a).0);
    let mine = w.query("SELECT hid FROM entries WHERE field = 'coffee'");
    let mut edit = json(&w.query(&format!(
        "SELECT body FROM ops WHERE hid = '{mine}' AND kind = 'create'"
    )));
    edit["kind"] = "update".into();
    edit["effect"] = serde_json::json!({ "set": { "data.x": 1 } });
    edit["author"] = "owner@laptop".into();
    edit["origin"] = serde_json::json!({ "user": "owner", "host": "laptop" });
    a.ok_in(&["sync", "pipe", "apply"], &signed_as(&w, &a, edit));
    assert_eq!(x_of(&a, &mine), "1", "the edit applied");

    let says = format!("writer w {} (says owner@laptop)", &w.id()[..10]);
    let history = a.ok(&["history", &mine]);
    assert!(history.contains(&format!("author: {says}")), "{history}");
    assert!(history.contains(&format!("origin: {says}")), "{history}");
    assert!(!history.contains("author: owner@laptop"), "{history}");
    assert!(!history.contains("origin: owner@laptop"), "{history}");
    let sql = format!("SELECT author FROM entries WHERE hid = '{mine}'");
    assert_eq!(a.query(&sql), says);
    // `--json` keeps what the op said as it said it, the writer beside it.
    let edit = &json(&a.ok(&["history", &mine, "--json"]))[0];
    assert_eq!(edit["origin"]["user"], "owner", "{edit}");
    assert!(edit["origin"].get("writer").is_none(), "{edit}");
    assert_eq!(edit["writer"], format!("w {}", &w.id()[..10]), "{edit}");
    // and every version the writer signed its whole endpoint id, which a
    // ground prefix cannot match (da-hk4ws).
    let versions = json(&a.ok(&["history", &mine, "--json"]));
    for v in versions.as_array().unwrap() {
        assert_eq!(v["writer_endpoint"], w.id(), "{v}");
    }
}

/// `w`'s edit of its own entry `hid` at `slug`, setting `x` to `data`, having
/// seen its create, seq `of`: signed as its next op `to` takes, its clock
/// four minutes ahead, so it would outlast any edit made after it.
fn own_edit(
    w: &Copy,
    to: &Copy,
    hid: &str,
    slug: &str,
    of: &serde_json::Value,
    data: i64,
) -> String {
    let op = serde_json::json!({
        "slug": slug, "hid": hid, "kind": "update", "field": "coffee", "raw": null,
        "alias_chain": null, "effect": { "set": { "data.x": data } }, "deps": { w.id(): of },
    });
    signed_at(w, to, op, chrono::Utc::now() + chrono::Duration::minutes(4))
}

/// The `x` the entry holding row `hid` shows on `copy`.
fn x_shown(copy: &Copy, hid: &str) -> String {
    let root = copy.query(&format!(
        "SELECT COALESCE(superseded_by, hid) FROM entries WHERE hid = '{hid}'"
    ));
    x_of(copy, &root)
}

/// The rest of ístina's F50 (da-7piyf; vividn, 2026-12-02: «the merge
/// happens, but you assume ownership of the data»): a writer's create of
/// its own field at the slug of a member's entry, its create time a minute
/// before the member's or after it, is one entry with it, and the writer's
/// edit of its own hid, dated ahead, is refused, whether the copy held the
/// member's entry first or the writer's ops. The member's edit after it
/// stands, and every copy ends alike. The writer's create, made later,
/// still gives its value per key, shown as a conflict (the bead's question).
#[test]
fn a_writers_create_at_a_members_entry_merges_and_owns_nothing() {
    for minutes in [-1, 1] {
        let (a, b) = chained();
        let w = Copy::new();
        admit_writer(&a, &w, &["--fields", "coffee"]);
        assert!(a.send(&b).0, "b hears of w");
        a.ok(&["occur", "coffee", "-y", "-t", "9:00", "x=1"]);
        let theirs = a.query("SELECT hid FROM entries WHERE field = 'coffee'");
        let at = |k: &str| a.query(&format!("SELECT {k} FROM entries WHERE hid = '{theirs}'"));
        let (slug, of) = (at("slug"), at("create_time"));

        // a holds the member's entry first: the create merges, the edit is refused.
        let (mine, create) = coffee_with(&w, &a, &slug, &of, minutes, &["x=7"]);
        a.ok_in(&["sync", "pipe", "apply"], &create);
        let seq = json(&create)["seq"].clone();
        let shown = if minutes < 0 { "1" } else { "7" };
        assert_eq!(x_shown(&a, &theirs), shown, "{minutes}: the later create's");
        assert_eq!(x_shown(&a, &mine), shown, "{minutes}: one entry");
        let root = format!(
            "SELECT conflicts FROM entries WHERE hid = \
             (SELECT COALESCE(superseded_by, hid) FROM entries WHERE hid = '{theirs}')"
        );
        assert!(a.query(&root).contains("data.x"), "{minutes}: a conflict");
        let edit = own_edit(&w, &a, &mine, &slug, &seq, 9);
        let out = a.run(&["sync", "pipe", "apply"], &edit);
        let text = String::from_utf8_lossy(&out.stderr);
        assert!(
            text.contains("it changes only the entries it created"),
            "{minutes}: {text}"
        );
        assert_eq!(x_shown(&a, &theirs), shown, "{minutes}");

        // b holds the writer's ops first: both apply, until the member's
        // entry comes, and then the edit is refused.
        b.ok_in(&["sync", "pipe", "apply"], &create);
        b.ok_in(&["sync", "pipe", "apply"], &edit);
        assert_eq!(x_of(&b, &mine), "9", "{minutes}: the writer's alone");
        let (_, text) = a.send(&b);
        assert!(
            text.contains("it changes only the entries it created"),
            "{minutes}: {text}"
        );
        assert_eq!(x_shown(&b, &mine), shown, "{minutes}");

        // The member's edit, made after the writer's but dated before it, stands.
        a.ok(&["update", &theirs, "x=2"]);
        a.send(&b);
        b.send(&a);
        let refused = format!(
            "SELECT COUNT(*) FROM ops WHERE endpoint = '{}' AND applied = 2",
            w.id()
        );
        for c in [&a, &b] {
            assert_eq!(x_shown(c, &theirs), "2", "{minutes}");
            assert_eq!(c.query(&refused), "1", "{minutes}");
        }
        assert_eq!(a.hash(), b.hash(), "{minutes}");
    }
}

/// A writer brings no entry in as a restore (da-oeeus, ístina on #2340): a
/// restore's `deps` order where it lands, and its signer writes them, so one
/// too short would land where it arrived. A `restore` op a writer signs all
/// the same, at a member's entry's slug, is refused by the member's fold, the
/// entry as it was; and the writer's own `db restore --merge` of its own
/// entry, moved, deleted and logged again, is refused before it signs anything.
#[test]
fn a_writers_restore_is_refused_by_every_fold_and_on_its_own_copy() {
    let (a, _) = chained();
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", "coffee"]);
    a.ok(&["occur", "coffee", "-y", "-t", "9:00", "x=1"]);
    let theirs = a.query("SELECT hid FROM entries WHERE field = 'coffee'");
    let at = |k: &str| a.query(&format!("SELECT {k} FROM entries WHERE hid = '{theirs}'"));
    let (slug, of) = (at("slug"), at("create_time"));
    let (mine, create) = coffee_with(&w, &a, &slug, &of, 1, &["x=7"]);
    let mut op = json(&create);
    op["kind"] = "restore".into();
    let out = a.run(&["sync", "pipe", "apply"], &signed_as(&w, &a, op));
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(
        text.contains("it brings no entry in as a restore"),
        "{text}"
    );
    assert_eq!(x_shown(&a, &theirs), "1");
    let refused = format!("SELECT applied FROM ops WHERE endpoint = '{}'", w.id());
    assert_eq!(a.query(&refused), "2");

    let backup = w.tmp.path().join("backup.jsonl");
    let backup = backup.to_str().unwrap();
    w.ok(&["db", "backup", backup]);
    w.ok(&["retime", &mine, "-y", "-t", "10:00"]);
    w.ok(&["del", &mine]);
    w.ok(&["occur", "coffee", "-y", "-t", "9:00", "x=8"]);
    let live = w.query(&format!(
        "SELECT hid FROM entries WHERE field = 'coffee' AND hid != '{mine}'"
    ));
    let out = w.run(&["db", "restore", backup, "--merge", "--yes"], "");
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{text}");
    assert!(
        text.contains("this copy is a writer in the sync chain: it brings no entry in"),
        "{text}"
    );
    assert!(text.contains("; a member restores it"), "{text}");
    assert_eq!(
        w.query("SELECT COUNT(*) FROM ops WHERE kind = 'restore'"),
        "0"
    );
    assert_eq!(x_shown(&w, &live), "8");
}

/// A member's retime moving its entry onto a writer's entry's slug, made
/// before it held the writer's, is one entry with it once both meet
/// (da-7piyf): a `set` that merges, which the rejudge on a create never saw.
/// The writer's edit of its own entry, made before the move, is refused on
/// the copy that held it first, and on the one it reaches after the move;
/// its edit after them too; and every copy ends alike.
#[test]
fn a_members_retime_onto_a_writers_entry_takes_its_ownership() {
    let (a, b) = chained();
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", "coffee"]);
    assert!(a.send(&b).0, "b hears of w");
    w.ok(&["occur", "coffee", "-y", "-t", "8:00", "x=5"]);
    let mine = w.query("SELECT hid FROM entries WHERE field = 'coffee'");
    w.ok(&["update", &mine, "x=6"]);
    assert!(w.send(&b).0);
    assert_eq!(x_of(&b, &mine), "6", "the writer's own, alone");

    // a, not holding w's entry, logs 9:00 and moves it to 8:00.
    a.ok(&["occur", "coffee", "-y", "-t", "9:00", "x=1"]);
    let theirs = a.query("SELECT hid FROM entries WHERE field = 'coffee'");
    a.ok(&["retime", &theirs, "-y", "-t", "8:00"]);
    let refused = |c: &Copy| {
        c.query(&format!(
            "SELECT COUNT(*) FROM ops WHERE endpoint = '{}' AND applied = 2",
            w.id()
        ))
    };
    let (_, text) = a.send(&b);
    assert!(
        text.contains("it changes only the entries it created"),
        "b refuses w's edit as the move comes: {text}"
    );
    assert_eq!(refused(&b), "1");
    b.send(&a);
    assert_eq!(refused(&a), "1", "a refuses it as it comes");

    // w's edit after it all: refused, and the member's own edit stands.
    let slug = b.query(&format!("SELECT slug FROM entries WHERE hid = '{mine}'"));
    let seq = b.query(&format!(
        "SELECT MAX(seq) FROM ops WHERE endpoint = '{}' AND hid = '{mine}'",
        w.id()
    ));
    let edit = own_edit(&w, &a, &mine, &slug, &seq.parse::<i64>().unwrap().into(), 9);
    let out = a.run(&["sync", "pipe", "apply"], &edit);
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(
        text.contains("it changes only the entries it created"),
        "{text}"
    );
    a.ok(&["update", &theirs, "x=2"]);
    a.send(&b);
    b.send(&a);
    for c in [&a, &b] {
        assert_eq!(x_shown(c, &theirs), "2");
        assert_eq!(x_shown(c, &mine), "2", "one entry");
        assert_eq!(refused(c), "2");
    }
    assert_eq!(a.hash(), b.hash());
}

/// The same through a spec (da-7piyf, from #2272's review): a writer of
/// «coffee» and a member each set coffee up before either holds the
/// other's, so both specs are one entry at `spec:coffee`, the member's.
/// The writer's later edit of its spec is refused on every copy, and the
/// member's stands.
#[test]
fn a_writers_spec_at_a_members_spec_merges_and_owns_nothing() {
    let (a, b) = chained();
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", "coffee"]);
    assert!(a.send(&b).0, "b hears of w");
    a.ok(&["setup", "coffee", "--kind", "moment"]);
    w.ok(&["setup", "coffee", "--kind", "moment"]);
    let spec = |c: &Copy| c.query("SELECT hid FROM entries WHERE slug = 'spec:coffee'");
    let mine = spec(&w);
    let color = |c: &Copy| {
        c.query(&format!(
            "SELECT json_extract(data, '$.color') FROM entries WHERE hid = \
             (SELECT COALESCE(superseded_by, hid) FROM entries WHERE hid = '{mine}')"
        ))
    };
    w.ok(&["setup", "coffee", "--color", "red"]);
    let red = color(&w);
    let (_, text) = w.send(&a);
    assert!(
        text.contains("it changes only the entries it created"),
        "{text}"
    );
    a.ok(&["setup", "coffee", "--color", "blue"]);
    let blue = color(&a);
    assert_ne!(blue, red);
    a.send(&b);
    let refused = format!(
        "SELECT COUNT(*) FROM ops WHERE endpoint = '{}' AND applied = 2",
        w.id()
    );
    for c in [&a, &b] {
        assert_eq!(color(c), blue);
        assert_eq!(c.query(&refused), "1");
    }
    assert_eq!(a.hash(), b.hash());
}

/// A member's row moving away from the writer's row merged into it
/// (vremya's case on #2287, da-7piyf): ownership reads which hids ever
/// shared a slug, from the ops, never which rows are merged now. `b` moves
/// the member's row before it holds the writer's create, `a` after it holds
/// the writer's edit, so each sees the edit on the other side of the move;
/// at either create clock the edit is refused on both, so is the writer's
/// own retime away, and every copy ends alike.
#[test]
fn a_writers_edit_after_the_members_row_moves_away_is_refused_in_either_order() {
    for minutes in [-1, 1] {
        let (a, b) = chained();
        let w = Copy::new();
        admit_writer(&a, &w, &["--fields", "coffee"]);
        assert!(a.send(&b).0, "b hears of w");
        a.ok(&["occur", "coffee", "-y", "-t", "9:00", "x=1"]);
        assert!(a.send(&b).0, "b holds the member's entry");
        let theirs = a.query("SELECT hid FROM entries WHERE field = 'coffee'");
        let at = |k: &str| a.query(&format!("SELECT {k} FROM entries WHERE hid = '{theirs}'"));
        let (slug, of) = (at("slug"), at("create_time"));
        let (mine, create) = coffee_with(&w, &a, &slug, &of, minutes, &["x=7"]);
        // With the deps the writer's copy signed it with, as an honest
        // create carries them: what it saw, so a move it never saw meets it.
        let mut create = json(&create);
        let signed = format!("SELECT body FROM ops WHERE hid = '{mine}' AND kind = 'create'");
        create["deps"] = json(&w.query(&signed))["deps"].clone();
        assert_ne!(create["deps"], serde_json::json!({}), "it saw a's chain");
        let hlc = create["hlc"].as_str().unwrap().to_owned();
        let made = chrono::DateTime::parse_from_rfc3339(&hlc[..24]).unwrap();
        let create = signed_at(&w, &a, create, made.with_timezone(&chrono::Utc));
        let seq = json(&create)["seq"].clone();
        a.ok_in(&["sync", "pipe", "apply"], &create);
        let edit = own_edit(&w, &a, &mine, &slug, &seq, 9);
        let refused = |c: &Copy, op: &str, at: &str| {
            let out = c.run(&["sync", "pipe", "apply"], op);
            let text = String::from_utf8_lossy(&out.stderr);
            assert!(
                text.contains("it changes only the entries it created"),
                "{minutes} {at}: {text}"
            );
        };

        // a: the edit while the rows are one entry, the move still to come.
        refused(&a, &edit, "a, before the move");
        // b: the member moves its row away, then the writer's ops come.
        b.ok(&["retime", &theirs, "-y", "-t", "10:00"]);
        b.ok_in(&["sync", "pipe", "apply"], &create);
        refused(&b, &edit, "b, after the move");

        // The writer's retime of its own row away: refused as well.
        let mut away = json(&edit);
        away["effect"] = serde_json::json!({ "set": { "slug": "coffee:moved" } });
        away["slug"] = "coffee:moved".into();
        refused(&b, &signed_as(&w, &b, away), "its retime");

        b.send(&a);
        a.send(&b);
        let held = format!(
            "SELECT COUNT(*) FROM ops WHERE endpoint = '{}' AND applied = 1",
            w.id()
        );
        for c in [&a, &b] {
            assert_eq!(c.query(&held), "1", "{minutes}: the create alone stands");
            assert_ne!(x_shown(c, &mine), "9", "{minutes}");
        }
        assert_eq!(a.hash(), b.hash(), "{minutes}");
    }
}

/// A writer's create at a member's entry's slug whose header names another
/// slug (vremya on #2287, da-7piyf): which hids share a slug is read from the
/// headers, so one naming another would merge at the member's slug unseen
/// and keep its edits there. Refused for that, on a copy holding the
/// member's entry and on one holding the forgery first; the writer's edit
/// after it stands nowhere, and every copy ends alike.
#[test]
fn a_writers_create_naming_another_slug_than_it_gives_is_refused() {
    let (a, b) = chained();
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", "coffee"]);
    assert!(a.send(&b).0, "b hears of w");
    a.ok(&["occur", "coffee", "-y", "-t", "9:00", "x=1"]);
    let theirs = a.query("SELECT hid FROM entries WHERE field = 'coffee'");
    let at = |k: &str| a.query(&format!("SELECT {k} FROM entries WHERE hid = '{theirs}'"));
    let (slug, of) = (at("slug"), at("create_time"));
    let elsewhere = "coffee:2026-01-01T00:00:00.000Z";
    let (mine, create) = coffee_with(&w, &a, &slug, &of, -1, &["x=7"]);
    let mut create = json(&create);
    create["slug"] = elsewhere.into();
    assert_eq!(
        create["effect"]["create"]["slug"],
        slug.as_str(),
        "it gives S"
    );
    let made = create["hlc"].as_str().unwrap().to_owned();
    let made = chrono::DateTime::parse_from_rfc3339(&made[..24]).unwrap();
    let create = signed_at(&w, &a, create, made.with_timezone(&chrono::Utc));
    let named = |c: &Copy, op: &str, at: &str| {
        let out = c.run(&["sync", "pipe", "apply"], op);
        let text = String::from_utf8_lossy(&out.stderr);
        assert!(
            text.contains("an op it signs names the slug it gives its row"),
            "{at}: {text}"
        );
    };
    named(&a, &create, "a, holding the member's entry");
    named(&b, &create, "b, before the member's entry");
    let seq = json(&create)["seq"].clone();
    let edit = own_edit(&w, &a, &mine, elsewhere, &seq, 9);
    a.run(&["sync", "pipe", "apply"], &edit);
    b.run(&["sync", "pipe", "apply"], &edit);
    a.send(&b);
    b.send(&a);
    let applied = format!(
        "SELECT COUNT(*) FROM ops WHERE endpoint = '{}' AND applied = 1",
        w.id()
    );
    for c in [&a, &b] {
        assert_eq!(c.query(&applied), "0", "none of the writer's ops stands");
        assert_eq!(x_of(c, &mine), "-", "no row of the writer's");
        assert_eq!(x_shown(c, &theirs), "1", "the member's, as it made it");
    }
    assert_eq!(a.hash(), b.hash());
}

/// A create signed with no deps (da-vwyug), the shape from before da-vkeg0
/// that any signer can still send, at a member's entry's slug: `a` applies
/// it while the member's entry is there, `b` after the member moved it
/// away. A create naming nothing it saw saw no move, so it is one entry
/// with the member's on both, at either create clock, and every copy ends
/// alike: before, `a` kept the merge and `b` two entries, for good.
#[test]
fn a_create_with_no_deps_meets_an_entry_that_moved_in_any_order() {
    for minutes in [-1, 1] {
        let (a, b) = chained();
        let w = Copy::new();
        admit_writer(&a, &w, &["--fields", "coffee"]);
        a.ok(&["occur", "coffee", "-y", "-t", "9:00", "x=1"]);
        assert!(a.send(&b).0, "b holds w and the member's entry");
        let theirs = a.query("SELECT hid FROM entries WHERE field = 'coffee'");
        let at = |k: &str| a.query(&format!("SELECT {k} FROM entries WHERE hid = '{theirs}'"));
        let (slug, of) = (at("slug"), at("create_time"));
        let (mine, create) = coffee_with(&w, &a, &slug, &of, minutes, &["x=7"]);
        assert_eq!(json(&create)["deps"], serde_json::json!({}));

        a.ok_in(&["sync", "pipe", "apply"], &create);
        b.ok(&["retime", &theirs, "-y", "-t", "10:00"]);
        b.ok_in(&["sync", "pipe", "apply"], &create);
        b.send(&a);
        a.send(&b);
        let root = |c: &Copy| {
            c.query(&format!(
                "SELECT COALESCE(superseded_by, hid) FROM entries WHERE hid = '{mine}'"
            ))
        };
        let live = "SELECT COUNT(*) FROM entries WHERE field = 'coffee' AND superseded_by IS NULL";
        for c in [&a, &b] {
            assert_eq!(c.query(live), "1", "{minutes}: one entry");
            assert_eq!(root(c), root(&a), "{minutes}: the same survivor");
        }
        assert_eq!(a.hash(), b.hash(), "{minutes}");
    }
}

/// How far a create with no deps reaches (da-vwyug, vremya on #2303): an
/// entry at slug S moves away and the move reaches every copy; then a create
/// at S signed with no deps lands, one from a writer (forged: deps are the
/// signer's to write) or one from a member's datum before da-vkeg0, when
/// every create named none. The fold cannot tell the two apart, and under
/// fold rule 4 each is one entry with the entry that left S, on every copy:
/// a create that saw nothing did not see the move. Before rule 4 they stayed
/// two, so a refold makes such a pair of old entries one (vividn,
/// 2026-12-03: «yes that's fine, we're still in beta»).
#[test]
fn a_create_with_no_deps_joins_an_entry_that_left_its_slug_before_it() {
    for writer in [true, false] {
        let (a, b) = chained();
        let signer = Copy::new();
        if writer {
            admit_writer(&a, &signer, &["--fields", "coffee"]);
        } else {
            admit(&a, &signer, "c", None);
        }
        a.ok(&["occur", "coffee", "-y", "-t", "9:00", "x=1"]);
        let theirs = a.query("SELECT hid FROM entries WHERE field = 'coffee'");
        let at = |k: &str| a.query(&format!("SELECT {k} FROM entries WHERE hid = '{theirs}'"));
        let (slug, of) = (at("slug"), at("create_time"));
        a.ok(&["retime", &theirs, "-y", "-t", "10:00"]);
        assert!(a.send(&b).0, "{writer}: b holds the move");
        if !writer {
            assert!(
                a.send(&signer).0,
                "the member holds the move before it logs"
            );
        }
        let (mine, create) = coffee_with(&signer, &a, &slug, &of, 1, &["x=7"]);
        assert_eq!(json(&create)["deps"], serde_json::json!({}));

        for c in [&a, &b] {
            c.ok_in(&["sync", "pipe", "apply"], &create);
        }
        let root = |c: &Copy| {
            c.query(&format!(
                "SELECT COALESCE(superseded_by, hid) FROM entries WHERE hid = '{mine}'"
            ))
        };
        let live = "SELECT COUNT(*) FROM entries WHERE field = 'coffee' AND superseded_by IS NULL";
        for c in [&a, &b] {
            assert_eq!(c.query(live), "1", "{writer}: one entry");
            assert_eq!(root(c), theirs, "{writer}: the entry that left S");
        }
        assert_eq!(a.hash(), b.hash(), "{writer}");
    }
}

/// A create meeting two entries that are not one with each other makes all
/// three one entry, under the earliest created, on every copy whatever order
/// it holds the ops in (da-m81r5). The member logs 9:00, moves it to 10:00
/// and logs 9:00 again: two entries, the second having seen the move. The
/// writer's create at that slug saw neither, so it is one with both. `a`
/// holds the member's entries first and the create last; `b` the create
/// first, so the member's second entry, landing after, meets the create the
/// first took in. Before, `a` joined the create to the second and `b` to the
/// first, and their rows differed for good.
#[test]
fn a_create_meeting_two_entries_joins_both_in_any_order() {
    for minutes in [-1, 1] {
        let (a, b) = chained();
        let w = Copy::new();
        admit_writer(&a, &w, &["--fields", "coffee"]);
        assert!(a.send(&b).0, "b hears of w");
        a.ok(&["occur", "coffee", "-y", "-t", "9:00", "x=1"]);
        let first = a.query("SELECT hid FROM entries WHERE field = 'coffee'");
        let at = |k: &str| a.query(&format!("SELECT {k} FROM entries WHERE hid = '{first}'"));
        let (slug, of) = (at("slug"), at("create_time"));
        a.ok(&["retime", &first, "-y", "-t", "10:00"]);
        a.ok(&["occur", "coffee", "-y", "-t", "9:00", "x=2"]);
        let live = "SELECT COUNT(*) FROM entries WHERE field = 'coffee' AND superseded_by IS NULL";
        assert_eq!(a.query(live), "2", "the member's two entries");
        let second = a.query(&format!(
            "SELECT hid FROM entries WHERE field = 'coffee' AND hid != '{first}'"
        ));
        let (mine, create) = coffee_with(&w, &a, &slug, &of, minutes, &["x=7"]);

        a.ok_in(&["sync", "pipe", "apply"], &create);
        b.ok_in(&["sync", "pipe", "apply"], &create);
        a.send(&b);
        b.send(&a);
        let root = |c: &Copy, hid: &str| {
            c.query(&format!(
                "SELECT COALESCE(superseded_by, hid) FROM entries WHERE hid = '{hid}'"
            ))
        };
        let earliest = if minutes < 0 { &mine } else { &first };
        for c in [&a, &b] {
            assert_eq!(c.query(live), "1", "{minutes}: one entry");
            for hid in [&first, &second, &mine] {
                assert_eq!(&root(c, hid), earliest, "{minutes}: {hid}");
            }
        }
        assert_eq!(a.hash(), b.hash(), "{minutes}");
    }
}

/// A create meeting two entries that each left its slug makes all three one
/// whichever was created first (da-m81r5, vremya on #2303): before, a create
/// later than both joined one and left the other an entry of its own.
#[test]
fn a_create_joins_every_entry_that_left_its_slug() {
    for minutes in [-1, 1] {
        let (a, b) = chained();
        let w = Copy::new();
        admit_writer(&a, &w, &["--fields", "coffee"]);
        a.ok(&["occur", "coffee", "-y", "-t", "9:00", "x=1"]);
        let first = a.query("SELECT hid FROM entries WHERE field = 'coffee'");
        let at = |k: &str| a.query(&format!("SELECT {k} FROM entries WHERE hid = '{first}'"));
        let (slug, of) = (at("slug"), at("create_time"));
        a.ok(&["retime", &first, "-y", "-t", "10:00"]);
        a.ok(&["occur", "coffee", "-y", "-t", "9:00", "x=2"]);
        let second = a.query(&format!(
            "SELECT hid FROM entries WHERE field = 'coffee' AND hid != '{first}'"
        ));
        a.ok(&["retime", &second, "-y", "-t", "11:00"]);
        assert!(a.send(&b).0, "b holds both moves");
        let (mine, create) = coffee_with(&w, &a, &slug, &of, minutes, &["x=7"]);
        for c in [&a, &b] {
            c.ok_in(&["sync", "pipe", "apply"], &create);
        }
        let live = "SELECT COUNT(*) FROM entries WHERE field = 'coffee' AND superseded_by IS NULL";
        let root = |c: &Copy, hid: &str| {
            c.query(&format!(
                "SELECT COALESCE(superseded_by, hid) FROM entries WHERE hid = '{hid}'"
            ))
        };
        let earliest = if minutes < 0 { &mine } else { &first };
        for c in [&a, &b] {
            assert_eq!(c.query(live), "1", "{minutes}: one entry");
            for hid in [&first, &second, &mine] {
                assert_eq!(&root(c, hid), earliest, "{minutes}: {hid}");
            }
        }
        assert_eq!(a.hash(), b.hash(), "{minutes}");
    }
}

/// Every order of `0..n`.
fn every_order(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![vec![]];
    }
    let mut out = Vec::new();
    for rest in every_order(n - 1) {
        for at in 0..=rest.len() {
            let mut o = rest.clone();
            o.insert(at, n - 1);
            out.push(o);
        }
    }
    out
}

/// The survivor is no function of arrival order (da-m81r5, ístina on
/// #2325): the member logs 9:00 and moves it to 10:00, then, with `again`,
/// logs 9:00 once more; the writer's create at that slug saw none of it. Each
/// of those ops goes to a fresh copy in every order, 3! and 4! of them, at
/// either create clock, and every copy ends on one entry, the earliest
/// created, with one hash. A copy holds an op until what it names is there,
/// so an order the member's seqs or deps forbid lands as the nearest one
/// they allow: the orders that differ are where the create falls. One test
/// per case, so they run side by side.
fn ends_on_one_survivor_in_every_order(again: bool, minutes: i64) {
    let at = format!("again {again}, {minutes}");
    let n = if again { 4 } else { 3 };
    let orders = every_order(n);
    let a = Copy::new();
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", "coffee"]);
    let copies: Vec<Copy> = (0..orders.len())
        .map(|i| {
            let c = Copy::new();
            admit(&a, &c, &format!("c{i}"), None);
            c
        })
        .collect();
    for c in &copies {
        assert!(a.send(c).0, "{at}: c holds the chain");
    }
    let head = || {
        a.query(&format!(
            "SELECT MAX(seq) FROM ops WHERE endpoint = '{}'",
            a.id()
        ))
    };
    let mut units = Vec::new();
    let mut step = |args: &[&str]| {
        let from = head();
        a.ok(args);
        units.push(a.query(&format!(
            "SELECT group_concat(body, char(10)) FROM
               (SELECT body FROM ops WHERE endpoint = '{}' AND seq > {from} ORDER BY seq)",
            a.id()
        )));
    };
    step(&["occur", "coffee", "-y", "-t", "9:00", "x=1"]);
    let first = a.query("SELECT hid FROM entries WHERE field = 'coffee'");
    let of = |k: &str| a.query(&format!("SELECT {k} FROM entries WHERE hid = '{first}'"));
    let (slug, made) = (of("slug"), of("create_time"));
    step(&["retime", &first, "-y", "-t", "10:00"]);
    if again {
        step(&["occur", "coffee", "-y", "-t", "9:00", "x=2"]);
    }
    let (mine, create) = coffee_with(&w, &a, &slug, &made, minutes, &["x=7"]);
    units.push(create);
    a.ok_in(&["sync", "pipe", "apply"], units.last().unwrap());

    let earliest = if minutes < 0 { &mine } else { &first };
    let hids: Vec<String> = a
        .query("SELECT group_concat(hid) FROM entries WHERE field = 'coffee'")
        .split(',')
        .map(str::to_owned)
        .collect();
    assert_eq!(hids.len(), n - 1, "{at}: every entry");
    let live = "SELECT COUNT(*) FROM entries WHERE field = 'coffee' AND superseded_by IS NULL";
    let hash = a.hash();
    for (c, order) in std::iter::once((&a, &vec![])).chain(copies.iter().zip(&orders)) {
        for &i in order {
            c.ok_in(&["sync", "pipe", "apply"], &units[i]);
        }
        assert_eq!(c.query(live), "1", "{at} {order:?}: one entry");
        for hid in &hids {
            let root = c.query(&format!(
                "SELECT COALESCE(superseded_by, hid) FROM entries WHERE hid = '{hid}'"
            ));
            assert_eq!(&root, earliest, "{at} {order:?}: {hid}");
        }
        assert_eq!(c.hash(), hash, "{at} {order:?}");
    }
}

#[test]
fn one_entry_moved_ends_on_one_survivor_in_every_order_the_create_earlier() {
    ends_on_one_survivor_in_every_order(false, -1);
}

#[test]
fn one_entry_moved_ends_on_one_survivor_in_every_order_the_create_later() {
    ends_on_one_survivor_in_every_order(false, 1);
}

#[test]
fn two_entries_end_on_one_survivor_in_every_order_the_create_earlier() {
    ends_on_one_survivor_in_every_order(true, -1);
}

#[test]
fn two_entries_end_on_one_survivor_in_every_order_the_create_later() {
    ends_on_one_survivor_in_every_order(true, 1);
}

/// [`ends_on_one_survivor_in_every_order`] with a restore (da-m81r5, ístina
/// on #2325): `a` logs 9:00 and is backed up, then moves the entry to 10:00
/// and deletes it, and logs 9:00 again; `b`, holding all of it, restores the
/// backup with `--merge`, which makes the backup's entry one with the live
/// one. Each op goes to a fresh copy in every order, and every copy ends as
/// `b` did: the restored row under the live entry, the tombstone its own.
/// The restore's `deps` hold it until a copy holds what `b` held, so it
/// lands under what `b`'s landed under (da-oeeus): before them, it landed
/// under whatever held its slug as it arrived, and stayed there.
#[test]
fn a_restore_ends_on_one_survivor_in_every_order() {
    let (a, b) = chained();
    let orders = every_order(4);
    let copies: Vec<Copy> = (0..orders.len())
        .map(|i| {
            let c = Copy::new();
            admit(&a, &c, &format!("c{i}"), None);
            c
        })
        .collect();
    for c in std::iter::once(&b).chain(&copies) {
        assert!(a.send(c).0, "c holds the chain");
    }
    let head = |c: &Copy| {
        c.query(&format!(
            "SELECT COALESCE(MAX(seq), 0) FROM ops WHERE endpoint = '{}'",
            c.id()
        ))
    };
    let since = |c: &Copy, from: &str| {
        c.query(&format!(
            "SELECT group_concat(body, char(10)) FROM
               (SELECT body FROM ops WHERE endpoint = '{}' AND seq > {from} ORDER BY seq)",
            c.id()
        ))
    };
    let mut units = Vec::new();
    let from = head(&a);
    a.ok(&["occur", "coffee", "-y", "-t", "9:00", "x=1"]);
    units.push(since(&a, &from));
    let gone = a.query("SELECT hid FROM entries WHERE field = 'coffee'");
    let backup = a.tmp.path().join("backup.jsonl");
    let backup = backup.to_str().unwrap();
    a.ok(&["db", "backup", backup]);
    let from = head(&a);
    a.ok(&["retime", &gone, "-y", "-t", "10:00"]);
    a.ok(&["del", &gone]);
    units.push(since(&a, &from));
    let from = head(&a);
    a.ok(&["occur", "coffee", "-y", "-t", "9:00", "x=2"]);
    units.push(since(&a, &from));
    let live = a.query(&format!(
        "SELECT hid FROM entries WHERE field = 'coffee' AND hid != '{gone}'"
    ));
    assert!(a.send(&b).0, "b holds all of a's");
    let from = head(&b);
    b.ok(&["db", "restore", backup, "--merge", "--yes"]);
    units.push(since(&b, &from));
    let restored = b.query(&format!(
        "SELECT hid FROM entries WHERE field = 'coffee' AND hid NOT IN ('{gone}', '{live}')"
    ));
    assert_eq!(
        b.query(&format!(
            "SELECT superseded_by FROM entries WHERE hid = '{restored}'"
        )),
        live
    );

    let shown =
        "SELECT COUNT(*) FROM entries WHERE field = 'coffee' AND superseded_by IS NULL AND deleted_at IS NULL";
    let hash = b.hash();
    let mut wrong = Vec::new();
    for (c, order) in std::iter::once((&b, &vec![])).chain(copies.iter().zip(&orders)) {
        for &i in order {
            c.ok_in(&["sync", "pipe", "apply"], &units[i]);
        }
        let root = |hid: &str| {
            c.query(&format!(
                "SELECT COALESCE(superseded_by, hid) FROM entries WHERE hid = '{hid}'"
            ))
        };
        let ends = (
            c.query(shown),
            root(&live) == live,
            root(&restored) == live,
            root(&gone) == gone,
            c.hash() == hash,
        );
        if ends != ("1".to_string(), true, true, true, true) {
            wrong.push(format!("{order:?}: {ends:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "(shown, live, restored under live, tombstone its own, hash):\n{}",
        wrong.join("\n")
    );
}

/// A row merged into an entry stays in it when the entry goes under
/// another (da-rglep): `b` and `a` each log 10:00, one entry under `b`'s,
/// which is moved to 10:05; `c` logged 10:05 first, not having seen the
/// move, so all three are one entry under `c`'s. The move is `a`'s, having
/// seen both rows, or `b`'s, having seen only its own, so that `a`'s row can
/// arrive last. Each copy, in every order, shows all three rows' data in one
/// entry, with one hash. Before, `a`'s row went under `c`'s and was merged
/// by nothing: its data showed nowhere, in every order.
fn a_row_merged_into_an_entry_goes_with_it_under_another(by_a: bool) {
    let a = Copy::new();
    let (b, c) = (Copy::new(), Copy::new());
    admit(&a, &b, "b", None);
    admit(&a, &c, "c", None);
    let orders = every_order(3);
    let copies: Vec<Copy> = (0..orders.len())
        .map(|i| {
            let x = Copy::new();
            admit(&a, &x, &format!("x{i}"), None);
            x
        })
        .collect();
    for x in [&b, &c].into_iter().chain(&copies) {
        assert!(a.send(x).0, "holds the chain");
    }
    let head = |x: &Copy| {
        x.query(&format!(
            "SELECT COALESCE(MAX(seq), 0) FROM ops WHERE endpoint = '{}'",
            x.id()
        ))
    };
    // What `x` signed for `args`, in seq order.
    let step = |x: &Copy, args: &[&str]| {
        let from = head(x);
        x.ok(args);
        x.query(&format!(
            "SELECT group_concat(body, char(10)) FROM
               (SELECT body FROM ops WHERE endpoint = '{}' AND seq > {from} ORDER BY seq)",
            x.id()
        ))
    };
    let mut units = vec![
        step(&c, &["occur", "held", "-y", "-t", "10:05", "theirs=1"]),
        step(&b, &["occur", "held", "-y", "-t", "10:00", "mine=1"]),
    ];
    let first = b.query("SELECT hid FROM entries WHERE field = 'held'");
    let moved = ["retime", &first, "-y", "-t", "10:05"];
    // A copy's later op waits on its earlier by seq: each copy's ops are
    // one unit.
    if !by_a {
        units[1] = format!("{}\n{}", units[1], step(&b, &moved));
    }
    units.push(step(&a, &["occur", "held", "-y", "-t", "10:00", "also=1"]));
    assert!(b.send(&a).0);
    if by_a {
        units[2] = format!("{}\n{}", units[2], step(&a, &moved));
    }
    assert!(c.send(&a).0);

    let live = "SELECT data FROM entries WHERE field = 'held' AND superseded_by IS NULL";
    let hash = a.hash();
    let mut wrong = Vec::new();
    for (x, order) in std::iter::once((&a, &vec![])).chain(copies.iter().zip(&orders)) {
        for &i in order {
            x.ok_in(&["sync", "pipe", "apply"], &units[i]);
        }
        let ends = (x.query(live), x.hash() == hash);
        if ends != (r#"{"also":1,"mine":1,"theirs":1}"#.to_string(), true) {
            wrong.push(format!("{order:?}: {ends:?}"));
        }
    }
    assert!(wrong.is_empty(), "(shown, hash):\n{}", wrong.join("\n"));
}

#[test]
fn a_row_merged_into_an_entry_goes_with_it_under_another_moved_having_seen_it() {
    a_row_merged_into_an_entry_goes_with_it_under_another(true);
}

#[test]
fn a_row_merged_into_an_entry_goes_with_it_under_another_moved_not_having_seen_it() {
    a_row_merged_into_an_entry_goes_with_it_under_another(false);
}

/// A state word two fields list (da-wsvvv, vividn, 2026-12-02: «First set up
/// wins, by the spec's own timestamp so every synced copy agrees; changing it
/// is a member's act, never a co-writer's»): it changes the field whose spec
/// was created first on two copies that took the specs in opposite orders; a
/// member's `--take-word` gives it to the other on both; a writer's is refused
/// as it is typed, and signed anyway, by a member's fold.
#[test]
fn a_shared_state_word_changes_the_first_set_up_and_a_member_alone_gives_it_away() {
    let (a, b) = chained();
    // b's `place` is set up first, a's `envi` after: a holds envi's row
    // first, b place's.
    b.ok(&[
        "setup",
        "place",
        "--kind",
        "change",
        "--states",
        "outside,home",
    ]);
    a.ok(&[
        "setup",
        "envi",
        "--kind",
        "change",
        "--states",
        "outside,inside",
    ]);
    assert!(a.send(&b).0 && b.send(&a).0);
    let changed = |c: &Copy, t: &str| {
        c.ok(&["outside", "-y", "-t", t]);
        c.query(
            "SELECT field FROM entries WHERE state = '\"outside\"'
               AND hid = (SELECT hid FROM entries WHERE field IN ('envi', 'place')
                           ORDER BY create_time DESC LIMIT 1)",
        )
    };
    assert_eq!(changed(&a, "8:00"), "place");
    assert_eq!(changed(&b, "8:10"), "place");
    let check = a.ok(&["check", "aliases"]);
    assert!(
        check.contains("state 'outside' changes 'place'") && check.contains("--take-word outside"),
        "{check}"
    );

    // A member gives it to envi, on every copy.
    a.ok(&["setup", "envi", "--take-word", "outside"]);
    assert!(a.send(&b).0);
    assert_eq!(changed(&a, "8:20"), "envi");
    assert_eq!(changed(&b, "8:30"), "envi");

    // A writer of its own field with the state: refused as typed.
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", "out"]);
    w.ok(&["setup", "out", "--kind", "change", "--states", "outside"]);
    let out = w.fails(&["setup", "out", "--take-word", "outside"], "");
    assert!(
        out.contains("a member's to say (`takes_words`); a member sets it"),
        "{out}"
    );
    assert!(w.send(&a).0);

    // Signed anyway, by create and by edit: a member's fold refuses both.
    let sql = format!(
        "SELECT body FROM ops WHERE kind = 'create' AND slug = 'spec:out' AND endpoint = '{}'",
        w.id()
    );
    let create = json(&w.query(&sql));
    let mut edit = create.clone();
    edit["kind"] = "update".into();
    edit["deps"] = serde_json::json!({ w.id(): create["seq"] });
    edit["effect"] = serde_json::json!({ "set": { "data.takes_words": ["outside"] } });
    let out = a.run(&["sync", "pipe", "apply"], &signed_as(&w, &a, edit));
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(text.contains("a member's to say (`takes_words`)"), "{text}");
    assert_eq!(changed(&a, "8:40"), "envi");

    let mut forged = create.clone();
    forged["hid"] = "wout0000000000000000000000".into();
    forged["effect"]["create"]["hid"] = forged["hid"].clone();
    forged["deps"] = serde_json::json!({});
    forged["effect"]["create"]["data"]["takes_words"] = serde_json::json!(["outside"]);
    let out = a.run(&["sync", "pipe", "apply"], &signed_as(&w, &a, forged));
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(text.contains("a member's to say (`takes_words`)"), "{text}");
    assert_eq!(changed(&a, "8:50"), "envi");
}

/// A writer's spec dated before its admission takes no member's state word
/// (da-wsvvv, ístina and vremya on #2394): its signer writes the create's
/// `create_time`, and its HLC too, which a writer may date before its
/// admission ([`Step`]'s first role judges it). So the word goes to the
/// member's field set up first, whichever of the two the writer backdates.
#[test]
fn a_writers_backdated_spec_takes_no_members_word() {
    let then = chrono::DateTime::parse_from_rfc3339("2020-01-01T00:00:00Z")
        .unwrap()
        .with_timezone(&chrono::Utc);
    for backdate_hlc in [false, true] {
        let (a, _b) = chained();
        a.ok(&[
            "setup",
            "place",
            "--kind",
            "change",
            "--states",
            "outside,home",
        ]);
        let w = Copy::new();
        admit_writer(&a, &w, &["--fields", "out"]);
        // Typed on its own copy and never sent: the template it signs again.
        w.ok(&["setup", "out", "--kind", "change", "--states", "outside"]);
        let sql = format!(
            "SELECT body FROM ops WHERE kind = 'create' AND slug = 'spec:out' AND endpoint = '{}'",
            w.id()
        );
        let mut create = json(&w.query(&sql));
        create["deps"] = serde_json::json!({});
        create["effect"]["create"]["create_time"] = "2020-01-01T00:00:00.000Z".into();
        let at = if backdate_hlc {
            then
        } else {
            chrono::Utc::now()
        };
        let out = a.run(&["sync", "pipe", "apply"], &signed_at(&w, &a, create, at));
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        a.ok(&["outside", "-y", "-t", "8:00"]);
        assert_eq!(
            a.query(
                "SELECT field FROM entries WHERE state = '\"outside\"'
                  AND field IN ('place', 'out')"
            ),
            "place",
            "backdated hlc: {backdate_hlc}"
        );
    }
}

/// A spec writers and members both created ranks no earlier than its
/// earliest member create (da_v2z4bl1y, ístina on #2394): a writer's
/// backdated `spec:out` and a member's own `setup out` are one entry at the
/// slug, the writer's row surviving by its early date, and `out` still takes
/// no word from `place`, set up before the member's create.
#[test]
fn a_spec_a_member_set_up_too_ranks_by_the_members_create() {
    let (a, b) = chained();
    a.ok(&[
        "setup",
        "place",
        "--kind",
        "change",
        "--states",
        "outside,home",
    ]);
    let w = Copy::new();
    admit_writer(&a, &w, &["--fields", "out"]);
    w.ok(&["setup", "out", "--kind", "change", "--states", "outside"]);
    let sql = format!(
        "SELECT body FROM ops WHERE kind = 'create' AND slug = 'spec:out' AND endpoint = '{}'",
        w.id()
    );
    let mut create = json(&w.query(&sql));
    create["deps"] = serde_json::json!({});
    create["effect"]["create"]["create_time"] = "2020-01-01T00:00:00.000Z".into();
    let then = chrono::DateTime::parse_from_rfc3339("2020-01-01T00:00:00Z")
        .unwrap()
        .with_timezone(&chrono::Utc);
    let out = a.run(&["sync", "pipe", "apply"], &signed_at(&w, &a, create, then));
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // The member's own `setup out`, on a copy that never saw the writer's.
    b.ok(&["setup", "out", "--kind", "change", "--states", "outside"]);
    assert!(b.send(&a).0);
    assert_eq!(
        a.query("SELECT COUNT(*) FROM entries WHERE slug = 'spec:out' AND superseded_by IS NULL"),
        "1"
    );
    a.ok(&["outside", "-y", "-t", "8:00"]);
    assert_eq!(
        a.query(
            "SELECT field FROM entries WHERE state = '\"outside\"'
              AND field IN ('place', 'out')"
        ),
        "place"
    );
}

/// A writer's create merged into a member's spec at its slug moves that
/// spec in no order (da-wsvvv): an unfiltered writer's backdated create of
/// `spec:place` is one entry with the member's, which may take the writer's
/// hid, and `place` keeps the word it holds over `envi`, set up after it.
#[test]
fn a_writers_create_merged_into_a_members_spec_moves_it_in_no_order() {
    let (a, _b) = chained();
    a.ok(&[
        "setup",
        "place",
        "--kind",
        "change",
        "--states",
        "outside,home",
    ]);
    a.ok(&[
        "setup",
        "envi",
        "--kind",
        "change",
        "--states",
        "outside,inside",
    ]);
    let w = Copy::new();
    admit_writer(&a, &w, &[]);
    let sql = "SELECT body FROM ops WHERE kind = 'create' AND slug = 'spec:place'";
    let mut create = json(&a.query(sql));
    create["hid"] = "wplace00000000000000000000".into();
    create["effect"]["create"]["hid"] = create["hid"].clone();
    create["effect"]["create"]["create_time"] = "2019-01-01T00:00:00.000Z".into();
    create["deps"] = serde_json::json!({});
    let out = a.run(&["sync", "pipe", "apply"], &signed_as(&w, &a, create));
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    a.ok(&["outside", "-y", "-t", "8:00"]);
    assert_eq!(
        a.query(
            "SELECT field FROM entries WHERE state = '\"outside\"'
              AND field IN ('place', 'envi')"
        ),
        "place"
    );
    // The merged row took the writer's hid: the case the guard is for.
    assert_eq!(
        a.query("SELECT hid FROM entries WHERE slug = 'spec:place' AND superseded_by IS NULL"),
        "wplace00000000000000000000"
    );
}
