//! The TRACK document — the row that says a field exists and what it is.
//!
//! `datum track <field>` has always written a switch row into the log
//! (da-2sr): tracking is evidence, not a spec flag. da-c8mh made that row
//! travel with the field's FIRST log too; da-gvcen took that half back —
//! a first log declares its field in its OWN `following_state`, and the
//! spec is what records that the field exists. What still writes a TRACK
//! row is the EXPLICIT act: `datum track`, which has no entry of its own
//! to carry a trailing state and whose row is what un-ignores a field
//! (ignored-ness is read off the log, da-d08c) — and only for a field
//! that is IGNORED (da_d2hmrs7h): any other field gets its spec and no
//! row. It is the mirror of an IGNORED row: from here, an absent entry
//! means it did not happen. `db v2import` declares the fields it brings with their
//! specs alone (da-r6ofr).
//!
//! The row carries that answer in `extra_metadata.track`, which is also
//! how every reader recognises it: a TRACK row's state is the TRACKED
//! sentinel (da-5ifp; `false` on a switch or span field before da-6fvys,
//! indistinguishable from a plain `end`). The marker is what lets `get`
//! and the write echo print `ATTEND●` where they would otherwise print an
//! action. A TABLE does not (da-ftg8p): a column only a declaration fills
//! is one row re-laying-out the rows around it.

use serde_json::{json, Value as JsonValue};

use crate::action::Action;
use crate::entry::{Entry, Verb};
use crate::shape::TRACKED_STATE_VALUE;
use crate::time::DatumTime;

/// The `extra_metadata` key a TRACK row is marked with. Its value is the
/// verb the field was declared with, as a string.
pub const TRACK_META_KEY: &str = "track";

/// The SQL predicate for "this row is not a declaration". Every reader
/// that counts TRANSITIONS — opens and closes, the states a field has been
/// switched to, what `stats` measures — spells the exclusion with this one
/// clause rather than its own.
pub const NOT_A_DECLARATION_SQL: &str =
    "json_extract(COALESCE(extra_metadata, '{}'), '$.track') IS NULL";

/// The action word a TRACK row renders as, `ATTEND` beside `IGNORE`, plus one
/// glyph naming the kind — a dot for a moment, a bar for on/off, a hatched
/// square for a change, `¢` for a record and a ruled square for a whole
/// day. Each glyph is one display column.
pub fn track_action_label(verb: Action) -> &'static str {
    match kind_symbol(verb) {
        "▬" => "ATTEND▬",
        "▨" => "ATTEND▨",
        "¢" => "ATTEND¢",
        "▤" => "ATTEND▤",
        _ => "ATTEND●",
    }
}

/// A field kind's glyph: what `ATTEND` prints after it, and the symbol a
/// field with none of its own draws (da_2phqitig, vividn, 2026-12-16: «use
/// the data type symbol rather than always a dot»).
pub fn kind_symbol(verb: Action) -> &'static str {
    match verb {
        Action::Start | Action::Stop | Action::Block => "▬",
        Action::Switch => "▨",
        Action::Add | Action::Note => "¢",
        Action::Occur => "●",
        Action::AllDay => "▤",
    }
}

/// The verb a TRACK row declares, or `None` when the row is not one.
pub fn track_verb(entry: &Entry) -> Option<Action> {
    entry
        .extra_metadata
        .as_ref()?
        .get(TRACK_META_KEY)?
        .as_str()?
        .parse()
        .ok()
}

/// The verb a field is declared with when its first log used `action` —
/// the five canonical choices, reached from any command word. `end` on a
/// never-started field declares it a `start` field (vividn, 2026-09-15): an
/// end is evidence of a span, and the span is what the field is for.
pub fn verb_for_action(action: Action) -> Action {
    match action {
        Action::Start | Action::Stop | Action::Block => Action::Start,
        Action::Switch => Action::Switch,
        Action::Add | Action::Note => Action::Add,
        Action::Occur => Action::Occur,
        Action::AllDay => Action::AllDay,
    }
}

/// The trailing state a field's FIRST log declares itself with (da-gvcen):
/// `false` for a field that holds a state, because the block that declared
/// it has ended, and the TRACKED sentinel for one with no off state to sit
/// in (da-5ifp). Either way it is not IGNORED, which is what un-ignores a
/// field.
pub fn declared_state(verb: Action) -> JsonValue {
    if matches!(verb, Action::Start | Action::Switch) {
        JsonValue::Bool(false)
    } else {
        JsonValue::String(TRACKED_STATE_VALUE.to_string())
    }
}

/// The TRACK document for `field` declared with `verb`, at `at`. Its state
/// is the TRACKED sentinel whatever the verb (da-6fvys). `datum track` and
/// `attend` write it only for a field that is IGNORED, so it never ends a
/// running field.
pub fn track_entry(field: &str, verb: Action, at: DatumTime, client_id: &str) -> Entry {
    let state = JsonValue::String(TRACKED_STATE_VALUE.to_string());
    let mut entry = Entry::new_legacy(
        field,
        Verb::Switch,
        Some(state),
        None,
        Some(at),
        None,
        client_id,
    );
    entry.extra_metadata = Some(json!({ TRACK_META_KEY: verb.to_string() }));
    entry
}
