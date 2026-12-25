//! `--atomic`, the default, and `--no-atomic` / `--nonatomic` on `retime`,
//! `update` and `delete` of several entries (da_6oz35fuh).

use crate::common::datum;
use datum_test_util::TmpDb;

struct Cli(TmpDb);

impl Cli {
    /// Run `line`, giving its exit code, stdout and stderr.
    fn run(&self, line: &str) -> (i32, String, String) {
        let out = datum()
            .env("DATUM_DB", &*self.0)
            .env("NO_COLOR", "1")
            .args(line.split(' '))
            .output()
            .unwrap();
        let text = |bytes| String::from_utf8(bytes).unwrap();
        (
            out.status.code().unwrap(),
            text(out.stdout),
            text(out.stderr),
        )
    }

    fn ok(&self, line: &str) -> String {
        let (code, out, err) = self.run(line);
        assert_eq!(code, 0, "{line}: {err}");
        out
    }

    /// Two coffees, at 10:00 and 11:00, and a tea, at 11:00, by hid.
    fn seeded() -> (Self, [String; 3]) {
        let cli = Cli(TmpDb::new("datum-no-atomic"));
        let hids = [("coffee", 10), ("coffee", 11), ("tea", 11)].map(|(field, hour)| {
            cli.ok(&format!("moment {field} -d 2026-10-05 -t {hour}:00"));
            cli.ok("get _::hid").trim().to_string()
        });
        (cli, hids)
    }

    /// Every live entry, whole.
    fn all(&self) -> String {
        self.ok("export --jsonl")
    }
}

#[test]
fn one_bad_id_refuses_all_unless_no_atomic() {
    for (cmd, rest) in [
        ("retime", " --offset 5m"),
        ("update", " k=1"),
        ("delete", ""),
    ] {
        let (cli, [good, ..]) = Cli::seeded();
        let line = format!("{cmd} {good},nosuchid{rest}");
        let before = cli.all();
        for flag in ["", " --atomic", " --no-atomic --atomic"] {
            let (code, out, err) = cli.run(&format!("{line}{flag}"));
            assert_eq!((code, out.as_str()), (1, ""), "{line}{flag}: {err}");
            assert!(err.contains("nosuchid"), "{line}{flag}: {err}");
            assert_eq!(cli.all(), before, "{line}{flag}");
        }
        for flag in ["--no-atomic", "--nonatomic"] {
            let (code, _, err) = cli.run(&format!("{line} {flag} --dry-run"));
            assert_eq!(code, 1, "{line} {flag} --dry-run: {err}");
            assert_eq!(cli.all(), before, "{line} {flag} --dry-run");

            let (code, out, err) = cli.run(&format!("{line} {flag}"));
            assert_eq!(code, 1, "{line} {flag}: {err}");
            assert!(out.contains("coffee"), "{line} {flag}: {out}");
            assert!(err.contains("nosuchid"), "{line} {flag}: {err}");
            assert!(!err.contains("nothing was changed"), "{line} {flag}: {err}");
            assert_ne!(cli.all(), before, "{line} {flag}");
            cli.ok("undo");
        }
    }
}

/// A failure at the write itself: each is named, the rest land, and one `undo`
/// takes them all back.
#[test]
fn no_atomic_names_each_entry_that_cannot_be_written() {
    let (cli, [a, b, tea]) = Cli::seeded();
    cli.ok("moment coffee -d 2026-10-05 -t 09:00");
    let before = cli.all();
    for line in [
        format!("retime {a},{tea},{b} 0900 --no-atomic"),
        "retime --after 2026-10-05T10:00 --offset -1h --no-atomic".into(),
    ] {
        let (code, out, err) = cli.run(&line);
        assert_eq!(code, 1, "{line}: {err}");
        assert!(err.contains("already taken"), "{line}: {err}");
        assert!(out.contains("tea"), "{line}: {out}");
        cli.ok("undo");
        assert_eq!(cli.all(), before, "{line}");
    }
    let (_, _, err) = cli.run(&format!("retime {a},{tea},{b} 0900 --no-atomic"));
    for slug in [&a, &b].map(|hid| cli.ok(&format!("get {hid}::slug"))) {
        assert!(err.contains(slug.trim()), "{slug}: {err}");
    }
}

/// A key one entry's field refuses is that entry's failure alone.
#[test]
fn no_atomic_update_writes_the_entries_whose_fields_take_the_key() {
    let (cli, [coffee, _, tea]) = Cli::seeded();
    cli.ok("setup coffee -k cups= --key-type cups=number");
    let line = format!("update {coffee},{tea} cups=many");
    let before = cli.all();
    assert_eq!(cli.run(&line).0, 1);
    assert_eq!(cli.all(), before);
    let (code, _, err) = cli.run(&format!("{line} --no-atomic"));
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("coffee"), "{err}");
    assert_eq!(cli.ok(&format!("get {tea}::cups")).trim(), "many");
}

/// The bare spec of a field left empty goes once its entries have, though it is
/// a target itself.
#[test]
fn no_atomic_delete_of_everything_fails_nothing() {
    let (cli, _) = Cli::seeded();
    cli.ok("delete --all --no-atomic");
    assert_eq!(cli.all(), "");
}

/// A filter that selects nothing is no entry's failure, so it names none.
#[test]
fn no_atomic_filter_that_selects_nothing_says_so() {
    let (cli, _) = Cli::seeded();
    let (code, _, err) = cli.run("retime --field milk --offset 5m --no-atomic");
    // CI's RUST_BACKTRACE puts a backtrace under it.
    let says = err.lines().next();
    assert_eq!((code, says), (1, Some("Error: no entries retimed")));
}
