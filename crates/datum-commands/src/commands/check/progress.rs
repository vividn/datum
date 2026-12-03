//! `datum check`'s progress on a terminal (da-gscd8).

/// What `datum check` is reading now (da-gscd8; vividn, 2026-12-03: «as each
/// thing is checked show a message for what is being checked one by one,
/// rather than just silence until it's all done»): one line on stderr, each
/// checker's overwriting the last, cleared before the report prints. Only on
/// a terminal, so a pipe, `--json` and datum.day read nothing of it.
pub(super) struct Progress(bool);

impl Progress {
    pub(super) fn new() -> Self {
        use std::io::IsTerminal;
        Progress(std::io::stderr().is_terminal())
    }

    /// Says `what`, and is true, for a checker's `run(name) && say(…)`.
    pub(super) fn say(&self, what: &str) -> bool {
        if self.0 {
            eprint!("\r\x1b[2Kdatum check: {what}…");
        }
        true
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        if self.0 {
            eprint!("\r\x1b[2K");
        }
    }
}
