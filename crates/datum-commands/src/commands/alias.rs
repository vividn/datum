//! `datum alias` — CLI alias management (set, list, delete), and the line
//! in a shell's rc file that lets the shell run them by bare name.
//!
//! Aliases are stored in the database and resolved in the CLI pre-pass
//! before the parser sees argv (see `crate::args::expand_argv`).
//!
//! What each subcommand *decides* — which row to write, which sentence to
//! print — is `datum_core::field_spec::alias_effect`, which takes the rows
//! rather than the database. This function is the database half: load the
//! rows, ask, perform.
//!
//! An alias is an entry (da-b3752): a write is stamped with this device and
//! leaves `_LAST` on it, so `revert _LAST` steps it back like any doc.

use anyhow::{bail, Result};
use datum_core::visible::visible;
use datum_core::{
    db::Db,
    field_spec::{alias_effect, user_alias_to_save, AliasEffect},
};
use datum_parse::alias::{sh_quote, shell_join};

use crate::args::AliasCommand;

/// Each word a spec gives a line's first word that no alias of `user`
/// takes, by its field: the field's own and its states', read live
/// (da-oklbf), a state two fields list only the one it changes.
fn words(
    db: &Db,
    user: &[datum_core::field_spec::Alias],
) -> Result<Vec<(String, datum_core::field_spec::Alias)>> {
    let registry = db.load_registry()?;
    let mut specs: Vec<_> = registry.fields.values().collect();
    specs.sort_by(|a, b| a.field.cmp(&b.field));
    let mut words = Vec::new();
    for spec in specs {
        for name in std::iter::once(&spec.field).chain(spec.allowed_states.iter().flatten()) {
            let Some(word) = spec.word(name) else {
                continue;
            };
            if user.iter().any(|a| &a.name == name) {
                continue;
            }
            if let Some(alias) = db.field_word(name)?.filter(|a| a.expands_to == word) {
                words.push((spec.field.clone(), alias));
            }
        }
    }
    Ok(words)
}

pub fn alias(mut sub: AliasCommand, db_name: Option<&str>, db: &Db) -> Result<()> {
    match &sub {
        AliasCommand::List { names: true, .. } => {
            let user = db.list_user_aliases()?;
            let words = words(db, &user)?;
            let names = (words.iter().map(|(_, a)| &a.name)).chain(user.iter().map(|a| &a.name));
            for name in shell_names(names) {
                println!("{name}");
            }
            return Ok(());
        }
        AliasCommand::Install { shell } => return install(shell, db_name),
        AliasCommand::Uninstall { shell } => return uninstall(shell, db_name),
        _ => {}
    }
    let mut user = db.list_user_aliases()?;
    let effect = {
        // `show` says a field's or a state's word as a line runs it, read
        // live from the spec (`moment coffee`, da-zhlz0, da-oklbf), and
        // `remove` names it.
        let mut words = match &sub {
            AliasCommand::Show { name } | AliasCommand::Remove { name } => {
                (db.field_word(name)?.into_iter())
                    .map(|a| (String::new(), a))
                    .collect()
            }
            _ => words(db, &user)?,
        };
        let related = |to: &str| super::alias_fields::related(to, db);
        if let AliasCommand::List {
            field: Some(field), ..
        } = &mut sub
        {
            super::helpers::read_field(db, field)?;
            user.retain(|a| {
                let found = related(&a.expands_to);
                found.fields.contains(field) || found.unresolved.is_some()
            });
            words.retain(|(f, _)| f == field);
        }
        alias_effect(
            &sub,
            &user,
            &db.alias_kits()?,
            &words,
            &|to| super::help::spelled(to, db),
            &related,
        )
    };
    match effect {
        // A listing fits the width, its expansion giving way (da-ky7m6).
        AliasEffect::Say(text) if matches!(sub, AliasCommand::List { .. }) => {
            print!(
                "{}",
                crate::render::term_layout::clip_lines(&format!("{}\n", visible(&text)))
            )
        }
        AliasEffect::Say(text) => println!("{}", visible(&text)),
        AliasEffect::Save {
            alias,
            text,
            warning,
        } => {
            let shadows = warning.is_some();
            if let Some(w) = warning {
                let yes = matches!(sub, AliasCommand::Set { yes: true, .. });
                if !yes && !confirmed(&w)? {
                    println!("Alias '{}' not saved.", alias.name);
                    return Ok(());
                }
                if yes {
                    eprintln!("warning: {}", visible(&w));
                }
            }
            remember(db, save(db, &alias, shadows)?);
            // A dry run's copy saves it and says nothing.
            if !crate::render::Queued::is_dry_run() {
                println!("{}", visible(&text));
            }
        }
        AliasEffect::Delete { name, text } => {
            if let Some(hid) = db.delete_alias(&name)? {
                remember(db, hid);
            }
            if !crate::render::Queued::is_dry_run() {
                println!("{}", visible(&text));
            }
        }
        AliasEffect::Refuse(message) => bail!(message),
        AliasEffect::Nothing => {}
    }
    Ok(())
}

/// `alias list --names`: each alias name a shell alias can take, sorted.
/// A name like `x;rm` is left out.
fn shell_names<'a>(names: impl Iterator<Item = &'a String>) -> Vec<&'a str> {
    let mut names: Vec<&str> = names
        .map(String::as_str)
        .filter(|n| datum_parse::alias::is_plain_alias_name(n))
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// The log commands the loop makes a shell alias of beside the alias
/// names: the words of the vocabulary, not their old aliases (da-klera).
/// `datum help alias` names the same. A new log command goes here too: the
/// words are `COMMAND_SYNONYMS`' in datum-parse's `alias/expand.rs` but
/// `card`, datum.day's, and with `allday`, a command of its own.
const SHELL_COMMANDS: &str = "moment on off change record remark allday";

/// The loop for `shell`'s rc file: a shell alias `NAME='datum NAME'` for
/// each alias name and log command, unless the shell already finds something
/// by that name (`find` stays `/usr/bin/find`). Only names come from
/// datum at a shell's start, never code (vividn, 2026-10-21).
fn rc_loop(db_name: Option<&str>) -> Result<String> {
    let datum = datum_word(db_name)?;
    Ok(format!(
        "{} {SHELL_COMMANDS}; do\n  \
         command -v \"$__datum_a\" >/dev/null 2>&1 || alias \"$__datum_a={datum} $__datum_a\"\n\
         done\n\
         {LOOP_END}",
        loop_head(&datum)
    ))
}

/// The loop's last line, which every build has printed.
const LOOP_END: &str = "unset __datum_a\n";

/// The loop's first line up to its commands, which every four-line build
/// has printed for `datum`: the commands after it change (da-ik88w).
fn loop_head(datum: &str) -> String {
    format!("for __datum_a in $({datum} alias list --names 2>/dev/null)")
}

/// `rc` without the loops `install` printed for `datum` (for any, with
/// none), and the line number of each head left because its `unset` line
/// is not three lines below it, where every four-line build put it. The
/// first build's loop (6627637cf) was one line, its names written out.
pub(crate) fn without_loops(rc: &str, datum: Option<&str>) -> (String, Vec<usize>) {
    let head = datum.map_or_else(|| "for __datum_a in $(".to_string(), loop_head);
    let one_end = match datum {
        Some(datum) => format!(
            "alias \"$__datum_a=\"{}\"$__datum_a\"; done; unset __datum_a",
            sh_quote(&format!("{datum} "))
        ),
        None => "\"$__datum_a\"; done; unset __datum_a".to_string(),
    };
    let lines: Vec<&str> = rc.split_inclusive('\n').collect();
    let (mut kept, mut left, mut i) = (String::new(), Vec::new(), 0);
    while i < lines.len() {
        let line = lines[i];
        if line.starts_with("for __datum_a in ") && line.trim_end().ends_with(&one_end) {
            i += 1;
            continue;
        }
        if line.starts_with(&head) {
            let end = lines.get(i + 3).map(|l| l.trim_end());
            if end == Some(LOOP_END.trim_end()) {
                i += 4;
                continue;
            }
            left.push(i + 1);
        }
        kept.push_str(line);
        i += 1;
    }
    (kept, left)
}

/// `datum`, with `--db NAME` when one is named.
fn datum_word(db_name: Option<&str>) -> Result<String> {
    Ok(match db_name {
        // Inside the loop's double quotes, where these would expand, and
        // in the alias's text, where a newline would end its command.
        Some(name) if name.chars().any(|c| c.is_control() || "\"$`\\".contains(c)) => {
            bail!(
                "alias install: a --db name with a control character or \", $, ` or \\ \
                 cannot go in the loop"
            )
        }
        Some(name) => format!("datum --db {}", sh_quote(name)),
        None => "datum".to_string(),
    })
}

/// `alias install`: the loop on stdout and nothing else, so `datum alias
/// install zsh >> ~/.zshrc` adds it; what it is for goes to stderr. It
/// writes no file (vividn, 2026-10-21: «have the user do them manually»).
fn install(shell: &str, db_name: Option<&str>) -> Result<()> {
    print!("{}", rc_loop(db_name)?);
    let rc = match shell {
        "zsh" => "${ZDOTDIR:-$HOME}/.zshrc",
        _ => "~/.bashrc",
    };
    eprintln!(
        "add it to your rc file with `>> {rc}` after this command: \
         a new shell then runs your aliases by name"
    );
    Ok(())
}

/// `alias uninstall`: take the loops `install` printed for this database
/// out of `shell`'s rc file, every copy, whatever verbs the build that
/// printed them had.
fn uninstall(shell: &str, db_name: Option<&str>) -> Result<()> {
    remove_loops(shell, Some(&datum_word(db_name)?))
}

/// `datum uninstall`'s (da-uphgn): every loop `install` printed, for any
/// database, out of `shell`'s rc file.
pub(crate) fn uninstall_every(shell: &str) -> Result<()> {
    remove_loops(shell, None)
}

/// The loops for `datum` (for any, with none) out of `shell`'s rc file.
fn remove_loops(shell: &str, datum: Option<&str>) -> Result<()> {
    let home = |var| std::env::var_os(var).filter(|v| !v.is_empty());
    let dir = match shell {
        "zsh" => home("ZDOTDIR").or_else(|| home("HOME")),
        _ => home("HOME"),
    };
    let Some(dir) = dir else {
        bail!("HOME is not set: no rc file to change");
    };
    let path = std::path::Path::new(&dir).join(format!(".{shell}rc"));
    let rc = match std::fs::read_to_string(&path) {
        Ok(rc) => rc,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let shown = path.display();
    let (kept, left) = without_loops(&rc, datum);
    for line in left {
        eprintln!(
            "{shown}:{line}: a datum alias loop whose `unset __datum_a` is not three \
             lines below its first: left as it is"
        );
    }
    if kept == rc {
        println!("not in {shown}");
    } else {
        std::fs::write(&path, kept)?;
        println!("✓ removed from {shown}");
    }
    Ok(())
}

/// Write `alias` as this device's entry, with the shadow mark that puts it
/// in the place of the command of its name where `shadows`.
fn save(
    db: &Db,
    alias: &datum_core::field_spec::Alias,
    shadows: bool,
) -> Result<datum_core::ids::Hid> {
    db.set_client_id(&crate::config::client_id()?);
    Ok(match shadows {
        true => db.save_shadowing_alias(alias)?,
        false => db.save_alias(alias)?,
    })
}

/// Whether the person says yes to an alias running in a command's place,
/// as `warning` says it would (vividn, 2026-12-03). No answer is no.
fn confirmed(warning: &str) -> Result<bool> {
    let question = super::question::Question::yes_no(
        format!("{}. Save it?", visible(warning)),
        "save",
        Some(false),
    );
    Ok(super::question::is_yes(&question.ask()?))
}

/// Point `_LAST` at the alias entry a command just wrote.
fn remember(db: &Db, hid: datum_core::ids::Hid) {
    let _ = datum_core::last_docs::set_last_docs(db, &[hid]);
}

/// The guards an inline `--alias` passes, and the row and warning it makes:
///
/// * rejects empty names;
/// * when `overwrite` (`--alias-overwrite`) is false, an existing alias is an
///   error explaining how to replace it;
/// * says when the name is a built-in command's: the alias would run in
///   its place, and `\name` reach the command (da-zhlz0).
pub(crate) fn new_user_alias(
    name: &str,
    expands_to: String,
    overwrite: bool,
    db: &Db,
) -> Result<(datum_core::field_spec::Alias, Option<String>)> {
    if !overwrite {
        if let Some(existing) = db.lookup_alias(name)? {
            bail!(
                "alias '{name}' already exists (currently → datum {prev}). \
                 Re-run with --alias-overwrite to replace it.",
                prev = existing.expands_to,
            );
        }
    }
    user_alias_to_save(name, expands_to).map_err(|e| anyhow::anyhow!(e))
}

/// If `name` is `Some`, record the current invocation's canonical
/// argv form (with the alias-naming flags stripped) as a user alias.
///
/// Called by `dispatch` after a successful logging command, or line of
/// several. The caller captures the pre-expansion argv (via
/// [`crate::args::peek_intent_context`]) *before* the command runs,
/// because `log_entry` consumes the thread-local intent context.
///
/// * Strips `--alias <NAME>`, `--alias=<NAME>`, and
///   `--alias-overwrite` tokens from the captured argv.
/// * Passes [`new_user_alias`], which carries the
///   guards: empty-name rejection and the overwrite policy. A name a
///   command has is not saved: only `alias set` asks to put an alias in
///   a command's place (vividn, 2026-12-03). The next invocation's
///   pre-pass picks the alias up automatically through `DbAliasResolver`.
pub fn record_inline_alias(
    name: Option<String>,
    overwrite: bool,
    raw_argv: &[String],
    db: &Db,
) -> Result<()> {
    let Some(name) = name else {
        return Ok(());
    };

    let canonical = canonical_form(raw_argv);
    if canonical.is_empty() {
        bail!("--alias: nothing to record (canonical command is empty)");
    }

    let (alias, warning) = new_user_alias(&name, canonical.clone(), overwrite, db)?;
    if warning.is_some() {
        eprintln!(
            "alias '{name}' not saved: a command has the name; \
             `datum alias set {name} …` asks to put it in the command's place"
        );
        return Ok(());
    }
    save(db, &alias, false)?;

    // A dry run's copy keeps it for a script's later lines, and says nothing.
    if !crate::render::Queued::is_dry_run() {
        eprintln!("✓ Alias '{name}' → datum {canonical}");
    }
    Ok(())
}

/// Build the canonical command string from the pre-expansion argv tail
/// (i.e. `argv[1..]`), stripping the alias-naming flags.
///
/// Recognised forms:
///
/// * `--alias <NAME>` (consumes the next token as the name)
/// * `--alias=<NAME>` (single token)
/// * `--alias-overwrite` (switch — no value)
///
/// Tokens are re-joined via [`shell_join`] so values that contain
/// whitespace or quotes round-trip back through `shell_split`.
fn canonical_form(raw_argv: &[String]) -> String {
    let mut keep: Vec<String> = Vec::with_capacity(raw_argv.len());
    let mut i = 0;
    while i < raw_argv.len() {
        let tok = raw_argv[i].as_str();
        if tok == "--alias" {
            // Drop the flag and its detached value (if any).
            i += if i + 1 < raw_argv.len() { 2 } else { 1 };
            continue;
        }
        if let Some(rest) = tok.strip_prefix("--alias=") {
            // Attached form — drop the whole token. (`rest` is the name;
            // we deliberately discard it since the goal is to strip.)
            let _ = rest;
            i += 1;
            continue;
        }
        if tok == "--alias-overwrite" {
            i += 1;
            continue;
        }
        keep.push(raw_argv[i].clone());
        i += 1;
    }
    shell_join(&keep)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn canonical_strips_detached_alias() {
        let argv = v(&["start", "sleep", "-K", "stage", "--alias", "bedtime"]);
        assert_eq!(canonical_form(&argv), "start sleep -K stage");
    }

    #[test]
    fn canonical_strips_attached_alias() {
        let argv = v(&["occur", "coffee", "--alias=cof"]);
        assert_eq!(canonical_form(&argv), "occur coffee");
    }

    #[test]
    fn canonical_strips_overwrite_switch() {
        let argv = v(&["start", "sleep", "--alias", "bedtime", "--alias-overwrite"]);
        assert_eq!(canonical_form(&argv), "start sleep");
    }

    #[test]
    fn canonical_quotes_tokens_with_whitespace() {
        let argv = v(&["note", "word", "to run", "--alias=vbp"]);
        // The third token has whitespace, so it needs quoting.
        assert_eq!(canonical_form(&argv), "note word \"to run\"");
    }
}
