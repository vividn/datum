//! `datum track <field>` / `datum ignore <field>` — `setup F … --track` /
//! `--ignore` (da-ijf3p), and `datum attend <field>`: the TRACK row, echoed
//! ATTEND, that ends a field's ignoring (da_d2hmrs7h).

use anyhow::Result;
use datum_core::{
    action::Action,
    db::{Db, IGNORED_STATE_VALUE},
    entry::{Entry, Verb},
    field_spec::{verb_choice, VERB_CHOICES_TEXT, VERB_NAMES_TEXT},
    shape::{is_finished_state, is_ignored_state, FINISHED_STATE_VALUE},
    time::{DatumTime, DefaultDirection, TimeCtx},
    timezone_field::TIMEZONE_FIELD,
    track::track_entry,
};

use super::log_core::zone_name;
use crate::args::{FinishArgs, SpecCommand, SpecSetArgs};
use crate::config::client_id;
use crate::render::{
    self,
    action::{RenderContext, Surface},
    show_action_with_context, Outcome, OutputArgs,
};
use datum_parse::input::data_args::DataArgs;
use datum_parse::input::{Show, TimeArgs};
use datum_parse::spec_keys::parse_key_decl;

/// `--verb V` read, or refused naming the four and where they are explained.
pub(crate) fn parse_verb(raw: &str) -> Result<Action> {
    verb_choice(raw).ok_or_else(|| {
        anyhow::anyhow!(
            "invalid --kind '{raw}' — must be one of: {VERB_NAMES_TEXT} \
             (`datum help logging` says what each is)"
        )
    })
}

/// The verb `field` should be declared with, given an explicit `--verb`
/// and whatever the database already knows.
///
/// The order is: what the user said, then what the spec already says,
/// then what the log implies — read ONCE and written down, so the
/// decision stops depending on the log. A field with none of the three
/// has nothing to infer from, and the user is asked (da-c8mh).
pub fn resolve_verb(field: &str, requested: Option<&str>, db: &Db) -> Result<Action> {
    // da-yw6o2: reserved, and a switch whatever is asked.
    if field == TIMEZONE_FIELD {
        return match requested.map(parse_verb).transpose()? {
            None | Some(Action::Switch) => Ok(Action::Switch),
            Some(_) => anyhow::bail!("'{field}' is a change"),
        };
    }
    if let Some(raw) = requested {
        return parse_verb(raw);
    }
    if let Some(spec) = db.load_spec(field)? {
        return Ok(spec.verb);
    }
    db.verb_from_field_log(field)?.ok_or_else(|| {
        anyhow::anyhow!(
            "'{field}' is new — say what a press of it means: --kind {VERB_CHOICES_TEXT}"
        )
    })
}

/// Whether tracking `field` at `now` ends an ignoring, and so writes its
/// TRACK row (da_d2hmrs7h). Any other field, a new one too, gets its spec
/// and no row, which would change nothing.
pub(crate) fn ends_ignoring(db: &Db, field: &str, now: &DatumTime) -> Result<bool> {
    // da-yw6o2: `timezone` holds what is logged to it, and no TRACKED.
    Ok(field != TIMEZONE_FIELD && ignored_at(db, field, now)?)
}

/// `track F [CHANGES]` / `ignore F [CHANGES]` (da-ijf3p): `setup F [CHANGES]
/// --track` / `--ignore`, but for `F` alone on a field with a spec, which
/// writes the status only and leaves the spec as it is. `ignore F` alone
/// on a field with none writes its row too, and declares nothing: hiding a
/// field asks for no verb (vremya, 10-16; vividn to rule).
///
/// `F` may be a list, `a,b,c`: one write each, in that order, each echoed
/// as alone (da-klzka). Every name is checked first, and the rows they
/// would get are written and rolled back, so a list with one refused writes
/// nothing.
///
/// `attend` is `track` of a field that is there: it declares none, and a
/// name no entry or spec holds is refused.
pub fn status(args: SpecSetArgs, attend: bool, db: &Db) -> Result<()> {
    let fields: Vec<String> = args.field.split(',').map(String::from).collect();
    let now = status_time(&args.time)?;
    let mut rows = Vec::new();
    for (i, field) in fields.iter().enumerate() {
        anyhow::ensure!(
            !attend
                || db.load_spec(field)?.is_some()
                || !db.entries_for_field(field, Some(1))?.is_empty(),
            "no field '{field}' to attend; `datum track {field}` starts one"
        );
        check_new(field, &args, db)?;
        // Where `status_one` saves a spec, the merge refuses what the name's
        // own spec does (da-axcwu), and a template may tie another. One name
        // needs no asking ahead, and an `--icon` from a pipe reads only once.
        if fields.len() > 1
            && (!bare(&args) || args.track && !attend && db.load_spec(field)?.is_none())
        {
            let one = SpecSetArgs {
                field: field.clone(),
                ..args.clone()
            };
            super::spec::merged(&one, db, &|_| ())?;
            db.refuse_tying_template(field, &fields[..i])?;
        }
        let writes = if args.ignore {
            !ignored_at(db, field, &now)?
        } else {
            ends_ignoring(db, field, &now)?
        };
        if writes {
            // Stands in for a TRACK row too: the same field and instant.
            rows.push(ignored_entry(field, now.clone(), client_id()?));
        }
    }
    db.check_new_entries(rows)?;
    for field in fields {
        status_one(
            SpecSetArgs {
                field,
                ..args.clone()
            },
            attend,
            db,
        )?;
    }
    Ok(())
}

fn ignored_at(db: &Db, field: &str, at: &DatumTime) -> Result<bool> {
    Ok(db
        .state_at(field, at.timestamp())?
        .is_some_and(|s| is_ignored_state(&s)))
}

/// A name no entry or spec holds yet is a name being chosen: asked before
/// anything of a list is written.
fn check_new(field: &str, args: &SpecSetArgs, db: &Db) -> Result<()> {
    if db.load_spec(field)?.is_some() {
        return Ok(());
    }
    if db.entries_for_field(field, Some(1))?.is_empty() {
        datum_core::slug::validate_field_name(field)?;
        datum_core::slug::validate_new_field_name(field)?;
        if args.track {
            datum_parse::field_name::check_declared(field)?;
        }
    }
    Ok(())
}

/// Nothing set but the field and the status. A flag `SpecSetArgs` gains is
/// a change by this comparison with no edit here.
fn bare(args: &SpecSetArgs) -> bool {
    args.track != args.ignore
        && SpecSetArgs {
            field: args.field.clone(),
            show: args.show,
            track: args.track,
            ignore: args.ignore,
            time: args.time.clone(),
            ..Default::default()
        } == *args
}

fn status_one(args: SpecSetArgs, attend: bool, db: &Db) -> Result<()> {
    let bare = bare(&args);
    let field = &args.field;
    let now = status_time(&args.time)?;
    let entry = if bare && args.track && (attend || db.load_spec(field)?.is_some()) {
        let verb = db.field_verb(field)?;
        ends_ignoring(db, field, &now)?
            .then(|| client_id().map(|c| track_entry(field, verb, now, &c)))
            .transpose()?
    } else if bare && args.ignore {
        // da-t3quu: a typo's IGNORED row is hidden from `fields`.
        super::helpers::note_unseen_field(db, field, "ignoring")?;
        (!ignored_at(db, field, &now)?)
            .then(|| client_id().map(|c| ignored_entry(field, now, c)))
            .transpose()?
    } else {
        return super::spec::spec(SpecCommand::Set(Box::new(args)), db);
    };
    // Nothing if it's already in that status, as `setup --track` (da-2pbvd).
    let Some(mut entry) = entry else {
        if args.show != Show::Json {
            println!("no change");
        } else if let Some(row) = db.entries_for_field(field, Some(1))?.pop() {
            echo(db, &row, Outcome::NoDiff, args.show)?;
        } else if let Some(row) = db.spec_entry(field)? {
            // Only its spec holds the field: the terminal's words, not that entry's (da_3rminq04).
            echo(db, &row, Outcome::NoDiff, args.show)?;
            super::spec::in_place_of_entry("no change");
            let color = render::colors::field_hex(field, db.load_spec(field)?.as_ref());
            render::json_echo::annotate_last("field", field.as_str().into());
            render::json_echo::annotate_last("field_color", color.into());
        }
        return Ok(());
    };
    crate::args::stamp_intent(&mut entry);
    db.insert_entry(&entry)?;
    let _ = datum_core::last_docs::set_last_docs(db, std::slice::from_ref(&entry.hid));
    echo_status(db, &entry, args.show)
}

/// `finish F` (da-udkd3): the FINISHED row, at now or where the time flags
/// place it. A field already finished there gets none, «no change»; a name
/// no entry or spec holds is refused, as is `timezone`. A list is one write,
/// so a list with one refused writes nothing (da-bidys).
pub fn finish(args: FinishArgs, db: &Db) -> Result<()> {
    let now = status_time(&args.time)?;
    let (data, values) = finish_data(&args, &now)?;
    let fields = args
        .field
        .split(',')
        .map(|f| super::log_core::compound_field(f.to_string(), &args.field_keys, &values))
        .collect::<Result<Vec<String>>>()?;
    let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
    for field in &fields {
        anyhow::ensure!(
            *field != TIMEZONE_FIELD,
            "'{field}' is reserved and never finished"
        );
        anyhow::ensure!(
            db.load_spec(field)?.is_some() || !db.entries_for_field(field, Some(1))?.is_empty(),
            "no field '{field}' to finish"
        );
    }
    // `None`: finished there already, or named earlier in the list.
    let mut rows: Vec<Option<Entry>> = Vec::new();
    for (i, field) in fields.iter().enumerate() {
        let finished = fields[..i].contains(field)
            || db
                .state_at(field, now.timestamp())?
                .is_some_and(|s| is_finished_state(&s));
        let client = client_id()?;
        rows.push((!finished).then(|| {
            let mut row = status_entry(field, FINISHED_STATE_VALUE, now.clone(), client);
            row.data = data.clone();
            row
        }));
    }
    rows.iter_mut()
        .flatten()
        .for_each(crate::args::stamp_intent);
    let new: Vec<Entry> = rows.iter().flatten().cloned().collect();
    if !new.is_empty() {
        let hids = db.insert_entries_atomic(new)?;
        let _ = datum_core::last_docs::set_last_docs(db, &hids);
    }
    for row in rows {
        match row {
            Some(row) => echo(db, &row, Outcome::Finish, args.show)?,
            None => println!("no change"),
        }
    }
    Ok(())
}

/// The data a FINISHED row carries (da_8fg82ovh): `-k` slots and `K=V`
/// words read as a log reads them. A key that is a column of the row (its
/// state, time, duration, field) is refused: the finish places those.
/// An `-F` key's value names the field and leaves the data, as a log's
/// does (da_ozl2v3x6); returned beside it for [`compound_field`].
///
/// [`compound_field`]: super::log_core::compound_field
type FieldValues = Vec<(String, Option<String>)>;
fn finish_data(
    args: &FinishArgs,
    now: &DatumTime,
) -> Result<(Option<serde_json::Value>, FieldValues)> {
    let mut data = datum_parse::input::data_args::handle_data_args(&DataArgs {
        data: args.data.clone(),
        verbatim: args.verbatim.clone(),
        keys: args.field_keys.iter().chain(&args.keys).cloned().collect(),
        base: Some(now.clone()),
        time_flags: Some(args.time.clone()),
        ..DataArgs::default()
    })?;
    let kept: Vec<&str> = args.keys.iter().map(|k| parse_key_decl(k).0).collect();
    let values = args
        .field_keys
        .iter()
        .map(|k| parse_key_decl(k).0)
        .filter(|k| !kept.contains(k))
        .map(|k| {
            let v = super::log_core::datum_value_to_slug_string(data.remove(k).as_ref());
            (k.to_string(), (!v.is_empty()).then_some(v))
        })
        .collect();
    let mut held = Some(serde_json::Value::Object(data.clone()));
    super::log_core::extract_reserved_columns(&mut held)?;
    let kept = held.as_ref().and_then(|v| v.as_object());
    let taken: Vec<&String> = data
        .keys()
        .filter(|k| !kept.is_some_and(|o| o.contains_key(*k)))
        .collect();
    anyhow::ensure!(
        taken.is_empty(),
        "finish sets its row's field, state, time and duration: {} is no data of it",
        taken
            .iter()
            .map(|k| format!("{k}="))
            .collect::<Vec<_>>()
            .join(", ")
    );
    Ok((
        (!data.is_empty()).then_some(serde_json::Value::Object(data)),
        values,
    ))
}

/// A status row's echo, as any log's (da-te4id): `ATTEND` or `IGNORE`,
/// over the state change into TRACKED or IGNORED.
pub(crate) fn echo_status(db: &Db, row: &Entry, show: Show) -> Result<()> {
    let ignoring = row.state.as_ref().is_some_and(is_ignored_state);
    let action = if ignoring {
        Outcome::Ignore
    } else {
        Outcome::Create
    };
    echo(db, row, action, show)
}

fn echo(db: &Db, row: &Entry, action: Outcome, show: Show) -> Result<()> {
    let ctx = RenderContext::for_entry(db, row, Surface::Action, None)?;
    show_action_with_context(
        row,
        action,
        super::helpers::registry_for(db, &[&row.field]).as_ref(),
        Some(&ctx),
        &OutputArgs {
            show: match show {
                Show::Json => render::Show::Json,
                _ => render::Show::Default,
            },
            format_string: None,
        },
    );
    Ok(())
}

/// When a status row says the field began being attended or ignored: now, or
/// where the time flags place it (da-l0we0), as `flag` places its moment.
pub(crate) fn status_time(time: &TimeArgs) -> Result<DatumTime> {
    let now = crate::args::window_now().unwrap_or_else(DatumTime::now);
    Ok(time
        .builder(TimeCtx::now().facing(DefaultDirection::NearestDate))?
        .with_timezone(zone_name(time)?)
        .build_now(now.timestamp()))
}

/// The row that ignores `field` from `at` on.
pub(crate) fn ignored_entry(field: &str, at: DatumTime, client: String) -> Entry {
    status_entry(field, IGNORED_STATE_VALUE, at, client)
}

/// The change of `field` into the status `state` at `at`.
fn status_entry(field: &str, state: &str, at: DatumTime, client: String) -> Entry {
    Entry::new_legacy(
        field,
        Verb::Switch,
        Some(serde_json::Value::String(state.to_string())),
        None,
        Some(at),
        None,
        client,
    )
}
