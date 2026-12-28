//! `--show json` (da-yc9w): the action echo as data.
//!
//! Driven through the real binary because the mode is defined by what lands
//! on *stdout*, and because the web passes `FORCE_COLOR=1` (there is no tty)
//! — so every case here runs with colour ON, which is the condition under
//! which an un-stripped escape would leak into the JSON.

use std::path::PathBuf;
use std::process::Output;

use datum_cli::output::strip_ansi;
use serde_json::Value;
use tempfile::TempDir;

struct Env {
    _tmp: TempDir,
    home: PathBuf,
    config_home: PathBuf,
    db: PathBuf,
}

impl Env {
    fn new() -> Self {
        let tmp = tempfile::tempdir().expect("create tmpdir");
        let home = tmp.path().join("home");
        let config_home = tmp.path().join("config");
        let db = tmp.path().join("show_json.db");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&config_home).unwrap();
        Self {
            _tmp: tmp,
            home,
            config_home,
            db,
        }
    }

    /// `datum <args...>`, with colour on (what the web passes).
    fn output(&self, args: &[&str]) -> Output {
        crate::common::datum()
            .env("DATUM_DB", &self.db)
            .env("DATUM_HOME", &self.home)
            .env("DATUM_CONFIG_HOME", &self.config_home)
            .env("FORCE_COLOR", "1")
            .env_remove("NO_COLOR")
            .args(args)
            .output()
            .expect("spawn datum")
    }

    /// stdout of `datum <args...>`.
    fn run(&self, args: &[&str]) -> String {
        String::from_utf8(self.output(args).stdout).expect("utf-8 stdout")
    }

    /// The `docs` array of the one JSON document `args` printed.
    fn docs(&self, args: &[&str]) -> Vec<Value> {
        parse_docs(&self.run(args))
    }
}

/// The `docs` array of the one JSON document in `stdout`.
fn parse_docs(stdout: &str) -> Vec<Value> {
    assert!(
        !stdout.contains('\u{1b}'),
        "`--show json` must carry text, not escapes: {stdout:?}"
    );
    assert_eq!(
        stdout.lines().count(),
        1,
        "one JSON document on stdout and nothing else, got: {stdout:?}"
    );
    let doc: Value = serde_json::from_str(stdout.trim_end())
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {stdout:?}"));
    doc["docs"].as_array().cloned().expect("docs array")
}

/// The bare shape: one doc per entry the echo printed, the three
/// addressable pieces, no data. A field's FIRST log prints ONE — the
/// declaration rides in the entry's own `following_state` (da-gvcen).
#[test]
fn occur_emits_one_doc_with_the_addressable_pieces() {
    let env = Env::new();
    let docs = env.docs(&["occur", "coffee", "--show", "json"]);
    assert_eq!(docs.len(), 1, "one entry, one doc");
    let d = &docs[0];

    assert_eq!(d["action"], "MOMENT");
    assert_eq!(d["created"], true);
    let hid = d["hid"].as_str().unwrap();
    let id = d["id"].as_str().unwrap();
    assert_eq!(hid.len(), 5, "the displayed hid, not the stored 12: {hid}");
    assert!(
        id.starts_with("coffee:"),
        "the full slug, not the hid: {id}"
    );
    assert_eq!(
        d["header"].as_str().unwrap(),
        format!("MOMENT {hid} {id}"),
        "the header is exactly its three pieces"
    );
    assert!(d["info"].as_str().unwrap().contains("coffee"));
    assert_eq!(d["data"].as_array().unwrap().len(), 0, "no data was given");
    assert_eq!(d["data_inline"], "");
}

/// Each doc names the shape of what its entry STORES, in six characters
/// (da-hxjrk): read off the row, so two commands that store one shape say
/// one word, and `start` on a field already on is still an ON/OFF. Geometry
/// first (da-cswh8): a point is a MOMENT with a state or none, and anything
/// with a duration a PERIOD, a hole's false block included.
///
/// And that word heads the echo (da-p01v9): the terminal's header and
/// `action` alike, a note's REMARK, so datum.day labels the frame with
/// `action` and chooses nothing.
#[test]
fn each_doc_names_the_shape_its_entry_stores() {
    let env = Env::new();
    let terminal = Env::new();
    let cases: &[(&[&str], &str)] = &[
        (&["moment", "coffee"], "MOMENT"),
        (&["occur", "coffee", "cups=2"], "MOMENT"),
        (&["occur", "blink", "dur=0"], "MOMENT"),
        (&["occur", "nap", "dur=30m"], "PERIOD"),
        (&["start", "work"], "ON/OFF"),
        (&["start", "work"], "ON/OFF"),
        (&["end", "work"], "ON/OFF"),
        (&["start", "posture", "4"], "PERIOD"),
        (&["end", "posture", "5"], "PERIOD"),
        (&["switch", "mood", "happy"], "CHANGE"),
        (&["change", "mood", "sad"], "CHANGE"),
        (&["switch", "mood", "sad", "20m"], "PERIOD"),
        (&["switch", "mood", "calm", "dur=0"], "MOMENT"),
        (&["switch", "mood", "calm", "dur=MOMENT"], "MOMENT"),
        (&["add", "book", "dune", "title=x"], "RECORD"),
        (&["note", "jot", "hi"], "RECORD"),
        (&["remark", "jot", "ho"], "RECORD"),
        (&["record", "book", "emma"], "RECORD"),
    ];
    for (args, shape) in cases {
        let docs = env.docs(&[args, &["--show", "json"][..]].concat());
        assert_eq!(docs.len(), 1, "{args:?}: one entry, one doc");
        assert_eq!(docs[0]["shape"], *shape, "{args:?}");
        let word = if ["note", "remark"].contains(&args[0]) {
            "REMARK"
        } else {
            shape
        };
        assert_eq!(docs[0]["action"], word, "{args:?}");
        assert_eq!(docs[0]["created"], true, "{args:?}");
        let printed = strip_ansi(&terminal.run(args));
        assert_eq!(printed.split(' ').next(), Some(word), "{args:?}: {printed}");
    }
    let update = env.docs(&["update", "_LAST", "x=1", "--show", "json"]);
    assert_eq!(
        update[0]["action"], "UPDATE",
        "any other action keeps its word"
    );
    assert!(update[0].get("created").is_none(), "an update made nothing");
}

/// A side of a line of several is headed as it is alone, and a row two sides
/// merged into is a REMARK only if both are (da-hfgst).
#[test]
fn a_remark_side_of_several_is_headed_remark() {
    let cases: [(&str, &[&str]); 4] = [
        ("remark jot hi , moment coffee", &["REMARK", "MOMENT"]),
        (
            "remark n state=a -y -t 10 , remark n state=b -y -t 10",
            &["REMARK"],
        ),
        ("remark n state=a -y -t 10 , change n b", &["CHANGE"]),
        (
            "change n a -y -t 10 , remark n state=b -y -t 10",
            &["CHANGE"],
        ),
    ];
    for (line, heads) in cases {
        let args: Vec<_> = line.split(' ').collect();
        let printed = strip_ansi(&Env::new().run(&args));
        let words: Vec<_> = printed
            .lines()
            .filter_map(|l| l.split(' ').next())
            .filter(|w| ["REMARK", "MOMENT", "CHANGE"].contains(w))
            .collect();
        assert_eq!(words, heads, "{line}: {printed}");
    }
}

/// `moment` is the command and `occur` its alias (da-cswh8, vividn, 2026-10-31:
/// «we can still use occur as an alias for moment»): a line, an alias's body and
/// a trailing word each write the same entry and print the same, only the raw
/// line differing.
#[test]
fn moment_and_occur_write_the_same_entry() {
    let written = |line: &[&str], setup: &[&[&str]]| {
        let env = Env::new();
        for args in setup {
            assert!(env.output(args).status.success(), "{args:?}");
        }
        let at = ["-t", "2026-03-16T09:15:00Z", "--show", "json"];
        let out = env.output(&[line, &at[..]].concat());
        assert!(out.status.success(), "{line:?}: {out:?}");
        let printed = String::from_utf8(out.stdout).unwrap();
        let hid = parse_docs(&printed)[0]["hid"].as_str().unwrap().to_string();
        let doc = parse_docs(&printed.replace(&hid, "hid")).remove(0);
        let row: [Option<String>; 9] = rusqlite::Connection::open(&env.db)
            .unwrap()
            .query_row(
                "SELECT slug, content_hash, state, dur, following_state, verb, data, at,
                        raw_input FROM entries WHERE hid LIKE ?1 || '%'",
                [&hid],
                |r| {
                    Ok(std::array::from_fn(|i| {
                        r.get::<_, Option<String>>(i).unwrap()
                    }))
                },
            )
            .unwrap();
        let (row, raw) = (row[..8].to_vec(), row[8].clone().unwrap());
        (doc, row, raw)
    };

    let moment = written(&["moment", "coffee", "cups=2"], &[]);
    let occur = written(&["occur", "coffee", "cups=2"], &[]);
    assert_eq!(moment.0, occur.0, "the same echo");
    assert_eq!(moment.0["shape"], "MOMENT");
    assert_eq!(moment.1, occur.1, "the same row");
    assert!(moment.2.starts_with("moment coffee"), "{}", moment.2);
    assert!(occur.2.starts_with("occur coffee"), "{}", occur.2);

    for (name, body) in [("m", "moment coffee"), ("o", "occur coffee")] {
        let via = written(&[name], &[&["alias", "set", name, body]]);
        assert_eq!(via.0["shape"], "MOMENT", "{body}");
        assert_eq!(via.0["field"], "coffee", "{body}");
    }
    let alias: &[&[&str]] = &[&["alias", "set", "bed", "start sleep"]];
    let moment = written(&["bed", "moment"], alias);
    let occur = written(&["bed", "occur"], alias);
    assert_eq!(moment.0, occur.0, "a trailing word: the same echo");
    assert_eq!(moment.1, occur.1, "a trailing word: the same row");
    assert_eq!(moment.0["shape"], "MOMENT");
}

/// One string per key, and an inline join the caller never has to compose.
/// Asserting on the joined string is what a per-key-only assertion misses:
/// a join bug would still pass the array check.
#[test]
fn data_is_one_string_per_key_and_the_inline_join_holds_them_all() {
    let env = Env::new();
    let docs = env.docs(&[
        "occur",
        "coffee",
        "beans=ethiopian",
        "cups=2",
        "grind=fine",
        "--show",
        "json",
    ]);
    let d = &docs[0];
    let items: Vec<&str> = d["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(items.len(), 3, "one string per key, got {items:?}");
    assert!(items.contains(&"beans: \"ethiopian\""), "{items:?}");
    assert!(items.contains(&"cups: 2"), "{items:?}");
    assert!(items.contains(&"grind: \"fine\""), "{items:?}");

    let inline = d["data_inline"].as_str().unwrap();
    for key in ["beans", "cups", "grind"] {
        assert!(
            inline.contains(key),
            "inline join dropped {key}: {inline:?}"
        );
    }
    assert_eq!(inline, items.join(", "), "inline is the CLI's own join");
}

/// A command that echoes several entries emits one doc per entry, in the
/// order it printed them — this is what lets a caller draw a section each.
#[test]
fn several_entries_emit_several_docs_in_printed_order() {
    let env = Env::new();
    env.run(&["occur", "coffee", "cups=1", "--show", "none"]);
    env.run(&["occur", "coffee", "cups=2", "--show", "none"]);

    let printed = strip_ansi(&env.run(&["get", "coffee"]));
    // Two entries and no declaration row: the first log declares its
    // field in its own columns (da-gvcen).
    let printed_hids: Vec<&str> = printed
        .lines()
        .filter(|l| l.starts_with("EXISTS "))
        .map(|l| l.split_whitespace().nth(1).unwrap())
        .collect();
    assert_eq!(printed_hids.len(), 2, "two entries: {printed:?}");

    let docs = env.docs(&["get", "coffee", "--show", "json"]);
    let json_hids: Vec<&str> = docs.iter().map(|d| d["hid"].as_str().unwrap()).collect();
    assert_eq!(json_hids, printed_hids, "same docs, same order");
}

/// The anti-drift gate. The JSON is not a second formatter: its `header` and
/// `info` are byte-for-byte what `--show default` prints for the same entry,
/// ANSI stripped. If anyone adds a second path that formats an action, this
/// is the test that fails.
#[test]
fn header_and_info_are_byte_identical_to_the_default_show() {
    let env = Env::new();
    for args in [
        vec!["occur", "coffee", "beans=ethiopian", "cups=2", "grind=fine"],
        vec!["switch", "mood", "happy"],
        vec!["start", "work", "project=datum"],
    ] {
        env.run(&[args.clone(), vec!["--show", "none"]].concat());
        let field = args[1];
        let printed = strip_ansi(&env.run(&["get", field]));
        let mut printed_lines = printed.lines();
        let header = printed_lines.next().expect("header line");
        let info = printed_lines.next().unwrap_or_default();

        let docs = env.docs(&["get", field, "--show", "json"]);
        // One row per log, declaration included (da-gvcen).
        assert_eq!(docs.len(), 1, "the entry on {field}");
        assert_eq!(docs[0]["header"], header, "header drifted on {field}");
        assert_eq!(docs[0]["info"], info, "info drifted on {field}");
    }
}

/// The LAST `--show` wins, in both directions (da-qt6z). `none` used to
/// latch over anything after it; vividn asked for last-wins, so silence is
/// now as overridable as every other value.
#[test]
fn the_last_show_wins_over_none_in_both_directions() {
    let env = Env::new();
    let stdout = env.run(&["occur", "coffee", "--show", "none", "--show", "json"]);
    let doc: Value = serde_json::from_str(stdout.trim_end()).unwrap_or_else(|e| {
        panic!("--show none --show json prints the document ({e}): {stdout:?}")
    });
    assert_eq!(
        doc["docs"].as_array().map(Vec::len),
        Some(1),
        "the document, not silence: {stdout:?}"
    );
    assert_eq!(
        env.run(&["occur", "tea", "--show", "json", "--show", "none"]),
        "",
        "--show json --show none is silent"
    );
    // `--json` is exactly `--show json`, so the pair is still json.
    assert_eq!(
        env.docs(&["occur", "milk", "--show", "json", "--json"])
            .len(),
        1
    );
}

/// An unknown value is still not a `Show`. (The CLI's `resolve()` has always
/// fallen back to the default show for one — `--show json` changes nothing
/// about that; what must not happen is an unknown value quietly parsing.)
#[test]
fn an_unknown_show_value_still_errors() {
    use std::str::FromStr;
    assert!(datum_cli::output::Show::from_str("bogus").is_err());
    assert!(datum_parse::input::output_args::Show::from_str("bogus").is_err());
    assert_eq!(
        datum_cli::output::Show::from_str("json").unwrap(),
        datum_cli::output::Show::Json
    );
}

/// A batch with an id that names nothing writes nothing (da_hs79znw9), so
/// `--show json` echoes nothing and stderr says why.
#[test]
fn a_refused_batch_echoes_nothing() {
    let env = Env::new();
    let tea = env.docs(&["occur", "tea", "--show", "json"]);
    let ids = format!("{},nope9", tea[0]["hid"].as_str().unwrap());
    for args in [&["del", &ids][..], &["update", &ids, "n=1"]] {
        let out = env.output(&[args, &["--show", "json"]].concat());
        assert!(!out.status.success() && out.stdout.is_empty(), "{args:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("nope9"));
        assert!(env.run(&["tail"]).contains("tea"), "{args:?}");
    }
}

/// An update of several entries echoes each one's change (da-27x6p): every
/// changed part before and after under `diff`, the info line and the
/// data view drawn as the change, the unchanged parts as they are.
#[test]
fn an_update_of_several_entries_carries_each_ones_before_and_after() {
    let env = Env::new();
    let a = env.docs(&[
        "occur",
        "tea",
        "-y",
        "-t",
        "9:00",
        "size=large",
        "shop=corner",
        "--show",
        "json",
    ]);
    let b = env.docs(&[
        "occur",
        "tea",
        "-y",
        "-t",
        "9:30",
        "size=small",
        "--show",
        "json",
    ]);
    let (a, b) = (a[0]["hid"].as_str().unwrap(), b[0]["hid"].as_str().unwrap());

    let docs = env.docs(&[
        "update",
        &format!("{a},{b}"),
        "size=medium",
        "--show",
        "json",
    ]);
    assert_eq!(docs.len(), 2, "{docs:?}");
    assert_eq!(docs[0]["hid"], a);
    assert_eq!(
        docs[0]["data"],
        serde_json::json!(["size: \"large\" → \"medium\"", "shop: \"corner\""])
    );
    assert_eq!(
        docs[0]["diff"],
        serde_json::json!([{"part": "data", "key": "size", "before": "\"large\"", "after": "\"medium\""}])
    );
    assert_eq!(docs[1]["hid"], b);
    assert_eq!(docs[1]["diff"][0]["before"], "\"small\"");

    let moved = env.docs(&["update", a, "at=10:00", "--show", "json"]);
    let info = moved[0]["info"].as_str().unwrap();
    assert!(info.contains(":00:00") && info.contains(" → "), "{info}");
    assert_eq!(moved[0]["diff"][0]["part"], "time");
    let segments: String = moved[0]["info_segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["text"].as_str().unwrap())
        .collect();
    assert_eq!(segments, info, "the segments are the diff line too");

    let created = env.docs(&["occur", "tea", "--show", "json"]);
    assert!(
        created[0].get("diff").is_none(),
        "only an update carries a diff"
    );
}

/// `undo` echoes UNDONE (da-3mryj): the change it took back, after the
/// undo ← before it (da-nafql), the header naming the command it undid, and `--show
/// json` carrying that command's action and time as `undid`.
#[test]
fn an_undone_update_is_the_change_taken_back() {
    let env = Env::new();
    env.run(&[
        "occur",
        "tea",
        "-y",
        "-t",
        "9:00",
        "size=large",
        "shop=corner",
    ]);
    let update = env.docs(&["update", "_LAST", "size=small", "--show", "json"]);
    let hid = update[0]["hid"].as_str().unwrap();

    let docs = env.docs(&["undo", "--show", "json"]);
    assert_eq!(docs.len(), 1, "{docs:?}");
    assert_eq!(docs[0]["action"], "REVERT");
    assert_eq!(docs[0]["action_color"], "#9a8cff");
    assert_eq!(docs[0]["hid"], hid);
    assert_eq!(
        docs[0]["data"],
        serde_json::json!(["size: \"large\" ← \"small\"", "shop: \"corner\""])
    );
    assert_eq!(docs[0]["diff"][0]["before"], "\"small\"");
    assert_eq!(docs[0]["undid"]["action"], "UPDATE");
    assert!(docs[0]["undid"]["time"].as_str().unwrap().ends_with('Z'));

    // The terminal says the same, naming the command in the header.
    env.run(&["redo"]);
    let printed = strip_ansi(&env.run(&["undo"]));
    let header = printed.lines().next().unwrap();
    assert!(
        header.starts_with(&format!("REVERT {hid} tea:")) && header.contains("(the UPDATE of "),
        "{printed}"
    );
    assert!(printed.contains("size: \"large\" ← \"small\""), "{printed}");
}

/// Each undo says what it changes, and no two read alike with no color at
/// all, as on a terminal with no strikethrough (da-nafql): an undone create
/// `−` on every line, «gone», an undone delete `+`, «back», an undone update
/// its arrows reversed with `+` on the key it brings back and `−` on the key it
/// takes away. The same strings reach `--show json`.
#[test]
fn each_undo_says_what_it_changes() {
    let env = Env::new();
    env.run(&["occur", "tea", "-y", "-t", "9:00", "size=large"]);
    env.run(&["occur", "tea", "-y", "-t", "9:30", "size=small", "cups=2"]);

    let undo = |env: &Env| {
        let printed = env.run(&["undo"]);
        env.run(&["redo"]);
        let docs = env.docs(&["undo", "--show", "json"]);
        env.run(&["redo"]);
        (printed, docs)
    };
    // The lines under an echo's header, with the time masked.
    let body = |printed: &str| {
        strip_ansi(printed)
            .lines()
            .skip(1)
            .map(|l| match l.find("09:") {
                Some(at) => {
                    let end = at + l[at..].find(' ').unwrap();
                    format!("{}TIME{}", &l[..at], &l[end..])
                }
                None => l.to_string(),
            })
            .collect::<Vec<_>>()
    };

    // Undoing a create: every line a `−`, and struck where a terminal can.
    let (printed, docs) = undo(&env);
    assert!(
        strip_ansi(&printed)
            .lines()
            .next()
            .unwrap()
            .ends_with(", gone)"),
        "{printed}"
    );
    assert_eq!(
        body(&printed),
        ["− -1d TIME  tea  ●", "  − cups: 2", "  − size: \"small\""]
    );
    assert!(printed.contains("\x1b[2;9m"), "struck: {printed:?}");
    assert_eq!(docs[0]["undid"]["action"], "CREATE");
    assert_eq!(
        docs[0]["data"],
        serde_json::json!(["− cups: 2", "− size: \"small\""])
    );
    assert!(docs[0]["info"]
        .as_str()
        .unwrap()
        .starts_with(docs[0]["info_time"].as_str().unwrap()));
    let segments: String = docs[0]["info_segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["text"].as_str().unwrap())
        .collect();
    assert_eq!(segments, docs[0]["info"].as_str().unwrap());

    // Undoing a delete: every line a `+`, and nothing struck.
    env.run(&["delete", "_LAST"]);
    let (printed, docs) = undo(&env);
    assert!(
        strip_ansi(&printed)
            .lines()
            .next()
            .unwrap()
            .ends_with(", back)"),
        "{printed}"
    );
    assert_eq!(
        body(&printed),
        ["+ -1d TIME  tea  ●", "  + cups: 2", "  + size: \"small\""]
    );
    assert!(
        !printed.contains("\x1b[2;9m"),
        "back, unstruck: {printed:?}"
    );
    assert_eq!(docs[0]["undid"]["action"], "DELETE");
    assert_eq!(
        docs[0]["data"],
        serde_json::json!(["+ cups: 2", "+ size: \"small\""])
    );

    // Undoing an update: its arrow reversed, the key it added taken away as
    // `−`, and what it left alone left alone.
    env.run(&["undo"]);
    env.run(&["update", "_LAST", "size=large", "milk=oat"]);
    let (printed, docs) = undo(&env);
    assert!(
        strip_ansi(&printed)
            .lines()
            .next()
            .unwrap()
            .contains("(the UPDATE of "),
        "{printed}"
    );
    assert_eq!(
        body(&printed),
        [
            "-1d TIME  tea  ●",
            "  size: \"small\" ← \"large\"",
            "  − milk: \"oat\"",
            "  cups: 2",
        ]
    );
    assert_eq!(docs[0]["undid"]["action"], "UPDATE");
    assert_eq!(docs[0]["data"][0], "size: \"small\" ← \"large\"");

    // And the key an update took away comes back as `+`.
    env.run(&["update", "_LAST", "--strategy", "rekey", "cups=mugs"]);
    let (printed, _) = undo(&env);
    assert_eq!(
        body(&printed)[1..3],
        ["  + cups: 2", "  − mugs: 2"],
        "{printed}"
    );
}

/// A bare undo of a comma-list command echoes each entry it took back,
/// all naming the one command; `redo` echoes each as the UPDATE it puts
/// back, in the diff form (da-3mryj).
#[test]
fn a_bare_undo_of_a_list_echoes_each_entry_and_redo_the_update() {
    let env = Env::new();
    let a = env.docs(&["occur", "tea", "-y", "-t", "9:00", "n=1", "--show", "json"]);
    let b = env.docs(&["occur", "tea", "-y", "-t", "9:30", "n=2", "--show", "json"]);
    let (a, b) = (a[0]["hid"].as_str().unwrap(), b[0]["hid"].as_str().unwrap());
    env.run(&["update", &format!("{a},{b}"), "n=5"]);

    let docs = env.docs(&["undo", "--show", "json"]);
    assert_eq!(docs.len(), 2, "{docs:?}");
    let hids: Vec<_> = docs.iter().map(|d| d["hid"].as_str().unwrap()).collect();
    assert!(hids.contains(&a) && hids.contains(&b), "{hids:?}");
    for doc in &docs {
        assert_eq!(doc["action"], "REVERT");
        assert_eq!(doc["undid"], docs[0]["undid"], "one command undone");
        assert_eq!(doc["undid"]["action"], "UPDATE");
        assert_eq!(doc["diff"][0]["before"], "5");
    }

    let redone = env.docs(&["redo", "--show", "json"]);
    assert_eq!(redone.len(), 2, "{redone:?}");
    for doc in &redone {
        assert_eq!(doc["action"], "UPDATE");
        assert!(doc.get("undid").is_none(), "{doc}");
        assert_eq!(doc["diff"][0]["after"], "5");
    }
}

/// A dry run is a DRYRUN document carrying the time and the length the entry
/// would take, what datum.day's nowview draws before it is logged
/// (da-axrdv) — a length the field's spec assigns included — and writes
/// nothing.
#[test]
fn a_dry_run_is_a_dryrun_doc_with_its_time_and_length() {
    let env = Env::new();
    env.run(&["setup", "run", "--verb", "start", "--assign", "dur=20m"]);
    let docs = env.docs(&[
        "switch",
        "mood",
        "meh",
        "-t",
        "2026-03-16T09:15:00Z",
        "dur=10m",
        "--dry-run",
        "--show",
        "json",
    ]);
    assert_eq!(docs.len(), 1, "{docs:?}");
    assert_eq!(docs[0]["action"], "DRYRUN");
    assert_eq!(docs[0]["at"], "2026-03-16T09:15:00.000Z");
    assert_eq!(docs[0]["dur_seconds"], 600);

    let assigned = env.docs(&["start", "run", "--dry-run", "--show", "json"]);
    assert_eq!(assigned[0]["dur_seconds"], 1200, "the spec's dur=20m");
    let moment = env.docs(&["moment", "coffee", "--dry-run", "--show", "json"]);
    assert_eq!(moment[0]["dur_seconds"], Value::Null);

    let tail = env.run(&["tail", "--json"]);
    let rows: Value = serde_json::from_str(&tail).unwrap();
    assert_eq!(
        rows["rows"].as_array().map(Vec::len),
        Some(0),
        "nothing written: {tail}"
    );
}

/// da_z5tzbnl4: `get`'s document says the entry's time, its length and the
/// states around it as `tail --json` does, which datum.day draws its pill from.
#[test]
fn get_says_the_time_the_length_and_the_states_around() {
    let env = Env::new();
    env.run(&["change", "activity", "work", "-t", "2026-03-16T09:00:00Z"]);
    env.run(&["change", "activity", "lunch", "-t", "2026-03-16T12:30:00Z"]);
    env.run(&["on", "run", "90m", "-t", "2026-03-16T15:30:00Z"]);
    env.run(&["record", "book", "goldmund"]);

    let rows: Value = serde_json::from_str(&env.run(&["tail", "--json"])).unwrap();
    let row = |field: &str| {
        let all = rows["rows"].as_array().unwrap();
        all.iter().rfind(|r| r["field"] == field).unwrap()
    };
    for field in ["activity", "run", "book"] {
        let row = row(field);
        let doc = &env.docs(&["get", row["hid"].as_str().unwrap(), "--show", "json"])[0];
        for key in [
            "dur_seconds",
            "previous_state",
            "previous_state_color",
            "following_state",
            "following_state_color",
        ] {
            assert_eq!(doc[key], row[key], "{field} {key}");
        }
        // An untimed row's `time` there is the one it was made at.
        let time = (field != "book").then_some(&row["time"]);
        assert_eq!(&doc["time"], time.unwrap_or(&Value::Null), "{field}");
    }
    assert_eq!(row("activity")["previous_state"], "work");
    assert_eq!(row("activity")["following_state"], "lunch");
    assert_eq!(row("run")["dur_seconds"], 5400);
}
