//! Fail-before, a report (da_flrfm50p; vividn, 2026-12-10: «report, only run
//! on tests that have been added or changed»). A test that passes on the PR's
//! parent may not test the change; a correct PR can have one (a missing test
//! added, a test moved), so this names such tests and never fails a run.
//!
//! `cargo xtask fail-before PARENT DIR` plans the Rust half, which
//! `scripts/fail-before.sh` runs: each new or changed test in `DIR/rust.tests`,
//! a line `<package>\t<name>\t<file>\t<added|changed>`, grouped by file; the
//! file to lay on the parent for them at `DIR/lay/<file>`; and for each test the
//! same file without the others, at `DIR/alone/<name>/<file>`, for when they do
//! not all build there. A test in an integration
//! test file or a whole-file test module takes the PR's file; one in a source
//! file's `#[cfg(test)]` module takes the parent's code before that module and
//! the PR's module, and anything else is named and not run.

use std::fs;
use std::path::Path;

use anyhow::{bail, Result};

use crate::testmap::{changed_lines, declared_test_module, git, tests_touched, Side};

pub fn run(args: Vec<String>) -> Result<()> {
    let [parent, dir] = args.as_slice() else {
        bail!("usage: cargo xtask fail-before PARENT DIR");
    };
    let root = git(&["rev-parse", "--show-toplevel"])?.trim().to_string();
    let lay = Path::new(dir).join("lay");
    let _ = fs::remove_dir_all(&lay);
    let _ = fs::remove_dir_all(Path::new(dir).join("alone"));
    let head = |p: &str| fs::read_to_string(Path::new(&root).join(p)).ok();
    let diff = git(&["diff", "-U0", "--no-renames", parent, "HEAD", "--", "*.rs"])?;
    let mut tests = String::new();
    for (file, lines) in changed_lines(&diff, Side::New) {
        let text = head(&file).unwrap_or_default();
        let mut names = tests_touched(&text, &lines);
        names.retain(|n| body_touched(&text, n, &lines));
        if names.is_empty() {
            continue;
        }
        let Some(pkg) = package(&root, &file) else {
            println!("{file}: {names:?} not run: in no crate");
            continue;
        };
        let old = git(&["show", &format!("{parent}:{file}")]).unwrap_or_default();
        let applied = if file.contains("/tests/") || declared_test_module(&file, &head) {
            text
        } else if let Some(t) = splice(&old, &text, &names) {
            t
        } else {
            println!("{file}: {names:?} not run: outside its #[cfg(test)] module, so not separable from the fix");
            continue;
        };
        put(&lay.join(&file), &applied)?;
        for n in &names {
            let others: Vec<&String> = names.iter().filter(|o| *o != n).collect();
            let alone = Path::new(dir).join("alone").join(n).join(&file);
            put(&alone, &without(&applied, &others))?;
            let why = if old.contains(&format!("fn {n}(")) {
                "changed"
            } else {
                "added"
            };
            println!("{file}: the PR {why} test `{n}`");
            tests.push_str(&format!("{pkg}\t{n}\t{file}\t{why}\n"));
        }
    }
    fs::write(Path::new(dir).join("rust.tests"), tests)?;
    Ok(())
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

fn put(to: &Path, text: &str) -> Result<()> {
    fs::create_dir_all(to.parent().unwrap())?;
    Ok(fs::write(to, text)?)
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

/// `text` without the tests `others`: a file whose new tests do not all build
/// on the parent, laid for the one test left.
fn without(text: &str, others: &[&String]) -> String {
    let mut src: Vec<&str> = text.lines().collect();
    for n in others {
        if let Some((start, end)) = span(&src, n) {
            src.drain(start..=end);
        }
    }
    src.iter().map(|l| format!("{l}\n")).collect()
}

/// The package `file` belongs to: the nearest manifest above it with a
/// `[package]` (a crate under crates/, or xtask).
fn package(root: &str, file: &str) -> Option<String> {
    Path::new(file).ancestors().skip(1).find_map(|dir| {
        let manifest = fs::read_to_string(Path::new(root).join(dir).join("Cargo.toml")).ok()?;
        let package = manifest.split("[package]").nth(1)?;
        package
            .lines()
            .find_map(|l| l.strip_prefix("name = \""))
            .map(|n| n.trim_end_matches('"').to_string())
    })
}

/// `parent`'s code up to its `#[cfg(test)] mod … {`, then `head`'s from its
/// own: when every one of `names` is in that module of `head`.
fn splice(parent: &str, head: &str, names: &[String]) -> Option<String> {
    let at = |text: &str| {
        let lines: Vec<&str> = text.lines().collect();
        let i = (0..lines.len()).find(|&i| {
            lines[i].trim() == "#[cfg(test)]"
                && lines[i + 1..]
                    .iter()
                    .map(|l| l.trim())
                    .find(|l| !l.is_empty() && !l.starts_with("#[") && !l.starts_with("//"))
                    .is_some_and(|l| l.starts_with("mod ") && l.ends_with('{'))
        })?;
        Some(lines[..i].iter().map(|l| l.len() + 1).sum::<usize>())
    };
    let tests = &head[at(head)?..];
    if !names.iter().all(|n| tests.contains(&format!("fn {n}("))) {
        return None;
    }
    let code = &parent[..at(parent).unwrap_or(parent.len())];
    Some(format!(
        "{code}{}{tests}",
        if code.ends_with('\n') || code.is_empty() {
            ""
        } else {
            "\n"
        }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_file_takes_the_parents_code_and_the_prs_test_module() {
        let parent =
            "fn f() -> u8 { 1 }\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn old() {}\n}\n";
        let head = "fn f() -> u8 { 2 }\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn old() {}\n    #[test]\n    fn two() {}\n}\n";
        let names = ["two".to_string()];
        assert_eq!(
            splice(parent, head, &names).unwrap(),
            "fn f() -> u8 { 1 }\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn old() {}\n    #[test]\n    fn two() {}\n}\n"
        );
        // The parent had no test module: the PR's goes after its code.
        assert_eq!(
            splice("fn f() {}", head, &names).unwrap(),
            format!("fn f() {{}}\n{}", &head[20..])
        );
        // A test outside the module is not separable from the fix.
        assert_eq!(splice(parent, "#[test]\nfn two() {}\n", &names), None);
        let cfg_use = "#[cfg(test)]\nuse x;\nfn two() {}\n";
        assert_eq!(splice(parent, cfg_use, &names), None);
    }

    #[test]
    fn a_file_belongs_to_the_nearest_package_above_it() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        assert_eq!(
            package(root, "xtask/src/fail_before.rs").as_deref(),
            Some("xtask")
        );
        let core = package(root, "crates/datum-core/tests/x/y.rs");
        assert_eq!(core.as_deref(), Some("datum-core"));
        assert_eq!(package(root, "web/tests/a.test.mjs"), None);
    }

    #[test]
    fn a_test_is_touched_from_its_attributes_to_its_closing_brace() {
        let text = "#[test]\nfn a() {\n    x();\n}\n\n#[test]\nfn b() {}\n";
        assert!(body_touched(text, "a", &[1]) && body_touched(text, "a", &[4]));
        // The blank line before b, which tests_touched gives a.
        assert!(!body_touched(text, "a", &[5]));
        assert!(body_touched(text, "b", &[7]));
    }

    #[test]
    fn a_test_laid_alone_keeps_the_files_other_code() {
        // A comment naming b is not its definition.
        let text = "use x;\n\n#[test]\nfn a() {\n    // fn b() too\n}\n\nfn helper() {}\n\n#[test]\nfn b() {}\n";
        let b = "b".to_string();
        assert_eq!(
            without(text, &[&b]),
            "use x;\n\n#[test]\nfn a() {\n    // fn b() too\n}\n\nfn helper() {}\n\n"
        );
    }
}
