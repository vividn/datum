//! `datum setup` — field-spec management: `setup [FIELD] [CHANGES]`.

use anyhow::{Context, Result};
use datum_core::{
    action::Action,
    db::{Db, IGNORED_STATE_VALUE},
    entry::Entry,
    field_spec::{
        parse_key_decl, FieldSpec, KeyKind, Label, Render, SubfieldSpec, SubfieldType, SymbolBy,
    },
    kit_color::resolve,
    shape::{is_ignored_state, TRACKED_STATE_VALUE},
    time::DatumTime,
    track::track_entry,
};
use serde_json::Value as JsonValue;
use std::collections::BTreeMap;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::args::{SpecCommand, SpecSetArgs};
use crate::config::client_id;
use crate::render::{self, show_action, Outcome, OutputArgs};
use datum_parse::input::Show;

pub fn spec(sub: SpecCommand, db: &Db) -> Result<()> {
    // A spec is an entry (da-lc26c): a write is stamped with this client.
    if matches!(sub, SpecCommand::Set(_)) {
        db.set_client_id(&client_id()?);
    }
    match sub {
        SpecCommand::Show { field, show } => match db.load_spec(&field)? {
            Some(spec) => {
                let raw = db.spec_entry(&field)?.and_then(|e| e.data);
                warn_keys(&spec, raw.as_ref());
                if show == Show::Json {
                    println!("{}", serde_json::to_string_pretty(&spec_json(&spec))?)
                } else {
                    print!("{}", Block::of(&spec, status_now(db, &field)?).render(None))
                }
            }
            None => {
                if let Some(say) = datum_parse::field_name::several_fields("setup", &field) {
                    anyhow::bail!(say);
                }
                println!(
                    "No spec defined for field '{field}'; set one up: `datum setup {field} --kind moment` \
                     (or on/off, change, record; `datum help logging` says what each is)"
                )
            }
        },
        SpecCommand::Set(args) => spec_set(*args, db)?,
        SpecCommand::Premade { show } => super::premade::premade(show)?,
        SpecCommand::List { tag } => {
            if let Some(tag) = tag {
                let specs = db.list_specs_by_tag(&tag)?;
                if specs.is_empty() {
                    println!("No field specs tagged '{tag}'.");
                } else {
                    for spec in &specs {
                        println!("  {}", listed(&spec.field));
                    }
                }
            } else {
                let reg = db.load_registry()?;
                if reg.fields.is_empty() {
                    println!("No field specs defined.");
                } else {
                    let mut names: Vec<&String> = reg.fields.keys().collect();
                    names.sort();
                    for name in names {
                        println!("  {}", listed(name));
                    }
                }
            }
        }
        SpecCommand::Delete { field, show } => {
            // Deleting what is not there changes nothing, and says so.
            let Some(row) = db.spec_entry(&field)? else {
                eprintln!("⚠ '{field}' has no spec: nothing deleted");
                return Ok(());
            };
            db.delete_field_spec(&field)?;
            remember(db, row.hid.clone());
            echo(db, &row, Outcome::Delete, show)?;
        }
    }
    Ok(())
}

/// A spec's line in the listing: a template's says so, since it covers
/// fields and is not one (da-jguh2).
fn listed(field: &str) -> String {
    if datum_core::field_spec::contains_template(field) {
        format!("{field}  (template)")
    } else {
        field.to_string()
    }
}

/// `field`'s status now, what a spec's block says beside it: ignored,
/// finished (da-udkd3) or tracked.
fn status_now(db: &Db, field: &str) -> Result<&'static str> {
    Ok(match db.state_at(field, DatumTime::now().timestamp())? {
        Some(s) if is_ignored_state(&s) => "ignored",
        Some(s) if datum_core::shape::is_finished_state(&s) => "finished",
        _ => "tracked",
    })
}

/// The spec entry's action: the one-line summary over its block, or under
/// `--show json` the echo the web's bar draws (da-ez40f).
fn echo(db: &Db, entry: &Entry, action: Outcome, show: Show) -> Result<()> {
    let show = match show {
        Show::Json => render::Show::Json,
        _ => render::Show::Minimal,
    };
    let args = OutputArgs {
        show,
        format_string: None,
    };
    show_action(
        entry,
        action,
        Some(&db.load_registry_for(&[&entry.field])?),
        &args,
    );
    Ok(())
}

/// Under `--show json`, the block the terminal prints in place of the spec
/// entry's own line and data (da-a3u8x): its head the info line, with no
/// time, as no clock means anything for a spec, and each line under it a row.
pub(super) fn in_place_of_entry(block: &str) {
    let mut lines = block.lines();
    let info = lines.next().unwrap_or_default();
    let rows: Vec<&str> = lines.map(|l| l.strip_prefix("  ").unwrap_or(l)).collect();
    for (key, value) in [
        ("info", serde_json::json!(info)),
        ("info_time", serde_json::json!("")),
        ("info_segments", serde_json::json!([])),
        ("data_inline", serde_json::json!(rows.join(", "))),
        ("data", serde_json::json!(rows)),
    ] {
        render::json_echo::annotate_last(key, value);
    }
}

/// `field`'s spec from `--from-json`'s JSON, read as a save reads it:
/// what `dayview --sample` draws is what saving it would store.
pub(crate) fn spec_from_json(field: &str, json: &str, db: &Db) -> Result<FieldSpec> {
    let mut v: JsonValue = serde_json::from_str(json).with_context(|| "Invalid field spec JSON")?;
    if let Some(obj) = v.as_object_mut() {
        obj.insert("field".into(), field.into());
        // `setup F --json`'s reading of the spec, not the spec (`SpecJson`).
        obj.remove("keys");
        obj.remove("keys_by_state");
        obj.remove("archived_states");
        obj.remove("template");
    }
    // da-eciuy: the colours it changes, as `--color` would.
    let old = db.load_spec(field)?.map(serde_json::to_value);
    datum_core::kit_color::resolve_changed(&mut v, old.transpose()?.as_ref())?;
    serde_json::from_value(v).with_context(|| "Invalid field spec JSON")
}

/// The spec `setup` would save of `args`, nothing written: the field's own
/// spec with the changes merged in, refused as `setup` refuses it. `warn`
/// takes what it says on the way.
pub(crate) fn merged(args: &SpecSetArgs, db: &Db, warn: &dyn Fn(String)) -> Result<FieldSpec> {
    crate::commands::helpers::refuse_hid_named_field(db, &args.field)?;
    // --from-json replaces the entire spec; individual flags merge in.
    let mut spec = if let Some(json) = &args.from_json {
        spec_from_json(&args.field, json, db)?
    } else {
        match db.load_spec(&args.field)? {
            Some(s) => s,
            // da-c8mh: a spec cannot be born verbless. On a field with a
            // log, `--verb` is optional and the log answers once; on a new
            // one the user is asked, because there is nothing to read.
            // Naming the states a field can be in says it is a switch field.
            None if args.verb.is_none() && !states_named(args).is_empty() => {
                FieldSpec::new(&args.field, Action::Switch)
            }
            None => FieldSpec::new(
                &args.field,
                crate::commands::track::resolve_verb(&args.field, args.verb.as_deref(), db)?,
            ),
        }
    };

    if let Some(v) = &args.verb {
        spec.verb = crate::commands::track::parse_verb(v)?;
    }
    // Set as `--track` creates the spec, and kept by a `--from-json` that replaces it.
    spec.declared |= db
        .load_spec(&args.field)?
        .map_or(args.track, |old| old.declared);
    if args.from_json.is_some() {
        for state in spec.allowed_states.iter().flatten() {
            check_state_name(&spec.field, state)?;
        }
    }
    for state in states_named(args) {
        check_state_name(&spec.field, state)?;
    }
    // da-f9bky: a state dropped from the list drops what it carries, and
    // one removed that was neither listed nor carried anything is said.
    // One archived (da-tdpjf) leaves the list and keeps what it carries.
    let archive = &args.archive_states;
    if args.states.is_some()
        || !args.remove_states.is_empty()
        || !args.add_states.is_empty()
        || !archive.is_empty()
    {
        let mut states = spec.allowed_states.take().unwrap_or_default();
        let remove: Vec<String> = args.remove_states.iter().chain(archive).cloned().collect();
        let (lost, absent) = edit_list(&mut states, &args.states, &args.add_states, &remove);
        spec.allowed_states = Some(states).filter(|s| !s.is_empty());
        for state in lost {
            if !archive.contains(&state) {
                spec.forget_state(&state);
            } else if !spec.archived.contains(&state) {
                spec.archived.push(state);
            }
        }
        // A state listed again is no longer archived.
        let listed = spec.allowed_states.as_deref().unwrap_or_default();
        spec.archived.retain(|s| !listed.contains(s));
        for state in absent {
            if archive.contains(&state) {
                if !spec.declared_states().contains(&&state) {
                    warn(format!(
                        "⚠ '{}' has no state '{state}': nothing archived",
                        spec.field
                    ));
                } else if !spec.archived_states().contains(&&state) {
                    warn(format!(
                        "⚠ '{}' lists no states, so it may be in any: nothing archived",
                        spec.field
                    ));
                }
            } else if !spec.forget_state(&state) {
                warn(format!(
                    "⚠ '{}' has no state '{state}': nothing removed",
                    spec.field
                ));
            }
        }
    }
    // One colour rule, a kit's (da-xw1rx): `--color red` is the red
    // `color = "red"` is, and one the renderer cannot draw is refused.
    if let Some(c) = &args.color {
        spec.color = Some(c)
            .filter(|c| !c.is_empty())
            .map(|c| resolve(c, &spec.field))
            .transpose()
            .context("--color")?;
    }
    if let Some(t) = &args.id_template {
        datum_core::field_spec::refuse_name_only_marker(t, None)?;
        spec.id_template = Some(t.clone()).filter(|t| !t.is_empty());
    }
    if let Some(d) = &args.description {
        spec.description = Some(d.clone()).filter(|d| !d.is_empty());
    }
    if let Some(f) = &args.state_lookup_field {
        spec.state_lookup_field = Some(f.clone()).filter(|f| !f.is_empty());
    }
    let any = |_: &str, _: &str| Ok(());
    let state_colors = args
        .state_colors
        .iter()
        .map(|pair| match pair.split_once('=') {
            Some((state, c)) if !c.is_empty() => Ok(format!("{state}={}", resolve(c, state)?)),
            _ => Ok(pair.clone()),
        })
        .collect::<Result<Vec<_>>>()
        .context("--state-color")?;
    set_pairs(
        &mut spec.state_colors,
        &state_colors,
        "--state-color",
        "STATE=COLOR",
        any,
    )?;
    // da-zwqk: per-state descriptions, same STATE=TEXT shape as colors.
    set_pairs(
        &mut spec.state_descriptions,
        &args.state_descriptions,
        "--state-description",
        "STATE=TEXT",
        any,
    )?;
    // da-cej7q: the `--state-key` flags naming a state give its whole key
    // list, as `--data-key` gives the field's; `STATE=` clears it.
    let mut given: std::collections::HashMap<&str, Vec<&str>> = Default::default();
    for pair in &args.state_keys {
        let (state, key) = pair.split_once('=').with_context(|| {
            format!("Invalid --state-key format: expected STATE=KEY, got '{pair}'")
        })?;
        given.entry(state).or_default().push(key);
    }
    for (state, keys) in given {
        set_state_keys(&mut spec, state, &keys);
    }
    // da-ulc0v: `--state-assign STATE=KEY=VALUE` merges into the state's
    // assigned keys; an empty VALUE removes one.
    for pair in &args.state_assign {
        let (state, kv) = pair.split_once('=').with_context(|| {
            format!("Invalid --state-assign format: expected STATE=KEY=VALUE, got '{pair}'")
        })?;
        set_state_assign(&mut spec, state, std::slice::from_ref(&kv.to_string()))?;
    }
    // da-gzowt: occur-dot symbols, in `color` / `state_colors`' shape. An
    // empty value clears, as it does for every STATE=VALUE flag.
    if let Some(g) = &args.symbol {
        if !g.is_empty() {
            check_symbol("--symbol", g)?;
        }
        spec.presentation.symbol = Some(g.clone()).filter(|g| !g.is_empty());
    }
    let pres = &mut spec.presentation;
    set_pairs(
        &mut pres.state_symbols,
        &args.state_symbols,
        "--state-symbol",
        "STATE=CHAR",
        check_symbol,
    )?;
    match args.symbol_by.as_deref() {
        Some("") => pres.symbol_by = None,
        // A new key starts a new map: the old values were another key's.
        Some(key) if pres.symbol_by.as_ref().map(|g| g.key.as_str()) != Some(key) => {
            pres.symbol_by = Some(SymbolBy {
                key: key.to_string(),
                map: Default::default(),
            })
        }
        _ => {}
    }
    if !args.symbol_map.is_empty() {
        let by = pres
            .symbol_by
            .as_mut()
            .context("--symbol-map needs --symbol-by <KEY> to say which data key it maps")?;
        let mut map = by.map.clone().into_iter().collect();
        set_pairs(
            &mut map,
            &args.symbol_map,
            "--symbol-map",
            "VALUE=CHAR",
            check_symbol,
        )?;
        by.map = map.into_iter().collect();
    }
    // da-45wgz: `--icon FILE` reads the file, or is the `<svg>` itself (a
    // browser has no file to name); an empty value clears. An
    // icon from `--from-json` is vetted the same way, so none is stored
    // unread.
    if let Some(path) = &args.icon {
        spec.presentation.icon = if path.is_empty() {
            None
        } else if path.trim_start().starts_with('<') {
            Some(path.clone())
        } else {
            Some(
                String::from_utf8(std::fs::read(path).with_context(|| format!("--icon {path}"))?)
                    .map_err(|_| not_svg())?,
            )
        };
    }
    if let Some(svg) = &spec.presentation.icon {
        spec.presentation.icon = Some(check_icon(svg)?);
    }
    let pres = &mut spec.presentation;
    pres.symbol_scale = args.symbol_scale.or(pres.symbol_scale);
    pres.symbol_aspect = args.symbol_aspect.or(pres.symbol_aspect);
    check_factors(&mut spec)?;
    // da-ulc0v: a key lives in one place — each declaration takes its name
    // out of the others first.
    add_slots(&mut spec, &args.data_keys, false);
    add_slots(&mut spec, &args.id_keys, true);
    for (k, _) in assigned(args.assign.iter().chain(&args.id_assign)) {
        spec.forget_key(k);
    }
    for key in &args.remove_keys {
        let had = spec.declared_keys(None).iter().any(|k| k.name == *key);
        spec.forget_key(key);
        spec.subfields.remove(key);
        if !had {
            warn(format!(
                "⚠ '{}' has no key '{key}': nothing removed",
                spec.field
            ));
        }
    }
    set_assign(&mut spec.assign, &args.assign, "--assign")?;
    set_assign(&mut spec.id_assign, &args.id_assign, "--id-assign")?;
    for pair in &args.key_types {
        set_key_type(&mut spec, pair)?;
    }
    if let Some(order) = &args.key_order {
        slot_subfields(&mut spec);
        let at = |k: &String| {
            let name = parse_key_decl(k).0;
            order.iter().position(|o| o == name).unwrap_or(order.len())
        };
        spec.id_keys.sort_by_key(at);
        spec.data_keys.sort_by_key(at);
    }
    // The field's and its states' words off: the person's own aliases do
    // what they want there (da-cap5m, da-oklbf).
    if let Some(off) = args.no_autoalias {
        spec.no_autoalias = off;
    }
    // A state word two fields list goes to the first set up, unless the
    // other takes it (da-wsvvv).
    for s in &args.take_words {
        if !spec.allowed_states.iter().flatten().any(|a| a == s) {
            anyhow::bail!(
                "'{s}' is no state of {}: `--add-state {s}` first",
                spec.field
            );
        }
        if !spec.takes_words.contains(s) {
            spec.takes_words.push(s.clone());
        }
    }
    spec.takes_words.retain(|w| !args.leave_words.contains(w));
    if let Some(k) = args.only_listed_keys {
        spec.only_listed_keys = k;
    }
    if let Some(s) = args.only_listed_states {
        spec.only_listed_states = s;
    }
    // `-R KEY` or `-C` names the whole route of the leftover words, as on
    // `track` (da-zqnt3; the parser refuses `-S` alone and `-C` with `-R`).
    if args.remainder.is_some() || args.comment_remainder {
        spec.remainder = args.remainder.clone().filter(|r| !r.is_empty());
        spec.string_remainder = args.string_remainder && spec.remainder.is_some();
        spec.comment_remainder = args.comment_remainder;
    }
    if let Some(n) = args.never_false {
        spec.never_false = n;
    }
    if let Some(a) = args.auto_setup {
        spec.auto_setup = a;
    }
    if let Some(c) = args.conflict {
        spec.conflict = c;
    }
    for (key, c) in &args.key_conflicts {
        match c {
            Some(c) => spec.key_conflict.insert(key.clone(), *c),
            None => spec.key_conflict.remove(key),
        };
    }
    if let Some(hide) = args.hide {
        spec.presentation.render = match hide {
            true => Some(Render::All(false)),
            false => drawn(db, &spec.field)?,
        };
    }
    let pres = &mut spec.presentation;
    pres.y = args.y.unwrap_or(pres.y);
    pres.height = args.height.unwrap_or(pres.height);
    pres.z_index = args.z_index.unwrap_or(pres.z_index);
    pres.anchorable = args.anchorable.unwrap_or(pres.anchorable);
    match args.relative_to.as_deref() {
        Some("") => {
            pres.relative_to = None;
            pres.anchor_pos_ratio = None;
            pres.anchor_size_ratio = None;
        }
        Some(to) => {
            pres.relative_to = Some(to.to_string());
            pres.anchor_pos_ratio.get_or_insert(0.0);
            pres.anchor_size_ratio.get_or_insert(1.0);
        }
        None => {}
    }
    // Either with no anchor is refused at the save (`validate_anchor_triple`).
    pres.anchor_pos_ratio = args.anchor_pos.or(pres.anchor_pos_ratio);
    pres.anchor_size_ratio = args.anchor_size.or(pres.anchor_size_ratio);
    if let Some(labels) = &args.labels {
        pres.labels = labels
            .iter()
            .map(|l| {
                let (show, at) = l
                    .rsplit_once('=')
                    .with_context(|| format!("--labels expects SHOW=AT, got '{l}'"))?;
                Ok(Label {
                    show: show.into(),
                    at: at.into(),
                })
            })
            .collect::<Result<_>>()?;
    }
    let (_, absent) = edit_list(
        &mut spec.tags,
        &args.tags,
        &args.add_tags,
        &args.remove_tags,
    );
    for tag in absent {
        warn(format!(
            "⚠ '{}' has no tag '{tag}': nothing removed",
            spec.field
        ));
    }

    spec.validate_verb().map_err(|e| anyhow::anyhow!(e))?;
    Ok(spec)
}

fn spec_set(args: SpecSetArgs, db: &Db) -> Result<()> {
    let spec = merged(&args, db, &|w| eprintln!("{w}"))?;
    let raw = args
        .from_json
        .as_deref()
        .map(serde_json::from_str)
        .transpose()?;
    warn_keys(&spec, raw.as_ref());

    // da-2pbvd: `--track` / `--ignore` write the field's status with its
    // spec, in its transaction — one command, one undo — and only where the
    // status changes: a TRACK row for a field that is ignored, an IGNORED
    // row for one that is not (da_d2hmrs7h).
    anyhow::ensure!(
        !(args.track && args.ignore),
        "--track and --ignore: give one"
    );
    let now = super::track::status_time(&args.time)?;
    let mut status = if args.track && super::track::ends_ignoring(db, &spec.field, &now)? {
        Some(track_entry(&spec.field, spec.verb, now, &client_id()?))
    } else if args.ignore
        && !db
            .state_at(&spec.field, now.timestamp())?
            .is_some_and(|s| is_ignored_state(&s))
    {
        Some(super::track::ignored_entry(&spec.field, now, client_id()?))
    } else {
        None
    };
    status.iter_mut().for_each(crate::args::stamp_intent);
    let before = db.spec_entry(&spec.field)?;
    let old = db.load_spec(&spec.field)?;
    // No change, no write, no undo step (da-ez40f).
    if status.is_none()
        && old.as_ref().map(serde_json::to_value).transpose()? == Some(serde_json::to_value(&spec)?)
    {
        match (&before, &old, args.show) {
            (Some(row), Some(old), Show::Json) => {
                echo(db, row, Outcome::NoDiff, Show::Json)?;
                in_place_of_entry(&Block::of(old, status_now(db, &old.field)?).render(None));
            }
            _ => println!("no change"),
        }
        return Ok(());
    }
    let was_status = status_now(db, &spec.field)?;
    let was = old.as_ref().map(|old| Block::of(old, was_status));
    let report = db.save_field_spec_with(&spec, status.as_ref())?;
    remember(db, report.hid.clone());
    let row = db
        .spec_entry(&spec.field)?
        .context("the spec just saved is not there")?;
    let action = match before {
        Some(_) => Outcome::Update,
        None => Outcome::Create,
    };
    echo(db, &row, action, args.show)?;
    // Read back: a covered field's own keys are what was stored.
    let saved = db.load_spec(&spec.field)?.unwrap_or(spec);
    let block = Block::of(&saved, status_now(db, &saved.field)?).render(was.as_ref());
    match args.show {
        Show::Json => in_place_of_entry(&block),
        _ => print!("{block}"),
    }
    if let Some(row) = &status {
        super::track::echo_status(db, row, args.show)?;
    }
    warn_alias_conflicts(&report);
    // da-kba2e: a state's alias a command takes the name of never fires.
    for state in states_named(&args) {
        if report.saved.contains(state)
            && datum_parse::alias::KNOWN_SUBCOMMANDS.contains(&state.as_str())
        {
            eprintln!(
                "  ⚠ alias '{state}' shadowed by the command `datum {state}`, which runs instead; log the state with `datum change {} {state}`",
                args.field
            );
        }
    }
    // da-c2hr1: so does a new field's own word.
    let word = saved.word(&saved.field);
    if let (Outcome::Create, Some(to)) = (action, word) {
        if datum_parse::alias::KNOWN_SUBCOMMANDS.contains(&saved.field.as_str()) {
            eprintln!(
                "  ⚠ field '{f}' shadowed by the command `datum {f}`, which runs instead; log the field with `datum {to}`",
                f = saved.field
            );
        }
    }
    Ok(())
}

/// The `render` a field `--draw` stores (da-bbhlp): none, but for a field under
/// a template that has one, whose own would show through.
fn drawn(db: &Db, field: &str) -> Result<Option<Render>> {
    let Some(covered) = db.load_spec(field)?.and_then(|s| s.template) else {
        return Ok(None);
    };
    let template = db.load_spec(&covered.template)?;
    let says = template.is_some_and(|t| t.presentation.render.is_some());
    Ok(says.then_some(Render::All(true)))
}

/// The pictures `render` keeps a field out of (da-bbhlp), for its line in the
/// block; none where it is drawn on all of them.
fn hidden_from(render: Option<&Render>) -> Vec<&str> {
    match render {
        Some(Render::All(false)) => vec!["dayview", "nowview"],
        Some(Render::PerSurface(map)) => map
            .iter()
            .filter(|(_, drawn)| !**drawn)
            .map(|(surface, _)| surface.as_str())
            .collect(),
        _ => Vec::new(),
    }
}

/// The states `--states` and `--add-state` name.
fn states_named(args: &SpecSetArgs) -> Vec<&String> {
    args.states
        .iter()
        .flatten()
        .chain(&args.add_states)
        .collect()
}

/// A list's three operations (da-f9bky): exactly `exact` in its order, then
/// each of `add` it lacks appended, then each of `remove` dropped. The names
/// it lost, one added and dropped at once among them (`--add-state S
/// --archive-state S` archives a state it had forgotten), and those of
/// `remove` it neither held nor was given.
fn edit_list(
    list: &mut Vec<String>,
    exact: &Option<Vec<String>>,
    add: &[String],
    remove: &[String],
) -> (Vec<String>, Vec<String>) {
    let was = std::mem::take(list);
    for name in exact.as_ref().unwrap_or(&was).iter().chain(add) {
        if !list.contains(name) {
            list.push(name.clone());
        }
    }
    // Absent is neither held before nor added now: one `--states` drops is
    // removed, whichever flag says so.
    let absent = remove
        .iter()
        .filter(|n| !was.contains(n) && !list.contains(n))
        .cloned()
        .collect();
    list.retain(|n| !remove.contains(n));
    let lost = (was.into_iter().chain(add.iter().cloned()))
        .filter(|n| !list.contains(n))
        .collect();
    (lost, absent)
}

/// `-k` / `-K` (da-ulc0v): each a slot of its list, a name already there
/// taking the new spelling in its place, and out of every other place.
pub(crate) fn add_slots(spec: &mut FieldSpec, keys: &[String], id: bool) {
    for key in keys {
        let name = parse_key_decl(key).0;
        let list = if id { &spec.id_keys } else { &spec.data_keys };
        let at = list.iter().position(|k| parse_key_decl(k).0 == name);
        spec.forget_key(name);
        let list = if id {
            &mut spec.id_keys
        } else {
            &mut spec.data_keys
        };
        list.insert(at.unwrap_or(list.len()), key.clone());
        // A typed key's subfield repeats its slot, and is read over it.
        if let Some(sub) = spec.subfields.remove(name) {
            let sub = subfield(key, id, sub.value_type);
            spec.subfields.insert(name.to_string(), sub);
        }
    }
}

/// The subfield that gives the slot `key`, as `-k`/`-K` spells it, a type.
fn subfield(key: &str, in_slug: bool, value_type: SubfieldType) -> SubfieldSpec {
    let kind = parse_key_decl(key).1;
    SubfieldSpec {
        required: matches!(kind, KeyKind::Required),
        default: match kind {
            KeyKind::Default(v) if matches!(value_type, SubfieldType::String) => Some(v.into()),
            KeyKind::Default(v) => Some(serde_json::from_str(&v).unwrap_or_else(|_| v.into())),
            _ => None,
        },
        value_type,
        in_slug,
    }
}

/// Give each key only a subfield declares its slot, as a key's place in the
/// order, or its declaration with its type gone, is there.
fn slot_subfields(spec: &mut FieldSpec) {
    for key in spec.declared_keys(None) {
        let spelled = match key.kind {
            KeyKind::Required => key.name.clone(),
            KeyKind::Optional => format!("{}=", key.name),
            KeyKind::Default(v) => format!("{}={v}", key.name),
            KeyKind::Assign(_) => continue,
        };
        let listed = spec.id_keys.iter().chain(&spec.data_keys);
        if !listed.into_iter().any(|k| parse_key_decl(k).0 == key.name) {
            let list = if key.id {
                &mut spec.id_keys
            } else {
                &mut spec.data_keys
            };
            list.push(spelled);
        }
    }
}

/// `--key-type KEY=TYPE` (da_xf1obsvv), an empty TYPE clearing it.
fn set_key_type(spec: &mut FieldSpec, pair: &str) -> Result<()> {
    let (name, ty) = pair
        .split_once('=')
        .with_context(|| format!("--key-type expects KEY=TYPE, got '{pair}'"))?;
    slot_subfields(spec);
    if ty.is_empty() {
        spec.subfields.remove(name);
        return Ok(());
    }
    let value_type = serde_json::from_value(ty.into()).map_err(|_| {
        anyhow::anyhow!(
            "--key-type {name}: no type '{ty}' (`datum help setup` lists them, under TYPES)"
        )
    })?;
    let slot = |keys: &[String]| keys.iter().find(|k| parse_key_decl(k).0 == name).cloned();
    let (key, id) = match (slot(&spec.id_keys), slot(&spec.data_keys)) {
        (Some(key), _) => (key, true),
        (_, Some(key)) => (key, false),
        _ => anyhow::bail!("'{}' has no key '{name}': `-k {name}` first", spec.field),
    };
    spec.subfields
        .insert(name.to_string(), subfield(&key, id, value_type));
    Ok(())
}

/// IGNORED, TRACKED and FINISHED are statuses, not states a spec can list (da-h1l5o):
/// completion offers a listed state to switch to, and picking one of them
/// ignores the field or declares it. `false` stays listable: it is how a
/// never-false field keeps its `end` (da-eqb30).
pub(crate) fn check_state_name(field: &str, name: &str) -> Result<()> {
    let does = match name {
        IGNORED_STATE_VALUE => "ignore",
        TRACKED_STATE_VALUE => "attend",
        datum_core::shape::FINISHED_STATE_VALUE => "finish",
        _ => return Ok(()),
    };
    anyhow::bail!("'{name}' is a status, not a state; `datum {does} {field}` does that")
}

/// Point `_LAST` at the spec entry a command just wrote, so `revert _LAST`
/// steps it back like any doc's edit.
fn remember(db: &Db, hid: datum_core::ids::Hid) {
    let _ = datum_core::last_docs::set_last_docs(db, &[hid]);
}

/// Give `state` the keys its flags name, in order (da-cej7q): an empty one
/// clears those before it, and none left removes the entry.
fn set_state_keys(spec: &mut FieldSpec, state: &str, flags: &[&str]) {
    let keys = flags.iter().fold(Vec::new(), |mut keys, k| {
        match *k {
            "" => keys.clear(),
            k => keys.push(k.to_string()),
        }
        keys
    });
    for key in &keys {
        spec.forget_state_key(state, parse_key_decl(key).0);
    }
    if keys.is_empty() {
        spec.state_keys.remove(state);
    } else {
        spec.state_keys.insert(state.to_string(), keys);
    }
}

/// Merge `--assign`-style `KEY=VALUE` flags into an assigned-key map
/// (da-ulc0v), by [`set_pairs`]' convention: an empty VALUE removes KEY.
fn set_assign(map: &mut BTreeMap<String, String>, pairs: &[String], flag: &str) -> Result<()> {
    let mut pairs_map = std::mem::take(map).into_iter().collect();
    set_pairs(&mut pairs_map, pairs, flag, "KEY=VALUE", |_, _| Ok(()))?;
    *map = pairs_map.into_iter().collect();
    Ok(())
}

/// The `KEY=VALUE` pairs that assign — an empty VALUE removes instead.
fn assigned<'a>(
    pairs: impl IntoIterator<Item = &'a String>,
) -> impl Iterator<Item = (&'a str, &'a str)> {
    pairs
        .into_iter()
        .filter_map(|p| p.split_once('='))
        .filter(|(_, v)| !v.is_empty())
}

/// Merge `pairs` into `state`'s assigned keys; none left removes the entry.
fn set_state_assign(spec: &mut FieldSpec, state: &str, pairs: &[String]) -> Result<()> {
    for (k, _) in assigned(pairs) {
        spec.forget_state_key(state, k);
    }
    let mut map = spec.state_assign.remove(state).unwrap_or_default();
    set_assign(&mut map, pairs, "--state-assign")?;
    if !map.is_empty() {
        spec.state_assign.insert(state.to_string(), map);
    }
    Ok(())
}

/// Apply `KEY=VALUE` flags to a map — the clear convention shared by every
/// such flag here: an empty VALUE removes KEY's entry. `check` vets a
/// non-empty VALUE.
fn set_pairs(
    map: &mut std::collections::BTreeMap<String, String>,
    pairs: &[String],
    flag: &str,
    shape: &str,
    check: impl Fn(&str, &str) -> Result<()>,
) -> Result<()> {
    for pair in pairs {
        match pair.split_once('=') {
            Some((key, "")) => {
                map.remove(key);
            }
            Some((key, value)) => {
                check(flag, value)?;
                map.insert(key.to_string(), value.to_string());
            }
            None => anyhow::bail!("Invalid {flag} format: expected {shape}, got '{pair}'"),
        }
    }
    Ok(())
}

/// A symbol is ONE printable character (da-gzowt): the SVG draws it as
/// given; the terminal band draws it when it is one column wide and `●`
/// when it is two (most emoji), so no column of the band moves; the echo and
/// `tail` draw it in their two-column LEAD slot (da-pc7x7).
fn check_symbol(flag: &str, symbol: &str) -> Result<()> {
    let mut chars = symbol.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None)
            if !c.is_whitespace() && UnicodeWidthChar::width(c).is_some_and(|w| w > 0) =>
        {
            Ok(())
        }
        _ => anyhow::bail!("{flag} expects one printable character, got '{symbol}'"),
    }
}

/// The most SVG an icon may be (da-45wgz): a few kB keeps a spec something
/// a person could read, and one copy is all a dayview carries.
const ICON_MAX_BYTES: usize = 4096;

fn not_svg() -> anyhow::Error {
    anyhow::anyhow!("an icon must be an .svg file (one <svg> element)")
}

/// Vet an icon and return what is stored: the `<svg>` element alone, with
/// no prolog. It is drawn inside the dayview's own SVG and so inside the
/// page, so nothing that could run, restyle the page or reach outside the
/// picture is let in — and it needs a `viewBox` to scale to a dot.
fn check_icon(svg: &str) -> Result<String> {
    let whole = roxmltree::Document::parse(svg).map_err(|_| not_svg())?;
    let svg = &svg[whole.root_element().range()];
    if svg.len() > ICON_MAX_BYTES {
        anyhow::bail!(
            "the icon is {:.1} kB of SVG; an icon may be at most {} kB",
            svg.len() as f64 / 1024.0,
            ICON_MAX_BYTES / 1024
        );
    }
    let doc = roxmltree::Document::parse(svg).map_err(|_| not_svg())?;
    let root = doc.root_element();
    if !svg.starts_with("<svg") || root.tag_name().name() != "svg" {
        return Err(not_svg());
    }
    if root.attribute("viewBox").is_none() {
        anyhow::bail!("an icon needs a viewBox on its <svg>, to scale to the size of a dot");
    }
    if root.attribute("id").is_some() {
        anyhow::bail!("an icon's <svg> may not carry an id: the dayview names it");
    }
    for el in root.descendants().filter(|n| n.is_element()) {
        let name = el.tag_name().name();
        if matches!(name, "script" | "style" | "foreignObject") {
            anyhow::bail!("an icon may not contain <{name}>");
        }
        // `<set>` / `<animate>` can write an href or a handler later.
        let target = el.attribute("attributeName").unwrap_or("");
        if target.starts_with("on") || target.ends_with("href") {
            anyhow::bail!("an icon may not animate {target}");
        }
        for a in el.attributes() {
            if a.name().starts_with("on")
                || (a.name() == "href" && !a.value().starts_with('#'))
                || fetches(a.value())
            {
                anyhow::bail!("an icon may not carry {}=\"{}\"", a.name(), a.value());
            }
        }
    }
    Ok(svg.to_string())
}

/// A glyph's size factors are numbers above zero (da-c05v1) — whatever
/// route they came by, `--from-json` and a kit included — and 1, which is
/// what an unset factor draws, is stored as unset.
fn check_factors(spec: &mut FieldSpec) -> Result<()> {
    let pres = &mut spec.presentation;
    for (key, slot) in [
        ("symbol_scale", &mut pres.symbol_scale),
        ("symbol_aspect", &mut pres.symbol_aspect),
    ] {
        if let Some(n) = slot.filter(|n| !(*n > 0.0 && n.is_finite())) {
            anyhow::bail!("{key} must be a number above 0, got {n}");
        }
        *slot = slot.filter(|&n| n != 1.0);
    }
    Ok(())
}

/// A kit's field meets `setup`'s checks (da-dtmlv): every symbol is one
/// printable character, the icon is vetted and stored as `--icon`'s is, and
/// so are the glyph's size factors (da-gah1q).
pub(crate) fn check_presentation(spec: &mut FieldSpec) -> Result<()> {
    let pres = &mut spec.presentation;
    // Each symbol names what it belongs to, as spec's flags do (da-am7cq).
    if let Some(symbol) = &pres.symbol {
        check_symbol("symbol", symbol)?;
    }
    for (state, symbol) in &pres.state_symbols {
        check_symbol(&format!("state '{state}' symbol"), symbol)?;
    }
    for (value, symbol) in pres.symbol_by.iter().flat_map(|b| &b.map) {
        check_symbol(&format!("symbol_by value '{value}' symbol"), symbol)?;
    }
    if let Some(svg) = &pres.icon {
        pres.icon = Some(check_icon(svg)?);
    }
    check_factors(spec)
}

/// Vet a STORED icon again where it is drawn (da-45wgz): a spec can arrive
/// by sync or a hand edit without passing `setup`, so the stored text is
/// untrusted whatever route it came by. One that fails is dropped — its dots
/// draw as if it had none — and said once per field on stderr.
pub(crate) fn drop_unvetted_icon(spec: &mut FieldSpec) {
    static WARNED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let Some(Err(e)) = spec.presentation.icon.as_deref().map(check_icon) else {
        return;
    };
    spec.presentation.icon = None;
    let mut warned = WARNED.lock().unwrap_or_else(|p| p.into_inner());
    if !warned.contains(&spec.field) {
        eprintln!("⚠ {}: icon not drawn — {e}", spec.field);
        warned.push(spec.field.clone());
    }
}

/// Whether an attribute value could make a browser fetch (da-45wgz). A
/// match on a function's NAME is one CSS escape from missing it — `\75 rl(`
/// IS `url(` — and `image-set('…')` fetches with no `url(` at all, so this
/// refuses the escape character outright and every function but those an
/// icon draws with: a transform, a colour, and `url()` to a `#fragment`.
fn fetches(value: &str) -> bool {
    const DRAWS: [&str; 10] = [
        "matrix",
        "translate",
        "scale",
        "rotate",
        "skewx",
        "skewy",
        "rgb",
        "rgba",
        "hsl",
        "hsla",
    ];
    let value = value.to_ascii_lowercase();
    value.contains('\\')
        || value.match_indices('(').any(|(i, _)| {
            let head = value[..i].trim_end();
            let name = &head[head
                .trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '-')
                .len()..];
            match name {
                "url" => !value[i + 1..]
                    .trim_start()
                    .trim_start_matches(['\'', '"'])
                    .starts_with('#'),
                _ => !DRAWS.contains(&name),
            }
        })
}

/// A spec's keys outside the keys a spec carries, each said on stderr
/// (da-las9r): `raw` is the document as written, where an old key shows.
fn warn_keys(spec: &FieldSpec, raw: Option<&JsonValue>) {
    for w in spec.key_warnings(raw) {
        eprintln!("{w}");
    }
}

/// Print the `⚠ auto-alias … skipped` lines from a save report to stderr.
/// Shared by every spec-mutating command that regenerates aliases.
fn warn_alias_conflicts(report: &datum_core::db::SaveSpecReport) {
    for conflict in &report.skipped {
        match &conflict.reason {
            datum_core::db::AliasConflictReason::UserAlias => eprintln!(
                "  ⚠ auto-alias '{}' skipped — user alias with the same name already exists",
                conflict.name
            ),
            datum_core::db::AliasConflictReason::OwnedByField(owner) => eprintln!(
                "  ⚠ auto-alias '{}' skipped — owned by field '{}'",
                conflict.name, owner
            ),
        }
    }
}

/// A spec as `setup F --json` and `fields --json` print it (da-p3hxn): the
/// stored spec, plus every key it declares ALREADY PARSED, so no reader
/// splits a spelling — `keys`, [`FieldSpec::declared_keys`] in binding
/// order as `{name, kind, value?, in_slug}`, `keys_by_state`, the same
/// list for an entry in each state that declares keys of its own, and
/// [`FieldSpec::archived_states`] (da-asr9x). None is stored: `setup
/// --from-json` ignores them.
#[derive(serde::Serialize)]
pub struct SpecJson<'a> {
    #[serde(flatten)]
    spec: &'a FieldSpec,
    keys: Vec<JsonValue>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    keys_by_state: BTreeMap<&'a str, Vec<JsonValue>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    archived_states: Vec<&'a String>,
    /// The template spec a covered field reads through, and the keys its
    /// own spec sets over it (da-38obu).
    #[serde(skip_serializing_if = "Option::is_none")]
    template: Option<&'a datum_core::field_spec::Covered>,
}

pub fn spec_json(spec: &FieldSpec) -> SpecJson<'_> {
    let keys = |state: Option<&str>| -> Vec<JsonValue> {
        spec.declared_keys(state)
            .into_iter()
            .map(|k| {
                let (kind, value) = match k.kind {
                    KeyKind::Required => ("required", None),
                    KeyKind::Optional => ("optional", None),
                    KeyKind::Default(v) => ("default", Some(v)),
                    KeyKind::Assign(v) => ("assign", Some(v)),
                };
                let mut key = serde_json::json!({"name": k.name, "kind": kind, "in_slug": k.id});
                if let Some(v) = value {
                    key["value"] = v.into();
                }
                key
            })
            .collect()
    };
    let states = spec.state_keys.keys().chain(spec.state_assign.keys());
    SpecJson {
        spec,
        keys: keys(None),
        keys_by_state: states.map(|s| (s.as_str(), keys(Some(s)))).collect(),
        archived_states: spec.archived_states(),
        template: spec.template.as_ref(),
    }
}

/// A spec as `setup F` prints it (da-ez40f): the field, its verb, colour and
/// status on one line, then one labelled line for each thing it says — every
/// flag's, so a change to any of them has a line to mark.
struct Block {
    field: String,
    /// The head's values by label (verb, color, status), then the lines'.
    head: Vec<(String, String)>,
    lines: Vec<(String, String)>,
}

impl Block {
    fn of(spec: &FieldSpec, status: &str) -> Self {
        let mut head = vec![("kind".to_string(), spec.verb.kind())];
        if let Some(c) = &spec.color {
            head.push(("color".into(), c.clone()));
        }
        head.push(("status".into(), status.into()));
        let mut lines: Vec<(String, String)> = Vec::new();
        let mut line = |label: &str, value: String| lines.push((label.to_string(), value));
        let pres = &spec.presentation;
        let listed = |only: bool| if only { "  only listed" } else { "" };
        // da-38obu: which keys a covered field's own spec sets; the rest
        // are the template's.
        if let Some(c) = &spec.template {
            let own = match c.own.is_empty() {
                true => String::new(),
                false => format!(" (own: {})", c.own.join(" ")),
            };
            line("template", format!("{}{own}", c.template));
        }
        if let Some(d) = &spec.description {
            line("description", d.clone());
        }
        if let Some(t) = &spec.id_template {
            line("id template", t.clone());
        }
        if let Some(g) = &pres.symbol {
            line("symbol", g.clone());
        }
        if let Some(icon) = &pres.icon {
            line(
                "icon",
                format!("{:.1} kB of SVG", icon.len() as f64 / 1024.0),
            );
        }
        if let Some(by) = &pres.symbol_by {
            let values: Vec<_> = by.map.iter().map(|(v, g)| format!("{v}={g}")).collect();
            line("symbol by", format!("{} {}", by.key, values.join(" ")));
        }
        if let Some(n) = pres.symbol_scale {
            line("symbol scale", format!("×{n}"));
        }
        if let Some(n) = pres.symbol_aspect {
            line("symbol aspect", n.to_string());
        }
        if !pres.labels.is_empty() {
            let labels: Vec<_> = pres
                .labels
                .iter()
                .map(|l| format!("{} {}", l.show, l.at))
                .collect();
            line("labels", labels.join(" · "));
        }
        let position: Vec<String> = [("y", pres.y), ("height", pres.height), ("z", pres.z_index)]
            .into_iter()
            .filter_map(|(k, v)| v.map(|v| format!("{k} {v}")))
            .collect();
        if !position.is_empty() {
            line("position", position.join("  "));
        }
        if let (Some(to), Some(pos), Some(size)) = (
            &pres.relative_to,
            pres.anchor_pos_ratio,
            pres.anchor_size_ratio,
        ) {
            line("anchored", format!("to {to}  at {pos}  size {size}"));
        }
        if pres.anchorable {
            line("anchorable", "yes".into());
        }
        let hidden = hidden_from(pres.render.as_ref());
        if !hidden.is_empty() {
            line(
                "hidden",
                format!("from {}: --draw draws it", hidden.join(" and ")),
            );
        }
        if let Some(f) = &spec.state_lookup_field {
            line("state lookup", f.clone());
        }
        let states = spec.allowed_states.as_deref().unwrap_or_default();
        if !states.is_empty() || spec.only_listed_states {
            let only = listed(spec.only_listed_states);
            line("states", format!("{}{only}", states.join(" · ")));
        }
        let archived: Vec<&str> = spec
            .archived_states()
            .into_iter()
            .map(String::as_str)
            .collect();
        if !archived.is_empty() {
            line("archived", archived.join(" · "));
        }
        if spec.never_false {
            line("never false", "yes".into());
        }
        if let Some(a) = spec.auto_setup {
            line(
                "auto setup",
                if a {
                    "yes"
                } else {
                    "no: a new field needs --setup"
                }
                .into(),
            );
        }
        // Each state's own, listed or not, in the list's order and then by name.
        for state in spec.declared_states() {
            let own: Vec<&str> = [spec.state_colors.get(state), pres.state_symbols.get(state)]
                .into_iter()
                .flatten()
                .map(String::as_str)
                .collect();
            let mut own = own.join(" ");
            if let Some(d) = spec.state_descriptions.get(state) {
                own = format!("{own} — {d}").trim_start().to_string();
            }
            if !own.is_empty() {
                line(&format!("state {state}"), own);
            }
            let keys: Vec<String> = spec
                .state_keys
                .get(state)
                .into_iter()
                .flatten()
                .cloned()
                .chain(
                    spec.state_assign
                        .get(state)
                        .into_iter()
                        .flatten()
                        .map(|(k, v)| format!("{k}={v} (assign)")),
                )
                .collect();
            if !keys.is_empty() {
                line(&format!("state {state} keys"), keys.join(" "));
            }
        }
        // Every key the spec declares, subfields too (da-9s98k), as the
        // line would spell it: `-K` a slug key, `-k` a data key.
        let (assigned, slots): (Vec<_>, Vec<_>) = spec
            .declared_keys(None)
            .into_iter()
            .partition(|k| matches!(k.kind, KeyKind::Assign(_)));
        let spell = |k: &datum_core::field_spec::DeclaredKey| {
            let flag = if k.id { "-K" } else { "-k" };
            match &k.kind {
                KeyKind::Required => format!("{flag} {}", k.name),
                KeyKind::Optional => format!("{flag} {}=", k.name),
                KeyKind::Default(v) | KeyKind::Assign(v) => format!("{flag} {}={v}", k.name),
            }
        };
        if !slots.is_empty() || spec.only_listed_keys {
            let keys: Vec<String> = slots.iter().map(spell).collect();
            line(
                "keys",
                format!("{}{}", keys.join(" "), listed(spec.only_listed_keys)),
            );
        }
        let types: Vec<String> = spec
            .subfields
            .iter()
            .filter_map(|(k, s)| {
                let ty = serde_json::to_value(&s.value_type).ok()?;
                (ty != "any").then(|| format!("{k}={}", ty.as_str().unwrap_or_default()))
            })
            .collect();
        if !types.is_empty() {
            line("key types", types.join(" "));
        }
        if !assigned.is_empty() {
            let keys: Vec<String> = assigned.iter().map(spell).collect();
            line("assign", keys.join(" "));
        }
        if let Some(r) = &spec.remainder {
            line("remainder", r.clone());
        }
        if let Some(c) = spec.conflict {
            line("conflict", c.word().into());
        }
        if !spec.key_conflict.is_empty() {
            let keys: Vec<String> = spec
                .key_conflict
                .iter()
                .map(|(k, c)| format!("{k}={}", c.word()))
                .collect();
            line("key conflict", keys.join(" "));
        }
        if !spec.tags.is_empty() {
            line("tags", spec.tags.join(" · "));
        }
        if spec.no_autoalias {
            line("auto-aliases", "off".into());
        }
        if !spec.takes_words.is_empty() {
            line("takes words", spec.takes_words.join(" · "));
        }
        Block {
            field: spec.field.clone(),
            head,
            lines,
        }
    }

    /// The block, each line `was` does not hold marked: `+` new, `~` changed
    /// (`old → new`), `−` gone. With no `was`, the block as it stands.
    fn render(&self, was: Option<&Block>) -> String {
        let head: Vec<&str> = self.head.iter().map(|(_, v)| v.as_str()).collect();
        let mut out = format!(
            "{}  {}
",
            self.field,
            head.join("  ")
        );
        let labels = [&self.head, &self.lines]
            .into_iter()
            .chain(was.into_iter().flat_map(|w| [&w.head, &w.lines]))
            .flatten();
        let width = labels.map(|(l, _)| l.width()).max().unwrap_or(0);
        // A head value that changed gets a line of its own under the head.
        if let Some(was) = was {
            diff(&mut out, &self.head, Some(&was.head), width, false);
        }
        diff(
            &mut out,
            &self.lines,
            was.map(|w| &w.lines[..]),
            width,
            true,
        );
        out
    }
}

/// `now`'s lines against `then`'s, by label, onto `out`; an unchanged one
/// only if `unchanged`.
fn diff(
    out: &mut String,
    now: &[(String, String)],
    then: Option<&[(String, String)]>,
    width: usize,
    unchanged: bool,
) {
    let mut put = |mark: &str, label: &str, value: &str| {
        let pad = " ".repeat(width - label.width());
        out.push_str(&format!("{mark} {label}{pad}  {value}\n"));
    };
    let find = |of: &[(String, String)], label: &str| of.iter().position(|(l, _)| l == label);
    for (label, value) in now {
        match then.map(|t| find(t, label).map(|i| &t[i].1)) {
            Some(None) => put("+", label, value),
            Some(Some(old)) if old != value => put("~", label, &format!("{old} → {value}")),
            _ if unchanged => put(" ", label, value),
            _ => {}
        }
    }
    for (label, value) in then.unwrap_or_default() {
        if find(now, label).is_none() {
            put("−", label, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use datum_core::db::Db;
    use datum_core::time::now_timestamp;
    use serde_json::json;

    #[test]
    fn cmd_spec_set_flag_flow_gives_each_state_its_word() {
        let db = Db::open_in_memory().unwrap();

        // spec mood --verb switch --states happy,sad \
        //               --color green --id-template "%field%:%state%"
        let args = SpecSetArgs {
            field: "mood".to_string(),
            from_json: None,
            verb: Some("switch".to_string()),
            states: Some(vec!["happy".to_string(), "sad".to_string()]),
            color: Some("green".to_string()),
            state_colors: vec!["happy=00ff00".to_string()],
            state_descriptions: vec![],
            id_template: Some("%field%:%state%".to_string()),
            description: None,
            track: true,
            ignore: false,
            id_keys: vec![],
            data_keys: vec![],
            no_autoalias: None,
            y: None,
            height: None,
            z_index: None,
            only_listed_keys: None,
            only_listed_states: None,
            remainder: None,
            ..Default::default()
        };
        spec_set(args, &db).unwrap();

        let spec = db.load_spec("mood").unwrap().unwrap();
        assert_eq!(spec.id_template.as_deref(), Some("%field%:%state%"));
        assert_eq!(spec.color, Some(resolve("green", "mood").unwrap()));
        let states = spec.allowed_states.as_ref().unwrap();
        assert!(states.contains(&"happy".to_string()) && states.contains(&"sad".to_string()));
        // da-2sr, da-2pbvd: --track on `setup` leaves the field tracked; the
        // spec itself carries no tracked/ignored bits.
        let mood_tracked = db.get_tracked_fields(now_timestamp()).unwrap();
        let mood_row = mood_tracked.iter().find(|f| f.field == "mood").unwrap();
        assert!(!mood_row.ignored);

        // Each state is a word, read live from the spec (da-oklbf).
        let happy = db.lookup_alias("happy").unwrap().unwrap();
        assert_eq!(happy.expands_to, "change mood happy");
        let sad = db.lookup_alias("sad").unwrap().unwrap();
        assert_eq!(sad.expands_to, "change mood sad");

        // Dropping "sad" from the states list drops its word.
        let args2 = SpecSetArgs {
            field: "mood".to_string(),
            from_json: None,
            verb: None,
            states: Some(vec!["happy".to_string()]),
            color: None,
            state_colors: vec![],
            state_descriptions: vec![],
            id_template: None,
            description: None,
            track: false,
            ignore: false,
            id_keys: vec![],
            data_keys: vec![],
            no_autoalias: None,
            y: None,
            height: None,
            z_index: None,
            only_listed_keys: None,
            only_listed_states: None,
            remainder: None,
            ..Default::default()
        };
        spec_set(args2, &db).unwrap();
        assert!(db.lookup_alias("sad").unwrap().is_none());
        assert!(db.lookup_alias("happy").unwrap().is_some());
    }

    /// `--no-autoalias` takes the field's and its states' words off; an
    /// alias list sent in a spec, as an older datum stored one, is read
    /// past (da-oklbf), so the person's words are their own aliases.
    #[test]
    fn no_autoalias_flag_takes_the_words_off_and_a_sent_list_is_read_past() {
        let db = Db::open_in_memory().unwrap();
        let set = |args: SpecSetArgs| spec_set(args, &db).unwrap();
        set(SpecSetArgs {
            field: "sleep".into(),
            verb: Some("start".into()),
            states: Some(vec!["deep".into()]),
            ..Default::default()
        });
        assert!(db.lookup_alias("sleep").unwrap().is_some());
        assert!(db.lookup_alias("deep").unwrap().is_some());
        assert!(db.lookup_alias("sleepe").unwrap().is_none(), "no <field>e");

        set(SpecSetArgs {
            field: "sleep".into(),
            no_autoalias: Some(true),
            ..Default::default()
        });
        assert!(db.lookup_alias("sleep").unwrap().is_none());
        assert!(db.lookup_alias("deep").unwrap().is_none());

        let mut spec = serde_json::to_value(db.load_spec("sleep").unwrap().unwrap()).unwrap();
        spec["derived_aliases"] = json!([{"state": "zz", "expands_to": "start sleep"}]);
        set(SpecSetArgs {
            field: "sleep".into(),
            from_json: Some(spec.to_string()),
            ..Default::default()
        });
        assert!(db.lookup_alias("zz").unwrap().is_none());
        let stored = db.spec_entry("sleep").unwrap().unwrap().data.unwrap();
        assert!(stored.get("derived_aliases").is_none(), "{stored}");
    }

    #[test]
    fn cmd_spec_set_empty_state_value_clears_entry() {
        let db = Db::open_in_memory().unwrap();

        // Set a color and a description for the same state...
        spec_set(
            SpecSetArgs {
                field: "mood".to_string(),
                verb: Some("switch".to_string()),
                state_colors: vec!["happy=00ff00".to_string()],
                state_descriptions: vec!["happy=joyful".to_string()],
                ..Default::default()
            },
            &db,
        )
        .unwrap();
        let spec = db.load_spec("mood").unwrap().unwrap();
        assert_eq!(
            spec.state_colors.get("happy").map(String::as_str),
            Some("#00ff00")
        );
        assert_eq!(
            spec.state_descriptions.get("happy").map(String::as_str),
            Some("joyful")
        );

        // ...then clear both via the empty-VALUE convention.
        spec_set(
            SpecSetArgs {
                field: "mood".to_string(),
                state_colors: vec!["happy=".to_string()],
                state_descriptions: vec!["happy=".to_string()],
                ..Default::default()
            },
            &db,
        )
        .unwrap();
        let spec = db.load_spec("mood").unwrap().unwrap();
        assert!(!spec.state_colors.contains_key("happy"));
        assert!(!spec.state_descriptions.contains_key("happy"));
    }

    /// `setup F --json` hands a reader every key already parsed (da-p3hxn), so
    /// the web never splits a spelling: an assign, which no list spells,
    /// is `brand` of kind assign; a state's own key is in its state's list
    /// alone.
    #[test]
    fn spec_json_carries_the_keys_parsed() {
        let mut spec = FieldSpec::new("mood", datum_core::action::Action::Switch);
        spec.id_keys = vec!["day".into()];
        spec.data_keys = vec!["size=".into(), "temp=hot".into()];
        spec.assign.insert("brand".into(), "acme".into());
        spec.state_keys.insert("sad".into(), vec!["reason".into()]);
        let shown = serde_json::to_value(spec_json(&spec)).unwrap();
        let key =
            |name: &str, kind: &str, id: bool| json!({"name": name, "kind": kind, "in_slug": id});
        let mut temp = key("temp", "default", false);
        temp["value"] = "hot".into();
        let mut brand = key("brand", "assign", false);
        brand["value"] = "acme".into();
        let field = vec![
            key("day", "required", true),
            key("size", "optional", false),
            temp,
            brand,
        ];
        assert_eq!(shown["keys"], JsonValue::from(field.clone()));
        let mut sad = field;
        sad.insert(3, key("reason", "required", false));
        assert_eq!(shown["keys_by_state"], json!({"sad": sad}));
        assert_eq!(shown["data_keys"], json!(["size=", "temp=hot"]));
    }
}
