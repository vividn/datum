//! `datum del <id_or_slug>` — mark an entry deleted (tombstone, sync-safe).

use anyhow::Result;
use datum_core::{
    db::{Db, ListParams},
    history::ChangeKind,
    ids::Hid,
    time::DatumTime,
};

use crate::{
    args::{DeleteArgs, OutputFlagsExt},
    commands::{
        helpers::{
            drop_orphaned_bare_specs, registry_of, resolve_batch, unchanged, BatchMode, Failures,
            FieldName,
        },
        render_helpers::build_render_contexts,
    },
    render::{print_entry, show_delete},
};

pub fn del(args: DeleteArgs, db: &Db) -> Result<()> {
    let output = args.output()?;
    // da-uzxj: bare `datum delete` defaults to `_LAST`. Nothing guards that
    // default any more (da-s6no) — see the warning below.
    let pattern = args
        .id_or_slug
        .as_deref()
        .unwrap_or(datum_core::ids::resolve::LAST_TOKEN);
    let (entries, token_errors) = if args.all {
        if let Some(id) = &args.id_or_slug {
            anyhow::bail!("--all deletes every entry; it takes no ID_OR_SLUG ('{id}')");
        }
        // Every live entry `tail -A` lists, or `tail` alone with
        // `--keep-meta` (da-97gth).
        let params = ListParams {
            include_meta: !args.keep_meta,
            ..Default::default()
        };
        let entries = db.list_entries(&params)?;
        if entries.is_empty() {
            println!("Nothing to delete");
            return Ok(());
        }
        (entries, Vec::new())
    } else if args.keep_meta {
        anyhow::bail!("--keep-meta goes with --all");
    } else {
        resolve_batch(db, pattern, BatchMode::Live, FieldName::Newest)
    };

    let mut failures = Failures::resolved(args.no_atomic, &entries, token_errors)?;

    // Read before the deletes, which may take a field's spec along.
    let registry = registry_of(db, &entries);
    if args.dry_run {
        let now = DatumTime::now();
        let ctxs = build_render_contexts(&entries, db);
        for (i, entry) in entries.iter().enumerate() {
            print_entry(entry, ctxs.get(i), Some(&now), registry.as_ref());
        }
        eprintln!(
            "[dry-run] would delete {} {}",
            entries.len(),
            if entries.len() == 1 {
                "entry"
            } else {
                "entries"
            },
        );
        return failures.finish();
    }

    // da-s6no: the fifteen-minute protection on the bare `_LAST` default is
    // gone. vividn, 2026-09-15 20:19: «you can remove the delete protection,
    // since undo is so easy, but do give the warning.» A delete is a
    // tombstone and `datum undo` brings it straight back, so the pointer's
    // age is worth SAYING — it is not worth a prompt the user answers blind
    // on a tty, or a refusal everywhere else (a script, the web app, which
    // have no stdin to answer with). Past ten minutes the warning names the
    // age, as the pointer's: when `_LAST` was set, which says nothing of when
    // the entry it names happened (da-nduwi). Nothing stops. An explicit id
    // names its own target and needs no warning about the pointer.
    if args.id_or_slug.is_none() && !args.all {
        crate::commands::helpers::warn_if_stale_default_last("deleting _LAST, set", db);
    }

    // Every write, `_LAST` included, lands before anything prints: a reader
    // closing the pipe ends the process at the print (da-ki5j3).
    let why = args.comment.as_ref().map(|c| format!("deleted: {c}"));
    // A field left with no live entry takes its bare spec with it, into the
    // same `_LAST` (da-elv6d), so `undo` restores both; `--keep-meta` keeps
    // every spec. One by one the specs go last, as a spec may be a target too.
    let kind = ChangeKind::UserEdit;
    let with_specs = !args.keep_meta && !args.no_atomic;
    let mut deleted = failures.write(
        &entries,
        |e| e.slug.as_str(),
        |entries| {
            let hids: Vec<&str> = entries.iter().map(|e| e.hid.as_str()).collect();
            let deleted = db.soft_delete_entries(&hids, kind, why.as_deref(), with_specs);
            unchanged(hids.len() > 1, deleted.map_err(Into::into))
        },
    )?;
    if args.no_atomic && !args.keep_meta {
        let (specs, dropped) = drop_orphaned_bare_specs(db, &deleted, kind);
        deleted.extend(specs);
        failures.keep("spec", dropped)?;
    }
    let deleted_hids: Vec<Hid> = deleted.iter().map(|e| e.hid.clone()).collect();
    if !deleted_hids.is_empty() {
        let _ = datum_core::last_docs::set_last_docs(db, &deleted_hids);
    }
    if args.all {
        // A wipe echoes its count, not a line per row.
        println!(
            "Deleted {} {} — `datum undo` brings {} back",
            deleted.len(),
            if deleted.len() == 1 {
                "entry"
            } else {
                "entries"
            },
            if deleted.len() == 1 { "it" } else { "them" },
        );
    } else {
        for dead in &deleted {
            show_delete(dead, registry.as_ref(), &output);
        }
    }
    failures.finish()
}
