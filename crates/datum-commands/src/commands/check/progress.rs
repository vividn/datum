//! `datum check`'s progress on a terminal (da-gscd8, da_ak6algwz).

use std::cell::Cell;

use super::{Check, FixReport};

/// What `datum check` is reading now (da-gscd8; vividn, 2026-12-03: «as each
/// thing is checked show a message for what is being checked one by one,
/// rather than just silence until it's all done»): one line on stderr, each
/// checker's overwriting the last, cleared before the report prints; and each
/// checker once done leaves a line that stays, in run order (da_ak6algwz;
/// vividn, 2026-12-09: «each check doesn't disappear once it is done. so:
/// tz..... ok / integrity.. ok»). Only on a terminal, so a pipe, `--json` and
/// datum.day read nothing of it.
pub(super) struct Progress {
    shown: bool,
    /// How many checks and fix passes already have their line.
    said: Cell<(usize, usize)>,
}

impl Progress {
    pub(super) fn new() -> Self {
        use std::io::IsTerminal;
        Progress {
            shown: std::io::stderr().is_terminal(),
            said: Cell::new((0, 0)),
        }
    }

    /// Says `what`, and is true, for a checker's `run(name) && say(…)`.
    pub(super) fn say(&self, what: &str) -> bool {
        if self.shown {
            eprint!("\r\x1b[2Kdatum check: {what}…");
        }
        true
    }

    /// Leaves a line for each check finished since the last call: its name,
    /// dots to one column, and what it found, the fix passes since counted
    /// as the last one's.
    pub(super) fn done(&self, checks: &[Check], fixes: &[FixReport]) {
        let (c, f) = self.said.replace((checks.len(), fixes.len()));
        if !self.shown {
            return;
        }
        let fixed: usize = fixes[f..].iter().map(|f| f.applied).sum();
        for (i, check) in checks.iter().enumerate().skip(c) {
            eprintln!(
                "\r\x1b[2K{}",
                line(check, (i + 1 == checks.len()).then_some(fixed))
            );
        }
    }
}

/// `tz .......... ok`, `integrity ... 3 found`, `verbs ....... 2 found, 2 fixed`.
fn line(check: &Check, fixed: Option<usize>) -> String {
    let mut said = Vec::new();
    if check.problems > 0 {
        said.push(format!("{} found", check.problems));
    }
    if let Some(n) = fixed.filter(|n| *n > 0) {
        said.push(format!("{n} fixed"));
    }
    if said.is_empty() {
        said.push("ok".into());
    }
    let dots = ".".repeat(12usize.saturating_sub(check.name.len()));
    format!("{} {dots} {}", check.name, said.join(", "))
}

impl Drop for Progress {
    fn drop(&mut self) {
        if self.shown {
            eprint!("\r\x1b[2K");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_says_ok_found_or_fixed_at_one_column() {
        let check = |name, problems| Check {
            name,
            problems,
            issues: Vec::new(),
        };
        assert_eq!(line(&check("tz", 0), None), "tz .......... ok");
        assert_eq!(line(&check("integrity", 3), None), "integrity ... 3 found");
        assert_eq!(
            line(&check("verbs", 2), Some(2)),
            "verbs ....... 2 found, 2 fixed"
        );
        assert_eq!(line(&check("slugs", 0), Some(0)), "slugs ....... ok");
    }
}
