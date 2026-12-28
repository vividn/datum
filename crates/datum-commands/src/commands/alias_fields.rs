//! The fields an alias relates to (`alias list --field`, da_xd6shjmp): its
//! expansion is read as a line is, through aliases, sides and the parser,
//! and each command says which of its words are fields. A word that is a
//! state, a value or a part of another is none.

use anyhow::{bail, ensure, Result};
use datum_core::{
    db::Db,
    field_spec::{contains_template, Related},
    ids::{contains_wildcard, resolve_quickid_all},
};
use datum_parse::{
    alias::{expand_into_sides, max_placeholder, shell_split},
    cli::MetaCommand,
    input::split_key_value,
    ParseError,
};

use super::helpers::{id_field_named, id_list, read_field};
use crate::args::*;

/// What `expansion` relates to. What can't be told before it runs is said in
/// [`Related::unresolved`], beside the fields that can.
pub(super) fn related(expansion: &str, db: &Db) -> Related {
    let mut found = Related::default();
    let line = |words: Vec<String>| [vec!["datum".to_string()], words].concat();
    let sides = expand_into_sides(line(shell_split(expansion)), &DbAliasResolver::new(db));
    let sides = sides.map(|e| e.sides).unwrap_or_else(|e| {
        found.unresolved = Some(e.to_string());
        Vec::new()
    });
    for side in sides {
        let fields = match datum_parse::parse_argv(&line(side)) {
            Ok(cli) => fields_of(cli.command, db),
            // A page of text is about no field.
            Err(
                ParseError::HelpRequested(_)
                | ParseError::ManRequested(_)
                | ParseError::GrammarRequested(_)
                | ParseError::VersionRequested,
            ) => continue,
            Err(e) => Err(e.into()),
        };
        for field in fields.unwrap_or_else(|e| {
            found.unresolved.get_or_insert(e.to_string());
            Vec::new()
        }) {
            if max_placeholder(std::slice::from_ref(&field)) > 0
                || contains_template(&field)
                || contains_wildcard(&field)
            {
                let why = format!("the field '{field}' is filled in when it runs");
                found.unresolved.get_or_insert(why);
            } else if !found.fields.contains(&field) {
                found.fields.push(field);
            }
        }
    }
    found
}

fn fields_of(mut command: Command, db: &Db) -> Result<Vec<String>> {
    crate::cmd::resolve_read_fields(&mut command, db)?;
    Ok(match command {
        Command::Occur(a)
        | Command::Start(a)
        | Command::Stop(a)
        | Command::Switch(a)
        | Command::Add(a)
        | Command::Note(a)
        | Command::AllDay(a) => vec![log_field(&a, db)?],
        Command::Tail(a) | Command::Head(a) => a.fields,
        Command::Now(a) => a.fields,
        Command::Grep(a) => a.fields,
        Command::Count(a) => a.fields,
        Command::Ids(a) => a.fields,
        Command::Fields(a) => a.fields,
        Command::States(a) => a.fields,
        Command::Dayview(a) => a.fields,
        Command::Nowview(a) => a.fields,
        Command::Export(a) => a.fields,
        Command::Import(a) => a.field.into_iter().collect(),
        Command::Stats(a) if a.pool.is_empty() => (a.selector.iter())
            .map(|s| s.split(':').next().unwrap_or(s).to_string())
            .collect(),
        Command::Stats(a) => a.pool,
        Command::Track(a)
        | Command::Ignore(a)
        | Command::Attend(a)
        | Command::Spec(SpecCommand::Set(a)) => (a.field.split(','))
            .chain(a.relative_to.as_deref())
            .chain(a.state_lookup_field.as_deref())
            .filter(|f| !f.is_empty())
            .map(String::from)
            .collect(),
        Command::Finish(a) => {
            ensure!(a.field_keys.is_empty(), BUILT);
            a.field.split(',').map(String::from).collect()
        }
        Command::Spec(SpecCommand::Show { field, .. } | SpecCommand::Delete { field, .. })
        | Command::Meta(MetaCommand::Add { field, .. } | MetaCommand::Show { field }) => {
            vec![field]
        }
        Command::Flag(a) => vec![a.field],
        Command::Rename(a) => a.field.map_or_else(|| vec![a.old, a.new], |f| vec![f]),
        Command::Get(a) if a.id_or_slug.is_none() && !a.matchers.is_empty() => Vec::new(),
        Command::Get(a) => entry_fields(a.id_or_slug.as_deref(), db)?,
        Command::Edit(a) => entry_fields(a.id_or_slug.as_deref(), db)?,
        Command::Delete(a) => entry_fields(a.id_or_slug.as_deref(), db)?,
        Command::Update(a) | Command::Merge(a) | Command::Rekey(a) => {
            let mut fields = entry_fields(a.id_or_slug.as_deref(), db)?;
            fields.extend(field_key(&a.rest));
            fields
        }
        Command::Retime(a) => match a.field {
            Some(field) => vec![field],
            None => entry_fields(a.slug.as_deref(), db)?,
        },
        Command::Revert(a) => entry_fields(Some(&a.id_or_slug), db)?,
        Command::History(a) => entry_fields(Some(&a.id_or_slug), db)?,
        Command::Why(a) => entry_fields(Some(&a.id_or_slug), db)?,
        Command::Reparse(a) => entry_fields(Some(&a.hids.join(",")), db)?,
        Command::Conflicts(ConflictsCommand::Resolve(a)) => entry_fields(Some(&a.hid), db)?,
        Command::View(a) if !a.list => bail!("a query's fields are not read"),
        Command::Script(_) | Command::Readline(_) | Command::Alias(AliasCommand::Set { .. }) => {
            bail!("it holds other lines, whose fields are not read")
        }
        // No field is among their words, but a sync filter's.
        _ => Vec::new(),
    })
}

const BUILT: &str = "-F builds the field's name when it runs";

/// The value of the last `field=` among `words`, which wins over the word in
/// the field's place.
fn field_key(words: &[String]) -> Option<String> {
    (words.iter().rev())
        .find_map(|w| split_key_value(w).filter(|(k, _)| *k == "field"))
        .map(|(_, v)| v.to_string())
}

/// The field a log line writes: `field=`, else its first word that is no key.
fn log_field(a: &LogArgs, db: &Db) -> Result<String> {
    ensure!(a.field_keys.is_empty(), BUILT);
    let words = [std::slice::from_ref(&a.field_or_verb), &a.rest].concat();
    let bare = |w: &&String| !w.is_empty() && split_key_value(w).is_none();
    let Some(field) = field_key(&words).or_else(|| words.iter().find(bare).cloned()) else {
        bail!("its field is typed after it");
    };
    Ok(super::log_core::written_field(db, &field, a.setup)?.unwrap_or(field))
}

/// The fields of the entries `list` names: a field, a slug's or a selector's
/// (`coffee:_`), or that of an entry there now by its hid.
fn entry_fields(list: Option<&str>, db: &Db) -> Result<Vec<String>> {
    let mut fields = Vec::new();
    for token in id_list(db, list.unwrap_or("_LAST")) {
        if let Some(field) = id_field_named(db, token)? {
            fields.push(field);
        } else if let Some((field, _)) = token.split_once(':').filter(|_| !token.starts_with('_')) {
            let mut field = field.to_string();
            read_field(db, &mut field)?;
            fields.push(field);
        } else {
            let entries = match token.starts_with('_') || contains_wildcard(token) {
                true => Vec::new(),
                false => resolve_quickid_all(db, token)?,
            };
            ensure!(
                !entries.is_empty(),
                "the entry '{token}' is known only when it runs"
            );
            fields.extend(entries.into_iter().map(|e| e.field));
        }
    }
    Ok(fields)
}
