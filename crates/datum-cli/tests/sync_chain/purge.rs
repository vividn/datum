//! `sync chain purge --data | --all` (da-qzrj9): the chain-wide hard purge,
//! carried out by each copy as it comes to hold the order.

use datum_parse::time::{now_timestamp, parse_rfc3339};
use jiff::SignedDuration;

use super::*;

/// What `copy` holds of data: entries, entry ops with a body, history rows.
fn data_of(copy: &Copy) -> [String; 3] {
    [
        "SELECT COUNT(*) FROM entries",
        "SELECT COUNT(*) FROM ops WHERE hid != '~chain' AND body != ''",
        "SELECT COUNT(*) FROM entry_history",
    ]
    .map(|sql| copy.query(sql))
}

const EMPTY: [&str; 3] = ["0", "0", "0"];

/// Each member's endpoint and whether it is revoked, as `copy` holds them.
fn members_of(copy: &Copy) -> Vec<(String, bool)> {
    let list = json(&copy.ok(&["sync", "chain", "list", "--json"]));
    let members = list["members"].as_array().unwrap().iter();
    members
        .map(|m| {
            (
                m["endpoint"].as_str().unwrap().into(),
                m["revoked"].is_string(),
            )
        })
        .collect()
}

/// `sync chain purge --data` (da-qzrj9, vividn 10-12): a signed order each
/// copy carries out as it comes to hold it. a orders it and b, online,
/// empties at its next sync. c was offline: it missed a's last entry and
/// logged one of its own, and empties when it next connects — to b, which
/// carried the order out, so the seqs b took of a's ops reach c as stubs it
/// would otherwise wait on forever. The confirmation said who learns when;
/// d, revoked, is never told. The members stay, a's backup restores what
/// went, and what is written afterwards syncs as ever.
#[test]
fn a_data_purge_empties_every_copy_as_it_connects_and_the_chain_syncs_on() {
    let (a, b) = chained();
    let (c, d) = (Copy::new(), Copy::new());
    admit(&a, &c, "c", None);
    admit(&a, &d, "d", None);
    a.ok(&["occur", "tea"]);
    for other in [&b, &c, &d] {
        assert!(a.send(other).0);
    }
    a.ok(&["sync", "chain", "expel", &d.id()[..10]]);
    a.ok(&["sync", "record-session", &b.id(), "--verify", "match"]);
    // As if b had admitted c: a never met it.
    a.exec(&format!(
        "DELETE FROM sync_peers WHERE endpoint_id = '{}'",
        c.id()
    ));
    a.ok(&["occur", "coffee"]);
    assert!(a.send(&b).0);
    c.ok(&["occur", "juice"]);
    let members = members_of(&a);

    // Without --yes: who learns of it when, on the reader's clock, and
    // nothing changes.
    a.exec(&format!(
        "UPDATE sync_peers SET last_seen = '2020-01-02T03:04:05Z' WHERE endpoint_id = '{}'",
        b.id()
    ));
    let out = a
        .cmd(&["sync", "chain", "purge", "--data"])
        .env("TZ", "Asia/Kathmandu")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let said = String::from_utf8(out.stdout).unwrap();
    for line in [
        format!(
            "b ({}) last synced with this copy at 2020-01-02 08:49: it purges",
            &b.id()[..10]
        ),
        format!(
            "c ({}) has not synced with this copy: it purges when it next connects",
            &c.id()[..10]
        ),
        format!(
            "d ({}) is expelled: it is never told, and keeps what it holds",
            &d.id()[..10]
        ),
        "nothing changed: `datum sync chain purge --data --yes` does it".into(),
    ] {
        assert!(said.contains(&line), "{line}\n{said}");
    }
    assert!(a.has("tea") && a.has("coffee"));

    let done = a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    assert_eq!(data_of(&a), EMPTY, "{done}");
    // A whole earlier copy beside b's file goes with what it holds.
    let snapshot = b
        .tmp
        .path()
        .join("data.db.pre-v1-to-v2-20260101T000000Z.bak");
    std::fs::write(&snapshot, "tea").unwrap();
    assert!(a.send(&b).0);
    assert_eq!(data_of(&b), EMPTY);
    assert!(!snapshot.exists());
    // c's entry, made before the order, is taken as it reaches b.
    assert!(c.send(&b).0);
    assert_eq!(data_of(&b), EMPTY);
    let (ok, text) = b.send(&c);
    assert!(ok, "{text}");
    assert_eq!(data_of(&c), EMPTY, "c's own entry goes too");
    for (from, to) in [(&c, &a), (&c, &b), (&a, &c)] {
        let (ok, text) = from.send(to);
        assert!(ok, "{text}");
    }
    for copy in [&a, &b, &c] {
        assert_eq!(members_of(copy), members);
        assert_eq!(data_of(copy), EMPTY);
    }
    // Each copy the order reached kept what it held, as a restore's does
    // (da-acwey); a, which ordered it, its own backup alone.
    assert!(kept(&a).is_empty(), "{:?}", kept(&a));
    assert_eq!((kept(&b).len(), kept(&c).len()), (1, 1));

    // Afterwards a new entry on any copy syncs to the others.
    c.ok(&["occur", "later"]);
    for (from, to) in [(&c, &b), (&b, &a)] {
        assert!(from.send(to).0);
    }
    assert!(a.has("later") && b.has("later"));
    assert_eq!(a.hash(), b.hash());
    assert_eq!(a.hash(), c.hash());

    // d is refused a session, so never told, and keeps what it holds.
    let hello = ["sync", "handshake", &d.id(), "--label", "d", "--addr", "{}"];
    a.fails(&hello, "");
    assert!(d.has("tea"));

    // a's backup, taken before it purged, restores what went.
    let backup = done.rsplit("backup: ").next().unwrap().trim();
    let fresh = Copy::new();
    fresh.ok(&["db", "restore", backup, "--yes"]);
    assert!(fresh.has("tea") && fresh.has("coffee") && !fresh.has("juice"));
}

/// What a chain purge wipes takes the stack with it: no undo is left to redo,
/// and no revert is left on the stack (da-zhnst, da-k5vg1).
#[test]
fn a_chain_purge_leaves_nothing_to_redo_or_undo() {
    let (a, _c) = chained();
    a.ok(&["moment", "x,y"]);
    a.ok(&["revert", "x"]);
    a.ok(&["undo"]);

    a.ok(&["sync", "chain", "purge", "--data", "--yes"]);

    assert_eq!(a.query("SELECT COUNT(*) FROM undo_actions"), "0");
    let redo = a.run(&["redo"], "");
    let said = String::from_utf8_lossy(&redo.stderr);
    assert!(said.contains("Nothing to redo"), "{said}");
}

/// da-acwey, vividn: «every member keeps one». c, offline, logs before a
/// chain purge it learns of later: what it held goes into a backup beside
/// it, which the next command, `check` and `sync status` name, saying
/// purged, until acknowledged, and `db restore --merge` of it brings the
/// entry back. The ordering copy keeps only its own, and a second purge
/// leaves the first one's backup.
#[test]
fn a_chain_purge_leaves_an_offline_copy_a_backup_of_what_it_drops() {
    let (a, c) = chained();
    a.ok(&["occur", "tea"]);
    assert!(a.send(&c).0);
    c.ok(&["occur", "before"]);
    a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    assert!(kept(&a).is_empty(), "{:?}", kept(&a));

    assert!(a.send(&c).0);
    assert_eq!(data_of(&c), EMPTY);
    let [file] = kept(&c).try_into().unwrap();
    let file = file.display().to_string();
    let lines = std::fs::read_to_string(&file).unwrap();
    assert!(
        lines.lines().next().unwrap().contains("daydumb_backup"),
        "{lines}"
    );
    assert!(lines.contains(r#""field":"before""#), "{lines}");
    assert!(lines.contains(r#""field":"tea""#), "{lines}");

    let next = c.run(&["tail"], "");
    let said = String::from_utf8_lossy(&next.stderr);
    let merge = format!("what this copy held is in {file} — `datum db restore {file} --merge`");
    assert!(
        said.contains("sync chain purged by ") && said.contains(&merge),
        "{said}"
    );
    assert!(c.ok(&["sync", "status"]).contains(&merge));
    let check = c.run(&["sync", "check"], "");
    let check = String::from_utf8_lossy(&check.stdout);
    assert!(
        check.contains("a restore or purge of the sync chain") && check.contains(&merge),
        "{check}"
    );

    c.ok(&["db", "restore", &file, "--merge"]);
    assert!(c.has("before") && c.has("tea"));
    c.ok(&["sync", "chain", "ack", "--all"]);
    assert!(!c.ok(&["sync", "status"]).contains(&merge));

    // A second purge: its own file, the first one's left in place.
    a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    assert!(a.send(&c).0);
    assert_eq!(data_of(&c), EMPTY);
    let both = kept(&c);
    assert!(
        both.len() == 2 && both.iter().any(|f| f.display().to_string() == file),
        "{both:?}"
    );
    assert!(kept(&a).is_empty(), "{:?}", kept(&a));
}

/// `sync chain purge --all` (da-qzrj9): the data goes and the chain
/// dissolves — every copy reads «in no sync chain», the offline one too once
/// it connects, here to b, which passes the order on. What one writes
/// afterwards reaches no other, the fold takes no record after it, and an
/// invite starts a new chain with a new key.
#[test]
fn an_all_purge_dissolves_the_chain_on_every_copy_as_it_connects() {
    let (a, b) = chained();
    let c = Copy::new();
    admit(&a, &c, "c", None);
    a.ok(&["occur", "tea"]);
    for other in [&b, &c] {
        assert!(a.send(other).0);
    }
    let said = a.ok(&["sync", "chain", "purge", "--all"]);
    assert!(said.contains("the chain dissolves"), "{said}");
    a.ok(&["sync", "chain", "purge", "--all", "--yes"]);
    assert!(b.has("tea") && c.has("tea"));
    assert!(a.send(&b).0);
    assert!(b.send(&c).0);
    for copy in [&a, &b, &c] {
        assert_eq!(data_of(copy), EMPTY);
        for cmd in [
            &["sync", "chain", "list"][..],
            &["sync", "admin", "list"],
            &["sync", "status"],
        ] {
            let out = copy.ok(cmd);
            assert!(out.contains("this copy is in no sync chain"), "{out}");
        }
        for cmd in [
            &["sync", "chain", "list", "--json"][..],
            &["sync", "admin", "list", "--json"],
        ] {
            let out = json(&copy.ok(cmd));
            assert!(
                out["chain"].is_null() && out["dissolved"].is_string(),
                "{out}"
            );
            assert_eq!(out["admins"], serde_json::json!([]), "{out}");
        }
        let status = json(&copy.ok(&["sync", "status", "--json"]));
        assert!(status["chain"].is_null() && status["dissolved"].is_string());
        assert_eq!(
            (&status["open"], &status["members"]),
            (&serde_json::json!(false), &serde_json::json!([]))
        );
    }

    a.ok(&["occur", "later"]);
    assert!(a.send(&b).0);
    assert!(!b.has("later"));
    let refused = a.fails(&["sync", "chain", "expel", &b.id()[..10]], "");
    assert!(refused.contains("dissolved by a purge"), "{refused}");

    let old = a.id();
    a.ok(&["sync", "new-invite"]);
    assert_ne!(a.id(), old);
    assert!(a.ok(&["sync", "chain", "list"]).contains("sync chain"));
    assert!(a.has("later"));
    // A dissolved copy is in no chain to `db purge` either: nothing to
    // leave, nothing to rejoin.
    c.ok(&["db", "purge", "--yes"]);
}

/// In a locked chain a purge is an admin act (da-qzrj9): any member orders
/// it with the admin key, and none without.
#[test]
fn in_a_locked_chain_a_purge_takes_the_admin_key() {
    let (a, b, admin) = locked();
    b.ok(&["occur", "tea"]);
    let refused = b.fails(&["sync", "chain", "purge", "--data", "--yes"], "");
    assert!(refused.contains("no approval code"), "{refused}");
    assert!(b.has("tea"));
    // Refused, it leaves no backup of a purge that never happened.
    let beside = std::fs::read_dir(b.tmp.path()).unwrap();
    let names: Vec<_> = beside.map(|f| f.unwrap().file_name()).collect();
    assert!(
        !names
            .iter()
            .any(|n| n.to_string_lossy().contains(".purge-")),
        "{names:?}"
    );
    b.ok(&[
        "sync",
        "chain",
        "purge",
        "--data",
        "--yes",
        "--admin-key",
        &admin,
    ]);
    assert_eq!(data_of(&b), EMPTY);
    assert!(b.send(&a).0);
    assert_eq!(data_of(&a), EMPTY);
}

/// datum.day's purge in a passkey-locked chain (da-459uh): the order is
/// refused at its approve link, leaving no backup, and `sync approve`
/// writes the wipe — after the backup the order would have written.
#[test]
fn a_passkey_approved_purge_leaves_its_backup() {
    let a = Copy::new();
    a.ok(&["sync", "new-invite"]);
    a.ok(&["sync", "admin", "add", &passkey_json()]);
    a.ok(&["occur", "tea"]);
    let out = a.run(&["db", "purge", "--chain", "--yes"], "");
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    let link = err
        .split_whitespace()
        .find(|w| w.contains("/sync/approve#"))
        .unwrap();
    let record = BASE64URL_NOPAD
        .decode(link.rsplit('#').next().unwrap().as_bytes())
        .unwrap();
    let said = a.ok_in(
        &["sync", "approve", link],
        &approval_code(&Sha256::digest(&record)),
    );
    assert!(!a.has("tea"));
    let backup = said
        .split("approved: wipe; backup: ")
        .nth(1)
        .unwrap()
        .trim();
    let fresh = Copy::new();
    fresh.ok(&["db", "restore", backup, "--yes"]);
    assert!(fresh.has("tea"));
}

/// A filtered reader's holes lie below what it holds, by design: a purge
/// empties it all the same, with no stub sent or waited on, and what is
/// written afterwards reaches it (da-qzrj9).
#[test]
fn a_filtered_reader_with_holes_is_purged_and_reads_on() {
    let (a, _b) = chained();
    let r = Copy::new();
    admit_filtered(&a, &r, "coffee");
    for field in ["coffee", "tea", "coffee", "tea", "coffee"] {
        a.ok(&["occur", field]);
    }
    assert!(feed(&a, &r).0);
    let held = |sql: &str| r.query(&format!("SELECT COUNT(*) FROM ops WHERE {sql}"));
    let gaps = "seq < (SELECT MAX(seq) FROM ops o WHERE o.endpoint = ops.endpoint)";
    assert_ne!(held(&format!("hid != '~chain' AND {gaps}")), "0");

    a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    a.ok(&["occur", "tea"]);
    a.ok(&["occur", "coffee", "note=after"]);
    assert!(feed(&a, &r).0);
    let rows = |c: &Copy, of: &str| {
        c.query(&format!(
            "SELECT group_concat(slug, ' ') FROM (SELECT slug FROM entries {of} ORDER BY slug)"
        ))
    };
    let coffee = "WHERE field = 'coffee' OR slug = 'spec:coffee'";
    assert_eq!(rows(&a, coffee).split(' ').count(), 2);
    assert_eq!(rows(&r, ""), rows(&a, coffee));
    assert!(!holds_any(&r, "tea"));
    assert_eq!(held("applied = 0"), "0");
    assert_eq!(verify_with(&a, &r), verify_with(&r, &a));

    // Its filter changing reads past the stubs it holds, and keeps them.
    let stubs = held("applied = 3");
    assert_ne!(stubs, "0");
    a.ok(&[
        "sync",
        "chain",
        "role",
        "r",
        "reader",
        "--fields",
        "coffee,tea",
    ]);
    let (ok, text) = feed(&a, &r);
    assert!(ok, "{text}");
    assert!(holds_any(&r, "tea"));
    assert_eq!(held("applied = 3"), stubs);
    assert_eq!(verify_with(&a, &r), verify_with(&r, &a));
}

/// A change queued before a wipe is the old copy's data (da-59hwx): landed
/// after the wipe, signed again as this copy's next, it would outlive the
/// order and reach every member. Here one waits on the ordering copy and
/// one on a copy the order reaches, each behind a drain that stepped aside
/// (another holds the spool's lock), and each drain after the wipe drops
/// its line and says so. A change queued after the order still lands.
#[test]
fn a_change_queued_before_a_wipe_does_not_outlive_it() {
    let (a, b) = chained();
    a.ok(&["occur", "tea"]);
    assert!(a.send(&b).0);
    // Queued behind the write lock, then kept queued behind the spool's.
    let queue = |copy: &Copy, field: &str| {
        let db = copy.tmp.path().join("data.db");
        let holder = rusqlite::Connection::open(&db).unwrap();
        holder.execute_batch("BEGIN IMMEDIATE").unwrap();
        assert!(copy.ok(&["occur", field]).contains("QUEUED"));
        let spool = std::fs::File::create(copy.key("data.db.spool.lock")).unwrap();
        spool.lock().unwrap();
        spool
    };
    let held = (queue(&a, "old_a"), queue(&b, "old_b"));
    a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    assert!(a.send(&b).0);
    assert_eq!(data_of(&b), EMPTY);
    drop(held);
    for copy in [&a, &b] {
        let out = copy.run(&["tail"], "");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(
            said.contains("dropped 1 queued change(s) made before the sync chain's purge"),
            "{said}"
        );
        assert!(!said.contains("written"), "{said}");
        assert_eq!(data_of(copy), EMPTY);
    }
    let db = b.tmp.path().join("data.db");
    let holder = rusqlite::Connection::open(&db).unwrap();
    holder.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(b.ok(&["occur", "new"]).contains("QUEUED"));
    drop(holder);
    b.ok(&["tail"]);
    for (from, to) in [(&a, &b), (&b, &a)] {
        assert!(from.send(to).0);
    }
    for copy in [&a, &b] {
        assert!(copy.has("new") && !copy.has("old_a") && !copy.has("old_b"));
    }
    assert_eq!(a.hash(), b.hash());
}

/// A change queued before a wipe but landed before the order reaches its
/// copy is the old copy's data too (da-m6c4j): signed again as it drains,
/// it carries when its command ran, and the wipe reads that. Here it
/// reaches the ordering copy after the wipe, and the order reaches it
/// after; both take it.
#[test]
fn a_change_queued_before_a_wipe_and_landed_before_it_arrives_does_not_outlive_it() {
    let (a, b) = chained();
    a.ok(&["occur", "tea"]);
    assert!(a.send(&b).0);
    let db = b.tmp.path().join("data.db");
    let holder = rusqlite::Connection::open(&db).unwrap();
    holder.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(b.ok(&["occur", "old_b"]).contains("QUEUED"));
    a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    drop(holder);
    b.ok(&["tail"]);
    assert!(b.has("old_b"));
    assert!(b.send(&a).0);
    assert!(!a.has("old_b") && data_of(&a) == EMPTY);
    assert!(a.send(&b).0);
    assert!(!b.has("old_b") && data_of(&b) == EMPTY);
    assert_eq!(a.hash(), b.hash());
}

/// da-a2wyw (vividn 10-16): without --yes, a chain purge and a revert say what
/// goes, then on a TTY ask for the database's name, as `db purge` does: a
/// wrong answer writes nothing, the right one does it. Off a TTY they change
/// nothing and name the command as it was typed, with --yes.
#[test]
fn a_chain_purge_and_a_revert_ask_on_a_tty_and_name_the_command_as_typed() {
    let (a, b) = chained();
    a.ok(&["occur", "tea"]);
    assert!(a.send(&b).0);
    b.ok(&["occur", "coffee"]);
    assert!(b.send(&a).0);
    for (argv, typed) in [
        (
            &["db", "purge", "--chain"][..],
            "datum db purge --chain --yes",
        ),
        (
            &["sync", "chain", "purge", "--all"],
            "datum sync chain purge --all --yes",
        ),
        (
            &["sync", "chain", "expel", "b", "--unjoin"],
            "datum sync chain expel b --unjoin --yes",
        ),
    ] {
        let said = a.ok(argv);
        assert!(
            said.contains(&format!("nothing changed: `{typed}` does it")),
            "{said}"
        );
    }
    assert!(a.has("tea") && a.has("coffee"));

    let path = a.tmp.path().join("data.db");
    let path = path.to_str().unwrap();
    let db = datum_core::db::Db::open(path).unwrap();
    // This thread signs as a's client, so it is a's endpoint.
    thread_local!(static CLIENT: std::cell::RefCell<String> = Default::default());
    CLIENT.with(|c| *c.borrow_mut() = a.query("SELECT client_id FROM sync_local"));
    datum_core::db::set_client_source(|| Some(CLIENT.with(|c| c.borrow().clone())));
    let on_a_tty = |words: &[&str], answer: &str| {
        let argv: Vec<String> = std::iter::once("datum")
            .chain(words.iter().copied())
            .map(Into::into)
            .collect();
        let datum_parse::Command::Sync(cmd) = datum_parse::parse_argv(&argv).unwrap().command
        else {
            unreachable!("{words:?} is a sync command")
        };
        datum_commands::commands::sync::sync_with_io(
            cmd,
            Some(path),
            &db,
            &mut answer.as_bytes(),
            true,
        )
    };
    for words in [
        &["sync", "chain", "expel", "b", "--unjoin"][..],
        &["db", "purge", "--chain"],
    ] {
        let e = on_a_tty(words, "nope\n").unwrap_err();
        assert!(
            e.to_string().contains("aborted (input did not match"),
            "{e}"
        );
        assert!(a.has("tea") && a.has("coffee"), "{words:?} wrote nothing");
    }
    // da-3aq7i: the hint, pasteable, keeps the global flags typed; the
    // prompt and its abort line name the command without them.
    let said = a.ok(&["--db", path, "--color", "never", "db", "purge", "--chain"]);
    assert!(
        said.contains(&format!(
            "nothing changed: `datum --db {path} --color never db purge --chain --yes` does it"
        )),
        "{said}"
    );
    let raw_argv: Vec<String> = [
        "--db",
        "p",
        "--color=never",
        "sync",
        "chain",
        "expel",
        "b",
        "--unjoin",
    ]
    .map(Into::into)
    .into();
    datum_commands::args::set_intent_context(datum_commands::args::IntentContext {
        raw_input: raw_argv.join(" "),
        raw_argv,
        alias_chain: Vec::new(),
    });
    let e = on_a_tty(&["sync", "chain", "expel", "b", "--unjoin"], "nope\n").unwrap_err();
    assert!(
        e.to_string()
            .starts_with("sync chain expel b --unjoin: aborted"),
        "{e}"
    );
    datum_commands::args::take_intent_context();
    on_a_tty(
        &["sync", "chain", "expel", "b", "--unjoin"],
        &format!("{path}\n"),
    )
    .unwrap();
    assert!(a.has("tea") && !a.has("coffee"));
    on_a_tty(&["db", "purge", "--chain"], &format!("{path}\n")).unwrap();
    assert_eq!(data_of(&a), EMPTY);
}

/// A revert's preview names the span of what goes on the reader's clock, as
/// `sync status` does, and --json keeps the instants (da-rzxnr).
#[test]
fn a_revert_preview_names_its_span_on_the_readers_clock() {
    let (a, b) = chained();
    b.ok(&["occur", "coffee"]);
    assert!(b.send(&a).0);
    let p = json(&a.ok(&["sync", "chain", "expel", "b", "--unjoin", "--json"]));
    let kathmandu = |at: &serde_json::Value| {
        let at = parse_rfc3339(at.as_str().unwrap()).unwrap();
        let east = jiff::tz::Offset::from_seconds(5 * 3600 + 45 * 60).unwrap();
        east.to_datetime(at).strftime("%H:%M").to_string()
    };
    let out = a
        .cmd(&["sync", "chain", "expel", "b", "--unjoin"])
        .env("TZ", "Asia/Kathmandu")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let said = String::from_utf8(out.stdout).unwrap();
    let span = format!(
        "every op it signed, {} to {}: 1 entry it created goes",
        kathmandu(&p["first"]),
        kathmandu(&p["last"])
    );
    assert!(said.contains(&span), "{span} in {said}");
}

/// The purge backup's name is predictable to the second (da-6vc3e): whoever
/// can write beside a database could plant a link at it, and the backup was
/// written through it, over whatever it named, with none beside the database.
/// A link at the name makes it taken: the backup goes to the next free name,
/// a regular file of its own, and nothing is written where a link points.
#[cfg(unix)]
#[test]
fn a_purge_backup_is_never_written_through_a_link_planted_at_its_name() {
    let (a, b) = chained();
    a.ok(&["occur", "tea"]);
    assert!(a.send(&b).0);
    let elsewhere = tempfile::tempdir().unwrap();
    let existing = elsewhere.path().join("existing");
    std::fs::write(&existing, "not a backup").unwrap();
    let now = now_timestamp();
    let mut planted = Vec::new();
    for s in 0..60 {
        let stamp = (now + SignedDuration::from_secs(s)).strftime("%Y%m%dT%H%M%SZ");
        let link = a.tmp.path().join(format!("data.db.purge-{stamp}.jsonl.gz"));
        let to = match s % 2 {
            0 => elsewhere.path().join(format!("dangling-{s}")),
            _ => existing.clone(),
        };
        std::os::unix::fs::symlink(to, &link).unwrap();
        planted.push(link);
    }

    let done = a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    assert_eq!(data_of(&a), EMPTY, "{done}");

    assert_eq!(std::fs::read(&existing).unwrap(), b"not a backup");
    let there: Vec<_> = std::fs::read_dir(elsewhere.path())
        .unwrap()
        .map(|f| f.unwrap().file_name())
        .collect();
    assert_eq!(
        there,
        ["existing"],
        "nothing is created where a link points"
    );
    for link in &planted {
        let meta = std::fs::symlink_metadata(link).unwrap();
        assert!(meta.file_type().is_symlink(), "{link:?}");
    }
    let backup = std::path::PathBuf::from(done.rsplit("backup: ").next().unwrap().trim());
    assert!(!planted.contains(&backup), "{backup:?}");
    assert!(
        backup.to_string_lossy().ends_with("-2.jsonl.gz"),
        "{backup:?}"
    );
    assert_eq!(backup.parent(), Some(a.tmp.path()));
    let meta = std::fs::symlink_metadata(&backup).unwrap();
    assert!(meta.file_type().is_file());
    let fresh = Copy::new();
    fresh.ok(&["db", "restore", backup.to_str().unwrap(), "--yes"]);
    assert!(fresh.has("tea"));
}

/// The backup a copy keeps of what it held as a wipe reaches it,
/// `<db>.wiped-<hlc>.jsonl`, is never written through a link at its name
/// (da-6vc3e): the wipe is refused naming it, the file the link names is
/// unchanged, and the copy keeps what it holds until the link is gone.
#[cfg(unix)]
#[test]
fn a_wiped_backup_is_never_written_through_a_link_planted_at_its_name() {
    let (a, b) = chained();
    a.ok(&["occur", "tea"]);
    assert!(a.send(&b).0);
    a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    let hlc = a.query(
        "SELECT hlc FROM ops WHERE hid = '~chain' \
         AND json_extract(body, '$.effect.type') = 'wipe'",
    );
    let name = format!(
        "data.db.wiped-{}.jsonl",
        hlc.replace(['-', ':'], "").replace('/', "-")
    );
    let elsewhere = tempfile::tempdir().unwrap();
    let existing = elsewhere.path().join("existing");
    std::fs::write(&existing, "not a backup").unwrap();
    let link = b.tmp.path().join(&name);
    std::os::unix::fs::symlink(&existing, &link).unwrap();

    let (ok, text) = a.send(&b);
    assert!(!ok, "{text}");
    assert!(
        text.contains(&format!("{} is a symbolic link", link.display())),
        "{text}"
    );
    assert_eq!(std::fs::read(&existing).unwrap(), b"not a backup");
    assert!(std::fs::symlink_metadata(&link)
        .unwrap()
        .file_type()
        .is_symlink());
    assert!(b.has("tea"));

    std::fs::remove_file(&link).unwrap();
    let (ok, text) = a.send(&b);
    assert!(ok, "{text}");
    assert_eq!(data_of(&b), EMPTY);
    assert_eq!(kept(&b), std::slice::from_ref(&link));
    assert!(std::fs::symlink_metadata(&link)
        .unwrap()
        .file_type()
        .is_file());
    assert!(std::fs::read_to_string(&link).unwrap().contains("\"tea\""));
}

/// What `to` lacks of `copy`'s entry ops, each signed again with `queued`
/// far ahead of its clock: what a member or writer running other code could
/// send, a signature binding only its endpoint (da-v89hn).
fn queued_far_ahead(copy: &Copy, to: &Copy) -> String {
    let ops = copy.ops_for(to);
    let ops = ops.lines().map(json).map(|mut op| {
        if op["hid"] != "~chain" {
            op["queued"] = "2999-01-01T00:00:00.000Z/0000".into();
        }
        sign(copy, op) + "\n"
    });
    ops.collect()
}

/// A purge order takes every entry op made before it, `made` an op's
/// `queued` where it carries one (da-m6c4j). A `queued` past its own clock
/// is no honest spool's, and the order takes the op by its clock: a member's
/// and a writer's alike, held when the order is written and arriving after
/// it (da-v89hn).
#[test]
fn a_queued_past_its_own_clock_keeps_no_op_from_a_purge() {
    for writer in [false, true] {
        let (a, b) = chained();
        let w = if writer {
            let w = Copy::new();
            super::writers::admit_writer(&a, &w, &[]);
            w
        } else {
            b
        };
        // Held when the order is written: the ordering copy's wipe takes it.
        w.ok(&["occur", "held", "-t", "-2"]);
        let out = a.run(&["sync", "pipe", "apply"], &queued_far_ahead(&w, &a));
        assert!(out.status.success() && a.has("held"), "{out:?}");
        // Made before the order, arriving after it: the apply takes it.
        w.ok(&["occur", "late", "-t", "-1"]);
        let late = queued_far_ahead(&w, &a);
        a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
        assert!(!a.has("held"), "writer: {writer}");
        let out = a.run(&["sync", "pipe", "apply"], &late);
        assert!(out.status.success(), "{out:?}");
        assert!(!a.has("late"), "writer: {writer}");
        assert_eq!(data_of(&a), EMPTY, "writer: {writer}");
    }
}

/// A purge order carried out by a build before da-v89hn read a far-ahead
/// `queued` as made then, kept the op and folded its entry back; a build
/// after it reads the same op as made before the order. So the newer
/// build, at its first apply to that copy, takes what the order should
/// have, once, as the copies the order reaches after it do (da-mk7vu). The
/// old build's wipe is played here by a trigger that keeps every op whose
/// `queued` is past its own clock, and by the stamp that build never wrote.
#[test]
fn a_purge_carried_out_before_ops_were_read_as_made_by_their_clock_is_carried_out_again() {
    for writer in [false, true] {
        let (a, b) = chained();
        let w = if writer {
            let w = Copy::new();
            super::writers::admit_writer(&a, &w, &[]);
            w
        } else {
            b
        };
        w.ok(&["occur", "held", "-t", "-2"]);
        let out = a.run(&["sync", "pipe", "apply"], &queued_far_ahead(&w, &a));
        assert!(out.status.success() && a.has("held"), "{out:?}");
        let db = || rusqlite::Connection::open(a.tmp.path().join("data.db")).unwrap();
        db().execute_batch(
            "CREATE TRIGGER old_made BEFORE UPDATE OF applied ON ops
             WHEN NEW.applied = 3 AND OLD.body != '' AND OLD.body ->> '$.queued' > OLD.hlc
             BEGIN SELECT RAISE(IGNORE); END;",
        )
        .unwrap();
        a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
        db().execute_batch(
            "DROP TRIGGER old_made; DELETE FROM _meta WHERE key = 'sync_wiped_made';",
        )
        .unwrap();
        assert!(a.has("held"), "the old build's wipe kept it");
        a.ok(&["tail"]);
        assert!(
            a.has("held"),
            "a command that applies nothing changes nothing"
        );
        // Made after the order: the next apply lands it, and takes `held`.
        w.ok(&["occur", "after"]);
        let out = a.run(&["sync", "pipe", "apply"], &queued_far_ahead(&w, &a));
        assert!(out.status.success(), "{out:?}");
        assert!(!a.has("held") && a.has("after"), "writer: {writer}");
        let held = |table: &str, column: &str| {
            a.query(&format!(
                "SELECT COUNT(*) FROM {table} WHERE {column} LIKE '%held%'"
            ))
        };
        assert_eq!(held("ops", "body"), "0", "writer: {writer}");
        assert_eq!(held("entry_history", "snapshot"), "0", "writer: {writer}");
        // Its rows are what its ops fold to.
        a.hash();
    }
}

/// The tables of `copy` holding `needle` in any column.
fn tables_holding(copy: &Copy, needle: &str) -> Vec<String> {
    let db = rusqlite::Connection::open(copy.tmp.path().join("data.db")).unwrap();
    let tables: Vec<String> = db
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    tables
        .into_iter()
        .filter(|t| {
            let mut stmt = db.prepare(&format!("SELECT * FROM \"{t}\"")).unwrap();
            let n = stmt.column_count();
            let mut rows = stmt.query([]).unwrap();
            let mut found = false;
            while let Some(row) = rows.next().unwrap() {
                found |= (0..n).any(|i| match row.get_ref(i).unwrap() {
                    rusqlite::types::ValueRef::Text(b) | rusqlite::types::ValueRef::Blob(b) => {
                        String::from_utf8_lossy(b).contains(needle)
                    }
                    _ => false,
                });
            }
            found
        })
        .collect()
}

/// [`queued_far_ahead`], each create also made far ahead, so the row it
/// lands beside at its slug survives it.
fn created_far_ahead(copy: &Copy, to: &Copy) -> String {
    let ops = copy.ops_for(to);
    let ops = ops.lines().map(json).map(|mut op| {
        if op["hid"] != "~chain" {
            op["queued"] = "2999-01-01T00:00:00.000Z/0000".into();
            if let Some(create) = op["effect"].get_mut("create") {
                create["create_time"] = "2999-01-01T00:00:00Z".into();
            }
        }
        sign(copy, op) + "\n"
    });
    ops.collect()
}

/// Carried out again, the order clears what showed what it took, as a wipe
/// does (da-mk7vu). Here the escaped entry is one with c's, logged at its
/// slug after the order by a copy that never held it, and c's row survives
/// the merge, showing the escaped data under its own hid; the ordering copy
/// edits the two, which puts them on its undo stack, and its stats cache
/// holds their day. After the re-run no table holds the escaped value, and
/// c's entry stands without it.
#[test]
fn a_purge_carried_out_again_leaves_nothing_that_showed_what_it_took() {
    for writer in [false, true] {
        let (a, b) = chained();
        let c = Copy::new();
        admit(&a, &c, "c", None);
        let w = if writer {
            let w = Copy::new();
            super::writers::admit_writer(&a, &w, &[]);
            w
        } else {
            b
        };
        w.ok(&["occur", "held", "-y", "-t", "10:00", "secret=escaped123"]);
        let out = a.run(&["sync", "pipe", "apply"], &created_far_ahead(&w, &a));
        assert!(out.status.success() && a.has("held"), "{out:?}");
        let db = || rusqlite::Connection::open(a.tmp.path().join("data.db")).unwrap();
        db().execute_batch(
            "CREATE TRIGGER old_made BEFORE UPDATE OF applied ON ops
             WHEN NEW.applied = 3 AND OLD.body != '' AND OLD.body ->> '$.queued' > OLD.hlc
             BEGIN SELECT RAISE(IGNORE); END;",
        )
        .unwrap();
        a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
        db().execute_batch("DROP TRIGGER old_made").unwrap();
        // Made after the order, it lands beside the escaped entry, at its slug.
        c.ok(&["occur", "held", "-y", "-t", "10:00", "mine=1"]);
        assert!(c.send(&a).0);
        a.ok(&["occur", "held", "-y", "-t", "10:00", "edited=1"]);
        a.ok(&["stats", "held"]);
        // c's row took the escaped one in, and shows its data as its own.
        let survivor = "SELECT data ->> '$.secret' FROM entries
                        WHERE field = 'held' AND superseded_by IS NULL AND data ->> '$.mine' = 1";
        assert_eq!(
            a.query(survivor),
            "escaped123",
            "the two are one entry, c's"
        );
        let shown = tables_holding(&a, "escaped123");
        for table in ["entries", "entry_history"] {
            assert!(shown.iter().any(|t| t == table), "{table} in {shown:?}");
        }
        // What is derived holds no value of a key's, only that it was there.
        let derived = ["undo_actions", "stats_cache", "last_docs"]
            .map(|t| a.query(&format!("SELECT COUNT(*) FROM {t}")));
        assert!(derived.iter().all(|n| n != "0"), "{derived:?}");
        // The build before da-v89hn wrote no stamp.
        db().execute_batch("DELETE FROM _meta WHERE key = 'sync_wiped_made'")
            .unwrap();
        w.ok(&["occur", "after"]);
        let out = a.run(&["sync", "pipe", "apply"], &created_far_ahead(&w, &a));
        assert!(out.status.success(), "{out:?}");
        assert_eq!(
            tables_holding(&a, "escaped123"),
            Vec::<String>::new(),
            "writer: {writer}"
        );
        for t in ["undo_actions", "stats_cache", "last_docs"] {
            assert_eq!(a.query(&format!("SELECT COUNT(*) FROM {t}")), "0", "{t}");
        }
        let c_own = "SELECT json_object('mine', data ->> '$.mine', 'edited', data ->> '$.edited')
                     FROM entries WHERE field = 'held' AND deleted_at IS NULL";
        assert_eq!(
            a.query(c_own),
            r#"{"mine":1,"edited":1}"#,
            "writer: {writer}"
        );
        a.hash();
    }
}

/// The family a re-run clears reaches a row the merge has demoted since
/// (da-abtdb): the escaped entry merges into c's at 10:00, a retimes the
/// one entry to 10:05, then d's row, made earlier at 10:05, takes the
/// identity. The escaped row and c's now both point at d's, so one hop
/// from the escaped row misses c's, whose history showed the escaped data
/// at 10:05, a slug no op of the escaped entry wrote. d's row shows it too,
/// merged with the entry it went with (da-rglep).
#[test]
fn a_purge_carried_out_again_clears_a_survivor_demoted_since() {
    let (a, b) = chained();
    let (c, d) = (Copy::new(), Copy::new());
    admit(&a, &c, "c", None);
    admit(&a, &d, "d", None);
    b.ok(&["occur", "held", "-y", "-t", "10:00", "secret=escaped123"]);
    let out = a.run(&["sync", "pipe", "apply"], &created_far_ahead(&b, &a));
    assert!(out.status.success() && a.has("held"), "{out:?}");
    let db = || rusqlite::Connection::open(a.tmp.path().join("data.db")).unwrap();
    db().execute_batch(
        "CREATE TRIGGER old_made BEFORE UPDATE OF applied ON ops
         WHEN NEW.applied = 3 AND OLD.body != '' AND OLD.body ->> '$.queued' > OLD.hlc
         BEGIN SELECT RAISE(IGNORE); END;",
    )
    .unwrap();
    a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    db().execute_batch("DROP TRIGGER old_made").unwrap();
    d.ok(&["occur", "held", "-y", "-t", "10:05", "theirs=1"]);
    c.ok(&["occur", "held", "-y", "-t", "10:00", "mine=1"]);
    assert!(c.send(&a).0);
    a.ok(&["retime", "held", "-y", "-t", "10:05"]);
    assert!(d.send(&a).0);
    // The shape: c's row and the escaped one both under d's, and c's
    // history holding the escaped data at a slug the escaped ops never wrote.
    let under = |key: &str| {
        a.query(&format!(
            "SELECT superseded_by = (SELECT hid FROM entries WHERE data ->> '$.theirs' = 1
                                       AND superseded_by IS NULL)
             FROM entries WHERE field = 'held' AND data ->> '$.{key}' IS NOT NULL
               AND superseded_by IS NOT NULL"
        ))
    };
    assert_eq!((under("secret"), under("mine")), ("1".into(), "1".into()));
    let elsewhere = "SELECT COUNT(*) FROM entry_history h JOIN entries e ON e.hid = h.entry_hid
                     WHERE e.data ->> '$.mine' = 1 AND h.snapshot LIKE '%escaped123%'
                       AND h.snapshot ->> '$.slug' NOT IN (SELECT o.slug FROM ops o
                         JOIN entries x ON x.hid = o.hid
                         WHERE x.data ->> '$.secret' IS NOT NULL AND x.superseded_by IS NOT NULL)";
    assert_ne!(a.query(elsewhere), "0");
    // The build before da-v89hn wrote no stamp.
    db().execute_batch("DELETE FROM _meta WHERE key = 'sync_wiped_made'")
        .unwrap();
    b.ok(&["occur", "after"]);
    let out = a.run(&["sync", "pipe", "apply"], &created_far_ahead(&b, &a));
    assert!(out.status.success(), "{out:?}");
    assert_eq!(tables_holding(&a, "escaped123"), Vec::<String>::new());
    let shown = "SELECT data FROM entries
                 WHERE field = 'held' AND superseded_by IS NULL AND deleted_at IS NULL";
    assert_eq!(a.query(shown), r#"{"mine":1,"theirs":1}"#);
    a.hash();
}

/// `a`'s ops past `b`'s head of them, by seq, each line as sent; and that head.
fn past_head(a: &Copy, b: &Copy) -> (i64, std::collections::BTreeMap<i64, String>) {
    let sql = format!("SELECT MAX(seq) FROM ops WHERE endpoint = '{}'", a.id());
    let head: i64 = b.query(&sql).parse().unwrap();
    let ops = a.ops_for(b);
    let lines = ops.lines().filter(|l| !l.starts_with("{\"purged\""));
    let ops = lines.map(|l| (json(l)["seq"].as_i64().unwrap(), l.to_string()));
    (head, ops.filter(|(n, _)| *n > head).collect())
}

/// Apply `lines` on `b`, each a line.
fn apply(b: &Copy, lines: &[&String]) {
    let all: String = lines.iter().map(|l| format!("{l}\n")).collect();
    b.ok_in(&["sync", "pipe", "apply"], &all);
}

/// A stub filled from a sender's `purged` word is provisional (da-u98ad): a
/// signed op arriving at its seq takes its place, and applies unless an
/// order takes it. Here a word names a chain record and an entry made after
/// the order: both apply when they come.
#[test]
fn a_purge_stub_gives_way_to_the_op_that_arrives_at_its_seq() {
    let (a, b) = chained();
    a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    assert!(a.send(&b).0);
    a.ok(&["sync", "chain", "rename", "kitchen"]);
    a.ok(&["occur", "later"]);
    a.ok(&["occur", "last"]);
    // The rename, `later` and its spec; `last` and its spec.
    let (head, ops) = past_head(&a, &b);
    let ops: Vec<&String> = ops.values().collect();
    assert_eq!(ops.len(), 5, "{ops:?}");
    let word = serde_json::json!({ "purged": { a.id(): [[head + 1, head + 3]] } }).to_string();
    apply(&b, &[ops[3], ops[4], &word]);
    assert!(b.has("last") && !b.has("later"));
    // The word raised a floor over the gap (da-ub1p8), which hides nothing.
    let floor = format!("SELECT seq FROM purge_floors WHERE endpoint = '{}'", a.id());
    assert_eq!(b.query(&floor), (head + 3).to_string());
    assert_ne!(member_of(&b, &a.id())["label"], "kitchen");

    apply(&b, &ops[..3]);
    assert!(b.has("later"));
    assert_eq!(member_of(&b, &a.id())["label"], "kitchen");
    assert_eq!(a.hash(), b.hash());
}

/// A `purged` word fills only the gaps before an op the copy holds
/// (da-u98ad): a run reaching seq 10^12 fills no seq past it. What it fills
/// is the endpoint's floor, one row however long the gap (da-ub1p8).
#[test]
fn a_purged_run_fills_no_seq_past_what_the_copy_holds() {
    let (a, b) = chained();
    a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    assert!(a.send(&b).0);
    let rows = || {
        b.query("SELECT COUNT(*) FROM ops")
            .parse::<usize>()
            .unwrap()
    };
    let held = rows();
    let (head, _) = past_head(&a, &b);
    let word = serde_json::json!({ "purged": { a.id(): [[head + 1, 1_000_000_000_000_i64]] } })
        .to_string();
    let floor = || {
        let sql = "SELECT COALESCE((SELECT seq FROM purge_floors WHERE endpoint = '{}'), '')";
        b.query(&sql.replace("{}", &a.id()))
    };
    apply(&b, &[&word]);
    assert_eq!(rows(), held, "nothing held past the head: nothing to fill");
    assert_eq!(floor(), "");

    // Held past a gap: the floor reaches up to it, and not past.
    a.ok(&["occur", "skipped"]);
    a.ok(&["occur", "held"]);
    let (_, ops) = past_head(&a, &b);
    let ops: Vec<&String> = ops.values().collect();
    let (gap, last) = ops.split_at(ops.len() - 2);
    apply(&b, &[last[0], last[1], &word]);
    assert_eq!(rows(), held + 2, "no row a seq");
    assert_eq!(floor(), (head + gap.len() as i64).to_string());
    assert!(b.has("held") && !b.has("skipped"));
    apply(&b, gap);
    assert_eq!(rows(), held + ops.len());
    assert!(b.has("skipped"));
    assert_eq!(a.hash(), b.hash());
}

/// The snapshots a purge removes stay owed until they are gone (da_9ro3w1bc):
/// one the wipe's apply cannot remove fails it after the wipe committed,
/// and the next open removes it.
#[test]
fn a_purge_whose_snapshot_removal_fails_removes_it_at_the_next_open() {
    let (a, b) = chained();
    a.ok(&["occur", "tea"]);
    assert!(a.send(&b).0);
    a.ok(&["sync", "chain", "purge", "--data", "--yes"]);
    let snapshot = b
        .tmp
        .path()
        .join("data.db.pre-v1-to-v2-20260101T000000Z.bak");
    // A directory: `remove_file` refuses it.
    std::fs::create_dir(&snapshot).unwrap();
    a.send(&b);
    assert_eq!(data_of(&b), EMPTY);
    let owed = "SELECT COUNT(*) FROM _meta WHERE key = 'sync_after_wipe'";
    assert_eq!(b.query(owed), "1");
    std::fs::remove_dir(&snapshot).unwrap();
    std::fs::write(&snapshot, "tea").unwrap();
    b.ok(&["tail"]);
    assert!(!snapshot.exists());
    assert_eq!(b.query(owed), "0");
}
