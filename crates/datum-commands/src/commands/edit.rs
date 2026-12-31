//! `datum edit [id_or_slug]` — open an entry's user-editable fields in $EDITOR.
//!
//! da-4lov: only fields the user is allowed to mutate appear in the editor
//! tempfile. System-only state — `extra_metadata`, `hid`, `slug`,
//! `content_hash`, `create_time`, `modify_time`, `client_id`, `parser_version`,
//! `raw_input`, `alias_chain`, `user_asserted_last_state`, `deleted_at` —
//! is never written to the buffer.
//!
//! da-5mnz: previously, a user who hand-typed a system-only key into the
//! tempfile had it silently dropped (UserEditableEntry has no slot for it).
//! That hides the boundary instead of enforcing it. Now we scan the parsed
//! JSON top-level for any [`SYSTEM_OWNED_KEYS`] entry and fail loud with a
//! clear "system-owned" message — better signal than a silent no-op.

// `edit()` and the helpers only it calls are `native`-gated below — it
// spawns $EDITOR over a temp file, which a wasm build cannot do. Their
// imports carry the same gate so a no-default-features build stays
// warning-free; what `UserEditableEntry` needs stays ungated, because
// `commands::grep` reuses that projection.
use anyhow::{Context, Result};
#[cfg(feature = "native")]
use datum_core::{db::Db, error::DatumError, history::ChangeKind};
use datum_core::{
    entry::{Entry, Verb},
    time::DatumTime,
};
#[cfg(feature = "native")]
use datum_parse::time::now_timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;

/// Top-level keys on `Entry` that are system-managed and may never be written
/// via `datum edit`. Injecting any of these into the editor tempfile is a
/// hard error — see the module docstring (da-5mnz).
#[cfg(feature = "native")]
const SYSTEM_OWNED_KEYS: &[&str] = &[
    "extra_metadata",
    "hid",
    "slug",
    "content_hash",
    "create_time",
    "modify_time",
    "client_id",
    "parser_version",
    "raw_input",
    "alias_chain",
    "user_asserted_last_state",
    "deleted_at",
];

#[cfg(feature = "native")]
use crate::{
    args::{EditArgs, OutputFlagsExt},
    commands::update_core::{render_outcome, UpdateOutcome},
};

/// Strict view of the fields a user is allowed to mutate via `datum edit`.
///
/// Anything not on this struct is system-only and physically cannot be
/// touched: it never gets written to the editor tempfile, and the
/// deserializer has nowhere to land it on read-back.
///
/// da-lzrh: `datum grep` reuses this projection as its search haystack, so
/// patterns can only match text the user can see. When the editable surface
/// grows, grep's haystack follows automatically.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(crate) struct UserEditableEntry {
    field: String,
    verb: Verb,
    #[serde(default)]
    state: Option<JsonValue>,
    #[serde(default)]
    /// Carries its own uncertainty in the string (`"PT30M±PT5M"`) — there
    /// is no separate `dur_precision` key since da-b8rs.
    dur: Option<datum_core::dur::Dur>,
    #[serde(default)]
    following_state: Option<JsonValue>,
    #[serde(default)]
    data: Option<JsonValue>,
    #[serde(default, rename = "at", alias = "occur_time")]
    /// Carries its own `"uncertainty"` key — there is no separate
    /// `at_precision` key since da-b8rs.
    at: Option<DatumTime>,
    #[serde(default)]
    lat: Option<f64>,
    #[serde(default)]
    lon: Option<f64>,
    #[serde(default)]
    location: Option<String>,
    #[serde(default)]
    id_structure: Option<String>,
    #[serde(default)]
    field_structure: Option<String>,
}

impl UserEditableEntry {
    pub(crate) fn from_entry(e: &Entry) -> Self {
        Self {
            field: e.field.clone(),
            verb: e.verb,
            state: e.state.clone(),
            dur: e.dur.clone(),
            following_state: e.following_state.clone(),
            data: e.data.clone(),
            at: e.at.clone(),
            lat: e.lat,
            lon: e.lon,
            location: e.location.clone(),
            id_structure: e.id_structure.clone(),
            field_structure: e.field_structure.clone(),
        }
    }

    /// Merge the user-edited fields back into the existing entry. Every
    /// field on `Entry` that isn't on this struct keeps its original value —
    /// extra_metadata, hid, slug, content_hash, create_time, client_id,
    /// parser_version, raw_input, alias_chain, user_asserted_last_state,
    /// deleted_at, etc.
    #[cfg(feature = "native")]
    fn apply_to(self, e: &mut Entry) {
        e.field = self.field;
        e.verb = self.verb;
        e.state = self.state;
        e.dur = self.dur;
        e.following_state = self.following_state;
        e.data = self.data;
        e.at = self.at;
        e.lat = self.lat;
        e.lon = self.lon;
        e.location = self.location;
        e.id_structure = self.id_structure;
        e.field_structure = self.field_structure;
    }
}

#[cfg(feature = "native")]
pub fn edit(args: EditArgs, db: &Db) -> Result<()> {
    // da-llcb7: a bare `datum edit` edits `_LAST`, asking first when the
    // pointer is stale, as `update` and `retime` do.
    let id = args
        .id_or_slug
        .as_deref()
        .unwrap_or(datum_core::ids::resolve::LAST_TOKEN);
    let existing = crate::commands::helpers::resolve_prefix_or_tombstone(db, id)?;
    if existing.deleted_at.is_some() {
        return Err(crate::commands::helpers::refuse_deleted(
            "edit",
            id,
            &existing.hid,
        ));
    }
    if args.id_or_slug.is_none()
        && !crate::commands::helpers::confirm_default_last_if_stale(
            db,
            None,
            false,
            "Edit",
            std::slice::from_ref(&existing),
        )?
    {
        println!("Aborted.");
        return Ok(());
    }

    let view = UserEditableEntry::from_entry(&existing);
    let original_json = serde_json::to_string_pretty(&view)
        .context("failed to serialize editable view for editing")?;

    let tmp = tempfile::Builder::new()
        .prefix("datum-edit-")
        .suffix(".json")
        .tempfile()
        .context("failed to create tempfile for editor")?;
    std::fs::write(tmp.path(), &original_json).context("failed to write entry to tempfile")?;

    // da-tkkz3: the precedence order is config.rs's, so `config show` cannot
    // name an editor this command does not run.
    let editor = crate::config::editor()?;

    // da-sdg6: spawn the editor's argv directly rather than through `sh -c`,
    // so the configured editor can never be interpreted as a shell
    // command. We still shell-split it so an editor carrying flags —
    // `EDITOR="code --wait"`, `"emacsclient -nw"` — keeps working; the
    // tempfile is appended as the final argument.
    let (program, editor_args) = split_editor(&editor)?;
    let status = std::process::Command::new(&program)
        .args(&editor_args)
        .arg(tmp.path())
        .status()
        .with_context(|| format!("failed to invoke editor: {editor}"))?;
    if !status.success() {
        anyhow::bail!("editor exited with non-zero status: {status}");
    }

    let edited =
        std::fs::read_to_string(tmp.path()).context("failed to read tempfile after editing")?;

    if edited == original_json {
        println!("No changes — entry {} unmodified", existing.slug);
        return Ok(());
    }

    let edited_value: JsonValue = serde_json::from_str(&edited)
        .map_err(|e| anyhow::anyhow!("edited content is not valid entry JSON: {e}"))?;

    if let JsonValue::Object(map) = &edited_value {
        if let Some(sys_key) = SYSTEM_OWNED_KEYS.iter().find(|k| map.contains_key(**k)) {
            anyhow::bail!(
                "datum edit cannot write to `{sys_key}` — this field is system-owned. \
                 Remove it from the edited JSON to save your other changes."
            );
        }
    }

    let edited_view: UserEditableEntry = serde_json::from_value(edited_value)
        .map_err(|e| anyhow::anyhow!("edited content is not valid entry JSON: {e}"))?;

    // Editor reflowed whitespace but no semantic change. Treat as no-op so
    // we don't bump modify_time / rewrite content_hash for nothing.
    if edited_view == view {
        println!("No changes — entry {} unmodified", existing.slug);
        return Ok(());
    }
    // da-4onoa: a place the edit changed is on Earth; one it left stays.
    for (k, now, was) in [
        ("lat", edited_view.lat, view.lat),
        ("lon", edited_view.lon, view.lon),
    ] {
        if let Some(why) = now
            .filter(|_| now != was)
            .and_then(|v| datum_core::entry::off_the_earth(k, v, v))
        {
            anyhow::bail!("{why}");
        }
    }

    let mut updated = existing.clone();
    edited_view.apply_to(&mut updated);
    settle_edited_zone(&existing, &mut updated)?;
    // As `update_core::settle_edit`: only a start this moves.
    if (&existing.at, &existing.dur) != (&updated.at, &updated.dur) {
        updated.check_start()?;
    }
    updated.modify_time = now_timestamp();
    crate::commands::helpers::resolve_spec_colors(&mut updated, &existing)?;
    crate::commands::helpers::settle_timezone_edit(&existing, &mut updated)?;

    // da-mryo: persist via the auto-reinterp path (like retime/update/rekey)
    // so a templated slug/field re-derives against the edited values —
    // at, field, data, and id_structure/field_structure themselves
    // are all editable here, and all feed the templates. The helper records
    // a UserEdit history row, recomputes content_hash, and returns the fresh
    // row under its possibly-rekeyed slug.
    if datum_core::entry::gains_at_key(&existing, &updated) {
        anyhow::bail!(datum_core::entry::AT_RESERVED);
    }
    let delim = crate::config::resolve_id_delimiter(None);
    let (mut saved, ()) = db.save_edits(
        |_| Ok::<_, DatumError>((vec![(existing.slug.clone(), updated.clone())], ())),
        &delim,
        ChangeKind::UserEdit,
    )?;
    let entry = saved.remove(0);
    let old_slug = (entry.slug != existing.slug).then(|| existing.slug.clone());

    render_outcome(
        &UpdateOutcome {
            entry,
            before: existing,
            old_slug,
            changed: true,
        },
        &args.output()?,
        db,
    );
    Ok(())
}

/// da-pzm3p: a zone the edit changed reads as `-z` does: a name that is no zone
/// is refused, a zone is stored in its own spelling and a fixed offset with no
/// name (da-kvosn), and the instant stands, its offset following the zone. A
/// zone the edit left stays, so a row already holding a bad one can be repaired.
///
/// da-i35uc: a moved instant takes its zone's offset there, as a retime's does,
/// and a bad zone left keeps the offset it has. A zone the edit changed is
/// stated, so no guess (da-n79py).
///
/// da_y3u2ynto: an offset edited against a zone that resolves is refused, not
/// stored as typed (`check tz`'s `tz_offset_mismatch`) nor silently replaced.
#[cfg(feature = "native")]
fn settle_edited_zone(existing: &Entry, updated: &mut Entry) -> Result<()> {
    let was = existing.at.as_ref();
    if let Some(t) = updated.at.as_mut() {
        if Some(t.timezone()) != was.map(|w| w.timezone()) {
            if let Some(name) = t.timezone() {
                let zone = datum_parse::time::resolve_timezone(name)?;
                *t = match datum_parse::time::fixed_offset_minutes(&zone) {
                    Some(offset) => DatumTime::from_stored(t.utc(), offset, None),
                    None => DatumTime::from_utc_and_tz(t.utc(), &zone)?,
                }
                .with_uncertainty(t.uncertainty.take());
            }
        } else {
            let typed = t.offset_minutes();
            let offset_edited = Some(typed) != was.map(|w| w.offset_minutes());
            if offset_edited || Some(t.utc()) != was.map(|w| w.utc()) {
                if let Ok(settled) = t.at_utc(t.utc()) {
                    *t = settled;
                }
            }
            if offset_edited && typed != t.offset_minutes() {
                anyhow::bail!(
                    "offset_minutes {typed} is not {}'s at that instant ({}): the offset \
                     follows the zone, so change the zone, or remove it to state an offset alone",
                    t.timezone().unwrap_or_default(),
                    t.offset_minutes()
                );
            }
        }
    }
    if updated.at.as_ref().map(|t| t.timezone()) != was.map(|w| w.timezone()) {
        updated.zone_stated();
    }
    Ok(())
}

/// Split the configured editor string into `(program, leading_args)` with
/// datum's shell splitter. Spawning this argv directly (no `sh -c`) is what
/// keeps the configured editor from injecting shell commands,
/// while still supporting an editor that legitimately carries flags
/// (`code --wait`). The caller appends the tempfile path as the final
/// argument. Errors only when the editor string is empty after splitting —
/// otherwise the tempfile itself would be executed as the program.
#[cfg(feature = "native")]
fn split_editor(editor: &str) -> Result<(String, Vec<String>)> {
    let mut parts = datum_parse::shell_split(editor);
    if parts.is_empty() {
        anyhow::bail!("no editor configured (the editor is empty)");
    }
    let program = parts.remove(0);
    Ok((program, parts))
}

#[cfg(all(test, feature = "native"))]
mod tests {
    //! `datum edit` tests.
    //!
    //! The edit command spawns the editor's argv directly (no shell — see
    //! [`split_editor`]), driven by the DATUM_EDITOR env var. Env vars are
    //! process-global, so these tests serialize against the shared
    //! `datum_test_util::env_lock`.

    use super::*;
    use datum_test_util::{env_lock, ScopedEnv};

    /// Run a closure with DATUM_EDITOR set to `cmd`, holding the env lock.
    fn with_datum_editor<F: FnOnce()>(cmd: &str, f: F) {
        with_datum_editor_result(cmd, f)
    }

    /// Like `with_datum_editor` but returns the closure's result.
    fn with_datum_editor_result<T, F: FnOnce() -> T>(cmd: &str, f: F) -> T {
        let _guard = env_lock();
        let _editor = ScopedEnv::set("DATUM_EDITOR", cmd);
        // The editor is resolved through config.rs, which reads datumrc.toml;
        // keep the developer's own out of it.
        let _config = ScopedEnv::set("DATUM_CONFIG", "/nonexistent/datumrc.toml");
        f()
    }

    #[test]
    fn split_editor_plain_program() {
        let (program, args) = split_editor("vi").unwrap();
        assert_eq!(program, "vi");
        assert!(args.is_empty());
    }

    #[test]
    fn split_editor_preserves_flags() {
        // The reason the splitter exists: editors that carry args must keep
        // working without a shell.
        let (program, args) = split_editor("code --wait").unwrap();
        assert_eq!(program, "code");
        assert_eq!(args, vec!["--wait".to_string()]);
        let (program, args) = split_editor("emacsclient -nw").unwrap();
        assert_eq!(program, "emacsclient");
        assert_eq!(args, vec!["-nw".to_string()]);
    }

    #[test]
    fn split_editor_empty_is_error() {
        // Empty / whitespace-only must fail loudly, never fall through to
        // executing the tempfile as the program.
        assert!(split_editor("").is_err());
        assert!(split_editor("   ").is_err());
    }

    #[test]
    fn split_editor_does_not_interpret_shell_metacharacters() {
        // da-sdg6: a `;`-chained payload is NOT a second command. It
        // tokenizes into argv, so "rm" lands as an argument to a
        // (nonexistent) program literally named "vi;" — never as its own
        // shell command. This is the whole security property.
        let (program, args) = split_editor("vi; rm -rf ~").unwrap();
        assert_eq!(program, "vi;");
        assert_eq!(
            args,
            vec!["rm".to_string(), "-rf".to_string(), "~".to_string()]
        );
    }

    /// Build a minimal JSON payload for the editor tempfile that targets the
    /// `UserEditableEntry` shape. `at` is taken verbatim from `e` so
    /// the round-trip preserves it (the deserializer lifts it back unchanged).
    fn editor_payload(e: &Entry, mutate: impl FnOnce(&mut serde_json::Value)) -> String {
        let mut doc = serde_json::json!({
            "field": e.field,
            "verb": e.verb.to_string(),
            "state": e.state,
            "dur": e.dur,
            "following_state": e.following_state,
            "data": e.data,
            "at": serde_json::to_value(&e.at).unwrap(),
            "lat": e.lat,
            "lon": e.lon,
            "location": e.location,
            "id_structure": e.id_structure,
            "field_structure": e.field_structure,
        });
        mutate(&mut doc);
        serde_json::to_string_pretty(&doc).unwrap()
    }

    fn write_editor_payload(payload: &str) -> tempfile::NamedTempFile {
        let prep = tempfile::Builder::new()
            .prefix("datum-edit-prep-")
            .suffix(".json")
            .tempfile()
            .unwrap();
        std::fs::write(prep.path(), payload).unwrap();
        prep
    }

    /// Stamp `extra_metadata` directly on the row via SQL. The public
    /// `save_existing_entry` deliberately doesn't write the `extra_metadata`
    /// column (only the import / migration path does), so tests that need
    /// to seed system-managed provenance write the column directly.
    fn stamp_extra_metadata(db: &Db, slug: &str, value: &JsonValue) {
        db.conn()
            .execute(
                "UPDATE entries SET extra_metadata = ?1 WHERE slug = ?2",
                rusqlite::params![value.to_string(), slug],
            )
            .unwrap();
    }

    fn seed_entry(
        db: &Db,
        field: &str,
        verb: Verb,
        value: Option<JsonValue>,
        extra: Option<JsonValue>,
    ) -> Entry {
        let t: jiff::Timestamp = "2024-01-01T00:00:00Z".parse().unwrap();
        let dt = DatumTime::from_stored(t, 0, Some("UTC"));
        let e = Entry::new_legacy(field, verb, value, extra, Some(dt), None, "d1");
        db.insert_entry(&e).unwrap();
        e
    }

    #[test]
    fn edit_modifies_entry_via_scripted_editor() {
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(
            &db,
            "mood",
            Verb::Switch,
            Some(serde_json::json!("happy")),
            Some(serde_json::json!({"note": "sunny"})),
        );

        let payload = editor_payload(&e, |doc| {
            doc["state"] = serde_json::json!("focused");
            doc["data"] = serde_json::json!({"note": "clearer"});
        });
        let prep = write_editor_payload(&payload);

        let editor_cmd = format!("cp {}", prep.path().display());
        with_datum_editor(&editor_cmd, || {
            edit(
                EditArgs {
                    id_or_slug: Some(e.slug.to_string()),
                    output: Default::default(),
                },
                &db,
            )
            .unwrap();
        });

        let after = db.get_entry(&e.slug).unwrap();
        assert_eq!(after.state, Some(serde_json::json!("focused")));
        assert_eq!(after.data, Some(serde_json::json!({"note": "clearer"})));
        // content_hash refreshed to match the new state.
        assert_eq!(after.content_hash, after.expected_content_hash());
        assert_ne!(after.content_hash, e.content_hash);
        assert!(after.modify_time >= e.modify_time);
    }

    #[test]
    fn edit_no_change_is_noop() {
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(&db, "coffee", Verb::Point, Some(serde_json::json!(1)), None);
        let before = db.get_entry(&e.slug).unwrap();

        // `true` ignores its args → tempfile is left untouched.
        with_datum_editor("true", || {
            edit(
                EditArgs {
                    id_or_slug: Some(e.slug.to_string()),
                    output: Default::default(),
                },
                &db,
            )
            .unwrap();
        });

        let after = db.get_entry(&e.slug).unwrap();
        assert_eq!(after.content_hash, before.content_hash);
        assert_eq!(after.modify_time, before.modify_time);
        assert_eq!(after.state, before.state);
    }

    /// da-eciuy: editing a spec holds the colour it changes to `spec
    /// --color`'s rule — a hue resolves, anything else is refused.
    #[test]
    fn edit_holds_a_spec_colour_to_the_rule() {
        let db = Db::open_in_memory().unwrap();
        let spec =
            datum_core::field_spec::FieldSpec::new("mood", datum_core::action::Action::Switch);
        db.save_field_spec(&spec).unwrap();
        let run = |color: &str| {
            let e = db.get_entry("spec:mood").unwrap();
            let prep = write_editor_payload(&editor_payload(&e, |doc| {
                doc["data"]["color"] = color.into()
            }));
            with_datum_editor_result(&format!("cp {}", prep.path().display()), || {
                edit(
                    EditArgs {
                        id_or_slug: Some("spec:mood".into()),
                        output: Default::default(),
                    },
                    &db,
                )
            })
        };
        let err = run("nonsense").unwrap_err();
        assert!(err.to_string().contains("is not a color"), "{err}");
        assert_eq!(db.load_spec("mood").unwrap().unwrap().color, None);
        run("red").unwrap();
        assert_eq!(
            db.load_spec("mood").unwrap().unwrap().color,
            Some(datum_core::kit_color::resolve("red", "mood").unwrap())
        );
    }

    /// da-6p3du: moving an entry to a field is choosing its name, so a
    /// comma is refused and the entry stays where it was.
    #[test]
    fn edit_refuses_a_comma_field() {
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(&db, "coffee", Verb::Point, None, None);
        let prep = write_editor_payload(&editor_payload(&e, |doc| doc["field"] = "a,b".into()));

        let err = with_datum_editor_result(&format!("cp {}", prep.path().display()), || {
            edit(
                EditArgs {
                    id_or_slug: Some(e.slug.to_string()),
                    output: Default::default(),
                },
                &db,
            )
            .unwrap_err()
        });
        assert!(err.to_string().contains("cannot contain ','"), "{err}");
        assert_eq!(db.get_entry(&e.slug).unwrap().field, "coffee");
    }

    #[test]
    fn edit_runs_the_toml_editor_that_config_show_reports() {
        // da-tkkz3: with DATUM_EDITOR unset, the toml `editor` key outranks
        // $VISUAL/$EDITOR — as `config show` says. $EDITOR fails and the toml
        // editor succeeds, so the exit status names which one ran.
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(&db, "coffee", Verb::Point, Some(serde_json::json!(1)), None);
        let toml = tempfile::NamedTempFile::new().unwrap();
        // Without db_path and client_id, Config::load would resolve them
        // through data_dir() and write a client_id file there. Pinning them
        // here keeps the test off DATUM_HOME, a process-wide setting every
        // other test's client_id() would follow (da-25oa).
        std::fs::write(
            toml.path(),
            "editor = \"true\"\ndb_path = \"/nonexistent/datum.db\"\nclient_id = \"edit-test\"\n",
        )
        .unwrap();

        let _guard = env_lock();
        let _config = ScopedEnv::set("DATUM_CONFIG", toml.path());
        let _datum_editor = ScopedEnv::remove("DATUM_EDITOR");
        let _visual = ScopedEnv::set("VISUAL", "false");
        let _editor = ScopedEnv::set("EDITOR", "false");
        let cfg = crate::config::Config::load(None).unwrap();
        assert_eq!(cfg.editor.value, "true");
        edit(
            EditArgs {
                id_or_slug: Some(e.slug.to_string()),
                output: Default::default(),
            },
            &db,
        )
        .unwrap();
    }

    #[test]
    fn edit_rejects_invalid_json() {
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(
            &db,
            "mood",
            Verb::Switch,
            Some(serde_json::json!("happy")),
            None,
        );
        let before = db.get_entry(&e.slug).unwrap();

        let prep = tempfile::Builder::new()
            .prefix("datum-edit-prep-")
            .suffix(".txt")
            .tempfile()
            .unwrap();
        std::fs::write(prep.path(), b"{ not valid json").unwrap();

        let editor_cmd = format!("cp {}", prep.path().display());
        let result = with_datum_editor_result(&editor_cmd, || {
            edit(
                EditArgs {
                    id_or_slug: Some(e.slug.to_string()),
                    output: Default::default(),
                },
                &db,
            )
        });
        let err = result.unwrap_err();
        assert!(
            err.to_string().contains("not valid entry JSON"),
            "unexpected error: {err}"
        );

        // Row untouched.
        let after = db.get_entry(&e.slug).unwrap();
        assert_eq!(after.content_hash, before.content_hash);
        assert_eq!(after.modify_time, before.modify_time);
    }

    /// da-5mnz: writing a system-only key into the editor tempfile is a
    /// hard error — the legitimate edits in the same payload do NOT apply,
    /// and the row is fully unchanged. Replaces the da-4lov silent-drop
    /// behavior with fail-loud feedback so the user sees the boundary.
    #[test]
    fn edit_rejects_extra_metadata_injection() {
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(
            &db,
            "mood",
            Verb::Switch,
            Some(serde_json::json!("happy")),
            None,
        );

        // Stamp system-managed provenance directly on the row, mimicking what
        // `datum db v2import --from <legacy>` would deposit.
        let original_meta = serde_json::json!({"_import": {"source": "legacy", "v": 1}});
        stamp_extra_metadata(&db, e.slug.as_str(), &original_meta);
        let before = db.get_entry(&e.slug).unwrap();
        assert_eq!(before.extra_metadata, Some(original_meta.clone()));

        let payload = editor_payload(&before, |doc| {
            // A legitimate change…
            doc["state"] = serde_json::json!("focused");
            // …paired with a system-key injection. The whole save must fail.
            doc["extra_metadata"] = serde_json::json!({"_evil": "hacked"});
        });
        let prep = write_editor_payload(&payload);

        let editor_cmd = format!("cp {}", prep.path().display());
        let result = with_datum_editor_result(&editor_cmd, || {
            edit(
                EditArgs {
                    id_or_slug: Some(e.slug.to_string()),
                    output: Default::default(),
                },
                &db,
            )
        });
        let err = result.unwrap_err().to_string();
        assert!(
            err.contains("extra_metadata") && err.contains("system-owned"),
            "expected system-owned rejection naming extra_metadata, got: {err}"
        );

        // Row fully unchanged: the legit `state` edit did NOT apply because
        // the save was rejected wholesale.
        let after = db.get_entry(&e.slug).unwrap();
        assert_eq!(after.state, before.state);
        assert_eq!(after.extra_metadata, Some(original_meta));
        assert_eq!(after.content_hash, before.content_hash);
        assert_eq!(after.modify_time, before.modify_time);
    }

    /// da-5mnz: every documented system-owned top-level key is rejected
    /// individually with a message that names it. Guards against a future
    /// refactor adding a new system column without updating the boundary.
    #[test]
    fn edit_rejects_each_system_owned_key() {
        let cases: &[(&str, JsonValue)] = &[
            ("extra_metadata", serde_json::json!({"_evil": "hacked"})),
            ("hid", serde_json::json!("ffffffffffff")),
            ("slug", serde_json::json!("attacker:owned")),
            ("content_hash", serde_json::json!("deadbeef")),
            ("create_time", serde_json::json!("1970-01-01T00:00:00Z")),
            ("modify_time", serde_json::json!("1970-01-01T00:00:00Z")),
            ("client_id", serde_json::json!("attacker-device")),
            ("parser_version", serde_json::json!(999)),
            ("raw_input", serde_json::json!("rm -rf /")),
            ("alias_chain", serde_json::json!(["evil"])),
            ("user_asserted_last_state", serde_json::json!("hacked")),
            ("deleted_at", serde_json::json!("2099-01-01T00:00:00Z")),
        ];

        for (key, attack) in cases {
            let db = Db::open_in_memory().unwrap();
            let e = seed_entry(
                &db,
                "mood",
                Verb::Switch,
                Some(serde_json::json!("happy")),
                None,
            );
            let before = db.get_entry(&e.slug).unwrap();

            let payload = editor_payload(&before, |doc| {
                doc[*key] = attack.clone();
            });
            let prep = write_editor_payload(&payload);

            let editor_cmd = format!("cp {}", prep.path().display());
            let result = with_datum_editor_result(&editor_cmd, || {
                edit(
                    EditArgs {
                        id_or_slug: Some(e.slug.to_string()),
                        output: Default::default(),
                    },
                    &db,
                )
            });
            let err = result.unwrap_err().to_string();
            assert!(
                err.contains(*key) && err.contains("system-owned"),
                "key {key}: expected system-owned rejection, got: {err}"
            );

            // Row untouched.
            let after = db.get_entry(&e.slug).unwrap();
            assert_eq!(
                after.content_hash, before.content_hash,
                "key {key}: row mutated"
            );
            assert_eq!(
                after.modify_time, before.modify_time,
                "key {key}: modify_time bumped"
            );
        }
    }

    /// da-mryo: `edit` must go through slug auto-reinterpolation like
    /// retime/update/rekey do. Editing `at` on a row whose
    /// `id_structure` references `%at%` rekeys the slug in place
    /// (hid preserved), records a `UserEdit` history row, and `datum undo`
    /// restores BOTH the old time and the old slug.
    #[test]
    fn edit_at_reinterpolates_templated_slug() {
        use datum_core::history::{self, ChangeKind};
        use datum_core::ids::Slug;

        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(
            &db,
            "mood",
            Verb::Switch,
            Some(serde_json::json!("happy")),
            None,
        );
        // Give the row a time-templated slug, mirroring the retime tests
        // (the default slug builder doesn't honor id_structure, so stamp
        // the canonical templated form via an explicit rekey).
        let stamped_slug = Slug("mood:2024-01-01T00:00:00.000Z".to_string());
        let mut stamped = e.clone();
        stamped.id_structure = Some("%at%".to_string());
        stamped.slug = stamped_slug.clone();
        db.save_existing_entry_with_rekey(&e.slug, &stamped)
            .unwrap();
        let before = db.get_entry(stamped_slug.as_str()).unwrap();

        let new_time: jiff::Timestamp = "2026-05-01T10:00:00Z".parse().unwrap();
        let new_dt = DatumTime::from_stored(new_time, 0, Some("UTC"));
        let payload = editor_payload(&before, |doc| {
            doc["at"] = serde_json::to_value(&new_dt).unwrap();
        });
        let prep = write_editor_payload(&payload);

        let editor_cmd = format!("cp {}", prep.path().display());
        with_datum_editor(&editor_cmd, || {
            edit(
                EditArgs {
                    id_or_slug: Some(stamped_slug.to_string()),
                    output: Default::default(),
                },
                &db,
            )
            .unwrap();
        });

        // Slug re-derived from the new at; row rekeyed in place.
        let after = db.get_entry(&e.hid).unwrap();
        assert_eq!(after.slug.as_str(), "mood:2026-05-01T10:00:00.000Z");
        assert_eq!(after.hid, e.hid);
        assert!(db.get_entry(stamped_slug.as_str()).is_err());

        // Pre-edit snapshot recorded as UserEdit, carrying the old slug.
        let hist = history::list(db.conn(), &e.hid, true).unwrap();
        assert_eq!(hist[0].change_kind, ChangeKind::UserEdit);
        assert_eq!(hist[0].snapshot.slug, stamped_slug);

        // Revert restores the old time AND the old slug.
        crate::commands::undo::revert(
            crate::args::RevertArgs {
                id_or_slug: after.slug.to_string(),
                ..Default::default()
            },
            &db,
        )
        .unwrap();
        let restored = db.get_entry(&e.hid).unwrap();
        assert_eq!(restored.slug, stamped_slug);
        assert_eq!(restored.at, before.at);
    }

    /// da-4lov complement: even when the user makes no semantic change,
    /// `extra_metadata` survives the round-trip. The editor view never carries
    /// it, so a save-without-changes still hits the "no-op" path or, if the
    /// editor whitespace-reformats, the apply path that copies user-only
    /// fields into a clone of the existing entry — extra_metadata stays put
    /// either way.
    #[test]
    fn edit_no_change_preserves_extra_metadata() {
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(
            &db,
            "mood",
            Verb::Switch,
            Some(serde_json::json!("happy")),
            None,
        );
        let original_meta = serde_json::json!({"_import": {"source": "legacy"}});
        stamp_extra_metadata(&db, e.slug.as_str(), &original_meta);
        let before = db.get_entry(&e.slug).unwrap();

        with_datum_editor("true", || {
            edit(
                EditArgs {
                    id_or_slug: Some(e.slug.to_string()),
                    output: Default::default(),
                },
                &db,
            )
            .unwrap();
        });

        let after = db.get_entry(&e.slug).unwrap();
        assert_eq!(after.extra_metadata, Some(original_meta));
        assert_eq!(after.content_hash, before.content_hash);
        assert_eq!(after.modify_time, before.modify_time);
    }
}
