//! `datum meta` — out-of-band protocol notes about a field's
//! classification (da-xn8j).
//!
//! Each note is stored as a `Verb::Point` entry on the named field,
//! `at = now` (so multiple notes on the same field disambiguate
//! by their wall-clock timestamps via the standard `<field>:<time>`
//! slug), its words in `state` and `extra_metadata = { "meta": true }`.
//! Plain reads (`tail`, `now`, `dayview`) can filter on
//! `extra_metadata.meta` to hide these; `meta show` queries explicitly for
//! them. A note's words are in `state` alone (da-gmjyx), as a flag's are:
//! a second copy in `extra_metadata`, which no edit reaches, kept the old
//! words after `edit` or `update state=…`.

use anyhow::{Context, Result};
use datum_core::{
    db::Db,
    dur::Dur,
    entry::{Entry, Verb},
    time::DatumTime,
};
use serde_json::Value as JsonValue;

use crate::commands::check::render_state_for_flag;
use crate::config::client_id;
use datum_parse::cli::MetaCommand;

pub fn meta(cmd: MetaCommand, db: &Db) -> Result<()> {
    match cmd {
        MetaCommand::Add { field, text } => add_note(&field, &text, db),
        MetaCommand::Show { field } => show_notes(&field, db),
    }
}

fn add_note(field: &str, text: &str, db: &Db) -> Result<()> {
    if text.trim().is_empty() {
        anyhow::bail!("`datum meta {field}` requires a non-empty note");
    }
    // da-bgk66: a note is written as its side runs, outside the one atomic
    // write a line of several is, so it is refused there.
    if crate::args::in_multi_window() {
        anyhow::bail!(
            "`datum meta` is a line of its own, so this note was not written: run `datum meta {field}` by itself"
        );
    }
    // `at = now` so notes slug to `<field>:<timestamp>` and read
    // back as point-in-time annotations. The user-facing temporal meaning
    // still lives in `create_time`, which equals this `at` at insert.
    //
    // `Dur::moment()` locks the row to `Verb::Point` regardless of state
    // shape so the verb classifier doesn't promote it to a switch.
    let mut entry = Entry::new(
        field,
        Verb::Point,
        Some(JsonValue::String(text.to_string())),
        None,
        Some(DatumTime::now()),
        Some(Dur::moment()),
        client_id()?,
    );
    entry.extra_metadata = Some(serde_json::json!({ "meta": true }));
    crate::args::stamp_intent(&mut entry);

    crate::commands::helpers::note_unseen_field(db, field, "noting")?;
    db.insert_entry(&entry)
        .with_context(|| format!("recording meta note on field '{field}'"))?;
    println!("META {} {}", entry.hid, entry.slug);
    Ok(())
}

fn show_notes(field: &str, db: &Db) -> Result<()> {
    // Pull every row for this field — meta-notes slug to
    // `<field>:<timestamp>` (at = now). Filter for rows whose
    // `extra_metadata.meta` is true and print them in `create_time` order.
    let mut entries = db
        .entries_for_field(field, None)
        .with_context(|| format!("loading entries for field '{field}'"))?;
    entries.retain(|e| {
        e.extra_metadata
            .as_ref()
            .and_then(|v| v.get("meta"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    });
    if entries.is_empty() {
        println!("(no meta notes for '{field}')");
        return Ok(());
    }
    entries.sort_by_key(|e| e.create_time);
    for e in &entries {
        let text = e
            .state
            .as_ref()
            .map_or("(no text)".to_string(), render_state_for_flag);
        let stamp = e.create_time.format("%Y-%m-%d %H:%M");
        println!("{stamp}  {text}");
    }
    Ok(())
}
