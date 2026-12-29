use super::*;

/// The code a row and its `conflicts` are folded by, against what it was
/// at [`FOLD_RULE`] (da-sqpjt). A change to it fails here: if the same
/// ops now fold to another row, bump `FOLD_RULE`, so every copy refolds
/// as it opens; then record the hash beside the rule either way.
///
/// The code is the items `ITEMS` names, each from its line to the first
/// line that is `;` ended (a const) or a `}` in the first column, which
/// rustfmt writes only where a top-level item ends. A line that is a
/// comment is left out; a comment after code on its line is not. What
/// it does not name it does not see: a helper a listed item comes to
/// call joins `ITEMS`, and a renamed item is renamed there.
#[test]
fn the_fold_rule_is_fingerprinted() {
    const RECORDED: (u32, &str) = (
        10,
        // da_k88cewg7: no row folds otherwise; merged_into only skips its query
        // where no row is superseded by the entry, which found none.
        "776a0ca1ac67006b8a99deaa8f99908302ae85d8edc7ed1622fd357347506ca3",
    );
    const ITEMS: &[&str] = &[
        "fn fold_into",
        "fn values",
        "const NOT_A_CONFLICT",
        "impl Op",
        "fn fold",
        "fn entry_from",
        "const PROVENANCE",
        "fn contestable",
        "fn settles",
        "fn intents",
        "fn automatic",
        "fn contention",
        "fn conflicts_of",
        "fn about",
        "fn side",
        "fn refresh_conflicts",
        "fn content",
        "fn own",
        "const TAKEN_BACK",
        "fn merged_into",
        "fn merge_rows",
        "fn merge_from",
        "fn derived",
        "fn rederive",
        "fn write_merged",
        "fn met",
        "struct Presence",
        "impl Presence",
        "fn refold",
    ];
    let source = include_str!("../sync.rs");
    let mut code = String::new();
    for item in ITEMS {
        let start = source
            .lines()
            .position(|l| {
                let l = l
                    .trim_start_matches("pub(super) ")
                    .trim_start_matches("pub(crate) ");
                l.strip_prefix(item)
                    .is_some_and(|rest| rest.starts_with([' ', '(', ':', '<']))
            })
            .unwrap_or_else(|| {
                panic!("`{item}` is not in sync.rs: name what replaced it in ITEMS")
            });
        let end = if item.starts_with("const") { ";" } else { "}" };
        for line in source.lines().skip(start) {
            if !line.trim_start().starts_with("//") {
                code.push_str(line);
                code.push('\n');
            }
            if line == end || end == ";" && line.ends_with(';') {
                break;
            }
        }
    }
    let now = (FOLD_RULE, sha256_hex(&code));
    assert_eq!(
        (now.0, now.1.as_str()),
        RECORDED,
        "the fold's code changed: if the same ops fold to another row now, bump FOLD_RULE; \
         then record {now:?} as RECORDED"
    );
}

/// An op signed before v48 folds as today's (da-lfsei): its effect's
/// `device_id` reads as `client_id`, and its body, which is signed,
/// is kept as it came.
#[test]
fn an_op_from_before_v48_folds_its_device_id_as_the_client_id() {
    let old = |effect: Value| {
        json!({"endpoint": "e", "seq": 1, "hlc": "h", "hid": "x", "slug": "s",
               "kind": "entry", "effect": effect, "sig": "g"})
        .to_string()
    };
    let create = Op::parse(&old(json!({"create": {"device_id": "d1"}}))).unwrap();
    let set = Op::parse(&old(json!({"set": {"device_id": "d2"}}))).unwrap();
    assert!(create.body.contains("device_id"));
    let mut row = None;
    fold_into(&mut row, &create.effect);
    assert_eq!(row.as_ref().unwrap()["client_id"], "d1");
    fold_into(&mut row, &set.effect);
    assert_eq!(
        row,
        Some(json!({"client_id": "d2"}).as_object().unwrap().clone())
    );
}

/// A rekey a session's copy is refused leaves its key (da-otz0d).
#[test]
fn a_rekey_refused_a_sessions_copy_changes_nothing() {
    let db = Db::open_in_memory().unwrap();
    let id = db.sync_endpoint_id().unwrap();
    db.sync_session_as(Some(&id));
    assert!(db.sync_rekey().is_err());
    assert_eq!(db.sync_endpoint_id().unwrap(), id);
    db.sync_session_as(None);
    assert_ne!(db.sync_rekey().unwrap(), id);
}

#[test]
fn canonical_json_sorts_keys_at_every_depth() {
    let v = json!({"b": 1, "a": {"d": [{"f": 1, "e": 2}], "c": null}});
    assert_eq!(
        canonical_json(&v),
        r#"{"a":{"c":null,"d":[{"e":2,"f":1}]},"b":1}"#
    );
}

/// Its scalars are written as `Value` writes them, the bytes every op
/// so far was signed over (da-f4vrr wrote it without the sorted copy).
#[test]
fn canonical_json_writes_scalars_as_value_does() {
    let v: Value = serde_json::from_str(
        r#"{"z":[1.5,-0.0,1e300,18446744073709551615,-9223372036854775808,
            "é\"\\\n\u0001😀",true,{},[]],"a":"ü"}"#,
    )
    .unwrap();
    assert_eq!(canonical_json(&v), v.to_string());
}

#[test]
fn hlc_orders_as_a_string_and_round_trips() {
    let a = format_hlc(1_790_000_000_123, 3);
    assert_eq!(a, "2026-09-21T14:13:20.123Z/0003");
    assert_eq!(parse_hlc(&a), Some((1_790_000_000_123, 3)));
    assert!(format_hlc(1_790_000_000_123, 10) > a);
    assert!(format_hlc(1_790_000_000_124, 0) > format_hlc(1_790_000_000_123, 9999));
    assert_eq!(parse_hlc("2026-09-21T14:13:20.123Z/3"), None);
}

#[test]
fn hlc_never_runs_behind_and_a_full_counter_moves_the_wall() {
    assert_eq!(advance(None, 50), (50, 0));
    assert_eq!(advance(Some((40, 7)), 50), (50, 0));
    assert_eq!(
        advance(Some((60, 7)), 50),
        (60, 8),
        "a clock behind the last op"
    );
    let full = advance(Some((60, HLC_COUNTER_MAX)), 50);
    assert_eq!(full, (61, 0));
    assert!(format_hlc(full.0, full.1) > format_hlc(60, HLC_COUNTER_MAX));
}

// ─── A fast clock (da-ns8dq) ────────────────────────────────────────────

/// Past a year by a margin: at exactly 365 days the wait read «365 days»
/// only because a millisecond passed, and «1 year» when none did.
const YEAR: i64 = 400 * 24 * 3600 * 1000;

/// Log an entry on `db` with its clock `skew` ms fast; its ops as lines.
fn log_at(db: &Db, skew: i64, field: &str) -> Vec<String> {
    SKEW.with(|s| s.set(skew));
    let e = Entry::new(
        field,
        crate::entry::Verb::Point,
        None,
        None,
        None,
        None,
        "t",
    );
    db.insert_entry(&e).unwrap();
    SKEW.with(|s| s.set(0));
    db.sync_ops_since(&BTreeMap::new(), false, None).unwrap()
}

fn apply_at(db: &Db, skew: i64, lines: &[String]) -> ApplySummary {
    SKEW.with(|s| s.set(skew));
    let s = db.sync_apply(&lines.join("\n")).unwrap();
    SKEW.with(|c| c.set(0));
    s
}

/// The HLC of the latest op `db` signed itself, as ms.
fn own_latest(db: &Db) -> i64 {
    let (mine, _) = own_head(&db.conn).unwrap();
    let hlc: String = db
        .conn
        .query_row(
            "SELECT MAX(hlc) FROM ops WHERE endpoint = ?1",
            [mine],
            |r| r.get(0),
        )
        .unwrap();
    parse_hlc(&hlc).unwrap().0
}

/// What the first op held waits for, named (da_immyclv1): a seq of its own
/// endpoint's before it, or an op of another's its deps name.
#[test]
fn an_op_held_says_whether_it_waits_on_a_gap_or_a_dep() {
    let (a, b, c) = (
        Db::open_in_memory().unwrap(),
        Db::open_in_memory().unwrap(),
        Db::open_in_memory().unwrap(),
    );
    let first = log_at(&a, 0, "coffee");
    let all = log_at(&a, 0, "tea");
    let later: Vec<String> = all.iter().filter(|l| !first.contains(l)).cloned().collect();
    let s = apply_at(&b, 0, &later);
    assert_eq!((s.applied, s.held), (0, later.len()));
    assert!(s
        .held_why
        .unwrap()
        .contains(": a gap, this copy holds its endpoint's ops to 0"));
    assert_eq!(apply_at(&b, 0, &first).held_why, None);

    let mine = own_head(&b.conn).unwrap().0;
    let own: Vec<String> = log_at(&b, 0, "water")
        .into_iter()
        .filter(|l| Op::parse(l).unwrap().endpoint == mine)
        .collect();
    let s = apply_at(&c, 0, &own);
    assert!(s.held > 0, "{s:?}");
    assert!(s.held_why.unwrap().contains(": a dep, "));
}

#[test]
fn an_op_from_a_clock_a_year_ahead_waits_and_does_not_pin_this_clock() {
    let (a, b, c) = (
        Db::open_in_memory().unwrap(),
        Db::open_in_memory().unwrap(),
        Db::open_in_memory().unwrap(),
    );
    let from_a = log_at(&a, YEAR, "coffee");
    let s = apply_at(&b, 0, &from_a);
    assert_eq!((s.applied, s.held), (0, from_a.len()));
    assert!(s.held_why.unwrap().contains("its clock is"));
    let waits = b.sync_clock_waits().unwrap();
    assert_eq!(waits.len(), 1);
    assert_eq!(waits[0].endpoint, own_head(&a.conn).unwrap().0);
    assert_eq!(waits[0].ops, from_a.len());
    assert!(
        waits[0].to_string().contains("1 change from")
            && waits[0].to_string().contains("its clock is 1 year ahead")
    );

    let from_b = log_at(&b, 0, "tea");
    assert!(own_latest(&b) <= now_ms(), "b's op is stamped at a's year");

    // B's clock passes the op's HLC less the limit: the next apply
    // applies it, and B folds as a copy that applied it at once.
    let late = YEAR - MAX_CLOCK_AHEAD.as_millis() as i64 + 60_000;
    let s = apply_at(&b, late, &[]);
    assert_eq!((s.applied, s.held), (from_a.len(), 0));
    assert!(b.sync_clock_waits().unwrap().is_empty());
    apply_at(&c, late, &from_a);
    apply_at(&c, late, &from_b);
    assert_eq!(
        b.sync_state_hash(None).unwrap(),
        c.sync_state_hash(None).unwrap()
    );
}

/// A chain record folded before its endpoint's history (da_yxjrlgek) stays
/// folded though this clock is set back behind it, and leaving the chain
/// forgets which were.
#[test]
fn a_record_folded_ahead_stays_folded_whatever_the_clock_does() {
    let (a, b) = (Db::open_in_memory().unwrap(), Db::open_in_memory().unwrap());
    log_at(&a, 0, "coffee");
    let genesis = serde_json::json!({"type": "genesis", "chain": "c", "admins": [], "label": "a"});
    a.sync_chain_write(genesis, true).unwrap();
    let records: Vec<String> = (a.sync_ops_since(&BTreeMap::new(), false, None).unwrap())
        .into_iter()
        .filter(|l| Op::parse(l).unwrap().is_chain())
        .collect();
    let s = apply_at(&b, 0, &records);
    assert_eq!((s.applied, s.held), (0, records.len()), "a gap before them");
    assert!(b.sync_chain().unwrap().exists());
    apply_at(&b, -3_600_000, &[]);
    assert!(b.sync_chain().unwrap().exists(), "the clock set back");

    b.sync_chain_leave().unwrap();
    assert_eq!(b.meta_value("sync_records_ahead").unwrap(), None);
}

/// The ordered state hash is kept until an entry changes (da-4be5x): a
/// verify after one reads the kept hash, and an insert, an update or a
/// delete of any entry row forgets it.
#[test]
fn the_ordered_state_hash_is_kept_until_an_entry_changes() {
    let db = Db::open_in_memory().unwrap();
    log_at(&db, 0, "coffee");
    let plant = |db: &Db| {
        db.sync_state_hash_ordered(None).unwrap();
        db.conn
            .execute("UPDATE sync_state_hashes SET hash = 'kept'", [])
            .unwrap();
        assert_eq!(db.sync_state_hash_ordered(None).unwrap().0, "kept");
    };
    for change in ["UPDATE entries SET state = '\"x\"'", "DELETE FROM entries"] {
        plant(&db);
        db.conn.execute(change, []).unwrap();
        let fresh = state_hash(shared_rows(&db.conn, None, None).unwrap().0);
        assert_eq!(
            db.sync_state_hash_ordered(None).unwrap(),
            fresh,
            "after {change}"
        );
    }
    plant(&db);
    log_at(&db, 0, "tea");
    assert_ne!(
        db.sync_state_hash_ordered(None).unwrap().0,
        "kept",
        "after an insert"
    );
}

/// The summed state hash kept as rows change is the one hashed from every
/// row (da-9ln3s): after an apply that creates, edits, deletes and
/// contests, after a write a hash never saw, and once the parts
/// are another rule's, it is the sum of every row's digest; and a verify reads
/// again only the rows a write touched.
#[test]
fn the_summed_state_hash_kept_is_the_one_hashed_from_every_row() {
    let (a, b) = (Db::open_in_memory().unwrap(), Db::open_in_memory().unwrap());
    let full = |db: &Db| {
        let (said, digest) = db.sync_digest(None).unwrap();
        let mut sum = [0; 32];
        for h in digest.values() {
            add(&mut sum, &unhex(h).unwrap(), 1);
        }
        assert_eq!(said, hex(&sum));
        said
    };
    let touched = |db: &Db| {
        db.conn
            .query_row("SELECT COUNT(*) FROM sync_rows_changed", [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap()
    };
    let mut both = Vec::new();
    for f in ["coffee", "tea", "juice", "water"] {
        both.extend(log_at(&a, 0, f));
    }
    apply_at(&b, 0, &both);
    assert_eq!(b.sync_state_hash(None).unwrap(), full(&b));
    assert_eq!(touched(&b), 0, "a verify keeps what it read");

    // Each copy edits coffee unseen by the other (a conflict), a deletes
    // tea and b juice, and a logs more: each applies the other's.
    let hid = |db: &Db, f: &str| {
        db.conn
            .query_row("SELECT hid FROM entries WHERE field = ?1", [f], |r| {
                r.get::<_, String>(0)
            })
            .unwrap()
    };
    let since = (a.sync_vector().unwrap(), b.sync_vector().unwrap());
    for (db, state) in [(&a, "x"), (&b, "y")] {
        let mut e = db.get_entry(&hid(db, "coffee")).unwrap();
        e.state = Some(json!(state));
        db.save_existing_entry(&e).unwrap();
    }
    a.soft_delete_entry(&hid(&a, "tea")).unwrap();
    b.soft_delete_entry(&hid(&b, "juice")).unwrap();
    log_at(&a, 0, "milk");
    let from_a = a.sync_ops_since(&since.0, false, None).unwrap();
    let from_b = b.sync_ops_since(&since.1, false, None).unwrap();
    apply_at(&a, 0, &from_b);
    apply_at(&b, 0, &from_a);
    assert!(touched(&b) > 0);
    assert!(b.sync_conflicts().unwrap().len() == 1, "a contested key");
    assert_eq!(b.sync_state_hash(None).unwrap(), full(&b));
    assert_eq!(
        a.sync_state_hash(None).unwrap(),
        b.sync_state_hash(None).unwrap()
    );

    // A write no hash saw, by another build's raw SQL, and a hash under
    // another rule's parts.
    b.conn
        .execute(
            "UPDATE entries SET state = '\"z\"' WHERE field = 'water'",
            [],
        )
        .unwrap();
    assert_eq!(b.sync_state_hash(None).unwrap(), full(&b));
    b.conn
        .execute("UPDATE sync_row_hashes SET hash = ?1", [hex(&[7; 32])])
        .unwrap();
    b.conn
        .execute(
            "UPDATE _meta SET value = 'old' WHERE key = 'sync_row_hashes'",
            [],
        )
        .unwrap();
    assert_eq!(b.sync_state_hash(None).unwrap(), full(&b));

    // Nothing touched: the kept sum, whatever the rows say.
    b.conn
        .execute("UPDATE sync_state_sums SET sum = ?1", [hex(&[9; 32])])
        .unwrap();
    assert_eq!(b.sync_state_hash(None).unwrap(), hex(&[9; 32]));
}

/// The kept parts are stamped by what a row's hash is computed by, and not
/// by the build (da-vpwkw): a deploy that hashes a row as the last did
/// reads no row again.
#[test]
fn the_row_hashes_are_stamped_by_their_rule_and_not_the_build() {
    let db = Db::open_in_memory().unwrap();
    log_at(&db, 0, "coffee");
    db.sync_state_hash(None).unwrap();
    let stamp: String = db
        .conn
        .query_row(
            "SELECT value FROM _meta WHERE key = 'sync_row_hashes'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stamp, row_hash_rule(&db.conn).unwrap());
    assert!(!stamp.contains(crate::build()), "{stamp}");
}

/// Parts kept under a fresh stamp that this build would not compute, a
/// change the probe holds no value of (da-g9wph): a sampled row that
/// differs reads every row again, and a row outside the sample is not
/// read, nor after a log, whose row is the newest and has no part yet.
#[test]
fn a_sampled_row_that_disagrees_rehashes_every_row() {
    let db = Db::open_in_memory().unwrap();
    for f in ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"] {
        log_at(&db, 0, f);
    }
    let right = db.sync_state_hash(None).unwrap();
    let stale = |sql: &str| {
        db.conn
            .execute(
                &format!("UPDATE sync_row_hashes SET hash = ?1 {sql}"),
                [hex(&[7; 32])],
            )
            .unwrap();
        db.conn
            .execute("UPDATE sync_state_sums SET sum = ?1", [hex(&[9; 32])])
            .unwrap();
    };
    let stale_parts = || -> i64 {
        db.conn
            .query_row(
                "SELECT COUNT(*) FROM sync_row_hashes WHERE hash = ?1",
                [hex(&[7; 32])],
                |r| r.get(0),
            )
            .unwrap()
    };
    stale("");
    assert_eq!(db.sync_state_hash(None).unwrap(), right);
    assert_eq!(stale_parts(), 0, "every part computed again");

    stale("WHERE hid = (SELECT hid FROM entries ORDER BY rowid LIMIT 1 OFFSET 5)");
    assert_eq!(db.sync_state_hash(None).unwrap(), hex(&[9; 32]));
    log_at(&db, 0, "k");
    db.sync_state_hash(None).unwrap();
    assert_eq!(stale_parts(), 1, "a log reads no row but its own");
}

/// [`ROW_HASH_PROBE`] sets every stored column of `entries` but those no
/// row's hash reads, every key a row's hash writes, and each JSON column
/// it sets parses: a column or key it leaves out is one a build could
/// serialize differently without [`row_hash_rule`] seeing it (da-vpwkw).
#[test]
fn the_row_hash_probe_sets_every_column_and_key() {
    const UNREAD: &[&str] = &["author"];
    let db = Db::open_in_memory().unwrap();
    let stored: BTreeSet<String> = db
        .conn
        .prepare("SELECT name FROM pragma_table_xinfo('entries') WHERE hidden = 0")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    let mut probe = db.conn.prepare(ROW_HASH_PROBE).unwrap();
    let probed: BTreeSet<String> = probe.column_names().map(Into::into).collect();
    let read: BTreeSet<String> = stored
        .into_iter()
        .filter(|c| !UNREAD.contains(&c.as_str()))
        .collect();
    assert_eq!(probed, read);

    let mut rows = probe.query([]).unwrap();
    let (mut keys, mut set) = (BTreeSet::new(), BTreeSet::new());
    while let Some(r) = rows.next().unwrap() {
        for c in [
            "state",
            "following_state",
            "data",
            "alias_chain",
            "user_asserted_last_state",
            "extra_metadata",
            "conflicts",
        ] {
            if let Some(text) = r.get::<_, Option<String>>(c).unwrap() {
                serde_json::from_str::<Value>(&text).unwrap_or_else(|e| panic!("{c}: {e}"));
            }
        }
        for (k, v) in state_row(r).unwrap() {
            if !v.is_null() {
                set.insert(k.clone());
            }
            keys.insert(k);
        }
    }
    assert_eq!(set, keys, "a key no probe row sets");
}

#[test]
fn a_sum_wraps_and_takes_back_what_it_added() {
    let (mut sum, part) = ([0xff; 32], [1; 32]);
    add(&mut sum, &part, 1);
    let mut want = [1; 32];
    want[0] = 0;
    assert_eq!(sum, want, "carried, and the last carry dropped");
    add(&mut sum, &part, -1);
    assert_eq!(sum, [0xff; 32]);
}

/// An op names who and what signed it (da-zjc9w), and the build before
/// origins reads it: that build's `Op`, this one without `origin`, denies
/// no key it does not know, and a signature is checked over the body as
/// sent, so the op verifies, applies and is served on whole.
#[test]
fn a_build_before_origins_reads_an_op_carrying_one() {
    #[derive(Deserialize)]
    #[allow(dead_code)]
    struct Before {
        endpoint: String,
        seq: i64,
        hlc: String,
        hid: String,
        slug: String,
        kind: String,
        #[serde(default)]
        field: Option<String>,
        #[serde(default)]
        raw: Option<String>,
        #[serde(default)]
        alias_chain: Option<Value>,
        effect: Value,
        #[serde(default)]
        deps: BTreeMap<String, i64>,
        #[serde(default)]
        queued: Option<String>,
        sig: String,
    }
    let (a, b) = (Db::open_in_memory().unwrap(), Db::open_in_memory().unwrap());
    let lines = log_at(&a, 0, "coffee");
    for line in &lines {
        let op: Value = serde_json::from_str(line).unwrap();
        assert_eq!(op["origin"]["program"], "datum", "{line}");
        assert_eq!(op["origin"]["version"], crate::build(), "{line}");
        serde_json::from_value::<Before>(op).expect("the build before reads it");
    }
    assert_eq!(apply_at(&b, 0, &lines).applied, lines.len());
    let served = b.sync_ops_since(&BTreeMap::new(), false, None).unwrap();
    assert!(lines.iter().all(|l| served.contains(l)), "{served:?}");
}

/// A round with a limit is the ops lowest by HLC (da-ymgiv): each
/// applies whole, and the next round goes on from the vector it left.
#[test]
fn rounds_of_a_limit_apply_whole_and_continue_from_the_vector() {
    let (a, b) = (Db::open_in_memory().unwrap(), Db::open_in_memory().unwrap());
    // Two endpoints, each op made after the other's last: a cut by
    // endpoint and seq would send ops whose deps it left out.
    let c = Db::open_in_memory().unwrap();
    for (i, f) in ["a", "b", "c", "d", "e", "f", "g"].into_iter().enumerate() {
        let (from, to) = if i % 2 == 0 { (&a, &c) } else { (&c, &a) };
        let lines = log_at(from, 0, f);
        apply_at(to, 0, &lines);
    }
    let all = a.sync_ops_since(&BTreeMap::new(), false, None).unwrap();
    let mut rounds = 0;
    loop {
        let since = b.sync_vector().unwrap();
        let round = a
            .sync_ops_round(&since, &Default::default(), false, None, 0, Some(3))
            .unwrap();
        if round.is_empty() {
            break;
        }
        assert!(round.len() <= 3, "{round:?}");
        let s = apply_at(&b, 0, &round);
        assert_eq!((s.applied, s.held), (round.len(), 0), "{round:?}");
        rounds += 1;
    }
    assert_eq!(rounds, all.len().div_ceil(3));
    assert_eq!(
        a.sync_state_hash(None).unwrap(),
        b.sync_state_hash(None).unwrap()
    );
}

/// Chunks past one vector are its ops, each once and in order, cut alike by
/// every copy that holds them (da_vyivb6v4).
#[test]
fn chunks_past_a_vector_hold_each_op_once_whoever_cuts_them() {
    let (a, b) = (Db::open_in_memory().unwrap(), Db::open_in_memory().unwrap());
    for f in ["a", "b", "c", "d"] {
        apply_at(&b, 0, &log_at(&a, 0, f));
        apply_at(&a, 0, &log_at(&b, 0, f));
    }
    let none = BTreeMap::new();
    let chunk = |db: &Db, skip| {
        db.sync_ops_round(&none, &Default::default(), false, None, skip, Some(3))
            .unwrap()
    };
    let mut all = a.sync_ops_since(&none, false, None).unwrap();
    let to = Db::open_in_memory().unwrap();
    let mut got = Vec::new();
    for skip in (0..=all.len()).step_by(3) {
        let (one, other) = (chunk(&a, skip), chunk(&b, skip));
        assert_eq!(one.len(), other.len());
        assert!(one.iter().all(|l| other.contains(l)), "{one:?} {other:?}");
        assert_eq!(apply_at(&to, 0, &one).held, 0);
        got.extend(one);
    }
    assert!(chunk(&a, usize::MAX).is_empty());
    all.sort();
    got.sort();
    assert_eq!(got, all);
}

#[test]
fn an_op_a_minute_ahead_applies_at_once() {
    let (a, b) = (Db::open_in_memory().unwrap(), Db::open_in_memory().unwrap());
    let from_a = log_at(&a, 60_000, "coffee");
    let s = apply_at(&b, 0, &from_a);
    assert_eq!((s.applied, s.held), (from_a.len(), 0));
    assert!(b.sync_clock_waits().unwrap().is_empty());
}

#[test]
fn a_refused_op_does_not_move_the_clock() {
    let (a, b) = (Db::open_in_memory().unwrap(), Db::open_in_memory().unwrap());
    apply_at(&b, 0, &log_at(&a, YEAR, "coffee"));
    b.conn.execute("UPDATE ops SET applied = 2", []).unwrap();
    log_at(&b, 0, "tea");
    assert!(own_latest(&b) <= now_ms());
}

/// da-95avu: an op signed before v76 reads as one signed after, its body as
/// signed; a data key by the old name is no column; and the one template by
/// its two names is no disagreement.
#[test]
fn an_old_ops_names_read_as_todays() {
    let mut effect = json!({
        "set": {"occur_time": {"utc": "t"}, "data.occur_time": 1},
        "unset": ["occur_time", "dur"],
    });
    read_as_today(&mut effect);
    assert_eq!(
        effect,
        json!({"set": {"at": {"utc": "t"}, "data.occur_time": 1}, "unset": ["at", "dur"]})
    );
    let mut create = json!({"create": {"occur_time": {"utc": "t"}, "data": {"occur_time": 1}}});
    read_as_today(&mut create);
    assert_eq!(
        create,
        json!({"create": {"at": {"utc": "t"}, "data": {"occur_time": 1}}})
    );

    let row = |t: &str| json!({"id_structure": t}).as_object().unwrap().clone();
    assert_eq!(content(&row("%occur_time%")), content(&row("%at%")));
    assert_ne!(content(&row("%pr%:%occur_time%")), content(&row("%at%")));
}

/// Only the moment's failure aborts a receive; any other error writing an
/// op's row is that row's, refused alone (da-tk8g3). An extended code reads
/// as its primary.
#[test]
fn only_the_moments_failure_aborts_a_receive() {
    let sqlite = |code| {
        DatumError::Db(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(code),
            None,
        ))
    };
    for code in [
        rusqlite::ffi::SQLITE_BUSY,
        rusqlite::ffi::SQLITE_LOCKED,
        rusqlite::ffi::SQLITE_IOERR_WRITE,
        rusqlite::ffi::SQLITE_FULL,
        rusqlite::ffi::SQLITE_NOMEM,
        rusqlite::ffi::SQLITE_READONLY,
        rusqlite::ffi::SQLITE_INTERRUPT,
        rusqlite::ffi::SQLITE_CORRUPT,
        rusqlite::ffi::SQLITE_NOTADB,
        rusqlite::ffi::SQLITE_CANTOPEN,
        rusqlite::ffi::SQLITE_PROTOCOL,
    ] {
        assert!(of_the_moment(&sqlite(code)), "{code}");
    }
    assert!(of_the_moment(&DatumError::Io(std::io::Error::other(
        "disk"
    ))));
    for row in [
        sqlite(rusqlite::ffi::SQLITE_CONSTRAINT_CHECK),
        sqlite(rusqlite::ffi::SQLITE_ERROR),
        DatumError::Other("following_state requires a duration when state is set".into()),
        DatumError::from(serde_json::from_str::<u8>("x").unwrap_err()),
        DatumError::RowRefused("its name and type are not its bytes'".into()),
    ] {
        assert!(!of_the_moment(&row), "{row}");
    }
}

/// A chained file copied to another path refolds its rows (da-j50sn): the refold's check asks whether this copy is a reader by the
/// key it holds, minting none, since the read it runs in writes nothing.
#[test]
fn a_chained_copy_at_another_path_refolds() {
    let dir = tempfile::tempdir().unwrap();
    let (from, to) = (dir.path().join("a.db"), dir.path().join("b.db"));
    let hid = {
        let db = Db::open(from.to_str().unwrap()).unwrap();
        let genesis = json!({"type": "genesis", "chain": "c1", "admins": [], "label": "a"});
        db.sync_chain_write(genesis, true).unwrap();
        let e = Entry::new(
            "coffee",
            crate::entry::Verb::Point,
            Some(json!(2)),
            None,
            None,
            None,
            "t",
        );
        db.insert_entry(&e).unwrap();
        e.hid.0
    };
    std::fs::copy(&from, &to).unwrap();
    Connection::open(&to)
        .unwrap()
        .execute_batch(&format!(
            "UPDATE entries SET state = '5' WHERE hid = '{hid}';
             UPDATE _meta SET value = '0' WHERE key = 'fold_rule'"
        ))
        .unwrap();
    let db = Db::open(to.to_str().unwrap()).unwrap();
    db.refold_for_rule(None).unwrap();
    assert_eq!(db.refold_failed(), None);
    assert_eq!(db.get_entry(&hid).unwrap().state, Some(json!(2)));
}

fn count(db: &Db, field: &str) -> i64 {
    let sql = "SELECT COUNT(*) FROM entries WHERE field = ?1";
    db.conn.query_row(sql, [field], |r| r.get(0)).unwrap()
}

fn every_op(db: &Db) -> Vec<String> {
    db.sync_ops_since(&BTreeMap::new(), false, None).unwrap()
}

fn line_key(l: &str, k: &str) -> Value {
    serde_json::from_str::<Value>(l).unwrap()[k].clone()
}

/// A member `m` of `a`'s chain logs `before` and leaves; a copy of its file
/// taken before, holding its key, signs ops dated before the leave from the
/// leave's seq on (da-3eomk). `forged` begins with the op at that seq;
/// `before` is what `m` serves short of its leave, its own ops alone.
struct Departed {
    a: Db,
    records: Vec<String>,
    from_m: Vec<String>,
    before: Vec<String>,
    forged: Vec<String>,
    leave: i64,
    me: String,
}

fn departed() -> Departed {
    let seq = |l: &String| line_key(l, "seq").as_i64().unwrap();
    let (a, m) = (Db::open_in_memory().unwrap(), Db::open_in_memory().unwrap());
    a.sync_chain_write(
        json!({"type": "genesis", "chain": "c1", "admins": [], "label": "a"}),
        true,
    )
    .unwrap();
    let invite = json!({"type": "invite", "chain": "c1", "invite_id": "i",
        "secret_hash": sha256_hex("s"), "expires": "2099-01-01T00:00:00Z", "caps": {}});
    a.sync_chain_write(invite, true).unwrap();
    let me = m.sync_endpoint_id().unwrap();
    let mine = |l: &String| line_key(l, "endpoint") == me.as_str();
    let admit = json!({"type": "admit", "chain": "c1", "endpoint": me, "label": "m", "via": "i", "secret": "s"});
    a.sync_chain_write(admit, true).unwrap();
    let records = every_op(&a);
    apply_at(&m, 0, &records);
    log_at(&m, 0, "before");

    // A copy of m's file holding its key, as a backup would.
    m.conn
        .execute("UPDATE sync_local SET path = ''", [])
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("twin.db");
    m.conn
        .execute("VACUUM INTO ?1", [path.to_str().unwrap()])
        .unwrap();
    let twin = Db::open(path.to_str().unwrap()).unwrap();
    assert_eq!(twin.sync_endpoint_id().unwrap(), me);

    SKEW.with(|s| s.set(60_000));
    assert!(m.sync_depart().unwrap().is_some());
    SKEW.with(|s| s.set(0));
    let from_m = every_op(&m);
    let leave = from_m.iter().filter(|l| mine(l)).map(seq).max().unwrap();
    log_at(&twin, -3_600_000, "forged");
    let forged: Vec<String> = log_at(&twin, -3_600_000, "forged")
        .into_iter()
        .filter(|l| mine(l) && seq(l) >= leave)
        .collect();
    assert_eq!(seq(&forged[0]), leave);
    assert!(forged.iter().any(|l| seq(l) > leave), "{forged:?}");
    let hlc = |l: &String| line_key(l, "hlc").as_str().unwrap().to_string();
    let left = hlc(from_m.iter().find(|l| mine(l) && seq(l) == leave).unwrap());
    assert!(
        forged.iter().all(|l| hlc(l) < left),
        "dated before the leave"
    );
    let before = from_m
        .iter()
        .filter(|l| !mine(l) || seq(l) < leave)
        .cloned()
        .collect();
    Departed {
        a,
        records,
        from_m,
        before,
        forged,
        leave,
        me,
    }
}

/// da-3eomk: a member leaves, and a copy of its file taken before, holding
/// its key, signs ops dated before the leave. Every copy refuses them: one
/// holding the leave, and one sent the leave after them. The ops the member
/// signed before it stand, and an op at a seq a copy holds, the leave's,
/// is refused as a second op at that seq, so nothing fills in under the cut.
#[test]
fn a_departed_keys_op_dated_before_its_leave_is_refused_on_every_copy() {
    let Departed {
        a,
        records,
        from_m,
        forged,
        leave,
        me,
        ..
    } = departed();
    let c = Db::open_in_memory().unwrap();

    // a holds the leave, then is sent the forged ops.
    apply_at(&a, 0, &from_m);
    let s = apply_at(&a, 0, &forged);
    let second = format!("{me}/{leave}: m signed two different ops at seq {leave}");
    assert!(s.refused.iter().any(|r| r.starts_with(&second)), "{s:?}");
    assert_eq!((count(&a, "before"), count(&a, "forged")), (1, 0));

    // c is sent the forged ops first, and the leave after them.
    apply_at(&c, 0, &records);
    apply_at(&c, 0, &forged[1..]);
    apply_at(&c, 0, &from_m);
    assert_eq!((count(&c, "before"), count(&c, "forged")), (1, 0));
    assert_eq!(
        a.sync_state_hash(None).unwrap(),
        c.sync_state_hash(None).unwrap()
    );
}

/// da-nfzam: two different ops one endpoint signed at one seq end the same
/// on every copy, whichever it got first. `a` holds the leave and is sent the
/// forged op at its seq after it; `c` is sent the forged ops first, that one
/// among them, and applies them, and the leave after. Each keeps the second
/// op it got and refuses the endpoint from that seq on: the forged entries go
/// on both, the member's entry from before stands, and the hashes agree.
#[test]
fn two_ops_at_one_seq_end_the_same_whichever_a_copy_got_first() {
    let Departed {
        a,
        records,
        from_m,
        before,
        forged,
        leave,
        me,
        ..
    } = departed();
    let c = Db::open_in_memory().unwrap();
    apply_at(&a, 0, &from_m);
    apply_at(&a, 0, &forged);

    apply_at(&c, 0, &records);
    apply_at(&c, 0, &before);
    apply_at(&c, 0, &forged);
    assert_eq!(count(&c, "forged"), 2, "applied before the leave came");
    let s = apply_at(&c, 0, &from_m);
    let second = format!("{me}/{leave}: m signed two different ops at seq {leave}");
    assert!(s.refused.iter().any(|r| r.starts_with(&second)), "{s:?}");

    for db in [&a, &c] {
        assert_eq!((count(db, "before"), count(db, "forged")), (1, 0));
        let forks = chain::forks(&db.conn).unwrap();
        assert_eq!(forks.get(&me), Some(&leave));
    }
    assert_eq!(
        a.sync_state_hash(None).unwrap(),
        c.sync_state_hash(None).unwrap()
    );
}

/// da-nfzam: a copy that kept the forged op and never got the leave learns
/// of the fork from any copy holding it, whatever its vector says: every
/// session sends both sides of each fork, so the copy that kept the other
/// op refuses the endpoint from there on too.
#[test]
fn a_fork_is_sent_to_a_copy_that_kept_the_other_op() {
    let Departed {
        a,
        records,
        from_m,
        before,
        forged,
        leave,
        me,
        ..
    } = departed();
    apply_at(&a, 0, &from_m);
    apply_at(&a, 0, &forged);
    let d = Db::open_in_memory().unwrap();
    apply_at(&d, 0, &records);
    apply_at(&d, 0, &before);
    apply_at(&d, 0, &forged);
    assert_eq!(count(&d, "forged"), 2);
    let since = d.sync_vector().unwrap();
    assert!(since[&me] > leave, "d holds past the leave's seq");
    let sent = a.sync_ops_since(&since, false, None).unwrap();
    apply_at(&d, 0, &sent);
    assert_eq!((count(&d, "before"), count(&d, "forged")), (1, 0));
    assert_eq!(chain::forks(&d.conn).unwrap().get(&me), Some(&leave));
    assert_eq!(
        a.sync_state_hash(None).unwrap(),
        d.sync_state_hash(None).unwrap()
    );
    // Sent again, the fork is no news.
    let again = apply_at(&d, 0, &a.sync_ops_since(&since, false, None).unwrap());
    assert!(again.refused.is_empty(), "{again:?}");
}

/// da-nfzam, the honest fork: two copies of one database sharing a key each
/// log after the copy is made, at the same seq. A third copy holding both
/// refuses that key from the seq on, and so does each of the two once it
/// holds the other's op: all three agree. What each entered after the fork
/// is not lost: `sync chain rekey` signs it again with the new key, and a
/// copy taking those ops holds it again.
#[test]
fn a_shared_key_fork_ends_the_same_everywhere_and_rekey_keeps_what_each_made() {
    let x = Db::open_in_memory().unwrap();
    log_at(&x, 0, "coffee");
    x.conn
        .execute("UPDATE sync_local SET path = ''", [])
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("y.db");
    x.conn
        .execute("VACUUM INTO ?1", [path.to_str().unwrap()])
        .unwrap();
    let y = Db::open(path.to_str().unwrap()).unwrap();
    let k = x.sync_endpoint_id().unwrap();
    assert_eq!(y.sync_endpoint_id().unwrap(), k);
    let from_x = log_at(&x, 0, "tea");
    let from_y = log_at(&y, 0, "juice");
    let z = Db::open_in_memory().unwrap();
    apply_at(&z, 0, &from_x);
    apply_at(&z, 0, &from_y);
    let s = apply_at(&x, 0, &from_y);
    assert!(
        s.refused
            .iter()
            .any(|r| r.contains("datum sync chain rekey")),
        "{s:?}"
    );
    apply_at(&y, 0, &from_x);
    let hash = z.sync_state_hash(None).unwrap();
    for db in [&x, &y, &z] {
        let made = ["coffee", "tea", "juice"].map(|f| count(db, f));
        assert_eq!(made, [1, 0, 0]);
        assert_eq!(db.sync_state_hash(None).unwrap(), hash);
    }

    let new_x = x.sync_rekey().unwrap();
    let new_y = y.sync_rekey().unwrap();
    assert!(new_x != k && new_y != k && new_x != new_y);
    assert_eq!(count(&x, "tea"), 1, "x keeps what it made");
    assert_eq!(count(&y, "juice"), 1, "y keeps what it made");
    for from in [&x, &y] {
        apply_at(&z, 0, &every_op(from));
    }
    for (to, from) in [(&x, &y), (&y, &x), (&x, &z), (&y, &z)] {
        apply_at(to, 0, &every_op(from));
    }
    let hash = z.sync_state_hash(None).unwrap();
    for db in [&x, &y, &z] {
        let made = ["coffee", "tea", "juice"].map(|f| count(db, f));
        assert_eq!(made, [1, 1, 1]);
        assert_eq!(db.sync_state_hash(None).unwrap(), hash);
    }
}

/// da-mc16v: once a member has published its post-quantum key, in its own
/// describe carrying `sig_pq`, its entry ops after it apply with `sig_pq`
/// and are refused without it.
#[test]
fn an_entry_op_stripped_of_its_post_quantum_signature_is_refused() {
    let all = |db: &Db| db.sync_ops_since(&BTreeMap::new(), false, None).unwrap();
    let key = |l: &String, k: &str| serde_json::from_str::<Value>(l).unwrap()[k].clone();
    let has = |db: &Db, field: &str| -> i64 {
        let sql = "SELECT COUNT(*) FROM entries WHERE field = ?1";
        db.conn.query_row(sql, [field], |r| r.get(0)).unwrap()
    };
    let (a, m) = (Db::open_in_memory().unwrap(), Db::open_in_memory().unwrap());
    a.sync_chain_write(
        json!({"type": "genesis", "chain": "c1", "admins": [], "label": "a"}),
        true,
    )
    .unwrap();
    let invite = json!({"type": "invite", "chain": "c1", "invite_id": "i",
        "secret_hash": sha256_hex("s"), "expires": "2099-01-01T00:00:00Z", "caps": {}});
    a.sync_chain_write(invite, true).unwrap();
    let me = m.sync_endpoint_id().unwrap();
    let admit = json!({"type": "admit", "chain": "c1", "endpoint": me, "label": "m", "via": "i", "secret": "s"});
    a.sync_chain_write(admit, true).unwrap();
    apply_at(&m, 0, &all(&a));
    for field in ["first", "signed", "bare"] {
        log_at(&m, 0, field);
    }
    let secret = endpoint(&m.conn).unwrap().key;
    let sign = |mut v: Value, pq: bool| {
        v.as_object_mut().unwrap().remove("sig");
        if pq {
            v["sig_pq"] = "mldsa65:00".into();
        }
        v["sig"] = hex(&secret.sign(&digest(&v)).to_bytes()).into();
        v.to_string()
    };
    // Its first op, the key's publication in place of its first entry.
    let lines: Vec<String> = all(&m)
        .into_iter()
        .filter(|l| key(l, "endpoint") == me.as_str())
        .map(|l| match key(&l, "field").as_str() {
            Some("first") => sign(
                json!({
                    "endpoint": me, "seq": key(&l, "seq"), "hlc": key(&l, "hlc"),
                    "hid": CHAIN_HID, "slug": CHAIN_HID, "kind": "chain",
                    "effect": {"type": "describe", "chain": "c1", "endpoint": me,
                        "label": "m", "sig_pq_key": "mldsa65:00"},
                }),
                true,
            ),
            Some("signed") => sign(serde_json::from_str(&l).unwrap(), true),
            _ => l,
        })
        .collect();
    assert_eq!(lines.len(), 3, "{lines:?}");
    let s = apply_at(&a, 0, &lines);
    assert_eq!(
        a.sync_chain().unwrap().member(&me).unwrap().pq_from,
        Some(1)
    );
    assert_eq!((has(&a, "signed"), has(&a, "bare")), (1, 0), "{s:?}");
    assert!(
        s.refused
            .iter()
            .any(|r| r.contains("no post-quantum signature")),
        "{s:?}"
    );
}

/// da-nfzam (ístina's review): a fork is two different signed contents,
/// never two spellings of one signature. `sig` reads as lowercase hex alone,
/// so the same bytes spelled in uppercase, or with a `+` for a leading zero,
/// are no signature: the op held stands, no fork is kept, no op of the
/// endpoint is refused, and the state is as it was.
#[test]
fn an_op_in_another_spelling_of_its_signature_is_no_fork() {
    let (a, b) = (Db::open_in_memory().unwrap(), Db::open_in_memory().unwrap());
    let lines = log_at(&a, 0, "coffee");
    apply_at(&b, 0, &lines);
    let hash = b.sync_state_hash(None).unwrap();
    let respell = |line: &String, f: &dyn Fn(&str) -> String| {
        let mut v: Value = serde_json::from_str(line).unwrap();
        let sig = v["sig"].as_str().unwrap().to_string();
        let other = f(&sig);
        assert_ne!(other, sig);
        v["sig"] = other.into();
        v.to_string()
    };
    let upper = |s: &str| s.to_uppercase();
    let plus = |s: &str| {
        let i = (0..s.len()).step_by(2).find(|&i| &s[i..=i] == "0");
        let i = i.expect("a byte below 0x10");
        format!("{}+{}", &s[..i], &s[i + 1..])
    };
    let mut respelled: Vec<String> = lines.iter().map(|l| respell(l, &upper)).collect();
    respelled.extend(lines.iter().map(|l| respell(l, &plus)));
    let s = apply_at(&b, 0, &respelled);
    assert_eq!(s.refused.len(), respelled.len(), "{s:?}");
    assert!(
        s.refused
            .iter()
            .all(|r| r.ends_with("sig is not an Ed25519 signature")),
        "{s:?}"
    );
    assert!(chain::forks(&b.conn).unwrap().is_empty());
    let refused: i64 = b
        .conn
        .query_row("SELECT COUNT(*) FROM ops WHERE applied = 2", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!((refused, count(&b, "coffee")), (0, 1));
    assert_eq!(b.sync_state_hash(None).unwrap(), hash);
}

/// da-nfzam: two bodies of one signed content, a second signature of it,
/// are one op, no fork; a change to anything the signature covers is two.
#[test]
fn one_signed_content_under_two_signatures_is_one_op() {
    let a = Db::open_in_memory().unwrap();
    let line = log_at(&a, 0, "coffee").pop().unwrap();
    let with = |k: &str, v: Value| {
        let mut op: Value = serde_json::from_str(&line).unwrap();
        op[k] = v;
        op.to_string()
    };
    let other_sig = with("sig", "ab".repeat(64).into());
    assert!(ops_io::same_signed(&line, &other_sig));
    assert!(!ops_io::same_signed(
        &line,
        &with("hlc", "2000-01-01T00:00:00.000Z/0000".into())
    ));
}

/// A bump of [`FOLD_RULE`] says whether it reaches past the rows a refold
/// narrows to (da-iy7q3ir1): until it is read against [`CANDIDATES`], every
/// open refolds every row.
#[test]
fn the_refold_candidates_are_reviewed() {
    assert_eq!(
        super::diagnose::CANDIDATES_REVIEWED,
        FOLD_RULE,
        "FOLD_RULE was bumped: if the rule can fold an entry outside diagnose.rs's CANDIDATES \
         differently, widen them, then say why in their comment and set CANDIDATES_REVIEWED"
    );
}

/// A refold after a bump reads the merged rows alone, and leaves what a
/// whole refold would (da-iy7q3ir1).
#[test]
fn a_fold_rule_refold_reads_only_the_rows_a_rule_reaches() {
    let (a, b) = (Db::open_in_memory().unwrap(), Db::open_in_memory().unwrap());
    let at = crate::time::DatumTime::now();
    let mine = Entry::new(
        "x",
        crate::entry::Verb::Point,
        Some(json!(1)),
        None,
        Some(at),
        None,
        "t",
    );
    let mut theirs = mine.clone();
    theirs.hid = crate::entry::new_hid();
    theirs.state = Some(json!(2));
    a.insert_entry(&mine).unwrap();
    b.insert_entry(&theirs).unwrap();
    for i in 0..20 {
        log_at(&b, 0, &format!("plain{i}"));
    }
    apply_at(&b, 0, &every_op(&a));
    // A backup's copy of a plain entry, brought in beside it.
    let plain = b.conn.query_row(
        "SELECT * FROM entries WHERE field = 'plain0'",
        [],
        crate::db::row_mapper::row_to_entry,
    );
    let mut restored = plain.unwrap();
    restored.hid = crate::entry::new_hid();
    restored.state = Some(json!(3));
    restore_row(&b.conn, &restored).unwrap();
    let merged = "SELECT COUNT(*) FROM entries WHERE superseded_by IS NOT NULL";
    assert_eq!(
        b.conn
            .query_row(merged, [], |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
    let right = b.sync_state_hash(None).unwrap();
    // Each pass from a merged row gone stale, as an older rule left it.
    let refold_from = |stamp: &str| {
        b.conn
            .execute_batch(&format!(
                "UPDATE entries SET state = '9' WHERE field = 'x' AND superseded_by IS NULL;
                 UPDATE _meta SET value = '{stamp}' WHERE key = 'fold_rule'"
            ))
            .unwrap();
        // The refold first: a state hash would run it itself (da_c0irki57).
        (
            b.refold_for_rule(None).unwrap(),
            b.sync_state_hash(None).unwrap(),
        )
    };
    // 23 is every row; 4 the candidates: the merged pair, and the restored
    // row with the plain entry it went under. A filter widened reads more.
    assert_eq!(refold_from("0"), (23, right.clone()));
    assert_eq!(refold_from("6"), (4, right.clone()));
    // A narrow pass stopped part way goes on narrow, a whole one whole.
    for (narrow, read) in [("1", 4), ("0", 23)] {
        let sql = "INSERT OR REPLACE INTO _meta (key, value) VALUES ('fold_rule_narrow', ?1)";
        b.conn.execute(sql, [narrow]).unwrap();
        assert_eq!(refold_from(&format!("{FOLD_RULE}:")), (read, right.clone()));
    }
}

/// Ed25519 is deterministic, so a key signs a message to the same bytes
/// whatever ed25519-dalek's version (da_oy82b1tx moved it 2 → 3): every
/// signed op and chain record verifies as it was signed. RFC 8032 § 7.1,
/// TEST 2.
#[test]
fn ed25519_signs_as_rfc_8032_says() {
    let key = SigningKey::from_bytes(
        &unhex("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb").unwrap(),
    );
    assert_eq!(
        hex(key.verifying_key().as_bytes()),
        "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c"
    );
    let sig = key.sign(&[0x72]);
    assert_eq!(
        hex(&sig.to_bytes()),
        "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da\
         085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00"
    );
    assert!(key.verifying_key().verify_strict(&[0x72], &sig).is_ok());
}

/// da_f98d2jed: two concurrent edits of one spec, each a valid spec alone and
/// none together (`verb` and its old name `default_verb` both stated), end
/// the same on a copy that got either first: the one later in fold order is
/// refused on both, not whichever arrived second.
#[test]
fn edits_valid_alone_and_not_together_end_the_same_in_either_order() {
    let (a, b) = (Db::open_in_memory().unwrap(), Db::open_in_memory().unwrap());
    let spec = crate::field_spec::FieldSpec::new("mood", crate::action::Action::Occur);
    a.save_field_spec(&spec).unwrap();
    apply_at(&b, 0, &every_op(&a));
    let edit = |db: &Db, f: &dyn Fn(&mut Map<String, Value>)| {
        let mut e = db.spec_entry("mood").unwrap().unwrap();
        f(e.data.as_mut().unwrap().as_object_mut().unwrap());
        db.save_existing_entry(&e).unwrap();
        every_op(db)
    };
    let w = edit(&a, &|d| {
        d.remove("verb");
        d.insert("default_verb".into(), json!("start"));
    });
    SKEW.with(|s| s.set(1000));
    let x = edit(&b, &|d| {
        d.insert("verb".into(), json!("switch"));
    });
    SKEW.with(|s| s.set(0));
    apply_at(&a, 0, &x);
    apply_at(&b, 0, &w);
    let data = |db: &Db| db.spec_entry("mood").unwrap().unwrap().data;
    assert_eq!(data(&a), data(&b));
    assert_eq!(
        data(&a).unwrap()["default_verb"],
        json!("start"),
        "the earlier edit kept"
    );
    assert_eq!(
        a.sync_state_hash(None).unwrap(),
        b.sync_state_hash(None).unwrap()
    );
}

/// The chain's refusal of a write is a variant, not a message's prefix
/// (da_fiqu2r53): its text is what a person read before, and a caller
/// tells it from a failure by its type.
#[test]
fn a_chain_refusal_is_its_own_variant() {
    let db = Db::open_in_memory().unwrap();
    let genesis = json!({"type": "genesis", "chain": "c1", "admins": [], "label": "a"});
    db.sync_chain_write(genesis, true).unwrap();
    let admit = json!({"type": "admit", "chain": "c1", "endpoint": "x", "label": "x", "via": "none", "secret": "s"});
    match db.sync_chain_write(admit, true) {
        Err(e @ DatumError::ChainRefused(_)) => {
            assert!(
                e.to_string().starts_with("the sync chain refuses it: "),
                "{e}"
            )
        }
        other => panic!("{other:?}"),
    }
}

/// `from` sends `to` rounds of at most `limit` until one moves nothing,
/// as a session does; what the last left waiting.
fn session(from: &Db, to: &Db, limit: usize) -> ApplySummary {
    loop {
        let since = to.sync_vector().unwrap();
        let asked = to.sync_provisional().unwrap();
        let peer = to.sync_endpoint_id().unwrap();
        let round = from
            .sync_ops_round(&since, &asked, false, Some(&peer), 0, Some(limit))
            .unwrap();
        let s = apply_at(to, 0, &round);
        if to.sync_vector().unwrap() == since {
            return s;
        }
    }
}

/// A chain of `n` copies, the first its founder, each holding it all.
fn chained(n: usize) -> Vec<Db> {
    let all: Vec<Db> = (0..n).map(|_| Db::open_in_memory().unwrap()).collect();
    let write = |r| all[0].sync_chain_write(r, true).unwrap();
    write(json!({"type": "genesis", "chain": "c1", "admins": [], "label": "0"}));
    for (i, db) in all.iter().enumerate().skip(1) {
        let i = i.to_string();
        write(
            json!({"type": "invite", "chain": "c1", "invite_id": i, "caps": {},
                     "secret_hash": chain::secret_hash(&i), "expires": "2099-01-01T00:00:00Z"}),
        );
        let id = db.sync_endpoint_id().unwrap();
        all[0]
            .sync_handshake(&id, &i, "{}", Some(&i), Some(""), 0, None, false)
            .unwrap();
    }
    for db in &all[1..] {
        assert_eq!(session(&all[0], db, 100).held, 0);
    }
    all
}

/// A create names no op of a non-member its copy refused; one signed before
/// that names it, and waits for it on no copy: the op stays where it came
/// (da_3rhgjr9b). Admitted later, its ops land after the create that named
/// one, here at the create's own slug, and the copy ends as one that got them
/// in order (ístina, on #2911).
#[test]
fn an_op_that_saw_a_non_members_refused_op_applies() {
    for before in [false, true] {
        let all = chained(2);
        let (a, b) = (&all[0], &all[1]);
        let (stranger, fresh) = (Db::open_in_memory().unwrap(), Db::open_in_memory().unwrap());
        let id = stranger.sync_endpoint_id().unwrap();
        let point = crate::entry::Verb::Point;
        let mut e = Entry::new("coffee", point, None, None, None, None, "t");
        e.state = Some(json!(1));
        stranger.insert_entry(&e).unwrap();
        assert!(!apply_at(a, 0, &every_op(&stranger)).refused.is_empty());
        if before {
            // Without its notice, `unname` leaves it: a create as signed before.
            a.conn.execute("DELETE FROM sync_notices", []).unwrap();
        }
        (e.hid, e.state) = (new_hid(), Some(json!(2)));
        a.insert_entry(&e).unwrap();
        let named = |l: &String| Op::parse(l).unwrap().deps.contains_key(&id);
        assert_eq!(every_op(a).iter().any(named), before);

        let s = session(a, b, 100);
        assert_eq!((s.held, s.held_why), (0, None));
        assert_eq!(count(b, "coffee"), 1);
        let held = "SELECT COUNT(*) FROM ops WHERE endpoint = ?1";
        let held = |db: &Db| {
            db.conn
                .query_row(held, [&id], |r| r.get::<_, i64>(0))
                .unwrap()
        };
        assert_eq!(held(b), 0, "never sent");

        for (db, name) in [(&stranger, "s"), (&fresh, "f")] {
            let invite = json!({"type": "invite", "chain": "c1", "invite_id": name, "caps": {},
                "secret_hash": chain::secret_hash(name), "expires": "2099-01-01T00:00:00Z"});
            a.sync_chain_write(invite, true).unwrap();
            let id = db.sync_endpoint_id().unwrap();
            a.sync_handshake(&id, name, "{}", Some(name), Some(""), 0, None, false)
                .unwrap();
        }
        // `fresh` gets the admission first, then the ops in HLC order.
        for db in [b, &fresh] {
            assert_eq!(session(a, db, 100).held, 0);
            assert!(held(db) > 0, "its op came");
            let hash = |db: &Db| db.sync_state_hash(None).unwrap();
            assert_eq!(hash(a), hash(db), "before: {before}");
        }
    }
}

/// A refused op moves no clock, so an op that saw it may sort before it: a
/// round cut between them held ops that all waited, and each session brought
/// that round again (da_3rhgjr9b).
#[test]
fn a_round_brings_the_refused_ops_its_own_saw_whatever_their_clock() {
    let all = chained(3);
    let (a, b, c) = (&all[0], &all[1], &all[2]);
    let id = c.sync_endpoint_id().unwrap();
    let revoke = json!({"type": "revoke", "chain": "c1", "endpoint": id});
    a.sync_chain_write(revoke, true).unwrap();
    let s = apply_at(a, 0, &log_at(c, 60_000, "intrusion"));
    assert!(!s.refused.is_empty());
    for field in ["coffee", "tea", "water", "juice"] {
        log_at(a, 0, field);
    }
    let s = session(a, b, 2);
    assert_eq!((s.held, s.held_why), (0, None));
    let hash = |db: &Db| db.sync_state_hash(None).unwrap();
    assert_eq!(hash(a), hash(b));
}

/// A copy needs a revoked member's op from after its revoke (da_idd1d9vc):
/// `d`, not yet told, applies it and signs an op that names it, which waits
/// for it on every copy.
#[test]
fn an_op_that_saw_a_revoked_members_late_op_needs_it() {
    let all = chained(4);
    let (a, b, c, d) = (&all[0], &all[1], &all[2], &all[3]);
    let id = b.sync_endpoint_id().unwrap();
    let seq = a.sync_vector().unwrap().get(&id).copied().unwrap_or(0);
    let revoke = json!({"type": "revoke", "chain": "c1", "endpoint": id, "seq": seq});
    a.sync_chain_write(revoke, true).unwrap();
    log_at(b, 0, "late");
    assert!(session(b, d, 100).refused.is_empty());
    log_at(d, 0, "coffee");
    session(d, a, 100);
    assert_eq!((count(a, "late"), count(a, "coffee")), (0, 1));

    let since = c.sync_vector().unwrap();
    let mut round = a.sync_ops_since(&since, false, None).unwrap();
    round.retain(|l| Op::parse(l).unwrap().endpoint != id);
    let s = apply_at(c, 0, &round);
    assert_eq!((s.held, count(c, "coffee")), (1, 0), "without it");

    assert_eq!(session(a, c, 100).held, 0);
    assert_eq!((count(c, "late"), count(c, "coffee")), (0, 1));
    let hash = |db: &Db| db.sync_state_hash(None).unwrap();
    assert_eq!(hash(a), hash(c));
}
