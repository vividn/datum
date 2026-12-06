//! Aliases are entries (da-b3752), following specs (da-lc26c): a user's or
//! kit's alias is the entry `alias:<name>` of field `alias`, so it backs up,
//! syncs and edits like any doc, while staying off the life-data surfaces.
//!
//! The real binary: what is asserted is what each command PRINTS.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

struct Env {
    tmp: TempDir,
}

impl Env {
    fn new() -> Self {
        Self {
            tmp: tempfile::tempdir().expect("create tmpdir"),
        }
    }

    fn db(&self, name: &str) -> PathBuf {
        self.tmp.path().join(name)
    }

    fn run_on(&self, db: &Path, args: &[&str], stdin: &[u8]) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_datum"))
            .env("DATUM_DB", db)
            .env("DATUM_HOME", self.tmp.path().join("home"))
            .env("DATUM_CONFIG_HOME", self.tmp.path().join("config"))
            .env("NO_COLOR", "1")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn datum");
        child.stdin.take().unwrap().write_all(stdin).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "`datum {}` failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr),
        );
        out
    }

    fn ok(&self, args: &[&str]) -> String {
        String::from_utf8(self.run_on(&self.db("data.db"), args, b"").stdout).unwrap()
    }

    fn kit(&self, name: &str, aliases: &[(&str, &str)]) {
        let mut toml = format!("[kit]\nname = \"{name}\"\n");
        for (a, to) in aliases {
            toml += &format!("\n[[alias]]\nname = \"{a}\"\nexpands_to = \"{to}\"\n");
        }
        let path = self.tmp.path().join(format!("{name}.toml"));
        std::fs::write(&path, toml).unwrap();
        self.ok(&["kit", "install", path.to_str().unwrap()]);
    }
}

/// `alias set` is an entry write: `undo` steps an overwrite back and a new
/// alias away, `alias remove` is undone too, and `history alias:vbp` lists
/// the versions.
#[test]
fn setting_an_alias_then_undo() {
    let env = Env::new();
    env.ok(&["alias", "set", "vbp", "note word pos=verb"]);
    env.ok(&["alias", "set", "vbp", "note word pos=noun"]);
    env.ok(&["undo"]);
    assert_eq!(
        env.ok(&["alias", "show", "vbp"]).trim(),
        "vbp → datum note word pos=verb"
    );
    assert!(env.ok(&["history", "alias:vbp"]).contains("undo"));

    env.ok(&["alias", "remove", "vbp"]);
    assert!(env.ok(&["alias", "show", "vbp"]).contains("No alias"));
    env.ok(&["undo"]);
    assert!(env.ok(&["alias", "show", "vbp"]).contains("pos=verb"));

    env.ok(&["alias", "set", "cof", "occur coffee"]);
    env.ok(&["undo"]);
    assert!(env.ok(&["alias", "show", "cof"]).contains("No alias"));
}

/// A backup carries the aliases: restored into a fresh database, each one
/// resolves again. An alias entry stays off the life-data surfaces.
#[test]
fn backup_then_restore_into_a_fresh_db_keeps_aliases() {
    let env = Env::new();
    env.ok(&["occur", "coffee"]);
    env.ok(&["alias", "set", "cof", "occur coffee"]);
    let tail = env.ok(&["tail"]);
    assert!(!tail.contains("alias"), "{tail}");
    assert!(env.ok(&["tail", "alias"]).contains("alias"));

    let backup = env
        .run_on(&env.db("data.db"), &["db", "backup", "-"], b"")
        .stdout;
    let fresh = env.db("fresh.db");
    env.run_on(&fresh, &["db", "restore", "-"], &backup);
    let shown = env.run_on(&fresh, &["alias", "show", "cof"], b"").stdout;
    assert_eq!(
        String::from_utf8(shown).unwrap().trim(),
        "cof → datum occur coffee"
    );
    env.run_on(&fresh, &["cof"], b"");
    let count = env.run_on(&fresh, &["count", "coffee"], b"").stdout;
    assert_eq!(String::from_utf8(count).unwrap().trim(), "2");
}

/// A kit's aliases are its: install marks them, export reads them, and
/// uninstall takes only its own — never the person's, never another kit's.
#[test]
fn a_kit_round_trip_removes_only_its_own() {
    let env = Env::new();
    env.ok(&["alias", "set", "mine", "occur mine"]);
    env.kit("drinks", &[("cof", "occur coffee"), ("tea", "occur tea")]);
    env.kit("water", &[("wat", "occur water")]);

    assert!(env.ok(&["kit", "list"]).contains("drinks"));
    let exported = env.ok(&["kit", "export", "drinks"]);
    assert!(
        exported.contains("cof") && exported.contains("tea") && !exported.contains("wat"),
        "{exported}"
    );

    env.ok(&["kit", "uninstall", "drinks"]);
    for gone in ["cof", "tea"] {
        assert!(
            env.ok(&["alias", "show", gone]).contains("No alias"),
            "{gone}"
        );
    }
    assert!(env.ok(&["alias", "show", "wat"]).contains("occur water"));
    assert!(env.ok(&["alias", "show", "mine"]).contains("occur mine"));
}

/// An alias named like a command runs in its place only with the shadow
/// mark, which `alias set` writes once the person says yes (vividn,
/// 2026-12-03): no answer saves nothing.
#[test]
fn alias_set_asks_before_an_alias_takes_a_commands_place() {
    let env = Env::new();
    let db = env.db("data.db");
    let out = env.run_on(&db, &["alias", "set", "stats", "occur juice"], b"");
    assert!(String::from_utf8_lossy(&out.stdout).contains("not saved"));
    assert!(env.ok(&["alias", "show", "stats"]).contains("No alias"));
    env.run_on(&db, &["alias", "set", "stats", "occur juice"], b"y\n");
    env.ok(&["stats"]);
    assert_eq!(env.ok(&["count", "juice"]).trim(), "1");
}

/// On `db`, `stats` is an alias with the shadow mark and `tail` one
/// without: `stats` runs the alias, `tail` the command, and `check aliases`
/// names `stats` alone as run in a command's place.
fn only_the_marked_alias_takes_the_command(env: &Env, db: &Path) {
    let run = |args: &[&str]| String::from_utf8(env.run_on(db, args, b"").stdout).unwrap();
    run(&["stats"]);
    run(&["tail"]);
    assert_eq!(run(&["count", "juice"]).trim(), "1");
    assert_eq!(run(&["count", "tea"]).trim(), "0");
    let check = run(&["check", "aliases"]);
    let over = check
        .lines()
        .skip_while(|l| !l.contains("alias_over_command"))
        .take(2)
        .collect::<String>();
    assert!(over.contains("(x1)") && over.contains("'stats'"), "{check}");
}

/// The mark is the entry's data, so a backup carries it, and one without
/// it is restored below the command (vividn, 2026-12-03).
#[test]
fn a_restored_alias_takes_a_command_only_with_its_mark() {
    let env = Env::new();
    env.ok(&["alias", "set", "stats", "occur juice", "--yes"]);
    env.ok(&["alias", "set", "tail", "occur tea", "--yes"]);
    env.ok(&["update", "alias:tail", "shadows=false"]);
    let backup = env
        .run_on(&env.db("data.db"), &["db", "backup", "-"], b"")
        .stdout;
    let fresh = env.db("fresh.db");
    env.run_on(&fresh, &["db", "restore", "-", "--merge"], &backup);
    only_the_marked_alias_takes_the_command(&env, &fresh);
}

/// A v2 backup's doc at `alias:<name>` is an alias like any, read by its
/// mark (vividn, 2026-12-03).
#[test]
fn an_imported_alias_takes_a_command_only_with_its_mark() {
    let env = Env::new();
    let docs = r#"{"docs":[
      {"_id":"alias:stats","data":{"field":"alias","name":"stats","expands_to":"occur juice","shadows":true}},
      {"_id":"alias:tail","data":{"field":"alias","name":"tail","expands_to":"occur tea"}}]}"#;
    let db = env.db("data.db");
    env.run_on(&db, &["db", "v2import", "-"], docs.as_bytes());
    only_the_marked_alias_takes_the_command(&env, &db);
}

/// A field and a state named like a command, as a newer datum may add one,
/// are listed by `check aliases` with the form that still reaches each, and
/// that form, run as printed, logs to the field (da-rt1zo).
#[test]
fn check_lists_a_field_a_command_took_with_the_form_that_logs_it() {
    let env = Env::new();
    env.ok(&["setup", "tail", "--kind", "moment"]);
    env.ok(&[
        "setup",
        "payment",
        "--kind",
        "change",
        "--states",
        "cash,check",
    ]);
    env.ok(&["tail"]);
    assert_eq!(env.ok(&["count", "tail"]).trim(), "0", "the command ran");

    let check = env.ok(&["check", "aliases"]);
    let forms: Vec<&str> = check
        .lines()
        .filter_map(|l| l.split("; type `datum ").nth(1)?.strip_suffix('`'))
        .collect();
    assert_eq!(forms, ["change payment check", "moment tail"], "{check}");
    for form in forms {
        env.ok(&form.split(' ').chain(["-y"]).collect::<Vec<_>>());
    }
    assert_eq!(env.ok(&["count", "tail"]).trim(), "1");
    assert!(env.ok(&["now", "payment"]).contains("check"));
}

/// A kit command named like a command, as a newer datum may add one, is
/// listed by `check aliases`: the command runs, for a kit command that
/// expands, runs a view or runs a script alike, and the form the check
/// lists reaches the kit command (da-iyw3t).
#[test]
fn check_lists_a_kit_command_a_command_took_with_the_form_that_reaches_it() {
    let env = Env::new();
    let kit = env.tmp.path().join("k.toml");
    let toml = "[kit]\nname = \"k\"\n\n\
        [[view]]\nname = \"v\"\nsql = \"SELECT 'from the view' AS said\"\n\n\
        [[command]]\nname = \"old_tail\"\nexpands_to = \"moment coffee\"\n\n\
        [[command]]\nname = \"old_fields\"\nview = \"v\"\n\n\
        [[command]]\nname = \"old_stats\"\nscript = \"moment tea -y\"\n";
    std::fs::write(&kit, toml).unwrap();
    env.ok(&["kit", "install", kit.to_str().unwrap()]);
    // Installed by a build with no command of the name: this one refuses it.
    let db = datum_core::db::Db::open(env.db("data.db").to_str().unwrap()).unwrap();
    let sql = "UPDATE entries SET slug = 'command:' || ?1, data = json_set(data, '$.name', ?1) \
               WHERE slug = 'command:old_' || ?1";
    for name in ["tail", "fields", "stats"] {
        db.conn().execute(sql, [name]).unwrap();
    }
    drop(db);

    env.ok(&["tail"]);
    assert!(!env.ok(&["fields"]).contains("from the view"));
    env.ok(&["stats"]);
    for field in ["coffee", "tea"] {
        assert_eq!(env.ok(&["count", field]).trim(), "0", "the command ran");
    }

    let check = env.ok(&["check", "aliases"]);
    let listed = |name: &str| {
        let head =
            format!("'{name}': `datum {name}` runs the built-in command, not the kit command; ");
        (check.lines())
            .find_map(|l| l.trim().strip_prefix(&head))
            .unwrap_or_else(|| panic!("{name} is not listed: {check}"))
            .to_string()
    };
    assert_eq!(listed("tail"), "type `datum moment coffee`");
    env.ok(&["moment", "coffee", "-y"]);
    assert_eq!(env.ok(&["count", "coffee"]).trim(), "1");
    assert!(listed("fields").starts_with("`datum view v` runs its view"));
    assert!(env.ok(&["view", "v"]).contains("from the view"));
    assert_eq!(
        listed("stats"),
        "no other form runs it: rename it in kit 'k' and install that again"
    );
}
