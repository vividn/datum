//! Command dispatch and argument → Entry conversion.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use datum_core::{
    db::{Collision, Db, InsertOutcome},
    entry::Entry,
    field_spec::{self, InterpolationContext},
};
use datum_parse::cli::{DebugCommand, MetaCommand};

use crate::{
    args::{
        AliasCommand, Cli, Command, ConfigCommand, ConflictsCommand, DbCommand, KitCommand,
        LogArgs, SpecCommand, SyncCommand,
    },
    commands::{log_core::show_outcome, render_helpers::build_render_contexts},
    render::OutputArgs,
};

/// Drive a raw argv through the unified comma-split-first pipeline
/// against `db`. Goes through the same
/// [`crate::args::parse_invocation_with_db`] entry point as the binary,
/// so test coverage at this layer exercises the same call graph that
/// `main.rs` runs at runtime — no parallel "tests-only" path.
pub fn dispatch_argv(argv: Vec<String>, db: &Db) -> Result<()> {
    let invocation = crate::args::parse_invocation_with_db(argv, db)?;
    dispatch_invocation(invocation, db)
}

/// Dispatch a parsed [`crate::args::Invocation`]. Single-row invocations
/// route through [`dispatch`]; multi-row invocations open the
/// multi-collector window, run each pre-parsed side, then atomically
/// commit the buffered entries with shared-occur-time normalization
/// and same-field merge.
///
/// Failure path: if any side fails during dispatch, the multi-collector
/// is drained and the error propagates — the atomic commit never runs,
/// so nothing is written.
pub fn dispatch_invocation(invocation: crate::args::Invocation, db: &Db) -> Result<()> {
    dispatch_whole(invocation, db, true)
}

/// [`dispatch_invocation`] on a `--dry-run`'s throwaway copy, where nothing
/// lands, so any side may be on a line of several (da-wlydx).
pub fn dispatch_on_copy(invocation: crate::args::Invocation, db: &Db) -> Result<()> {
    dispatch_whole(invocation, db, false)
}

fn dispatch_whole(invocation: crate::args::Invocation, db: &Db, lands: bool) -> Result<()> {
    crate::render::json_echo::scope(|| match invocation {
        crate::args::Invocation::Single(cli) => dispatch(cli, db),
        crate::args::Invocation::Multi {
            sides, side_argvs, ..
        } => {
            if lands {
                refuse_unbuffered_side(&sides, side_argvs)?;
            }
            datum_core::undo_log::scope(|| dispatch_line(sides, db))
        }
    })
}

/// da-ujy4x: a line of several is one write, which only a log and a `flag`
/// wait for. Any other write, a log's `-u` too, lands as its side runs and
/// would stay when another side failed, so it is refused before any side runs.
fn refuse_unbuffered_side(sides: &[Cli], argvs: Vec<Vec<String>>) -> Result<()> {
    for (cli, argv) in sides.iter().zip(argvs) {
        let (waits, undo) = match (&cli.command, logged(&cli.command)) {
            (_, Some(a)) => (!a.undo, a.undo),
            (Command::Flag(_), _) => (true, false),
            (c, _) => (writes_nothing(c), false),
        };
        if !waits {
            let (argv, _) = crate::config::split_off_global_db_flag(argv);
            // `--show` may stand before the command, which is what to name.
            let mut words = argv.iter().skip(1);
            let named = words.find(|w| datum_parse::help::find_command(w).is_some());
            let word = if undo {
                "-u"
            } else {
                named.unwrap_or(&argv[1])
            };
            // da-3is8o: only a native build has `script` to advise.
            let script = if cfg!(feature = "native") {
                " (`datum help script`: --atomic lands several lines as one)"
            } else {
                ""
            };
            anyhow::bail!(
                "`{word}` writes as it runs, so it is a line of its own, not a side of a line of \
                 several: nothing was written. Run it by itself{script}"
            );
        }
    }
    Ok(())
}

/// The arguments of a log command, any of them.
fn logged(command: &Command) -> Option<&LogArgs> {
    match command {
        Command::Occur(a)
        | Command::Start(a)
        | Command::Stop(a)
        | Command::Switch(a)
        | Command::Add(a)
        | Command::Note(a)
        | Command::AllDay(a) => Some(a),
        _ => None,
    }
}

/// da-cxmeb: a `--alias` name that would be refused is refused before anything
/// is written, and a dry run says so too.
fn refuse_alias(name: &str, overwrite: bool, db: &Db) -> Result<()> {
    crate::commands::alias::new_user_alias(name, String::new(), overwrite, db)
        .context("nothing was written")?;
    Ok(())
}

/// da-wmzd4: a side's `--alias` names the whole line, so it is saved once the
/// line has written, and a line that fails saves none.
fn dispatch_line(sides: Vec<Cli>, db: &Db) -> Result<()> {
    use crate::commands::alias::record_inline_alias;
    let aliases: BTreeMap<String, (bool, bool)> = sides
        .iter()
        .filter_map(|cli| logged(&cli.command))
        .filter_map(|a| Some((a.alias_name.clone()?, (a.alias_overwrite, a.dry_run))))
        .collect();
    for (name, &(overwrite, _)) in &aliases {
        refuse_alias(name, overwrite, db)?;
    }
    let line = raw_argv();
    dispatch_multi_sides(sides, db)?;
    for (name, (overwrite, dry_run)) in aliases {
        if !dry_run {
            record_inline_alias(Some(name), overwrite, &line, db)?;
        }
    }
    Ok(())
}

/// The line as typed, before alias expansion and less the binary's name.
fn raw_argv() -> Vec<String> {
    crate::args::peek_intent_context()
        .map(|ctx| ctx.raw_argv)
        .unwrap_or_default()
}

fn dispatch_multi_sides(sides: Vec<Cli>, db: &Db) -> Result<()> {
    crate::args::begin_multi_collector();

    let run_sides = || -> Result<()> {
        for (side, cli) in sides.into_iter().enumerate() {
            crate::args::set_side(side);
            // A name of an array says which one failed (da-p2ro6): the rest
            // of the line is every name's.
            let named = cli.command.log_args().filter(|l| l.in_array);
            let named = named.map(|l| l.field_or_verb.clone());
            dispatch(cli, db).map_err(|e| match named {
                Some(field) => e.context(format!("{field}: nothing was written")),
                None => e,
            })?;
        }
        Ok(())
    };

    let result = run_sides();
    let collected = crate::args::end_multi_collector().unwrap_or_default();
    // da-4t9mt: THE WINDOW IS OVER HERE, BY EVERY EXIT — so its buffered
    // declarations are taken here, beside the entries, and never left in
    // the thread-local for a later dispatch to read. They are written as
    // specs further down, only once `insert_entries_atomic` has
    // committed; if it fails, this local is simply dropped.
    //
    // ⚠ Draining CONDITIONALLY on `result` would not do, and looked as
    // though it did: the collision in
    // `a_failed_window_does_not_suppress_a_later_single_log` happens in
    // the atomic insert BELOW, after `result?`, so `run_sides()` returns
    // Ok and an `if result.is_err()` drain never fires. Taking it
    // unconditionally is what makes "a buffer must not outlive its
    // window" true rather than nearly true.
    let declared = crate::args::take_pending_declarations();
    result?;

    if collected.is_empty() {
        // No side produced a write-able entry (e.g. all sides were
        // non-logging verbs like `tail`). Nothing to do.
        return Ok(());
    }

    // A side that states its time keeps it, as its flags are scoped to it
    // (da-gh0 Rule 4, da-x34md); every other timed side takes the leftmost
    // timed side's. We rebuild slug and content_hash for any side whose
    // at changed so the identity columns reflect the shared time.
    let own_time: Vec<bool> = collected.iter().map(|(_, _, own, ..)| *own).collect();
    let (entries, sides): (Vec<_>, Vec<_>) = collected
        .into_iter()
        .map(|(e, o, _, c, remark)| (e, (o, c, remark)))
        .unzip();
    let normalized = normalize_shared_at(entries, &own_time);
    refuse_shared_flag(&normalized)?;

    // da-dayk: a merged row renders by its leftmost side's flags, and meets
    // an entry it lands on by the first side that names how, else the field's
    // (da-nsn52).
    let groups = by_group(&normalized, &sides);
    // A merged row is a remark only if every side of it is (da-hfgst).
    let group_echoes: Vec<(OutputArgs, bool)> = groups
        .iter()
        .map(|g| (g[0].0.clone(), g.iter().all(|s| s.2)))
        .collect();
    let how: Vec<Option<Collision>> = groups
        .iter()
        .map(|g| {
            let named = g.iter().find(|(_, c, _)| matches!(c, Some((true, _))));
            named.unwrap_or(&g[0]).1.clone().map(|(_, how)| how)
        })
        .collect();

    // da-z9efl: `switch f a , switch f TRACKED` merges into one parallel
    // state, which no side held alone; so may two sides' `following_state`.
    for e in datum_core::db::merge_same_field_groups(normalized.clone()) {
        for s in [&e.state, &e.following_state].into_iter().flatten() {
            if let Some(msg) = datum_core::shape::parallel_sentinel_error(s) {
                anyhow::bail!(msg);
            }
        }
    }

    // The sides only buffered: this commit is the write (da-wlbyx).
    let before = db.conn().total_changes();
    let outcomes = db.insert_sides_atomic(normalized, &how)?;
    // Each row keeps its own flags, a failed load or not.
    let landed: Vec<(InsertOutcome, Entry, (OutputArgs, bool))> = outcomes
        .into_iter()
        .zip(group_echoes)
        .filter_map(|(outcome, echo)| match db.get_entry(outcome.slug()) {
            Ok(entry) => Some((outcome, entry, echo)),
            Err(err) => {
                eprintln!(
                    "warning: could not load the written entry {}: {err}",
                    outcome.slug()
                );
                None
            }
        })
        .collect();
    let hids: Vec<_> = landed.iter().map(|(_, e, _)| e.hid.clone()).collect();
    if !hids.is_empty() {
        let _ = datum_core::last_docs::set_last_docs(db, &hids);
    }
    // da-gvcen: the rows are committed, so the fields they declared exist
    // and their specs may be written. Past the `?` above on purpose — a
    // failed window writes no spec, which is the both-or-neither property
    // da-c8mh's atomic pair used to give for free. `declared` was taken
    // when the window closed.
    for (field, action) in declared {
        crate::commands::helpers::save_track_spec(db, &field, action)?;
    }
    // da-dayk: every row is echoed as a single log's is, with the per-group
    // `OutputArgs` so `--show none` (and friends) still silence as expected.
    render_multi(db, &landed);
    warn_if_stale(db, Some(before));

    Ok(())
}

/// da-ak20j: field and instant name one entry, so a flag beside another side
/// there would merge into it, its words that entry's state and the flag lost.
/// The same flag twice (`flag a,a`) is still one.
fn refuse_shared_flag(entries: &[Entry]) -> Result<()> {
    let at = |e: &Entry| (e.field.clone(), e.at.as_ref().map(|t| t.utc));
    for flag in entries.iter().filter(|e| crate::commands::flag::is_flag(e)) {
        let shared = entries.iter().any(|e| {
            at(e) == at(flag) && !(crate::commands::flag::is_flag(e) && e.state == flag.state)
        });
        if shared {
            anyhow::bail!(
                "a flag is an entry of its own, and another side of this line writes {0} at its \
                 instant: nothing was written. Give the flag a time of its own (`-t`) or run \
                 `datum flag {0}` by itself",
                flag.field
            );
        }
    }
    Ok(())
}

/// Each side's `items`, grouped as
/// [`datum_core::db::merge_same_field_groups`] groups its entries: by the same
/// key, in first-appearance order, which is the order
/// [`datum_core::db::Db::insert_sides_atomic`] writes and returns.
fn by_group<'a, T>(entries: &[Entry], items: &'a [T]) -> Vec<Vec<&'a T>> {
    let mut keys = Vec::new();
    let mut groups: Vec<Vec<&T>> = Vec::new();
    for (entry, item) in entries.iter().zip(items) {
        let key = datum_core::db::merge_group_key(entry);
        match keys.iter().position(|k| *k == key) {
            Some(i) => groups[i].push(item),
            None => {
                keys.push(key);
                groups.push(vec![item]);
            }
        }
    }
    groups
}

/// da-dayk: echo every row of a line of several. `RenderContext`s are
/// batch-built so we share one state-history probe per field instead of N
/// point probes.
fn render_multi(db: &Db, landed: &[(InsertOutcome, Entry, (OutputArgs, bool))]) {
    if landed.is_empty() {
        return;
    }
    let entries: Vec<Entry> = landed.iter().map(|(_, e, _)| e.clone()).collect();
    let registry = crate::commands::helpers::registry_of(db, &entries);
    let contexts = build_render_contexts(&entries, db);
    for (idx, (outcome, entry, (output, remark))) in landed.iter().enumerate() {
        if crate::commands::flag::is_flag(entry) {
            crate::commands::flag::print_flag(entry);
            continue;
        }
        let mut ctx = contexts.get(idx).cloned().unwrap_or_default();
        ctx.remark = *remark;
        show_outcome(outcome, entry, registry.as_ref(), &ctx, output);
    }
}

/// Give every timed entry whose side stated no time of its own (`own_time`)
/// the leftmost timed entry's `at`; a side that stated one keeps it
/// (da-gh0 Rule 4, da-x34md), and an untimed entry stays untimed
/// (da-fz5v7). Slug and content_hash both depend on
/// at, so they are rebuilt whenever we change the time. Entries with a non-templated
/// slug get the default `<field>:<timestamp>` rebuild; entries
/// carrying an `id_structure` template are re-interpolated against
/// the post-mutation state via [`datum_core::field_spec::interpolate`].
///
/// da-gvcen: every row here is a side's own entry. A first log used to
/// hand the collector a second, TRACK row to place a millisecond ahead of
/// the shared instant; it now declares its field in its own
/// `following_state`, so there is one kind of row to move.
fn normalize_shared_at(
    mut entries: Vec<datum_core::entry::Entry>,
    own_time: &[bool],
) -> Vec<datum_core::entry::Entry> {
    let Some(shared) = entries.iter().find_map(|e| e.at.clone()) else {
        return entries;
    };
    for (entry, &own) in entries.iter_mut().zip(own_time) {
        if own || entry.at.as_ref().is_none_or(|t| t.utc == shared.utc) {
            continue;
        }
        entry.at = Some(shared.clone());
        // da-ivld: every entry now carries an id_structure; rebuild the
        // slug as `<field>:<body>` where body = interpolate(id_structure).
        if let Some(tmpl) = entry.id_structure.clone() {
            let ctx = InterpolationContext::from_entry(entry);
            let body = field_spec::interpolate(&tmpl, &ctx, ":");
            entry.slug = datum_core::ids::Slug(format!("{}:{}", entry.field, body));
        } else {
            entry.slug =
                datum_core::entry::build_slug(&entry.field, Some(&shared), &entry.create_time);
        }
        entry.content_hash = entry.expected_content_hash();
    }
    entries
}

/// Does `command` only read the database?
pub fn only_reads(command: &Command) -> bool {
    matches!(
        command,
        Command::Tail(_)
            | Command::Head(_)
            | Command::Now(_)
            | Command::Get(_)
            | Command::History(_)
            | Command::Why(_)
            | Command::Grep(_)
            | Command::Check(_)
            | Command::Count(_)
            | Command::Stats(_)
            | Command::Ids(_)
            | Command::Fields(_)
            | Command::States(_)
            | Command::Dayview(_)
            | Command::Nowview(_)
            | Command::View(_)
            | Command::Export(_)
            | Command::Kit(KitCommand::List | KitCommand::Export(_) | KitCommand::Show { .. })
            | Command::Db(DbCommand::Backup(_) | DbCommand::Attachment(Some(_)))
            | Command::Spec(SpecCommand::List { .. } | SpecCommand::Show { .. })
            | Command::Alias(AliasCommand::List { .. } | AliasCommand::Show { .. })
            | Command::Sync(SyncCommand::Status { .. } | SyncCommand::Grid { .. })
    )
}

/// Does `command` write nothing at all? Then a dry run has nothing to show,
/// and it may be a side of a line of several.
pub fn writes_nothing(command: &Command) -> bool {
    match command {
        Command::Db(DbCommand::Backup(_)) => false,
        Command::Db(DbCommand::Config(a)) => a.value.is_none(),
        Command::Db(DbCommand::Attachment(hash)) => hash.is_some(),
        // It signs the baselines a sync would, and changes no entry.
        Command::Db(DbCommand::OpsExport(_)) => true,
        Command::Check(a) => !a.fix,
        c => {
            only_reads(c)
                || matches!(
                    c,
                    Command::Db(DbCommand::Info(_))
                        | Command::Debug(DebugCommand::Ops(_))
                        | Command::Completions(_)
                        | Command::Spec(SpecCommand::Premade { .. })
                        | Command::Config(ConfigCommand::Show(_))
                        | Command::Conflicts(ConflictsCommand::List(_))
                        | Command::Meta(MetaCommand::Show { .. })
                        | Command::Sync(
                            SyncCommand::Members { .. }
                                | SyncCommand::AdminList { .. }
                                | SyncCommand::Relay { set: None }
                        )
                )
        }
    }
}

pub fn dispatch(cli: Cli, db: &Db) -> Result<()> {
    // `--width N` holds for this command's rows (da-ky7m6).
    let _width = cli
        .width
        .map(crate::render::term_layout::WidthOverride::set);
    let _iso = cli.iso_times.then(crate::render::dates::IsoTimes::set);
    // An op is signed by this client's endpoint; the id is read only if one is.
    // The entries' own resolver — `DATUM_CLIENT_ID` first: in the browser the
    // `client_id` file lives and dies with each process, and a new client per
    // process was a new endpoint key per process (da-6kpj5, da-mmkre).
    datum_core::db::set_client_source(|| crate::config::client_id().ok());
    datum_core::db::set_device_source(|| crate::config::device_key().ok());
    let notices = db.sync_notices_unannounced().unwrap_or_default();
    // The `--show json` echo is one document per run, not per entry, so the
    // outermost scope is the one that prints (da-yc9w). Both dispatch entry
    // points open a scope — `datum-cli` reaches `dispatch` directly, while
    // a multi-side run nests one per side.
    let mark = writes_a_batch(&cli.command)
        .then(|| datum_core::last_docs::history_mark(db).ok())
        .flatten();
    let outer = BATCH_MARK.replace(mark);
    // A write reminds a copy whose changes no other device has (da-u10rl); a
    // sync command is itself about syncing, and `sync status` says the rest.
    let watch = (!matches!(cli.command, Command::Sync(_))).then(|| db.conn().total_changes());
    // A command is one action on the undo stack (da-z0zh3), save the ones
    // that walk it and sync, whose writes are no command's own.
    let action = !matches!(
        cli.command,
        Command::Undo(_) | Command::Redo(_) | Command::Sync(_)
    );
    let run = || crate::render::json_echo::scope(|| dispatch_inner(cli, db));
    let result = if action {
        datum_core::undo_log::scope(run)
    } else {
        run()
    };
    stamp_batch(db);
    BATCH_MARK.set(outer);
    warn_if_stale(db, watch);
    crate::commands::sync::warn_new_members(db, &notices);
    result
}

/// After a command that changed the database since `before`, the warning
/// that changes made here have reached no other device for a day (da-u10rl).
fn warn_if_stale(db: &Db, before: Option<u64>) {
    if before.is_some_and(|n| db.conn().total_changes() > n) {
        if let Ok(Some(warning)) = db.sync_stale_warning() {
            eprintln!("{warning}");
        }
    }
}

thread_local! {
    /// Where `entry_history` stood when a batch command began, while it runs.
    static BATCH_MARK: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
}

/// Point `_LAST` at everything the running batch command has written. Each
/// calls it once its writes land and before it prints, as a reader closing
/// the pipe ends the process at the print (da-ki5j3); [`dispatch`] calls it
/// again when the command returns. Outside a batch command it does nothing.
pub(crate) fn stamp_batch(db: &Db) {
    if let Some(mark) = BATCH_MARK.get() {
        let _ = datum_core::last_docs::set_last_to_batch(db, mark, &[]);
    }
}

/// The commands that write a SET of entries in one invocation, whose whole
/// set becomes `_LAST` (da-yyjob), as it is one action on the undo stack. `delete`,
/// `update`, `rekey`, `merge` and a multi-side log stamp their own set; a log
/// verb is left out because its field's auto-declared spec is not part of
/// what `_LAST` should name. `v2import` stamps its own, as its bulk rows
/// leave no history to read the batch back from.
fn writes_a_batch(command: &Command) -> bool {
    use crate::args::{DbCommand, KitCommand};
    matches!(
        command,
        Command::Db(DbCommand::Restore(_))
            | Command::Kit(KitCommand::Install(_) | KitCommand::Uninstall(_))
            | Command::Retime(_)
            | Command::Rename(_)
            | Command::Reparse(_)
    )
}

/// da-tldkb: a read resolves each field it names by unique prefix
/// ([`read_field`](crate::commands::helpers::read_field)), after alias
/// expansion: `tail envi` is `tail environment` when no other field starts
/// `envi`, and each of a comma list (da-oqpsp). `get`'s names are `get`'s own
/// to resolve.
fn resolve_read_fields(command: &mut Command, db: &Db) -> Result<()> {
    use crate::commands::helpers::{read_as_one_field, read_fields};
    match command {
        Command::Tail(a) | Command::Head(a) => {
            if let (Some(_), [list]) = (&a.state_filter, a.fields.as_slice()) {
                if list.contains(',') && !db.field_exists(list)? {
                    anyhow::bail!("a state filter takes one field, and {list} is several");
                }
            }
            read_fields(db, &mut a.fields)
        }
        Command::States(a) => read_fields(db, &mut a.fields),
        Command::Grep(a) => read_fields(db, &mut a.fields),
        Command::Count(a) => read_fields(db, &mut a.fields),
        Command::Ids(a) => read_fields(db, &mut a.fields),
        Command::Now(a) => read_fields(db, &mut a.fields),
        Command::Dayview(a) => read_fields(db, &mut a.fields),
        Command::Nowview(a) => read_fields(db, &mut a.fields),
        // `fields` lists a name nothing has logged, so it starts no other.
        Command::Fields(a) => read_as_one_field(db, &mut a.fields),
        Command::Stats(a) => {
            let Some(selector) = a.selector.as_mut() else {
                return Ok(());
            };
            let (list, state) = match selector.split_once(':') {
                Some((f, s)) => (f.to_string(), Some(s.to_string())),
                None => (selector.clone(), None),
            };
            let mut fields: Vec<String> = list.split(',').map(|f| f.trim().to_string()).collect();
            fields.retain(|f| !f.is_empty());
            read_fields(db, &mut fields)?;
            match (fields.as_slice(), state) {
                ([], _) => {}
                ([field], None) => *selector = field.clone(),
                ([field], Some(s)) => *selector = format!("{field}:{s}"),
                (_, Some(_)) => anyhow::bail!(
                    "stats {selector}: a state filter takes one field, and {list} is several"
                ),
                (_, None) => a.pool = fields,
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn dispatch_inner(mut cli: Cli, db: &Db) -> Result<()> {
    use crate::commands;
    resolve_read_fields(&mut cli.command, db)?;
    match cli.command {
        // Repl is intercepted by the binary entry point before dispatch
        // (see `datum-cli::dispatch_single`). Reaching here means a
        // bare-flag invocation was routed into in-process dispatch — error
        // out instead of pretending to do work.
        Command::Repl => Err(anyhow::anyhow!(
            "no subcommand given — `datum` with only global flags is REPL-only"
        )),
        // So is `script`: a line of a script, or of a multi-command line, runs
        // no script of its own.
        Command::Script(_) => Err(anyhow::anyhow!(
            "`script` runs a whole script, not a line of one"
        )),
        Command::Readline(_) => Err(anyhow::anyhow!(
            "`readline` reads a terminal's lines, not a line of a script"
        )),
        Command::Occur(args) => run_log_with_alias(args, db, commands::occur::occur),
        Command::Start(args) => run_log_with_alias(args, db, commands::start::start),
        Command::Stop(args) => run_log_with_alias(args, db, commands::end::stop),
        Command::Switch(args) => run_log_with_alias(args, db, commands::switch::switch),
        Command::Add(args) => run_log_with_alias(args, db, commands::add::add),
        Command::Note(args) => run_log_with_alias(args, db, commands::note::note),
        Command::AllDay(args) => run_log_with_alias(args, db, commands::allday::allday),
        Command::Tail(args) => commands::tail::tail(args, db),
        Command::Head(args) => commands::head::head(args, db),
        Command::Now(args) => commands::now::now(args, db),
        Command::Get(args) => commands::get::get(args, db),
        Command::Delete(args) => commands::del::del(args, db),
        #[cfg(feature = "native")]
        Command::Edit(args) => commands::edit::edit(args, db),
        // `edit` shells out to $EDITOR over a temp file; a wasm build has
        // neither. Fail loudly rather than silently reporting success.
        #[cfg(not(feature = "native"))]
        Command::Edit(_) => anyhow::bail!("edit is unavailable in this build"),
        Command::Update(args) => commands::update::update(args, db),
        Command::Merge(args) => commands::merge::merge(args, db),
        Command::Rekey(args) => commands::rekey::rekey(args, db),
        Command::Retime(args) => commands::retime::retime(args, db),
        Command::Rename(args) => commands::rename::rename(args, db),
        Command::Import(args) => commands::jsonl::import(args, db),
        Command::Export(args) => commands::jsonl::export(args, db),
        Command::Undo(args) => commands::undo::undo(args, db),
        Command::Redo(args) => commands::undo::redo(args, db),
        Command::Revert(args) => commands::undo::revert(args, db),
        Command::History(args) => commands::history::history(args, db),
        Command::Why(args) => commands::why::why(args, db),
        Command::Spec(sub) => commands::spec::spec(sub, db),
        Command::Alias(sub) => commands::alias::alias(sub, cli.db.as_deref(), db),
        Command::Kit(sub) => commands::kit::kit(sub, db),
        Command::Conflicts(sub) => commands::conflicts::conflicts(sub, db),
        Command::Debug(sub) => commands::debug::debug(sub, db),
        // One handler: `args` says which status (`track` or `ignore` set).
        Command::Track(args) | Command::Ignore(args) => commands::track::status(*args, false, db),
        Command::Attend(args) => commands::track::status(*args, true, db),
        Command::Finish(args) => commands::track::finish(*args, db),
        Command::Meta(sub) => commands::meta::meta(sub, db),
        Command::Flag(args) => commands::flag::flag(args, db),
        Command::Grep(args) => commands::grep::grep(args, db),
        Command::Check(args) => commands::check::check(args, db),
        Command::Count(args) => commands::count::count(args, db),
        Command::Stats(args) => commands::stats::stats(args, db),
        Command::Ids(args) => commands::ids::ids(args, db),
        Command::Fields(args) => commands::fields::fields(args, db),
        Command::States(args) => commands::states::states(args, db),
        Command::Dayview(args) => commands::dayview::dayview(args, db),
        Command::Nowview(args) => commands::nowview::nowview(args, db),
        Command::View(args) => commands::view::view(args, db),
        Command::Db(sub) => commands::db::dispatch(sub, cli.db.as_deref(), db),
        Command::Config(sub) => commands::config::config(sub, cli.db.as_deref()),
        Command::Sync(sub) => commands::sync::sync(sub, cli.db.as_deref(), db),
        Command::Reparse(args) => commands::reparse::reparse(args, db),
        Command::FollowZone => commands::follow_zone::follow_zone(db),
        Command::Completions(sub) => commands::completions::run(&sub),
        #[cfg(feature = "net")]
        Command::Install(args) => commands::install::install(args),
        #[cfg(feature = "net")]
        Command::Uninstall => commands::install::uninstall(),
        #[cfg(feature = "net")]
        Command::Upgrade { auto: Some(on), .. } => commands::install::auto(on),
        #[cfg(feature = "net")]
        Command::Upgrade {
            check,
            to,
            past_pin,
            ..
        } => commands::install::upgrade(check, to.as_deref(), past_pin),
        #[cfg(not(feature = "net"))]
        Command::Install(_) | Command::Uninstall | Command::Upgrade { .. } => {
            anyhow::bail!("install, uninstall and upgrade are the native datum's")
        }
    }
}

/// Wrap a logging-verb dispatcher so that `--alias <NAME>` (and
/// `--alias-overwrite`) on the same invocation is honoured: the name is
/// checked ([`refuse_alias`]), the inner command runs, then on success the
/// canonical argv form is persisted to the alias table via
/// [`crate::commands::alias::record_inline_alias`]. A side of a line of
/// several leaves that to [`dispatch_line`], and a dry run saves none.
fn run_log_with_alias(args: LogArgs, db: &Db, inner: fn(LogArgs, &Db) -> Result<()>) -> Result<()> {
    let alias_name = args.alias_name.clone();
    let alias_name = alias_name.filter(|_| !crate::args::in_multi_window());
    let (alias_overwrite, dry_run) = (args.alias_overwrite, args.dry_run);
    if let Some(name) = &alias_name {
        refuse_alias(name, alias_overwrite, db)?;
    }
    let raw_argv = raw_argv();
    inner(args, db)?;
    let alias_name = alias_name.filter(|_| !dry_run);
    crate::commands::alias::record_inline_alias(alias_name, alias_overwrite, &raw_argv, db)
}

// ─── Edit ────────────────────────────────────────────────────────────────────

// Open an entry in the configured editor (`config::editor`) as pretty JSON;
// on save, re-parse and persist.
//
// `cmd_edit` was moved to `crate::commands::edit::edit` in da-4lov to
// route the editor flow through `UserEditableEntry`, which makes
// system-only fields (extra_metadata, hid, slug, content_hash, etc.)
// physically unreachable from the editor tempfile.

// ─── Update / Merge / Rekey ──────────────────────────────────────────────────
// Underlying logic lives in `commands::update_core::update_with_strategy`.
// See that module for the unified strategy function the wrappers (and S3
// batch mutations) call into.

// ─── Why ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::{DeleteArgs, GetArgs, RetimeArgs, TailArgs, UndoArgs, UpdateArgs};
    use crate::commands::log_core::log_entry;
    use crate::commands::update_core::{update_from_args, UpdateStrategy};
    use datum_core::action::Action;
    use datum_core::entry::Verb;
    use serde_json::Value as JsonValue;

    #[test]
    fn test_get_and_delete() {
        use datum_core::{db::Db, entry::Entry, time::DatumTime};
        let db = Db::open_in_memory().unwrap();
        let t = DatumTime::now();
        let entry = Entry::new_legacy("test", Verb::Point, None, None, Some(t), None, "dev");
        let slug = entry.slug.clone();
        db.insert_entry(&entry).unwrap();

        // get
        let fetched = db.get_entry(&slug).unwrap();
        assert_eq!(fetched.slug, slug);

        // delete
        db.delete_entry(&entry.hid).unwrap();
        let err = db.get_entry(&slug);
        assert!(matches!(
            err,
            Err(datum_core::error::DatumError::NotFound(_))
        ));
    }

    #[test]
    fn test_auto_track_on_occur() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        // Bare `occur coffee` — occur is stateless under da-k5o6 and rejects
        // bare positionals; the per-occurrence quantity, if any, would land
        // via `-k amount=2`. Auto-track depends on the verb, not the data.
        let args = LogArgs::with_field("coffee");
        log_entry(Action::Occur, args, &db).unwrap();
        let tracked = db.get_tracked_fields(chrono::Utc::now()).unwrap();
        assert!(tracked.iter().any(|f| f.field == "coffee" && !f.ignored));
    }

    #[test]
    fn test_auto_track_on_start() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let args = LogArgs::with_field("work");
        log_entry(Action::Start, args, &db).unwrap();
        let tracked = db.get_tracked_fields(chrono::Utc::now()).unwrap();
        assert!(tracked.iter().any(|f| f.field == "work" && !f.ignored));
    }

    #[test]
    fn test_undo_flag_deletes_last_matching_entry() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();

        // First insert: `datum switch coffee 2` (switch is the state-bearing
        // verb; `occur` carries no state under da-k5o6).
        let mut args = LogArgs::with_field("coffee");
        args.rest = vec!["2".to_string()];
        log_entry(Action::Switch, args, &db).unwrap();
        assert_eq!(
            datum_core::test_util::logged_entries(&db, "coffee").len(),
            1
        );

        // Undo via `-u`: same command form with `args.undo = true`. The
        // matching entry is soft-deleted, so the live count drops to 0.
        let mut undo_args = LogArgs::with_field("coffee");
        undo_args.rest = vec!["2".to_string()];
        undo_args.undo = true;
        log_entry(Action::Switch, undo_args, &db).unwrap();
        assert_eq!(
            datum_core::test_util::logged_entries(&db, "coffee").len(),
            0
        );
    }

    #[test]
    fn test_undo_flag_state_specific() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();

        // Two entries with different states under the same field.
        let mut a = LogArgs::with_field("coffee");
        a.rest = vec!["1".to_string()];
        log_entry(Action::Switch, a, &db).unwrap();
        let mut b = LogArgs::with_field("coffee");
        b.rest = vec!["2".to_string()];
        log_entry(Action::Switch, b, &db).unwrap();
        assert_eq!(
            datum_core::test_util::logged_entries(&db, "coffee").len(),
            2
        );

        // Undo only `switch coffee 2` — the `switch coffee 1` entry stays put.
        let mut undo = LogArgs::with_field("coffee");
        undo.rest = vec!["2".to_string()];
        undo.undo = true;
        log_entry(Action::Switch, undo, &db).unwrap();
        let live = datum_core::test_util::logged_entries(&db, "coffee");
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].state, Some(serde_json::json!(1)));
    }

    #[test]
    fn test_undo_flag_errors_when_no_match() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let mut args = LogArgs::with_field("coffee");
        args.rest = vec!["3".to_string()];
        args.undo = true;
        let err = log_entry(Action::Switch, args, &db).unwrap_err();
        assert!(
            err.to_string().contains("no matching entry to undo"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn test_no_auto_track_on_note() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let mut args = LogArgs::with_field("journal");
        // v3 (da-5ns): bare positional under the Add/Note family is rejected
        // (the v=20 schema dropped the implicit `value` column). Stage the
        // note as a kv pair. da-r17h: `Action::Note` is inherently timeless
        // (auto create_time id, no at) — without an `at`
        // event the state compiler emits nothing for a Point row, which is
        // what the original "add-only ⇒ ignored" semantic relied on.
        args.rest = vec!["text=some text".to_string()];
        log_entry(Action::Note, args, &db).unwrap();
        // da-2sr: an add-only field has no state-bearing entry, so state_at
        // returns None. da-m1l8: nothing has said to ignore it, so it is
        // TRACKED — the same answer `datum fields --json` has always given
        // it. `now` still draws no row for it: there is no state to draw.
        let tracked = db.get_tracked_fields(chrono::Utc::now()).unwrap();
        let journal = tracked.iter().find(|f| f.field == "journal");
        assert!(journal.is_some(), "field should be present after any write");
        assert!(
            !journal.unwrap().ignored,
            "an add-only field is tracked, not ignored"
        );
    }

    #[test]
    fn test_cmd_track_and_ignore() {
        use datum_core::db::Db;
        use datum_core::test_util::{advance_time, set_time};
        let db = Db::open_in_memory().unwrap();
        let run = |line: &[&str]| {
            let argv = std::iter::once("datum").chain(line.iter().copied());
            dispatch_argv(argv.map(String::from).collect(), &db).unwrap();
        };

        // da-afk: the rows are stamped with `DatumTime::now()`, and the slug
        // is `field:<ms-iso>`: freeze the clock and step it between calls so
        // the slugs are distinct by construction.
        let _g = set_time("2026-01-15T12:00:00Z");

        run(&[
            "track",
            "mood",
            "--verb",
            "switch",
            "--color",
            "ff6600",
            "--add-state",
            "happy",
            "--state-color",
            "happy=00ff00",
        ]);

        // da_d2hmrs7h: track wrote a spec for the colors and no row. The
        // derived projection sees mood as tracked.
        let tracked = db.get_tracked_fields(chrono::Utc::now()).unwrap();
        let mood = tracked.iter().find(|f| f.field == "mood").unwrap();
        assert!(!mood.ignored);
        assert_eq!(mood.color.as_deref(), Some("#ff6600"));

        let state_colors = db.get_all_state_colors().unwrap();
        assert_eq!(
            state_colors
                .get(&("mood".to_string(), "happy".to_string()))
                .map(|s| s.as_str()),
            Some("#00ff00")
        );

        advance_time("1m");
        // Ignore writes a switch IGNORED entry — the field's
        // first row — and leaves the spec (and its color) alone.
        run(&["ignore", "mood"]);
        let tracked2 = db.get_tracked_fields(chrono::Utc::now()).unwrap();
        let mood2 = tracked2.iter().find(|f| f.field == "mood").unwrap();
        assert!(mood2.ignored);
        // Color survives because it lives on FieldSpec, not in the entry log.
        assert_eq!(mood2.color.as_deref(), Some("#ff6600"));

        advance_time("1m");
        // Re-track flips it back to tracked (most recent switch wins).
        run(&["track", "mood"]);
        let tracked3 = db.get_tracked_fields(chrono::Utc::now()).unwrap();
        assert!(!tracked3.iter().find(|f| f.field == "mood").unwrap().ignored);
    }

    #[test]
    fn test_cmd_now_no_crash() {
        use crate::args::NowArgs;
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();

        // Empty db
        crate::commands::now::now(
            NowArgs {
                show_all: false,
                bare: true,
                ..NowArgs::default()
            },
            &db,
        )
        .unwrap();

        // With some tracked fields and entries
        let mut args = LogArgs::with_field("mood");
        args.rest = vec!["happy".to_string()];
        log_entry(Action::Switch, args, &db).unwrap();
        // da-2sr: writing the switch entry alone makes mood tracked; no
        // separate set_tracked / spec write is needed.

        crate::commands::now::now(
            NowArgs {
                show_all: false,
                bare: true,
                ..NowArgs::default()
            },
            &db,
        )
        .unwrap();
        crate::commands::now::now(
            NowArgs {
                show_all: true,
                bare: true,
                ..NowArgs::default()
            },
            &db,
        )
        .unwrap();
    }

    // ─── id-template tests (A1 acceptance) ──────────────────────────────────

    fn log_args(field: &str, rest: Vec<String>, id: Option<String>) -> LogArgs {
        let mut args = LogArgs::with_field(field);
        args.rest = rest;
        args.id = id;
        args
    }

    #[test]
    fn spec_id_template_is_default() {
        use datum_core::db::Db;
        use datum_core::field_spec::FieldSpec;
        let db = Db::open_in_memory().unwrap();

        // da-ivld: id_structure is body-only; the `<field>:` prefix is implicit.
        let mut spec = FieldSpec::new("coffee", Action::Occur);
        spec.id_template = Some("%uid%".to_string());
        db.save_field_spec(&spec).unwrap();

        log_entry(Action::Occur, log_args("coffee", vec![], None), &db).unwrap();

        let entries = datum_core::test_util::logged_entries(&db, "coffee");
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(
            e.id_structure.as_deref(),
            Some("%uid%"),
            "spec template must be persisted as id_structure"
        );
        // slug = field ":" short_uid → must start with "coffee:" and end with 5-char uid
        let expected_uid = e.short_uid();
        assert_eq!(e.slug, format!("coffee:{expected_uid}"));
    }

    #[test]
    fn explicit_id_flag_overrides_spec_default() {
        use datum_core::db::Db;
        use datum_core::field_spec::FieldSpec;
        let db = Db::open_in_memory().unwrap();

        // Spec has one template; --id passes a different one → --id wins.
        let mut spec = FieldSpec::new("coffee", Action::Occur);
        spec.id_template = Some("%uid%".to_string());
        db.save_field_spec(&spec).unwrap();

        log_entry(
            Action::Occur,
            log_args("coffee", vec![], Some("override-%uid%".to_string())),
            &db,
        )
        .unwrap();

        let entries = datum_core::test_util::logged_entries(&db, "coffee");
        let e = &entries[0];
        assert_eq!(e.id_structure.as_deref(), Some("override-%uid%"));
        let uid = e.short_uid();
        assert_eq!(e.slug, format!("coffee:override-{uid}"));
    }

    #[test]
    fn id_template_round_trip_through_db() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();

        log_entry(
            Action::Occur,
            log_args("coffee", vec![], Some("%uid%".to_string())),
            &db,
        )
        .unwrap();

        // Re-open registry path and fetch by slug — must still have id_structure.
        let entries = datum_core::test_util::logged_entries(&db, "coffee");
        let e = &entries[0];
        let fetched = db.get_entry(&e.slug).unwrap();
        assert_eq!(fetched.id_structure.as_deref(), Some("%uid%"));
        assert_eq!(fetched.slug, e.slug);
    }

    #[test]
    fn no_template_keeps_default_slug() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();

        log_entry(Action::Occur, log_args("coffee", vec![], None), &db).unwrap();

        let entries = datum_core::test_util::logged_entries(&db, "coffee");
        let e = &entries[0];
        // da-ivld: no --id and no spec template ⇒ default-populate id_structure
        // from the entry's at. Slug stays `<field>:<formatted at>`.
        assert_eq!(e.id_structure.as_deref(), Some("%at%"));
        assert!(e.slug.starts_with("coffee:"));
    }

    #[test]
    fn missing_key_collapses_delimiter_via_cli() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();

        // occur verb has no state → %state% empty → "::" collapses to ":"
        log_entry(
            Action::Occur,
            log_args("coffee", vec![], Some("%state%:%uid%".to_string())),
            &db,
        )
        .unwrap();

        let entries = datum_core::test_util::logged_entries(&db, "coffee");
        let e = &entries[0];
        let uid = e.short_uid();
        assert_eq!(e.slug, format!("coffee:{uid}"));
    }

    // da-es84: end-to-end fixture. `occur field --id %occurTime --id %comment
    // comment=abcdefg` must slug on BOTH id-keys — the at ISO and the
    // interpolated `comment` value — joined by `__`. Regression guard for the
    // multi-`--id`-collapse + un-interpolated-`%key` double bug.
    #[test]
    fn multiple_id_flags_interpolate_and_join_via_parser() {
        use datum_core::db::Db;
        use datum_parse::cli::Command;
        let db = Db::open_in_memory().unwrap();

        let cli = datum_parse::parse_argv_string(
            "occur field --id %occurTime --id %comment comment=abcdefg",
        )
        .unwrap();
        let Command::Occur(args) = cli.command else {
            panic!("expected an occur command");
        };
        // Parser composes both id-keys into one `%key%__%key%` template.
        assert_eq!(args.id.as_deref(), Some("%occurTime%__%comment%"));

        log_entry(Action::Occur, args, &db).unwrap();

        let entries = datum_core::test_util::logged_entries(&db, "field");
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e.id_structure.as_deref(), Some("%occurTime%__%comment%"));
        // Slug body = <at-iso>__abcdefg (both keys interpolated).
        let occur_iso =
            e.at.as_ref()
                .unwrap()
                .utc
                .format("%Y-%m-%dT%H:%M:%S%.3fZ")
                .to_string();
        assert_eq!(e.slug, format!("field:{occur_iso}__abcdefg"));
    }

    // ─── field-template (da-qjrc) tests ─────────────────────────────────────

    #[test]
    fn field_template_writes_field_structure_and_interpolates() {
        // Bead da-qjrc worked example, as v2's word alias spells it: keyless
        // values fill `-k` and `-K` slots in the order their flags appear,
        // and the slug is the `-K` keys' (da-zwp7g).
        use datum_core::db::Db;
        use datum_parse::cli::Command;
        let db = Db::open_in_memory().unwrap();

        let cli = datum_parse::parse_argv_string(
            "add word__%srcLang% -k srcLang -K pos -K source -R en de noun Hund dog",
        )
        .unwrap();
        let Command::Add(args) = cli.command else {
            panic!("expected an add command");
        };

        log_entry(Action::Add, args, &db).unwrap();

        let entries = datum_core::test_util::logged_entries(&db, "word__de");
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e.field, "word__de");
        assert_eq!(e.field_structure.as_deref(), Some("word__%srcLang%"));
        assert_eq!(e.id_structure.as_deref(), Some("%pos%__%source%"));
        assert_eq!(e.slug, "word__de:noun__Hund");
        let data = e.data.as_ref().expect("data populated");
        assert_eq!(data["srcLang"], serde_json::json!("de"));
        assert_eq!(data["pos"], serde_json::json!("noun"));
        assert_eq!(data["source"], serde_json::json!("Hund"));
        assert_eq!(data["en"], serde_json::json!("dog"));
    }

    #[test]
    fn field_template_update_cascades_to_field_and_slug() {
        // Re-interpolating field_structure on update must move the field
        // (and therefore the slug). Acceptance criterion from the bead.
        use crate::commands::update_core::{update_with_strategy, UpdateRequest, UpdateStrategy};
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();

        let mut args = LogArgs::with_field("word__%srcLang%");
        args.slug_keys = vec!["pos".to_string(), "source".to_string()];
        args.keys = args.slug_keys.clone();
        args.rest = vec![
            "srcLang=pt".to_string(),
            "noun".to_string(),
            "fundo".to_string(),
        ];
        log_entry(Action::Add, args, &db).unwrap();

        let original = datum_core::test_util::logged_entries(&db, "word__pt")
            .pop()
            .unwrap();

        update_with_strategy(
            UpdateRequest {
                id_or_slug: &original.slug,
                payload_value: None,
                payload_extra: Some(serde_json::json!({"srcLang": "es"})),
                strategy: UpdateStrategy::Replace,
                slug_delimiter: ":",
                id: None,
            },
            &db,
        )
        .unwrap();

        let live = datum_core::test_util::logged_entries(&db, "word__es");
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].field, "word__es");
        assert_eq!(live[0].field_structure.as_deref(), Some("word__%srcLang%"));
        assert_eq!(live[0].slug, "word__es:noun__fundo");
    }

    /// da-0ibow: `%hid%` is the whole hid and `%hid:N%` its first N.
    #[test]
    fn field_template_hid_and_hid_prefix() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let doc = || Some("doc".to_string());
        let rest = || vec!["a=1".to_string()];

        log_entry(Action::Add, log_args("x__%hid%", rest(), doc()), &db).unwrap();
        log_entry(Action::Add, log_args("y__%hid:8%", rest(), doc()), &db).unwrap();

        let all = db.list_including_deleted().unwrap();
        let x = all.iter().find(|e| e.field.starts_with("x__")).unwrap();
        assert_eq!(x.field, format!("x__{}", x.hid.as_str()));
        assert_eq!(x.hid.as_str().len(), 12);
        let y = all.iter().find(|e| e.field.starts_with("y__")).unwrap();
        assert_eq!(y.field, format!("y__{}", &y.hid.as_str()[..8]));
    }

    /// da-0ibow: a field template whose placeholder expands to nothing
    /// refuses, names the key, and writes nothing — it used to drop out
    /// of the name and land the entry in field `x`.
    #[test]
    fn field_template_empty_expansion_refuses() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let doc = || Some("doc".to_string());

        for (field, key) in [("x__%nope%", "%nope%"), ("w__%lang%", "%lang%")] {
            let err = log_entry(Action::Add, log_args(field, vec!["a=1".into()], doc()), &db)
                .unwrap_err()
                .to_string();
            assert!(err.contains(key), "{err}");
        }
        assert!(db.list_including_deleted().unwrap().is_empty());

        // The key present, or marked optional, still lands.
        let args = log_args("w__%lang%", vec!["lang=pt".into()], doc());
        log_entry(Action::Add, args, &db).unwrap();
        let args = log_args("v__%?lang%", vec!["a=1".into()], doc());
        log_entry(Action::Add, args, &db).unwrap();
        let mut fields: Vec<_> = db
            .list_including_deleted()
            .unwrap()
            .into_iter()
            .map(|e| e.field)
            .filter(|f| f != "spec")
            .collect();
        fields.sort();
        assert_eq!(fields, ["v", "w__pt"]);
    }

    /// da-0ibow: an update that drops a field template's key refuses too —
    /// the re-interpolation would otherwise move the entry to another field.
    #[test]
    fn field_template_update_dropping_key_refuses() {
        use crate::commands::update_core::{update_with_strategy, UpdateRequest, UpdateStrategy};
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let args = log_args("w__%lang%", vec!["lang=pt".into()], Some("doc".into()));
        log_entry(Action::Add, args, &db).unwrap();

        let err = update_with_strategy(
            UpdateRequest {
                id_or_slug: "w__pt:doc",
                payload_value: None,
                payload_extra: Some(serde_json::json!({"lang": null})),
                strategy: UpdateStrategy::Replace,
                slug_delimiter: ":",
                id: None,
            },
            &db,
        )
        .unwrap_err();
        assert!(err.to_string().contains("%lang%"), "{err}");
        let live = datum_core::test_util::logged_entries(&db, "w__pt");
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].data, Some(serde_json::json!({"lang": "pt"})));
    }

    #[test]
    fn no_field_template_leaves_field_structure_none() {
        // Bare field (no `%key%`) ⇒ field_structure stays None.
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();

        log_entry(Action::Occur, log_args("coffee", vec![], None), &db).unwrap();

        let entries = datum_core::test_util::logged_entries(&db, "coffee");
        let e = &entries[0];
        assert_eq!(e.field, "coffee");
        assert_eq!(e.field_structure, None);
    }

    // `make_entry_at` and `head_args` are shared helpers used by undo /
    // last_docs / etc. Per da-iwcd.1, the head cluster moved to
    // commands/head.rs::tests (with its own private copies); these stay
    // here until the remaining clusters that depend on them carve out too.
    fn make_entry_at(field: &str, secs_offset: i64, device: &str) -> datum_core::entry::Entry {
        use datum_core::{entry::Entry, time::DatumTime};
        // Fixed base time + offset keeps ids/slugs distinct and orderable.
        let base: chrono::DateTime<chrono::Utc> = "2024-01-01T00:00:00Z".parse().unwrap();
        let utc = base + chrono::Duration::seconds(secs_offset);
        let t = DatumTime {
            utc,
            offset_minutes: 0,
            timezone: Some("UTC".to_string()),
            uncertainty: None,
        };
        Entry::new_legacy(
            field,
            Verb::Point,
            Some(serde_json::json!(secs_offset)),
            None,
            Some(t),
            None,
            device,
        )
    }

    /// Build a `TailArgs` in head-mode (oldest-first) with the given field and count.
    /// Used by last_docs to verify pure-browse tail/head doesn't bump the pointer.
    fn head_args(field: Option<&str>, count: Option<usize>) -> TailArgs {
        TailArgs {
            fields: field.into_iter().map(String::from).collect(),
            count,
            oldest_first: true,
            ..TailArgs::default()
        }
    }

    // ─── update / merge / rekey command tests ───────────────────────────────

    fn update_args(id: &str, rest: Vec<&str>) -> UpdateArgs {
        UpdateArgs {
            id_or_slug: Some(id.to_string()),
            rest: rest.into_iter().map(String::from).collect(),
            verbatim: Vec::new(),
            strategy: None,
            id: None,
            id_delimiter: None,
            keys: vec![],
            comment: Vec::new(),
            comment_remainder: false,
            dry_run: false,
            all_or_nothing: false,
            output: Default::default(),
        }
    }

    fn seed_entry(
        db: &datum_core::db::Db,
        field: &str,
        verb: Verb,
        value: Option<JsonValue>,
        extra: Option<JsonValue>,
    ) -> datum_core::entry::Entry {
        use datum_core::{entry::Entry, time::DatumTime};
        let t: chrono::DateTime<chrono::Utc> = "2024-01-01T00:00:00Z".parse().unwrap();
        let dt = DatumTime {
            utc: t,
            offset_minutes: 0,
            timezone: Some("UTC".to_string()),
            uncertainty: None,
        };
        let e = Entry::new_legacy(field, verb, value, extra, Some(dt), None, "d1");
        db.insert_entry(&e).unwrap();
        e
    }

    #[test]
    fn update_replaces_extra_keys() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(
            &db,
            "gym",
            Verb::Point,
            Some(serde_json::json!(1)),
            Some(serde_json::json!({
                "weight": "70kg",
                "pose": "standing",
                "reps": 10,
            })),
        );
        // Let a moment pass so modified_at is observably greater than created_at.
        std::thread::sleep(std::time::Duration::from_millis(5));

        update_from_args(
            update_args(&e.slug, vec!["weight=80kg"]),
            UpdateStrategy::Replace,
            &db,
        )
        .unwrap();

        let after = db.get_entry(&e.slug).unwrap();
        let ex = after.data.as_ref().unwrap();
        // weight replaced
        assert_eq!(ex["weight"], serde_json::json!("80kg"));
        // unmentioned keys preserved
        assert_eq!(ex["pose"], serde_json::json!("standing"));
        assert_eq!(ex["reps"], serde_json::json!(10));
        // modified_at bumped; content_hash refreshed
        assert!(after.modify_time >= e.modify_time);
        assert_ne!(after.content_hash, e.content_hash);
        assert_eq!(after.content_hash, after.expected_content_hash());
    }

    #[test]
    fn merge_preserves_untouched_keys() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(
            &db,
            "notes",
            Verb::Point,
            None,
            Some(serde_json::json!({
                "nested": {"a": 1, "b": 2},
                "other": "keep",
            })),
        );

        update_from_args(
            update_args(&e.slug, vec!["tag=red"]),
            UpdateStrategy::Merge,
            &db,
        )
        .unwrap();

        let after = db.get_entry(&e.slug).unwrap();
        let ex = after.data.as_ref().unwrap();
        assert_eq!(ex["tag"], serde_json::json!("red"));
        // Deep-merge does NOT disturb existing keys anywhere in the tree.
        assert_eq!(ex["nested"]["a"], serde_json::json!(1));
        assert_eq!(ex["nested"]["b"], serde_json::json!(2));
        assert_eq!(ex["other"], serde_json::json!("keep"));
    }

    #[test]
    fn merge_deep_merges_nested_objects() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(
            &db,
            "notes",
            Verb::Point,
            None,
            Some(serde_json::json!({"nested": {"a": 1, "c": 3}})),
        );

        let mut args = update_args(&e.slug, vec![]);
        args.keys = vec!["nested.b=2".to_string()];
        // da-ju71.4: dotted paths are real paths now (the old flat_paths
        // compat shim is gone), so `nested.b=2` deep-sets into the
        // existing `nested` object. Original keys must survive the merge.
        update_from_args(args, UpdateStrategy::Merge, &db).unwrap();

        let after = db.get_entry(&e.slug).unwrap();
        let ex = after.data.as_ref().unwrap();
        // Original scalar keys intact (deep-merge preserved them)
        assert_eq!(ex["nested"]["a"], serde_json::json!(1));
        assert_eq!(ex["nested"]["c"], serde_json::json!(3));
        // Newly-set dotted path lands inside the nested object
        assert_eq!(ex["nested"]["b"], serde_json::json!(2));
    }

    // `merge_recurses_into_objects` lives in update_core.rs, beside
    // `combine_extra`; this crate-level test would be redundant.

    #[test]
    fn update_empty_value_drops_key() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(
            &db,
            "gym",
            Verb::Point,
            None,
            Some(serde_json::json!({"foo": "bar", "baz": "qux"})),
        );

        update_from_args(
            update_args(&e.slug, vec!["foo="]),
            UpdateStrategy::Replace,
            &db,
        )
        .unwrap();

        let after = db.get_entry(&e.slug).unwrap();
        let ex = after.data.as_ref().unwrap();
        assert!(ex.get("foo").is_none(), "foo= should drop the key");
        assert_eq!(ex["baz"], serde_json::json!("qux"));
    }

    #[test]
    fn rekey_renames_data_key_via_cli() {
        // CLI: `update <slug> --strategy rekey reps=repetitions` should
        // rename `data.reps` → `data.repetitions` in place. No new row.
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(
            &db,
            "gym",
            Verb::Point,
            None,
            Some(serde_json::json!({"reps": 10, "set": 3})),
        );

        update_from_args(
            update_args(&e.slug, vec!["reps=repetitions"]),
            UpdateStrategy::Rekey,
            &db,
        )
        .unwrap();

        let live = datum_core::test_util::logged_entries(&db, "gym");
        assert_eq!(live.len(), 1, "rekey is a key-rename, not a copy");
        let data = live[0].data.as_ref().unwrap();
        assert_eq!(data["repetitions"], serde_json::json!(10));
        assert!(data.get("reps").is_none());
        assert_eq!(data["set"], serde_json::json!(3));
    }

    #[test]
    fn rekey_without_mapping_errors() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(
            &db,
            "mood",
            Verb::Switch,
            Some(serde_json::json!("x")),
            None,
        );

        let err =
            update_from_args(update_args(&e.slug, vec![]), UpdateStrategy::Rekey, &db).unwrap_err();
        assert!(
            err.to_string().to_lowercase().contains("rekey"),
            "expected rekey-mapping error, got: {err}"
        );
    }

    #[test]
    fn update_tombstoned_row_errors() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(
            &db,
            "gym",
            Verb::Point,
            Some(serde_json::json!(1)),
            Some(serde_json::json!({"reps": 10})),
        );
        db.soft_delete_entry(&e.slug).unwrap();

        // Use id (slug lookup would also find the tombstoned row via
        // get_entry_including_deleted).
        let err = update_from_args(
            update_args(&e.slug, vec!["reps=20"]),
            UpdateStrategy::Replace,
            &db,
        )
        .unwrap_err();
        assert!(
            err.to_string().to_lowercase().contains("tombstoned"),
            "expected tombstone error, got: {err}"
        );

        // Merge and rekey must also reject tombstoned rows.
        let err = update_from_args(
            update_args(&e.slug, vec!["tag=red"]),
            UpdateStrategy::Merge,
            &db,
        )
        .unwrap_err();
        assert!(err.to_string().to_lowercase().contains("tombstoned"));

        // Rekey: pass a valid mapping so the tombstone check (which fires
        // before strategy dispatch) is what trips, not the empty-mapping check.
        let rk = update_args(&e.slug, vec!["reps=repetitions"]);
        let err = update_from_args(rk, UpdateStrategy::Rekey, &db).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("tombstoned"));
    }

    #[test]
    fn update_resolves_unique_prefix() {
        // C3 integration smoke: a unique prefix routes through update just
        // like the full id. Use the first 5 chars of the id — prefix matching
        // is anchored at the start by `LIKE '...%'`, and the ULID timestamp
        // leader makes the head of a single-row table unique.
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(&db, "gym", Verb::Point, Some(serde_json::json!(1)), None);
        let prefix: String = e.slug.chars().take(5).collect();
        update_from_args(
            update_args(&prefix, vec!["note=fixed"]),
            UpdateStrategy::Replace,
            &db,
        )
        .unwrap();
        let fresh = db.get_entry(&e.slug).unwrap();
        assert_eq!(fresh.data.unwrap()["note"], serde_json::json!("fixed"),);
    }

    #[test]
    fn update_ambiguous_prefix_errors() {
        use datum_core::{db::Db, entry::Entry, time::DatumTime};
        let db = Db::open_in_memory().unwrap();
        // Two entries on the same field at distinct instants — both slugs
        // start with `gym:`, so that prefix matches multiple rows.
        let t0: chrono::DateTime<chrono::Utc> = "2024-01-01T00:00:00.000Z".parse().unwrap();
        let t1: chrono::DateTime<chrono::Utc> = "2024-01-01T00:00:00.001Z".parse().unwrap();
        for (t, v) in [(t0, 1), (t1, 2)] {
            let dt = DatumTime {
                utc: t,
                offset_minutes: 0,
                timezone: Some("UTC".to_string()),
                uncertainty: None,
            };
            let e = Entry::new_legacy(
                "gym",
                Verb::Point,
                Some(serde_json::json!(v)),
                None,
                Some(dt),
                None,
                "d1",
            );
            db.insert_entry(&e).unwrap();
        }
        let err = update_from_args(
            update_args("gym:", vec!["note=x"]),
            UpdateStrategy::Replace,
            &db,
        )
        .unwrap_err();
        let msg = err.to_string().to_lowercase();
        assert!(msg.contains("ambiguous"), "expected ambiguous, got: {err}");
    }

    #[test]
    fn update_nonexistent_errors() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let err = update_from_args(
            update_args("no-such-id", vec!["foo=bar"]),
            UpdateStrategy::Replace,
            &db,
        )
        .unwrap_err();
        assert!(err.to_string().to_lowercase().contains("not found"));
    }

    #[test]
    fn update_strategy_flag_overrides_subcommand_default() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(
            &db,
            "notes",
            Verb::Point,
            None,
            Some(serde_json::json!({"tag": {"color": "red", "size": "m"}})),
        );

        // Invoke via Update default but override strategy to Merge — the nested
        // {color, size} should survive because deep-merge preserves siblings.
        let mut args = update_args(&e.slug, vec![]);
        args.strategy = Some(crate::args::UpdateStrategyArg::Merge);
        args.keys = vec!["tag.priority=1".to_string()];
        update_from_args(args, UpdateStrategy::Replace, &db).unwrap();

        let after = db.get_entry(&e.slug).unwrap();
        let ex = after.data.as_ref().unwrap();
        assert_eq!(ex["tag"]["color"], serde_json::json!("red"));
        assert_eq!(ex["tag"]["size"], serde_json::json!("m"));
        // da-ju71.4: dotted paths deep-set, so `tag.priority=1` lands as
        // `tag.priority` *inside* the existing nested `tag` object.
        assert_eq!(ex["tag"]["priority"], serde_json::json!(1));
    }

    #[test]
    fn update_value_replaces_primary() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = seed_entry(
            &db,
            "mood",
            Verb::Switch,
            Some(serde_json::json!("happy")),
            None,
        );

        update_from_args(
            update_args(&e.slug, vec!["sad"]),
            UpdateStrategy::Replace,
            &db,
        )
        .unwrap();
        let after = db.get_entry(&e.slug).unwrap();
        assert_eq!(after.state, Some(serde_json::json!("sad")));
    }

    #[test]
    fn update_auto_reinterps_slug_when_id_structure_present() {
        // Headline behavior: a regular `update` on a row whose id_structure
        // references a state-bearing template var should auto-rekey the
        // slug when that var changes — no manual --strategy rekey, no
        // --id flag. da-5ns.3: `state=` writes the column; `%state%`
        // resolves to `entry.state` for Verb::Switch.
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let mut e = seed_entry(
            &db,
            "mood",
            Verb::Switch,
            Some(serde_json::json!("happy")),
            None,
        );
        // da-ivld: id_structure is body-only; `<field>:` prefix is implicit.
        e.id_structure = Some("%state%".to_string());
        db.save_existing_entry(&e).unwrap();

        update_from_args(
            update_args(&e.slug, vec!["state=sad"]),
            UpdateStrategy::Replace,
            &db,
        )
        .unwrap();

        let live = datum_core::test_util::logged_entries(&db, "mood");
        assert_eq!(live.len(), 1, "auto-rekey is in-place; no new row");
        assert_eq!(live[0].slug, "mood:sad");
    }

    #[test]
    fn rekey_renames_key_referenced_by_id_structure_cascades_to_slug() {
        // Renaming a data key that the id_structure template references
        // should cascade: the rename triggers auto-reinterp, which moves
        // the slug.
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let mut e = seed_entry(
            &db,
            "task",
            Verb::Point,
            None,
            Some(serde_json::json!({"oldKind": "chore"})),
        );
        // da-ivld: id_structure is body-only; `<field>:` prefix is implicit.
        e.id_structure = Some("%kind%".to_string());
        db.save_existing_entry(&e).unwrap();

        update_from_args(
            update_args(&e.slug, vec!["oldKind=kind"]),
            UpdateStrategy::Rekey,
            &db,
        )
        .unwrap();

        let live = datum_core::test_util::logged_entries(&db, "task");
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].slug, "task:chore");
        let data = live[0].data.as_ref().unwrap();
        assert_eq!(data["kind"], serde_json::json!("chore"));
        assert!(data.get("oldKind").is_none());
    }

    // ─── B7: undo via soft-delete tombstone ─────────────────────────────────

    #[test]
    fn undo_restores_most_recent_delete() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();

        // Three entries; delete the middle one, as one command (da-z0zh3).
        // Bare `undo` must pick that one and bring it back.
        db.insert_entry(&make_entry_at("mood", 100, "d1")).unwrap();
        let doomed = make_entry_at("mood", 200, "d1");
        let doomed_id = doomed.slug.clone();
        db.insert_entry(&doomed).unwrap();
        db.insert_entry(&make_entry_at("mood", 300, "d1")).unwrap();

        datum_core::undo_log::scope(|| db.soft_delete_entry(&doomed_id)).unwrap();
        assert_eq!(datum_core::test_util::logged_entries(&db, "mood").len(), 2);

        crate::commands::undo::undo(UndoArgs::default(), &db).unwrap();

        let live = datum_core::test_util::logged_entries(&db, "mood");
        assert_eq!(live.len(), 3);
        assert!(live.iter().any(|e| e.slug == doomed_id));
    }

    /// da-s6no: an old tombstone is no longer out of reach. `undo` used to
    /// refuse anything older than `--window` unless `--force` was passed;
    /// with `redo` to walk it back, age only earns a warning.
    #[test]
    fn undo_reaches_an_old_tombstone_without_a_flag() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = make_entry_at("mood", 100, "d1");
        let id = e.slug.clone();
        db.insert_entry(&e).unwrap();
        datum_core::undo_log::scope(|| db.soft_delete_entry(&id)).unwrap();
        // Age the tombstone well past any window the old code would have had.
        db.conn()
            .execute(
                "UPDATE entries SET deleted_at = ?1 WHERE slug = ?2",
                rusqlite::params![
                    (chrono::Utc::now() - chrono::Duration::hours(30)).to_rfc3339(),
                    id
                ],
            )
            .unwrap();

        crate::commands::undo::undo(UndoArgs::default(), &db).unwrap();
        let live = datum_core::test_util::logged_entries(&db, "mood");
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].slug, id);
    }

    #[test]
    fn revert_of_a_slug_targets_that_row() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();

        // Two deletes; the most recent is B, but we want to restore A specifically.
        let a = make_entry_at("mood", 100, "d1");
        let a_id = a.slug.clone();
        let a_slug = a.slug.clone();
        let b = make_entry_at("mood", 200, "d1");
        let b_id = b.slug.clone();
        db.insert_entry(&a).unwrap();
        db.insert_entry(&b).unwrap();

        db.soft_delete_entry(&a_id).unwrap();
        db.soft_delete_entry(&b_id).unwrap();

        crate::commands::undo::revert(
            crate::args::RevertArgs {
                id_or_slug: a_slug.to_string(),
                ..Default::default()
            },
            &db,
        )
        .unwrap();

        // A is back, B is still tombstoned.
        let live: Vec<_> = datum_core::test_util::logged_entries(&db, "mood");
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].slug, a_id);
        assert!(db
            .get_entry_including_deleted(&b_id)
            .unwrap()
            .deleted_at
            .is_some());
    }

    // ─── B3: retime ─────────────────────────────────────────────────────────

    fn retime_args(slug: Option<&str>, offset: &str) -> RetimeArgs {
        RetimeArgs {
            slug: slug.map(str::to_string),
            offset: Some(offset.to_string()),
            ..Default::default()
        }
    }

    fn make_block(
        field: &str,
        start_secs: i64,
        end_secs: i64,
        device: &str,
    ) -> datum_core::entry::Entry {
        use datum_core::{entry::Entry, time::DatumTime};
        let base: chrono::DateTime<chrono::Utc> = "2024-01-01T00:00:00Z".parse().unwrap();
        let start = DatumTime {
            utc: base + chrono::Duration::seconds(start_secs),
            offset_minutes: 0,
            timezone: Some("UTC".to_string()),
            uncertainty: None,
        };
        let end = DatumTime {
            utc: base + chrono::Duration::seconds(end_secs),
            offset_minutes: 0,
            timezone: Some("UTC".to_string()),
            uncertainty: None,
        };
        Entry::new_legacy(
            field,
            Verb::Switch,
            None,
            None,
            Some(start),
            Some(end),
            device,
        )
    }

    #[test]
    fn retime_single_slug_offsets_start_and_end() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = make_block("sleep", 0, 3600, "d1");
        let id = e.slug.clone();
        // da-zwct: `at` is the block's END; the hour it lasted
        // precedes it, so `computed_start_time` is the derived edge.
        let t0_end = e.at.as_ref().unwrap().utc;
        let t0_start = e.computed_start_time().unwrap().utc;
        let hash_before = e.content_hash.clone();
        db.insert_entry(&e).unwrap();

        crate::commands::retime::retime(retime_args(Some(&id), "-5m"), &db).unwrap();

        let after = db.get_entry(&id).unwrap();
        let shift = chrono::Duration::minutes(-5);
        assert_eq!(after.at.as_ref().unwrap().utc, t0_end + shift);
        assert_eq!(after.computed_start_time().unwrap().utc, t0_start + shift);
        // content_hash follows the new timestamps; modified_at moves too.
        assert_ne!(after.content_hash, hash_before);
        assert_eq!(after.content_hash, after.expected_content_hash());
        assert!(after.modify_time >= e.modify_time);
    }

    #[test]
    fn retime_field_wide_offset_filtered_by_after() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();

        // Two coffee rows straddling an --after cutoff, plus an unrelated
        // field. Only the coffee row past the cutoff should shift. Fixture
        // times sit days either side of the cutoff so local-midnight
        // interpretation doesn't muddle the test across timezones.
        let cutoff: chrono::DateTime<chrono::Utc> = "2026-04-01T00:00:00Z".parse().unwrap();
        let early = make_entry_at_utc("coffee", cutoff - chrono::Duration::days(2), "d1");
        let early_start = early.at.as_ref().unwrap().utc;
        let late = make_entry_at_utc("coffee", cutoff + chrono::Duration::days(2), "d1");
        let late_start = late.at.as_ref().unwrap().utc;
        let other = make_entry_at_utc("water", cutoff + chrono::Duration::days(3), "d1");
        let other_start = other.at.as_ref().unwrap().utc;
        db.insert_entry(&early).unwrap();
        db.insert_entry(&late).unwrap();
        db.insert_entry(&other).unwrap();

        let args = RetimeArgs {
            offset: Some("+1h".to_string()),
            field: Some("coffee".to_string()),
            after: Some("2026-04-01".to_string()),
            ..Default::default()
        };
        crate::commands::retime::retime(args, &db).unwrap();

        let early_after = db.get_entry(&early.slug).unwrap();
        let late_after = db.get_entry(&late.slug).unwrap();
        let other_after = db.get_entry(&other.slug).unwrap();
        assert_eq!(
            early_after.at.as_ref().unwrap().utc,
            early_start,
            "pre-cutoff row must not shift"
        );
        assert_eq!(
            late_after.at.as_ref().unwrap().utc,
            late_start + chrono::Duration::hours(1),
            "post-cutoff row shifts +1h"
        );
        assert_eq!(
            other_after.at.as_ref().unwrap().utc,
            other_start,
            "other field must not shift"
        );
    }

    #[test]
    fn retime_bounds_speak_the_shared_time_vocabulary() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();

        // da-yv0i: `--after`/`--before` used to accept only RFC3339 and
        // `YYYY-MM-DD`, so a word form was a hard error while `--since`
        // had already learned it. Routed through `commands::time_bounds`,
        // `yesterday` resolves here too.
        //
        // Five days back is before yesterday's opening midnight and "now"
        // is after it, whatever the local hour — no midnight flake.
        let now = chrono::Utc::now();
        let old = make_entry_at_utc("coffee", now - chrono::Duration::days(5), "d1");
        let old_start = old.at.as_ref().unwrap().utc;
        let recent = make_entry_at_utc("coffee", now, "d1");
        let recent_start = recent.at.as_ref().unwrap().utc;
        db.insert_entry(&old).unwrap();
        db.insert_entry(&recent).unwrap();

        let args = RetimeArgs {
            offset: Some("+1h".to_string()),
            field: Some("coffee".to_string()),
            after: Some("yesterday".to_string()),
            ..Default::default()
        };
        crate::commands::retime::retime(args, &db).unwrap();

        assert_eq!(
            db.get_entry(&old.slug).unwrap().at.unwrap().utc,
            old_start,
            "five days back is before yesterday's midnight"
        );
        assert_eq!(
            db.get_entry(&recent.slug).unwrap().at.unwrap().utc,
            recent_start + chrono::Duration::hours(1),
            "today's row is after yesterday's midnight"
        );
    }

    #[test]
    fn retime_negative_offset() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = make_entry_at("focus", 10_000, "d1");
        let id = e.slug.clone();
        let t0 = e.at.as_ref().unwrap().utc;
        db.insert_entry(&e).unwrap();

        crate::commands::retime::retime(retime_args(Some(&id), "-30m"), &db).unwrap();

        let after = db.get_entry(&id).unwrap();
        assert_eq!(
            after.at.as_ref().unwrap().utc,
            t0 - chrono::Duration::minutes(30)
        );
    }

    /// da-jix52: a `-t -5` (where the parser puts `retime <id> -5`) is five
    /// minutes before the entry's own time, not before now.
    #[test]
    fn retime_relative_time_arg_is_read_from_the_entry() {
        use datum_core::db::Db;
        use datum_parse::input::TimeArgs;
        let db = Db::open_in_memory().unwrap();
        let e = make_entry_at("coffee", 10_000, "d1");
        let id = e.slug.clone();
        let t0 = e.at.as_ref().unwrap().utc;
        db.insert_entry(&e).unwrap();

        let args = RetimeArgs {
            slug: Some(id.to_string()),
            time: TimeArgs {
                time: Some("-5".to_string()),
                ..Default::default()
            },
            ..Default::default()
        };
        crate::commands::retime::retime(args, &db).unwrap();

        let after = db.get_entry(&e.hid).unwrap();
        assert_eq!(
            after.at.as_ref().unwrap().utc,
            t0 - chrono::Duration::minutes(5)
        );
    }

    /// da-rorg: bare-slug retime with no time-args defaults to "set to
    /// now" — the canonical shorthand for "this entry's time is wrong,
    /// stamp it now."
    #[test]
    fn retime_default_no_time_args_sets_to_now() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        // Seed an entry well in the past so "now" is meaningfully later.
        let e = make_entry_at_utc(
            "mood",
            chrono::Utc::now() - chrono::Duration::hours(2),
            "d1",
        );
        let id = e.slug.clone();
        db.insert_entry(&e).unwrap();

        let before = chrono::Utc::now();
        let args = RetimeArgs {
            slug: Some(id.to_string()),
            ..Default::default()
        };
        crate::commands::retime::retime(args, &db).unwrap();
        let after = chrono::Utc::now();

        // da-ivld: at template re-derives the slug; the stable
        // hid is the only safe lookup after a retime.
        let row = db.get_entry(&e.hid).unwrap();
        let t = row.at.as_ref().unwrap().utc;
        assert!(
            t >= before && t <= after,
            "at {t} not in [{before}, {after}]"
        );
    }

    /// da-rorg: bare `retime` (no slug at all) defaults to `_LAST`.
    /// Last-touched pointer is stamped by inserts, so the freshly-
    /// inserted entry is the target.
    #[test]
    fn retime_bare_no_slug_defaults_to_last() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = make_entry_at_utc(
            "focus",
            chrono::Utc::now() - chrono::Duration::hours(1),
            "d1",
        );
        let hid = e.hid.clone();
        db.insert_entry(&e).unwrap();
        // Stamp the last-docs pointer on the inserted hid — mirrors what
        // a real `occur`/`switch`/etc. would have done.
        let _ = datum_core::last_docs::set_last_docs(&db, std::slice::from_ref(&hid));

        let before = chrono::Utc::now();
        let args = RetimeArgs::default();
        crate::commands::retime::retime(args, &db).unwrap();
        let after = chrono::Utc::now();

        let row = db.get_entry(&hid).unwrap();
        let t = row.at.as_ref().unwrap().utc;
        assert!(
            t >= before && t <= after,
            "bare retime should have stamped _LAST to now; got {t}"
        );
    }

    /// da-rorg: `-r` flag flips a `-t -N` time-arg into a relative shift.
    /// `retime <id> -r -t -5` is equivalent to `retime <id> -5` —
    /// the entry's at moves by -5 min from its current value,
    /// not from "now".
    #[test]
    fn retime_relative_flag_shifts_by_delta_from_now() {
        use datum_core::db::Db;
        use datum_parse::input::TimeArgs;
        let db = Db::open_in_memory().unwrap();
        let e = make_entry_at("project", 50_000, "d1");
        let id = e.slug.clone();
        let t0 = e.at.as_ref().unwrap().utc;
        db.insert_entry(&e).unwrap();

        let args = RetimeArgs {
            slug: Some(id.to_string()),
            relative: true,
            time: TimeArgs {
                time: Some("-5".to_string()),
                ..Default::default()
            },
            ..Default::default()
        };
        crate::commands::retime::retime(args, &db).unwrap();

        let after = db.get_entry(&id).unwrap();
        assert_eq!(
            after.at.as_ref().unwrap().utc,
            t0 - chrono::Duration::minutes(5),
            "-r -t -5 should match `<id> -5`: shift by -5 min from current"
        );
    }

    fn make_entry_at_utc(
        field: &str,
        utc: chrono::DateTime<chrono::Utc>,
        device: &str,
    ) -> datum_core::entry::Entry {
        use datum_core::{entry::Entry, time::DatumTime};
        let t = DatumTime {
            utc,
            offset_minutes: 0,
            timezone: Some("UTC".to_string()),
            uncertainty: None,
        };
        Entry::new_legacy(field, Verb::Point, None, None, Some(t), None, device)
    }

    #[test]
    fn delete_then_undo_is_noop() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let e = make_entry_at("mood", 100, "d1");
        let id = e.slug.clone();
        let original_hash = e.content_hash.clone();
        db.insert_entry(&e).unwrap();

        datum_core::undo_log::scope(|| {
            crate::commands::del::del(
                DeleteArgs {
                    id_or_slug: Some(id.to_string()),
                    dry_run: false,
                    all_or_nothing: false,
                    comment: None,
                    output: Default::default(),
                    ..Default::default()
                },
                &db,
            )
        })
        .unwrap();
        crate::commands::undo::undo(UndoArgs::default(), &db).unwrap();

        // Row is back, identical to the original insertion (including content_hash).
        let restored = db.get_entry(&id).unwrap();
        assert_eq!(restored.slug, id);
        assert_eq!(restored.content_hash, original_hash);
        assert!(restored.deleted_at.is_none());
        assert_eq!(db.count_entries().unwrap(), 1);
    }

    // ─── da-e65: _LAST / _LAST_WITH_PROTECTION default targeting ─────────────
    //
    // Acceptance from the bead: bare get/delete/update/undo target the last
    // entry the user touched, with a 15-minute protection window for the
    // destructive variants. Read-only browsing (tail/head/grep) does NOT
    // bump the pointer.

    /// Bare `get` after `coffee=2` returns the just-inserted coffee entry.
    /// (Acceptance #1.)
    #[test]
    fn last_docs_bare_get_returns_most_recent_insert() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        log_entry(
            Action::Switch,
            log_args("coffee", vec!["2".to_string()], None),
            &db,
        )
        .unwrap();
        let inserted = datum_core::test_util::logged_entries(&db, "coffee")[0]
            .slug
            .clone();

        crate::commands::get::get(GetArgs::default(), &db).unwrap();

        let pointer = datum_core::last_docs::get_last_docs(&db).unwrap().unwrap();
        // One entry, one hid: the first log declares its field in its own
        // `following_state` rather than beside a second row (da-gvcen).
        assert_eq!(pointer.hids.len(), 1);
        // The pointer hid resolves to the same entry the get rendered.
        let resolved = datum_core::ids::resolve_quickid_single(&db, &pointer.hids[0]).unwrap();
        assert_eq!(resolved.slug, inserted);
    }

    /// Bare `delete` deletes the just-inserted coffee entry. (Acceptance #3.)
    #[test]
    fn last_docs_bare_delete_removes_most_recent_insert() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        log_entry(
            Action::Switch,
            log_args("coffee", vec!["2".to_string()], None),
            &db,
        )
        .unwrap();
        assert_eq!(
            datum_core::test_util::logged_entries(&db, "coffee").len(),
            1
        );

        crate::commands::del::del(
            DeleteArgs {
                id_or_slug: None,
                dry_run: false,
                all_or_nothing: false,
                comment: None,
                output: Default::default(),
                ..Default::default()
            },
            &db,
        )
        .unwrap();
        assert_eq!(
            datum_core::test_util::logged_entries(&db, "coffee").len(),
            0
        );
    }

    /// `_LAST` (no protection) resolves regardless of staleness — and bare
    /// `get` defaults to it.
    #[test]
    fn last_docs_plain_last_ignores_window() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let entry = make_entry_at("mood", 100, "d1");
        let hid = entry.hid.clone();
        db.insert_entry(&entry).unwrap();

        // Stamp pointer at the entry but rewrite the time to be ancient.
        let stale = (chrono::Utc::now() - chrono::Duration::days(2)).to_rfc3339();
        db.conn()
            .execute(
                "INSERT INTO last_docs (id, hids, time) VALUES (1, ?1, ?2)",
                rusqlite::params![format!("[\"{hid}\"]"), stale],
            )
            .unwrap();

        // get is non-destructive → defaults to _LAST → no protection check.
        crate::commands::get::get(GetArgs::default(), &db).unwrap();
    }

    /// Bare `get` against a fresh DB (no pointer ever set) errors with a
    /// "no previous documents" message rather than panicking.
    #[test]
    fn last_docs_bare_get_on_fresh_db_errors_clearly() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let err = crate::commands::get::get(GetArgs::default(), &db).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("No previous documents") || msg.contains("touch a document"),
            "fresh-DB get should surface NoLastDocsRef: {msg}"
        );
    }

    /// Read-only browsing commands (tail in particular) do NOT bump the
    /// pointer — only commands that target a specific entry do.
    #[test]
    fn last_docs_tail_does_not_update_pointer() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        db.insert_entry(&make_entry_at("mood", 100, "d1")).unwrap();
        db.insert_entry(&make_entry_at("mood", 200, "d1")).unwrap();

        crate::commands::tail::tail(head_args(Some("mood"), Some(10)), &db).unwrap();

        // Pointer must still be untouched after a pure browse.
        assert!(datum_core::last_docs::get_last_docs(&db).unwrap().is_none());
    }

    /// When the pointer holds multiple hids (a future multi-insert batch
    /// or a comma-separated update), bare `get` resolves to all of them.
    /// Acceptance #4: after `dm coffee=2,coffee=3` the pointer holds two
    /// hids and a bare `dm get` returns both.
    #[test]
    fn last_docs_bare_get_returns_full_batch() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        let a = make_entry_at("coffee", 100, "d1");
        let b = make_entry_at("coffee", 200, "d1");
        let (a_hid, b_hid) = (a.hid.clone(), b.hid.clone());
        db.insert_entry(&a).unwrap();
        db.insert_entry(&b).unwrap();
        // Simulate a batch insert by stamping both hids in the pointer.
        datum_core::last_docs::set_last_docs(&db, &[a_hid.clone(), b_hid.clone()]).unwrap();

        // Bare `get` resolves _LAST → both entries are returned and
        // re-stamped onto the pointer (idempotent).
        crate::commands::get::get(GetArgs::default(), &db).unwrap();
        let pointer = datum_core::last_docs::get_last_docs(&db).unwrap().unwrap();
        let got: std::collections::HashSet<datum_core::ids::Hid> =
            pointer.hids.into_iter().collect();
        assert_eq!(
            got,
            std::collections::HashSet::from([a_hid, b_hid]),
            "bare get must surface every hid in the pointer"
        );
    }

    /// Update through the batch path stamps the pointer so a follow-up
    /// bare `get` reflects the just-mutated row.
    #[test]
    fn last_docs_update_stamps_pointer_for_followup_get() {
        use crate::commands::update_core::{update_batch_from_args, UpdateStrategy};
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        log_entry(
            Action::Switch,
            log_args("coffee", vec!["2".to_string()], None),
            &db,
        )
        .unwrap();
        let slug = datum_core::test_util::logged_entries(&db, "coffee")[0]
            .slug
            .clone();

        // Mutate via the explicit-id path; the batch should write the pointer.
        update_batch_from_args(update_args(&slug, vec!["3"]), UpdateStrategy::Replace, &db)
            .unwrap();

        let pointer = datum_core::last_docs::get_last_docs(&db).unwrap().unwrap();
        assert_eq!(pointer.hids.len(), 1);
        crate::commands::get::get(GetArgs::default(), &db).unwrap();
    }

    // ─── da-5ns.3: insert/update path wires the new schema ───────────────
    //
    // CLI scenarios from the bead description: reserved keys land on
    // entry columns, the storage layer's `derive_verb` classifies the
    // verb, and an unbound positional on `add` errors instead of silently
    // dropping the value. Unknown keys (including `value=`) fall through
    // to the user-data payload (da-53rz).

    fn make_add_args(field: &str, rest: Vec<&str>) -> LogArgs {
        let mut a = LogArgs::with_field(field);
        a.rest = rest.into_iter().map(String::from).collect();
        a
    }

    /// A timeless entry carries no duration (da-mec79): a dur-bearing
    /// note is given a time.
    fn make_timed_add_args(field: &str, rest: Vec<&str>) -> LogArgs {
        let mut a = make_add_args(field, rest);
        a.time.time = Some("10:00".into());
        a.time.yesterday = 1;
        a
    }

    #[test]
    fn add_with_state_and_dur_lands_block_switch_verb() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        // da-r17h: `note` is the timeless shape-inferring verb (auto
        // create_time id) that lets reserved keys drive the truth-table
        // classification. `Action::Occur` rejects explicit `state=` under
        // da-k5o6, and bare `add` now demands an explicit id — so the
        // truth-table contract belongs to `note`.
        log_entry(
            Action::Note,
            make_timed_add_args("focus", vec!["state=true", "dur=PT1H"]),
            &db,
        )
        .unwrap();
        let live = datum_core::test_util::logged_entries(&db, "focus");
        assert_eq!(live.len(), 1);
        let e = &live[0];
        // Timed, its trailing edge is filled (TRACKED): a block-switch.
        assert_eq!(e.verb, Verb::BlockSwitch);
        assert_eq!(e.state, Some(serde_json::json!(true)));
        assert_eq!(
            e.dur
                .as_ref()
                .map(datum_core::dur::Dur::to_storage_string)
                .as_deref(),
            Some("PT1H")
        );
    }

    #[test]
    fn add_with_state_zero_dur_following_state_lands_point_switch() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        log_entry(
            Action::Note,
            make_timed_add_args(
                "phase",
                vec!["state=true", "dur=PT0S", "following_state=false"],
            ),
            &db,
        )
        .unwrap();
        let live = datum_core::test_util::logged_entries(&db, "phase");
        assert_eq!(live.len(), 1);
        let e = &live[0];
        assert_eq!(e.verb, Verb::PointSwitch);
        assert_eq!(e.state, Some(serde_json::json!(true)));
        assert_eq!(
            e.dur
                .as_ref()
                .map(datum_core::dur::Dur::to_storage_string)
                .as_deref(),
            Some("MOMENT")
        );
        assert_eq!(e.following_state, Some(serde_json::json!(false)));
    }

    /// da-53rz: post-da-5ns the `value` column is gone, so `value=X`
    /// must fall through to the user-data payload like any other key
    /// (lands as `data.value = X`) instead of erroring as a reserved
    /// column-bound key. Hits real SQL via `log_entry` to catch any
    /// column-routing regression.
    #[test]
    fn datum_occur_with_user_value_key_lands_as_data_key() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        log_entry(Action::Occur, make_add_args("mood", vec!["value=1"]), &db).unwrap();
        let live = datum_core::test_util::logged_entries(&db, "mood");
        assert_eq!(live.len(), 1);
        let e = &live[0];
        assert_eq!(
            e.data.as_ref().and_then(|d| d.get("value")),
            Some(&serde_json::json!(1)),
            "expected data.value=1, got data={:?}",
            e.data,
        );
    }

    #[test]
    fn add_rejects_unbound_positional_value() {
        use datum_core::db::Db;
        let db = Db::open_in_memory().unwrap();
        // The first bare word is the id (da-znksm); a second has no slot.
        let err = log_entry(Action::Add, make_add_args("focus", vec!["x", "80"]), &db).unwrap_err();
        let msg = err.to_string().to_lowercase();
        assert!(
            msg.contains("unbound") || msg.contains("positional"),
            "expected unbound-positional rejection, got: {err}"
        );
    }

    #[test]
    fn update_state_recomputes_verb() {
        use datum_core::{db::Db, time::DatumTime};
        let db = Db::open_in_memory().unwrap();
        let t: chrono::DateTime<chrono::Utc> = "2024-01-01T00:00:00Z".parse().unwrap();
        let dt = DatumTime {
            utc: t,
            offset_minutes: 0,
            timezone: Some("UTC".to_string()),
            uncertainty: None,
        };
        let e = Entry::new(
            "mood",
            Verb::Switch,
            Some(serde_json::json!("happy")),
            None,
            Some(dt),
            None,
            "d1",
        );
        db.insert_entry(&e).unwrap();
        let after_seed = db.get_entry(&e.slug).unwrap();
        assert_eq!(after_seed.verb, Verb::Switch);

        // Mutate via update with a dur=PT30M — the row becomes a Block.
        crate::commands::update_core::update_from_args(
            update_args(&e.slug, vec!["dur=PT30M"]),
            crate::commands::update_core::UpdateStrategy::Replace,
            &db,
        )
        .unwrap();
        let after_update = db.get_entry(&e.slug).unwrap();
        assert_eq!(after_update.verb, Verb::Block);
        assert_eq!(
            after_update
                .dur
                .as_ref()
                .map(datum_core::dur::Dur::to_storage_string)
                .as_deref(),
            Some("PT30M")
        );
        assert_eq!(after_update.state, Some(serde_json::json!("happy")));
    }

    #[test]
    fn update_negative_dur_rejected() {
        use datum_core::{db::Db, time::DatumTime};
        let db = Db::open_in_memory().unwrap();
        let t: chrono::DateTime<chrono::Utc> = "2024-01-01T00:00:00Z".parse().unwrap();
        let dt = DatumTime {
            utc: t,
            offset_minutes: 0,
            timezone: Some("UTC".to_string()),
            uncertainty: None,
        };
        let e = Entry::new(
            "focus",
            Verb::Switch,
            Some(serde_json::json!("on")),
            None,
            Some(dt),
            None,
            "d1",
        );
        db.insert_entry(&e).unwrap();
        // Negative-dur rejection lives in the storage layer's
        // `derive_verb` call; it bubbles up from the update path.
        let err = crate::commands::update_core::update_from_args(
            update_args(&e.slug, vec!["dur=-PT5M"]),
            crate::commands::update_core::UpdateStrategy::Replace,
            &db,
        )
        .unwrap_err();
        let msg = err.to_string().to_lowercase();
        assert!(
            msg.contains("negative") || msg.contains("dur"),
            "expected negative-dur rejection, got: {err}"
        );
    }
}
