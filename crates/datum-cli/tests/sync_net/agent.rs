//! An agent's code (da-bdyor): `sync chain agent` makes it, and `sync
//! restore <code>` in a fresh home rebuilds a copy at its level, each one a
//! session of its own (docs/sync-vault.md §4.2).

use datum_parse::time::{now_timestamp, parse_rfc3339};

use super::*;

/// `a`, alone in the open chain its invite started.
fn alone() -> Copy {
    let a = Copy::new();
    a.ok(&["occur", "coffee", "-t", "-4400"]);
    a.ok(&["occur", "coffee", "-t", "-2880"]);
    a.ok(&["occur", "coffee"]);
    let (inviting, _) = a.invite(&[]);
    drop(inviting);
    a
}

/// The code `sync chain agent <args>` prints on `a`.
fn code(a: &Copy, args: &[&str]) -> String {
    let out = a.ok(&[&["sync", "chain", "agent"], args].concat());
    let code = out.lines().find(|l| l.starts_with("datum-agent:"));
    code.unwrap_or_else(|| panic!("{out}")).to_string()
}

fn count(copy: &Copy, field: &str) -> String {
    copy.query(&format!(
        "SELECT COUNT(*) FROM entries WHERE field = '{field}'"
    ))
}

fn grid(a: &Copy) -> serde_json::Value {
    serde_json::from_str(&a.ok(&["sync", "grid", "--json"])).unwrap()
}

/// A restore names the database it restores into, beside the inviter's
/// (da-kui6j): told only «database data», an agent wrote `--db data` into a
/// new database in no chain.
#[test]
fn a_restore_names_the_database_it_restores_into() {
    let a = alone();
    let code = code(&a, &["--level", "full", "--label", "claude"]);
    let _runs = a.serve(&["sync", "run"]);
    let mine = Copy::of("bob", "mine.db");
    let out = mine.run(&["sync", "restore", &code]);
    let told = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success()
            && told.contains("(its database «data») into this install's database «mine»"),
        "{told}"
    );
}

/// A restore says what its copy reads beside what it writes, and until when
/// its code holds (da_jevdt48z): an agent seeing three entries could not tell
/// the whole record from a window.
#[test]
fn a_restore_says_what_its_copy_reads_and_when_its_code_expires() {
    let a = alone();
    for (args, said) in [
        (
            &["--level", "full", "--write", "--expires", "never"][..],
            "as a writer: it writes its own entries, of any field, and reads everything; \
             the code never expires",
        ),
        (
            &["--level", "light", "--write", "--window", "1d"],
            "as a writer: it writes its own entries, of any field, and reads the last 1d, \
             every spec and alias; the code expires ",
        ),
        (
            &["--level", "write", "--fields", ""],
            "as a writer: it writes its own entries, of any field, and reads nothing but \
             the chain; the code expires ",
        ),
        (
            &["--level", "full", "--write", "--any-entry"],
            "as a member: it reads and writes everything; the code expires ",
        ),
        (
            &["--level", "light", "--fields", "coffee"],
            "as a reader: it reads «coffee» of the last 1d, every spec and alias; the code expires ",
        ),
    ] {
        let mut agent = Copy::new();
        agent.env = vec![("DATUM_SYNC_DIAL_TIMEOUT_S", "1")];
        let out = agent.run(&["sync", "restore", &code(&a, args)]);
        let told = String::from_utf8_lossy(&out.stderr);
        assert!(told.contains(said), "{args:?}: {told}");
    }
}

/// A restore with no member online installs no daemon, so it says nothing
/// here keeps trying and names `datum sync`, and that the sandbox keeps
/// nothing (da-a2lxa); its last line, and its own exit code, say nothing
/// synced, never read as done (da_48bxi54r).
#[test]
fn a_restore_with_no_member_online_says_it_has_not_synced() {
    let a = alone();
    let code = code(&a, &["--level", "full", "--label", "claude"]);
    let mut agent = Copy::new();
    agent.env = vec![
        ("DATUM_SYNC_DIAL_TIMEOUT_S", "2"),
        ("DATUM_SYNC_RESTORE_WAIT_S", "3"),
    ];
    let out = agent.run(&["sync", "restore", &code]);
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(13), "{said}");
    assert!(
        !said.contains("daemon keeps trying")
            && said.contains("Nothing here keeps trying: run `datum sync` again")
            && said.contains("This sandbox keeps nothing"),
        "{said}"
    );
    assert_eq!(
        said.lines().last(),
        Some(
            "Not synced yet: the code is accepted, but no device of the chain answered. \
             Keep a device of the chain online (the one that made the code, or any member), \
             or connect a sync vault, and run `datum sync`."
        )
    );
}

/// A restore keeps trying the inviter (da_48bxi54r): one online 15 s after
/// it starts, a tab still reaching its relay, is reached, and the restore
/// ends synced with its entries; 5 s it gave up and read as done.
#[test]
fn a_restore_waits_for_an_inviter_coming_online() {
    let a = alone();
    let code = code(&a, &["--level", "full", "--label", "claude"]);
    let mut agent = Copy::new();
    agent.env = vec![("DATUM_SYNC_RESTORE_WAIT_S", "60")];
    let restoring = agent
        .cmd(&["sync", "restore", &code])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_secs(15));
    let _runs = a.serve(&["sync", "run"]);
    let out = restoring.wait_with_output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!said.contains("Not synced yet"), "{said}");
    assert_eq!(count(&agent, "coffee"), "3");
}

/// A write code's restore kept pending, no member online, holds its writes
/// to the code's fields, in the words the chain's record says after the
/// first sync (da-8jd6s): before, the copy had no record of itself, so no
/// bounds, and it imported a row every member then refused.
#[test]
fn a_pending_write_restore_writes_only_the_codes_fields() {
    let a = alone();
    let code = code(
        &a,
        &[
            "--level", "write", "--fields", "coffee", "--label", "narrow",
        ],
    );
    let mut w = Copy::new();
    w.env = vec![("DATUM_SYNC_DIAL_TIMEOUT_S", "2")];
    let out = w.fails(&["sync", "restore", &code], "");
    assert!(out.contains("This sandbox keeps nothing"), "{out}");

    let said = "this copy is a writer of «coffee» in the sync chain, and this is «tea»";
    let coffee = r#"{"field": "coffee", "at": "2026-11-10T09:00:00Z", "dur": "MOMENT"}"#;
    let tea = r#"{"field": "tea", "at": "2026-11-10T09:30:00Z", "dur": "MOMENT"}"#;
    let out = w.fails(&["import", "-"], &format!("{coffee}\n{tea}\n"));
    assert!(out.contains(&format!("error: line 2: {said}")), "{out}");
    let out = w.fails(&["occur", "tea"], "");
    assert!(out.contains(said), "{out}");
    assert_eq!(
        (count(&w, "coffee"), count(&w, "tea")),
        ("0".into(), "0".into())
    );
    w.ok(&["occur", "coffee"]);
    assert_eq!(count(&w, "coffee"), "1");
}

/// A reader's restore kept pending writes nothing, as the reader's record
/// refuses once it is synced (da-8jd6s).
#[test]
fn a_pending_read_restore_writes_nothing() {
    let a = alone();
    let code = code(&a, &["--level", "full", "--label", "claude"]);
    let mut r = Copy::new();
    r.env = vec![("DATUM_SYNC_DIAL_TIMEOUT_S", "2")];
    r.fails(&["sync", "restore", &code], "");
    let out = r.fails(&["occur", "tea"], "");
    assert!(out.contains("reader"), "{out}");
    assert_eq!(count(&r, "tea"), "0");
}

/// A full code restores everything into a fresh home, as a reader; a
/// second fresh home from the same code is the same device, one row of the
/// grid, and a second session, the first not retired (§4.2); and the code
/// in the env does the same.
#[test]
fn a_full_code_restores_every_entry_and_a_second_restore_is_a_second_session() {
    let a = alone();
    let code = code(&a, &["--level", "full", "--label", "claude"]);
    let _runs = a.serve(&["sync", "run"]);

    let first = Copy::new();
    let out = first.ok(&["sync", "restore", &code]);
    assert!(out.trim_end().ends_with("lost with this sandbox"), "{out}");
    assert_eq!(count(&first, "coffee"), "3");
    let refused = first.fails(&["occur", "tea"], "");
    assert!(refused.contains("reader"), "{refused}");

    let mut second = Copy::new();
    second
        .env
        .push(("DATUM_AGENT_CODE", Box::leak(code.into_boxed_str())));
    second.ok(&["sync", "restore"]);
    assert_eq!(count(&second, "coffee"), "3");
    let rows = grid(&a);
    let agents: Vec<&serde_json::Value> = rows["devices"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["agent"] == true)
        .collect();
    assert_eq!(agents.len(), 1, "{rows}");
    let cell = agents[0]["cells"]
        .as_object()
        .unwrap()
        .values()
        .next()
        .unwrap();
    assert_eq!(
        (&cell["state"], &cell["endpoint"]),
        (&"reader".into(), &second.id().into())
    );
    let list: serde_json::Value =
        serde_json::from_str(&a.ok(&["sync", "chain", "list", "--json"])).unwrap();
    let revoked = |id: &str| {
        let m = list["members"].as_array().unwrap().iter();
        m.into_iter().find(|m| m["endpoint"] == id).unwrap()["revoked"].is_null()
    };
    assert!(revoked(&first.id()) && revoked(&second.id()), "{list}");
    let listed = a.ok(&["sync", "chain", "list"]);
    assert!(
        listed.contains("claude  agent ") && listed.contains("2 session(s)"),
        "{listed}"
    );
}

/// A light code holds a day of entries and the state at its start, every
/// spec and alias; a write code holds none and writes its own fields alone,
/// which `datum sync` brings to the member.
#[test]
fn a_light_code_holds_a_day_and_a_write_code_writes_its_fields() {
    let a = alone();
    a.ok(&["alias", "set", "cup", "occur coffee"]);
    let light = code(&a, &["--level", "light"]);
    let write = code(
        &a,
        &["--level", "write", "--fields", "tea", "--label", "bot"],
    );
    let _runs = a.serve(&["sync", "run"]);

    let l = Copy::new();
    l.ok(&["sync", "restore", &light]);
    assert_eq!(count(&l, "coffee"), "2", "two days old, the second is out");
    assert_eq!(count(&l, "alias"), "1");
    assert!(l.fails(&["occur", "tea"], "").contains("reader"));

    let w = Copy::new();
    w.ok(&["sync", "restore", &write]);
    assert_eq!(count(&w, "coffee"), "0");
    let refused = w.fails(&["occur", "coffee"], "");
    assert!(refused.contains("tea"), "{refused}");
    w.ok(&["occur", "tea"]);
    w.ok(&["sync"]);
    assert_eq!(count(&a, "tea"), "1");
}

/// A code is its device's secret, so with no `--expires` it lapses 30 days
/// on, said as a date beside it; `--expires never` makes one that does not,
/// and says so (da-4cw3v).
#[test]
fn a_code_expires_in_30_days_unless_never_is_asked() {
    let a = alone();
    let made = |args: &[&str]| {
        let argv = [&["sync", "chain", "agent", "--level", "full"], args].concat();
        let out: serde_json::Value =
            serde_json::from_str(&a.ok(&[&argv[..], &["--json"]].concat())).unwrap();
        (a.ok(&argv), out["expires"].clone())
    };
    let (said, expires) = made(&[]);
    let expires = expires.as_str();
    assert!(
        expires.is_some(),
        "a code made with no --expires expires: {said}"
    );
    let expires = parse_rfc3339(expires.unwrap()).unwrap();
    let days = (expires - now_timestamp()).as_hours() as f64 / 24.0;
    assert!((29.9..=30.0).contains(&days), "{days}");
    let on = datum_parse::time::Zone::host()
        .local_naive(expires)
        .strftime("%Y-%m-%d")
        .to_string();
    assert!(
        said.contains("Anyone with this code is this agent until it expires or you remove it")
            && said.contains(&format!("It expires {on}")),
        "{said}"
    );
    let (said, expires) = made(&["--expires", "never"]);
    assert!(expires.is_null(), "{expires}");
    assert!(said.contains("it never expires"), "{said}");
}

/// A code expelled or past its expiry restores nothing, saying why.
#[test]
fn a_revoked_or_expired_code_restores_nothing() {
    let a = alone();
    let blank = a.fails(
        &["sync", "chain", "agent", "--level", "full", "--label", " "],
        "",
    );
    assert!(blank.contains("cannot be blank"), "{blank}");
    let expiring = code(&a, &["--level", "full", "--expires", "1s"]);
    let revoked = code(&a, &["--level", "full", "--label", "gone"]);
    let _runs = a.serve(&["sync", "run"]);
    let copy = Copy::new();
    copy.ok(&["sync", "restore", &revoked]);
    a.ok(&["sync", "chain", "expel", &copy.id()]);

    std::thread::sleep(Duration::from_millis(1100));
    let new = "its person makes a new one in datum.day's Sync, Integrate with AI";
    for (code, why) in [
        (&expiring, "this agent's code expired"),
        (&revoked, "standing admission was revoked"),
    ] {
        let fresh = Copy::new();
        let said = one_line(&fresh.fails(&["sync", "restore", code], ""), why);
        assert!(said.ends_with(new), "{said}");
        let chain = fresh.run(&["sync", "chain", "list", "--json"]);
        let chain: serde_json::Value = serde_json::from_slice(&chain.stdout).unwrap();
        assert!(chain["chain"].is_null(), "{chain}");
    }

    // A database in another chain is refused before this install takes the
    // agent's device key, which stays the one it had.
    let other = Copy::new();
    let (inviting, _) = other.invite(&[]);
    drop(inviting);
    let key = || std::fs::read_to_string(other.tmp.path().join("home/device_key")).ok();
    let before = key();
    let said = other.fails(&["sync", "restore", &code(&a, &["--level", "full"])], "");
    one_line(&said, "in another sync chain");
    assert_eq!(key(), before);
}

/// A writing agent is a writer in every chain (da-10145): `full --write`
/// is made in an open chain as in a locked one, and its copy changes only
/// the entries it created, refusing the person's; `--any-entry` grants it
/// the person's too, which it changes and syncs. `chain list` and `grid`
/// say which.
#[test]
fn a_writing_agent_changes_only_its_own_entries_unless_granted_any() {
    for locked in [false, true] {
        let a = alone();
        let key = a.tmp.path().join("admin.key");
        std::fs::write(&key, "11".repeat(32)).unwrap();
        let key = key.to_str().unwrap();
        let signs: &[&str] = match locked {
            true => {
                a.ok(&["sync", "admin", "add", key]);
                &["--admin-key", key]
            }
            false => &[],
        };
        let own = code(
            &a,
            &[&["--level", "full", "--write", "--label", "own"], signs].concat(),
        );
        let any = [
            &[
                "--level",
                "full",
                "--write",
                "--any-entry",
                "--label",
                "any",
            ],
            signs,
        ];
        let any = code(&a, &any.concat());
        let _runs = a.serve(&["sync", "run"]);

        let o = Copy::new();
        o.ok(&["sync", "restore", &own]);
        let refused = o.fails(&["delete", "coffee"], "");
        assert!(
            refused.contains("it changes only the entries it created"),
            "locked: {locked}: {refused}"
        );
        o.ok(&["occur", "tea"]);
        o.ok(&["update", "tea", "x=1"]);
        o.ok(&["sync"]);
        assert_eq!(count(&a, "tea"), "1");

        let n = Copy::new();
        n.ok(&["sync", "restore", &any]);
        n.ok(&["delete", "coffee"]);
        n.ok(&["sync"]);
        let live = "SELECT COUNT(*) FROM entries WHERE field = 'coffee' AND deleted_at IS NULL";
        assert_eq!(a.query(live), "2", "locked: {locked}");

        let list: serde_json::Value =
            serde_json::from_str(&a.ok(&["sync", "chain", "list", "--json"])).unwrap();
        let scope = |id: String| {
            let m = list["members"].as_array().unwrap().iter();
            m.into_iter().find(|m| m["endpoint"] == id).unwrap()["scope"].clone()
        };
        assert_eq!([scope(o.id()), scope(n.id())], ["own", "any"], "{list}");
        let rows = grid(&a);
        let rows_of = rows["devices"].as_array().unwrap().iter();
        let mut scopes: Vec<_> = rows_of.filter_map(|r| r["scope"].as_str()).collect();
        scopes.sort();
        assert_eq!(scopes, ["any", "own"], "{rows}");
        assert!(a.ok(&["sync", "grid"]).contains("(agent, own entries)"));
    }
}

/// The member's notices of a device joining, in `sync status` and `datum sync check`.
fn joined(a: &Copy) -> [usize; 2] {
    [a.ok(&["sync", "status"]), a.ok(&["sync", "check"])]
        .map(|out| out.matches("⚠ another device joined: ").count())
}

/// The member's notices of an agent's code in use in two places (da-wtdw8).
fn two_places(a: &Copy, label: &str) -> [usize; 2] {
    let said = format!("⚠ agent {label}'s code is in use in two places: ");
    [a.ok(&["sync", "status"]), a.ok(&["sync", "check"])].map(|out| out.matches(&said).count())
}

/// Two restores from one code are one device, told once on the member;
/// another code's restore is another device, told too (da-w27bp). Neither
/// is a code in use in two places (da-wtdw8).
#[test]
fn a_code_restored_again_tells_the_member_of_no_new_device() {
    let a = alone();
    let claude = code(&a, &["--level", "full", "--label", "claude"]);
    let bot = code(&a, &["--level", "full", "--label", "bot"]);
    let _runs = a.serve(&["sync", "run"]);

    Copy::new().ok(&["sync", "restore", &claude]);
    assert_eq!(joined(&a), [1, 1]);
    Copy::new().ok(&["sync", "restore", &claude]);
    assert_eq!(joined(&a), [1, 1], "the same device, again");
    Copy::new().ok(&["sync", "restore", &bot]);
    assert_eq!(joined(&a), [2, 2], "another device");
    assert_eq!(two_places(&a, "claude"), [0, 0]);
}

/// One home a session, restoring at each one's start: a session a minute
/// after the last, which logged and synced, tells the member nothing
/// (vremya, on #2069: «a leak alarm that fires when nothing leaked is how
/// a real one gets ignored»).
#[test]
fn back_to_back_sessions_restoring_one_code_tell_of_no_two_places() {
    let a = alone();
    let bot = code(
        &a,
        &["--level", "write", "--fields", "tea", "--label", "bot"],
    );
    let _runs = a.serve(&["sync", "run"]);
    for _ in 0..2 {
        let session = Copy::new();
        session.ok(&["sync", "restore", &bot]);
        session.ok(&["occur", "tea"]);
        session.ok(&["sync"]);
    }
    assert_eq!(count(&a, "tea"), "2");
    assert_eq!(two_places(&a, "bot"), [0, 0]);
}

/// Two homes restoring from one code are two sessions (§4.2): the first,
/// logging after the second's restore, still writes, and the member is told
/// of no code in use twice.
#[test]
fn a_first_session_logging_after_a_second_restore_still_writes() {
    let a = alone();
    let bot = code(
        &a,
        &["--level", "write", "--fields", "tea", "--label", "bot"],
    );
    let _runs = a.serve(&["sync", "run"]);
    let first = Copy::new();
    first.ok(&["sync", "restore", &bot]);
    Copy::new().ok(&["sync", "restore", &bot]);
    first.ok(&["occur", "tea"]);
    first.ok(&["sync"]);
    assert_eq!(count(&a, "tea"), "1");
    assert_eq!(two_places(&a, "bot"), [0, 0]);
}

/// A code's session past its expiry syncs until a member sees it (§4.2):
/// a bare `datum sync` on a member ends it, with no vault, and the session's
/// next op is refused there.
#[test]
fn a_members_sync_ends_an_expired_codes_sessions() {
    let a = alone();
    let bot = code(
        &a,
        &[
            "--level",
            "write",
            "--fields",
            "tea",
            "--label",
            "bot",
            "--expires",
            "3s",
        ],
    );
    let session = Copy::new();
    {
        let _runs = a.serve(&["sync", "run"]);
        session.ok(&["sync", "restore", &bot]);
        session.ok(&["occur", "tea", "-y", "-t", "9:00"]);
        session.ok(&["sync"]);
    }
    std::thread::sleep(Duration::from_millis(3100));
    a.run(&["sync"]);
    let revokes =
        "SELECT COUNT(*) FROM ops WHERE json_extract(body, '$.effect.type') = 'revoke_standing'";
    assert_eq!(a.query(revokes), "1");
    let _runs = a.serve(&["sync", "run"]);
    session.ok(&["occur", "tea", "-y", "-t", "10:00"]);
    session.run(&["sync"]);
    assert_eq!(
        count(&a, "tea"),
        "1",
        "what it wrote before stands, nothing after"
    );
}

/// An agent is never an admin (da-ebxg5; vividn, 2026-11-13): a `full
/// --write --any-entry` agent made in a locked chain stays a member once the chain is
/// unlocked, and its copy refuses the `add_admin` it would write there, so
/// neither copy is locked (`standing.rs` tests the fold refusing one it
/// receives); nor
/// is a `full` agent promoted to a member of the open chain.
#[test]
fn an_agent_locks_no_unlocked_chain_and_is_promoted_to_no_member() {
    let a = alone();
    let key = a.tmp.path().join("admin.key");
    std::fs::write(&key, "11".repeat(32)).unwrap();
    let key = key.to_str().unwrap();
    a.ok(&["sync", "admin", "add", key]);
    let claude = code(
        &a,
        &[
            "--level",
            "full",
            "--write",
            "--any-entry",
            "--label",
            "claude",
            "--admin-key",
            key,
        ],
    );
    let bot = code(
        &a,
        &["--level", "full", "--label", "bot", "--admin-key", key],
    );
    let _runs = a.serve(&["sync", "run"]);
    let agent = Copy::new();
    agent.ok(&["sync", "restore", &claude]);
    Copy::new().ok(&["sync", "restore", &bot]);
    a.ok(&[
        "sync",
        "admin",
        "remove",
        "admin.key",
        "--allow-unlock",
        "--admin-key",
        key,
    ]);

    agent.ok(&["sync"]);
    let mine = agent.tmp.path().join("mine.key");
    std::fs::write(&mine, "22".repeat(32)).unwrap();
    let said = agent.fails(&["sync", "admin", "add", mine.to_str().unwrap()], "");
    assert!(said.contains("an agent is never an admin"), "{said}");
    agent.run(&["sync"]);
    let admins = |c: &Copy| c.ok(&["sync", "admin", "list", "--json"]);
    for copy in [&a, &agent] {
        let admins: serde_json::Value = serde_json::from_str(&admins(copy)).unwrap();
        assert_eq!(admins["admins"], serde_json::json!([]), "{admins}");
    }

    let said = a.fails(&["sync", "chain", "role", "bot", "member"], "");
    assert!(said.contains("an agent is at most a writer"), "{said}");
    let list = a.ok(&["sync", "chain", "list", "--json"]);
    let list: serde_json::Value = serde_json::from_str(&list).unwrap();
    let bot = list["members"].as_array().unwrap().iter();
    let bot: Vec<_> = bot
        .filter(|m| m["label"] == "bot")
        .map(|m| &m["role"])
        .collect();
    assert_eq!(bot, [&serde_json::json!("reader")], "{list}");
}

/// The refusal a failed command printed: its error line, the last it
/// printed, asserted one line with no cause under it (da-esct2), and that
/// it says `why`. A backtrace under it, where the run sets `RUST_BACKTRACE`
/// as CI does, is no part of what a person reads.
fn one_line(said: &str, why: &str) -> String {
    let said = said.split("\n\nStack backtrace:").next().unwrap();
    let at = said
        .rfind("rror: ")
        .unwrap_or_else(|| panic!("no error in {said}"));
    let line = said[at..].trim_end();
    assert!(!line.contains('\n') && line.contains(why), "{said}");
    line.to_string()
}

/// A code cut short, as a paste can leave it, or something that is no
/// agent's code, is refused in one line saying which (da-esct2): a cut code
/// said «not an agent's code» and the decoder's causes under it.
#[test]
fn a_cut_code_or_no_code_is_refused_in_one_line_saying_which() {
    let a = alone();
    let full = code(&a, &["--level", "full"]);
    let copy = Copy::new();
    let cut = "this agent's code is cut short or altered: paste it whole";
    for (code, why) in [
        (&full[..full.len() - 7], cut),
        (&format!("{}{}", &full[..40], &full[60..]), cut),
        ("datum-agent:", cut),
        ("hello", "not an agent's code (one starts datum-agent:)"),
        ("https://datum.day/sync/join#ABCD", "not an agent's code"),
    ] {
        one_line(&copy.fails(&["sync", "restore", code], ""), why);
    }
}

/// A code a chat, a form or a terminal wrapped, a line break or a space
/// inside it, `datum-agent:` too, restores as the whole code does
/// (da-uss21): its alphabet holds no whitespace, so none is content.
#[test]
fn a_code_with_whitespace_inside_restores_as_the_whole_code_does() {
    let a = alone();
    let full = code(&a, &["--level", "full"]);
    let _runs = a.serve(&["sync", "run"]);
    let inside = |at: usize, ws: &str| format!("{}{ws}{}", &full[..at], &full[at..]);
    for wrapped in [inside(76, "\n"), inside(200, " "), inside(6, "\r\n")] {
        let copy = Copy::new();
        copy.ok(&["sync", "restore", &wrapped]);
        assert_eq!(count(&copy, "coffee"), "3", "{wrapped:?}");
    }
}

/// Each write a writer's or a reader's code refuses says why and what would
/// let it, in one line (da-esct2).
#[test]
fn a_refused_write_says_why_and_its_fix_in_one_line() {
    let a = alone();
    let full = code(&a, &["--level", "full"]);
    let write = code(&a, &["--level", "full", "--write"]);
    let tea = code(&a, &["--level", "write", "--fields", "tea"]);
    let _runs = a.serve(&["sync", "run"]);

    let r = Copy::new();
    r.ok(&["sync", "restore", &full]);
    let reader = "it receives, and can't write; writing takes a writer's code or invite";
    one_line(&r.fails(&["occur", "tea"], ""), reader);

    let w = Copy::new();
    w.ok(&["sync", "restore", &write]);
    let own =
        "it changes only the entries it created; another's takes a code made with --any-entry";
    one_line(&w.fails(&["delete", "coffee"], ""), own);
    one_line(&w.fails(&["update", "coffee", "x=1"], ""), own);
    let alias = "no alias or other entry about the database; a member writes it";
    one_line(
        &w.fails(&["alias", "set", "mug", "occur coffee"], ""),
        alias,
    );

    let t = Copy::new();
    t.ok(&["sync", "restore", &tea]);
    let field = "this copy is a writer of «tea» in the sync chain, and this is «coffee»; a code \
                 whose --fields name it writes it";
    one_line(&t.fails(&["occur", "coffee"], ""), field);
    one_line(
        &t.fails(&["setup", "coffee", "--kind", "moment"], ""),
        field,
    );
}

/// An agent's copy a member removed is told so as it syncs, not to sync the
/// member with an inviter (da-esct2): no such sync admits it. A later restore
/// of its code retires no copy (§4.2).
#[test]
fn a_removed_agent_is_told_so_as_it_syncs() {
    let a = alone();
    let gone = code(
        &a,
        &["--level", "write", "--fields", "tea", "--label", "gone"],
    );
    let bot = code(
        &a,
        &["--level", "write", "--fields", "tea", "--label", "bot"],
    );
    let _runs = a.serve(&["sync", "run"]);
    let g = Copy::new();
    g.ok(&["sync", "restore", &gone]);
    a.ok(&["sync", "chain", "expel", "gone"]);
    let first = Copy::new();
    first.ok(&["sync", "restore", &bot]);
    Copy::new().ok(&["sync", "restore", &bot]);
    assert!(
        first.ok(&["sync"]).contains("verify ok"),
        "a session retires none"
    );

    let out = g.run(&["sync"]);
    let said = String::from_utf8_lossy(&out.stdout);
    let line = said
        .lines()
        .find(|l| l.contains("refused: "))
        .unwrap_or_else(|| panic!("{said}"));
    assert!(
        line.contains("gone was removed from it (") && !line.contains("the copy that invited it"),
        "{said}"
    );
}

/// A restore into a copy below a member's sync floor names the datum that
/// member runs (da-esct2).
#[test]
fn a_restore_below_a_sync_floor_names_the_datum_the_member_runs() {
    let mut a = alone();
    let full = code(&a, &["--level", "full"]);
    a.env.extend(super::schema::OVER);
    a.env.push(("DATUM_SYNC_TEST_BUILD", "3.99.9999 (abc1234)"));
    let _runs = a.serve(&["sync", "run"]);
    let out = Copy::new().run(&["sync", "restore", &full]);
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let line = said
        .lines()
        .find(|l| l.starts_with("update datum to sync with "));
    let line = line.unwrap_or_else(|| panic!("{said}"));
    assert!(line.contains("runs datum 3.99.9999)"), "{said}");
    // Restoring again changes nothing until datum updates (da-bt162).
    assert!(!out.status.success(), "{said}");
    assert!(!said.contains("restore the code again"), "{said}");
}

/// A copy in no chain starts one for its code, saying so in a line, as
/// datum.day does (da_lopbl2e3): `chain invite`, the only way in before,
/// serves until redeemed.
#[test]
fn a_code_on_a_copy_in_no_chain_starts_its_chain() {
    let a = Copy::new();
    a.ok(&["occur", "coffee"]);
    let out = a.run(&["sync", "chain", "agent", "--level", "full", "--write"]);
    let (said, told) = (
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(out.status.success(), "{told}");
    assert!(
        said.lines().any(|l| l.starts_with("datum-agent:")),
        "{said}"
    );
    assert!(told.contains("started sync chain"), "{told}");
    let chain: serde_json::Value =
        serde_json::from_str(&a.ok(&["sync", "chain", "list", "--json"])).unwrap();
    assert!(!chain["chain"].is_null(), "{chain}");
}
