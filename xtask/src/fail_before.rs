//! Fail-before, a report (da_flrfm50p; vividn, 2026-12-10: «report, only run
//! on tests that have been added or changed»). A test that passes on the PR's
//! parent may not test the change; a correct PR can have one (a missing test
//! added, a test moved), so this names such tests and never fails a run.
//!
//! `cargo xtask fail-before PARENT DIR`, the Rust half of
//! `scripts/fail-before.sh`, checks the parent out, lays the PR's tests on it, runs
//! them in one nextest call per test target (da_o8rhw2lp) and writes `DIR/says`.
//! A test in an integration test file or a whole-file test module takes the PR's
//! file; one in a source file's `#[cfg(test)]` module takes the parent's code
//! and the PR's such modules, and anything else is named and not run. So is a
//! test whose body changed and whose assertions did not, counted.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::ops::Range;
use std::path::Path;
use std::process::Command;

use anyhow::{bail, Context, Result};
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::visit::Visit;

use crate::testmap::{changed_lines, declared_test_module, git, tests_touched, Side};

struct Picked {
    /// Its package and target, as nextest's arguments: `-p datum-cli --test main`.
    target: String,
    name: String,
    file: String,
    why: &'static str,
}

pub fn run(args: Vec<String>) -> Result<()> {
    let [parent, dir] = args.as_slice() else {
        bail!("usage: cargo xtask fail-before PARENT DIR");
    };
    let root = git(&["rev-parse", "--show-toplevel"])?.trim().to_string();
    let head = |p: &str| fs::read_to_string(Path::new(&root).join(p)).ok();
    let diff = git(&["diff", "-U0", "--no-renames", parent, "HEAD", "--", "*.rs"])?;
    let (mut picked, mut lay) = (Vec::new(), Vec::new());
    let (mut same, mut inseparable) = (Vec::new(), Vec::new());
    for (file, lines) in changed_lines(&diff, Side::New) {
        let text = head(&file).unwrap_or_default();
        let old = git(&["show", &format!("{parent}:{file}")]).unwrap_or_default();
        let mut names = tests_touched(&text, &lines);
        names.retain(|n| body_touched(&text, n, &lines));
        let (mechanical, names): (Vec<_>, Vec<_>) = names
            .into_iter()
            .partition(|n| same_asserts(&old, &text, n));
        same.extend(mechanical);
        if names.is_empty() {
            continue;
        }
        let applied = if file.contains("/tests/") || declared_test_module(&file, &head) {
            Some(text)
        } else {
            splice(&old, &text, &names)
        };
        let (Some(target), Some(applied)) = (target(&root, &file), applied) else {
            inseparable.extend(names);
            continue;
        };
        lay.push((Path::new(&root).join(&file), applied));
        picked.extend(names.into_iter().map(|name| Picked {
            why: if span(&old.lines().collect::<Vec<_>>(), &name).is_some() {
                "changed"
            } else {
                "added"
            },
            target: target.clone(),
            file: file.clone(),
            name,
        }));
    }
    println!("changed, with the same assertions, not run: {same:?}");
    if !picked.is_empty() {
        git(&["checkout", "-q", "-f", "--detach", parent])?;
        for (to, text) in &lay {
            fs::create_dir_all(to.parent().unwrap())?;
            fs::write(to, text)?;
        }
    }
    let says = report(&picked, same.len(), &inseparable, nextest)?;
    Ok(fs::write(Path::new(dir).join("says"), says)?)
}

/// One nextest call over `target`'s picked tests: its exit code and its output.
fn nextest(target: &str, filter: &str) -> Result<(i32, String)> {
    let mut cmd = Command::new("cargo");
    cmd.args(["nextest", "run", "--locked", "--no-fail-fast"])
        .args(["--no-tests=fail", "--retries", "1", "--color", "never"])
        .args(["--status-level", "pass", "--final-status-level", "flaky"])
        .args(target.split(' '))
        .args(["-E", filter])
        .env("CARGO_TERM_COLOR", "never");
    if target.starts_with("-p datum-commands ") {
        cmd.args(["--features", "e2e-full"]);
    }
    let out = cmd.output()?;
    let log = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    println!("{log}");
    Ok((out.status.code().context("nextest was killed")?, log.into()))
}

/// Runs `picked` a target at a time through `nextest`, and says what the
/// reviewer needs: the counts, then the tests that pass on the parent.
fn report(
    picked: &[Picked],
    same: usize,
    inseparable: &[String],
    mut nextest: impl FnMut(&str, &str) -> Result<(i32, String)>,
) -> Result<String> {
    let (mut passes, mut fails) = (Vec::new(), Vec::new());
    let mut unbuilt: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for target in picked.iter().map(|t| &t.target).collect::<BTreeSet<_>>() {
        let tests: Vec<&Picked> = picked.iter().filter(|t| t.target == *target).collect();
        let names: BTreeSet<&str> = tests.iter().map(|t| t.name.as_str()).collect();
        let names: Vec<&str> = names.into_iter().collect();
        let (code, log) = nextest(target, &format!("test(/(^|::)({})$/)", names.join("|")))?;
        if ![0, 4, 100, 101].contains(&code) {
            bail!("nextest ended {code} on {target}");
        }
        for t in tests {
            let name = format!("`{}`", t.name);
            if code == 101 {
                let group = format!("`{target}`, {}", missing(&log));
                unbuilt.entry(group).or_default().push(name);
                continue;
            }
            match verdict(&log, t) {
                Some((true, retried)) => passes.push(format!(
                    "- {name} in `{}`: {}{}\n",
                    t.file,
                    t.why,
                    if retried {
                        ", passed only on its retry"
                    } else {
                        ""
                    }
                )),
                Some(_) => fails.push(name),
                // Its file is a module only the PR declares.
                None => unbuilt
                    .entry(format!("`{target}`, in no module of the parent's"))
                    .or_default()
                    .push(name),
            }
        }
    }
    let added = picked.iter().filter(|t| t.why == "added").count();
    let mut says = format!(
        "{} picked (added {added} / changed {}): {} pass on the parent, {} fail there, {} do not build there.",
        picked.len(),
        picked.len() - added,
        passes.len(),
        fails.len(),
        unbuilt.values().map(Vec::len).sum::<usize>(),
    );
    if same > 0 {
        says += &format!(" {same} more changed with the same assertions, not run.");
    }
    says += "\n";
    if !passes.is_empty() {
        says += &format!("\nPass on the parent:\n{}", passes.concat());
    }
    if !fails.is_empty() {
        says += &format!("\nFail on the parent: {}\n", fails.join(", "));
    }
    if !unbuilt.is_empty() {
        says += "\nDo not build on the parent, so not judged:\n";
        for (group, names) in &unbuilt {
            says += &format!(
                "- {group}: {} test{} ({})\n",
                names.len(),
                if names.len() == 1 { "" } else { "s" },
                names.join(", ")
            );
        }
    }
    if !inseparable.is_empty() {
        says += &format!(
            "\nNot run, not separable from the change: `{}`\n",
            inseparable.join("`, `")
        );
    }
    Ok(says)
}

/// Did `t` pass, and only on its retry? None when no line of `log` names it.
/// A line is `<status> [<time>] (<n>/<m>) <binary> <test>`; where tests of other
/// files share the name, those whose path has `t`'s module are read alone.
fn verdict(log: &str, t: &Picked) -> Option<(bool, bool)> {
    let mut runs: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for line in log.lines().filter(|l| l.contains("s] ")) {
        let words: Vec<&str> = line.split_whitespace().collect();
        if let [status, .., binary, test] = words[..] {
            if test.rsplit("::").next() == Some(&t.name) {
                let path = format!("{binary}::{test}");
                runs.entry(path).or_default().push(status);
            }
        }
    }
    let path = Path::new(&t.file).with_extension("");
    let module = if path.ends_with("mod") {
        path.parent()?
    } else {
        &path
    };
    let module = module.file_name()?.to_str()?;
    let ours = |p: &String| p.split("::").any(|s| s == module);
    if runs.keys().any(ours) {
        runs.retain(|p, _| ours(p));
    }
    let passed = |s: &Vec<&str>| s.iter().any(|s| ["PASS", "LEAK", "FLAKY"].contains(s));
    (!runs.is_empty()).then(|| {
        (
            runs.values().all(passed),
            runs.values().flatten().any(|s| *s == "FLAKY"),
        )
    })
}

/// What a failed build misses: the first unresolved name rustc gives, else its
/// first error.
fn missing(log: &str) -> String {
    const UNRESOLVED: [&str; 10] = [
        "E0405", "E0412", "E0422", "E0425", "E0432", "E0433", "E0559", "E0560", "E0599", "E0609",
    ];
    let errors = || log.lines().filter(|l| l.starts_with("error"));
    errors()
        .filter(|l| {
            UNRESOLVED
                .iter()
                .any(|c| l[5..].starts_with(&format!("[{c}]")))
        })
        .find_map(|l| {
            // «struct `S` has no field named `f`»: f.
            let from = l.find("named `").unwrap_or(0);
            let name = l[from..].split('`').nth(1)?;
            Some(format!("no `{}`", name.rsplit("::").next()?))
        })
        .or_else(|| errors().next().map(str::to_string))
        .unwrap_or_else(|| "no error line".to_string())
}

/// Did test `name` keep its assertions, whatever else of it changed? Not when it
/// has none to compare.
fn same_asserts(old: &str, new: &str, name: &str) -> bool {
    let asserts = |text: &str| {
        let src: Vec<&str> = text.lines().collect();
        let (start, end) = span(&src, name)?;
        let test = syn::parse_str::<syn::ItemFn>(&src[start..=end].join("\n")).ok()?;
        let mut found = Asserts(Vec::new());
        found.visit_item_fn(&test);
        (!found.0.is_empty()).then_some(found.0)
    };
    asserts(old).is_some_and(|o| Some(o) == asserts(new))
}

struct Asserts(Vec<String>);

impl Visit<'_> for Asserts {
    fn visit_macro(&mut self, m: &syn::Macro) {
        if m.path
            .segments
            .last()
            .is_some_and(|s| s.ident.to_string().contains("assert"))
        {
            self.0.push(m.to_token_stream().to_string());
        }
    }
}

/// The lines of test `name` in `src`, from its attributes to its closing
/// brace, 0-based and inclusive.
fn span(src: &[&str], name: &str) -> Option<(usize, usize)> {
    // Its definition, never a call or a comment naming it.
    let def = format!("fn {name}(");
    let f = src.iter().position(|l| {
        let l = l.trim_start();
        l.strip_prefix("async ").unwrap_or(l).starts_with(&def)
    })?;
    let mut start = f;
    while start > 0 && src[start - 1].trim_start().starts_with("#[") {
        start -= 1;
    }
    let indent = &src[f][..src[f].len() - src[f].trim_start().len()];
    let end = if src[f].trim_end().ends_with("{}") {
        f
    } else {
        (f..src.len())
            .find(|&i| src[i] == format!("{indent}}}"))
            .unwrap_or(src.len() - 1)
    };
    Some((start, end))
}

/// Does a changed line fall in test `name`? `tests_touched` gives a test the
/// lines up to the next one's, which here would judge a test the PR inserted
/// another one after.
fn body_touched(text: &str, name: &str, lines: &[u32]) -> bool {
    let src: Vec<&str> = text.lines().collect();
    let Some((start, end)) = span(&src, name) else {
        return true;
    };
    lines
        .iter()
        .any(|&l| (start + 1..=end + 1).contains(&(l as usize)))
}

/// The test target `file` belongs to, as nextest's arguments: its package, from
/// the nearest manifest above it with a `[package]` (a crate under crates/, or
/// xtask), and in it the integration test or the unit tests.
fn target(root: &str, file: &str) -> Option<String> {
    Path::new(file).ancestors().skip(1).find_map(|dir| {
        let manifest = fs::read_to_string(Path::new(root).join(dir).join("Cargo.toml")).ok()?;
        let package = manifest.split("[package]").nth(1)?;
        let name = package.lines().find_map(|l| l.strip_prefix("name = \""))?;
        let name = name.trim_end_matches('"');
        let Ok(test) = Path::new(file).strip_prefix(dir.join("tests")) else {
            return Some(format!("-p {name} --lib --bins"));
        };
        let top = Path::new(test.iter().next()?).file_stem()?.to_str()?;
        // With `autotests = false` (datum-cli), a file no `[[test]]` names is a module of main's.
        let own = !manifest.contains("autotests = false")
            || manifest.contains(&format!("path = \"tests/{top}.rs\""));
        Some(format!(
            "-p {name} --test {}",
            if own { top } else { "main" }
        ))
    })
}

/// `parent`'s code without its `#[cfg(test)] mod … { … }`s, then `head`'s: when
/// every one of `names` is in one of `head`'s. A file can have code between two
/// of them (`nowview.rs`), and that stays the parent's (da_h7x9l8f3).
fn splice(parent: &str, head: &str, names: &[String]) -> Option<String> {
    let modules = |text: &str| -> Option<Vec<Range<usize>>> {
        let items = syn::parse_file(text).ok()?.items;
        let test = |a: &syn::Attribute| a.to_token_stream().to_string() == "# [cfg (test)]";
        let inline = |i: &syn::Item| matches!(i, syn::Item::Mod(m) if m.content.is_some() && m.attrs.iter().any(test));
        Some(
            items
                .iter()
                .filter(|i| inline(i))
                .map(|i| i.span().byte_range())
                .collect(),
        )
    };
    let tests: String = modules(head)?
        .into_iter()
        .map(|m| format!("\n{}\n", &head[m]))
        .collect();
    if !names.iter().all(|n| tests.contains(&format!("fn {n}("))) {
        return None;
    }
    let mut code = parent.to_string();
    for m in modules(parent)?.into_iter().rev() {
        code.replace_range(m, "");
    }
    Some(code + &tests)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_file_takes_the_parents_code_and_the_prs_test_module() {
        let parent = "fn f() -> u8 { 1 }\n\n#[cfg(test)]\nmod tests {\n    fn old() {}\n}\n";
        let head = "fn f() -> u8 { 2 }\n\n#[cfg(test)]\nmod tests {\n    fn two() {}\n}\n";
        let names = ["two".to_string()];
        let tests = "\n#[cfg(test)]\nmod tests {\n    fn two() {}\n}\n";
        assert_eq!(
            splice(parent, head, &names).unwrap(),
            format!("fn f() -> u8 {{ 1 }}\n\n\n{tests}")
        );
        // The parent had no test module: the PR's goes after its code.
        assert_eq!(
            splice("fn f() {}", head, &names).unwrap(),
            format!("fn f() {{}}{tests}")
        );
        // A test outside the module is not separable from the fix.
        assert_eq!(splice(parent, "#[test]\nfn two() {}\n", &names), None);
        let cfg_use = "#[cfg(test)]\nuse x;\nfn two() {}\n";
        assert_eq!(splice(parent, cfg_use, &names), None);
    }

    /// #3016's shape: nowview.rs has a test module, the code the PR fixed, then
    /// the module with its test, which was reported as passing on the parent.
    #[test]
    fn code_between_two_test_modules_is_the_parents() {
        let file = |band: &str, test: &str| {
            format!("//! «é»\n#[cfg(test)]\nmod tests {{\n    const S: &str = \"\n}}\n\";\n}}\n\nfn band() -> f64 {{ {band} }}\n\n#[cfg(test)]\nmod config_tests {{\n    {test}\n}}\n")
        };
        let (old, new) = (file("50.0", ""), file("1.0", "fn short() {}"));
        let laid = splice(&old, &new, &["short".to_string()]).unwrap();
        assert!(
            laid.contains("{ 50.0 }") && !laid.contains("{ 1.0 }"),
            "{laid}"
        );
        assert_eq!(laid.matches("mod tests {").count(), 1, "{laid}");
        assert_eq!(laid.matches("mod config_tests {").count(), 1, "{laid}");
        assert!(syn::parse_file(&laid).is_ok(), "{laid}");
    }

    #[test]
    fn a_file_belongs_to_a_target_of_the_nearest_package_above_it() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        for (file, want) in [
            ("xtask/src/fail_before.rs", "-p xtask --lib --bins"),
            ("xtask/tests/mq_check.rs", "-p xtask --test mq_check"),
            ("crates/datum-core/tests/x/y.rs", "-p datum-core --test x"),
            (
                "crates/datum-cli/tests/sync_net/vault.rs",
                "-p datum-cli --test main",
            ),
            (
                "crates/datum-cli/tests/stats_cmd.rs",
                "-p datum-cli --test stats_cmd",
            ),
        ] {
            assert_eq!(target(root, file).as_deref(), Some(want));
        }
        assert_eq!(target(root, "web/tests/a.test.mjs"), None);
    }

    #[test]
    fn a_test_is_touched_from_its_attributes_to_its_closing_brace() {
        let text = "#[test]\nfn a() {\n    x();\n}\n\n#[test]\nfn b() {}\n";
        assert!(body_touched(text, "a", &[1]) && body_touched(text, "a", &[4]));
        // The blank line before b, which tests_touched gives a.
        assert!(!body_touched(text, "a", &[5]));
        assert!(body_touched(text, "b", &[7]));
    }

    fn picked(target: &str, name: &str, file: &str) -> Picked {
        let (target, name, file) = (target.into(), name.into(), file.into());
        Picked {
            target,
            name,
            file,
            why: "added",
        }
    }

    #[test]
    fn a_targets_tests_run_in_one_call_and_those_that_pass_are_named_first() {
        let tests = [
            picked("p", "a", "crates/p/tests/t.rs"),
            picked("p", "b", "crates/p/tests/t.rs"),
            picked("p", "c", "crates/p/tests/t.rs"),
            picked("p", "gone", "crates/p/src/new.rs"),
        ];
        let mut calls = Vec::new();
        // As nextest 0.9.146 prints them. Another file's `b` passes; c's retry does.
        let log = "        PASS [   0.005s] (1/4) p::t a\n        PASS [   0.005s] (2/4) p other::b\n  TRY 1 FAIL [   0.005s] (3/4) p::t b\n  TRY 2 FAIL [   0.005s] (3/4) p::t b\n  TRY 1 FAIL [   0.005s] (4/4) p::t c\n  TRY 2 PASS [   0.005s] (4/4) p::t c\n   FLAKY 2/2 [   0.005s] (4/4) p::t c\n";
        let says = report(&tests, 2, &[], |target, filter| {
            calls.push(format!("{target} {filter}"));
            Ok((100, log.to_string()))
        });
        assert_eq!(calls, ["p test(/(^|::)(a|b|c|gone)$/)"]);
        assert_eq!(
            says.unwrap(),
            "4 picked (added 4 / changed 0): 2 pass on the parent, 1 fail there, 1 do not build there. \
             2 more changed with the same assertions, not run.\n\
             \nPass on the parent:\n- `a` in `crates/p/tests/t.rs`: added\n- `c` in `crates/p/tests/t.rs`: added, passed only on its retry\n\
             \nFail on the parent: `b`\n\
             \nDo not build on the parent, so not judged:\n- `p`, in no module of the parent's: 1 test (`gone`)\n"
        );
    }

    #[test]
    fn a_target_that_does_not_build_is_one_line_by_what_it_misses() {
        let tests = [picked("p", "a", "x.rs"), picked("p", "b", "y.rs")];
        let log = "error[E0308]: mismatched types\nerror[E0425]: cannot find function `utc_now` in module `clock`\nerror: could not compile `p` (test \"t\")\n";
        let mut calls = 0;
        let says = report(&tests, 0, &[], |_, _| {
            calls += 1;
            Ok((101, log.to_string()))
        });
        let says = says.unwrap();
        assert_eq!(calls, 1);
        assert!(
            says.ends_with("\n- `p`, no `utc_now`: 2 tests (`a`, `b`)\n"),
            "{says}"
        );
        assert_eq!(missing("error[E0432]: unresolved import `a::b`"), "no `b`");
        assert_eq!(
            missing("error[E0560]: struct `S` has no field named `f`"),
            "no `f`"
        );
        assert_eq!(
            missing("error[E0308]: mismatched types"),
            "error[E0308]: mismatched types"
        );
        assert!(report(&tests, 0, &[], |_, _| Ok((104, String::new()))).is_err());
    }

    #[test]
    fn a_test_whose_body_changed_but_not_its_assertions_is_mechanical() {
        let test = |now: &str, want: &str| {
            format!("#[test]\nfn a() {{\n    let t = {now};\n    assert_eq!(\n        t,\n        {want}\n    );\n}}\n")
        };
        let old = test("Utc::now()", "1");
        assert!(same_asserts(&old, &test("utc_now()", "1"), "a"));
        assert!(!same_asserts(&old, &test("Utc::now()", "2"), "a"));
        assert!(!same_asserts("", &old, "a"));
        // Nothing to compare: it is run.
        assert!(!same_asserts(
            "fn a() {\n    x();\n}",
            "fn a() {\n    y();\n}",
            "a"
        ));
    }
}
