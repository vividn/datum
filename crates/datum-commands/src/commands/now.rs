//! `datum now` — snapshot of the currently-tracked fields and their states.

use anyhow::Result;
use chrono::Utc;
use datum_core::db::{Db, NowFilter};
use datum_core::time::DatumTime;
use datum_parse::time::chrono_compat::timestamp;
use datum_parse::time::{now_timestamp, utc_now};

use crate::args::{NowArgs, ShowFlag};
use crate::render::{render_pending_integrity_warning, render_snapshot};

pub fn now(args: NowArgs, db: &Db) -> Result<()> {
    // da-apbrm: `-w` redraws on every change, and each minute for the
    // clock, as `nowview -w` drew its terminal band before it drew the SVG
    // alone; in place on a terminal, as `view -w` does (da-199tl).
    if args.watch {
        use crate::commands::watch::{clear_on_terminal, watch_loop};
        let minute = Some(std::time::Duration::from_secs(60));
        return watch_loop(db, minute, |db| {
            print!("{}", clear_on_terminal());
            now_once(&args, db)
        });
    }
    now_once(&args, db)
}

fn now_once(args: &NowArgs, db: &Db) -> Result<()> {
    // da-tx8j: resolve the optional snapshot_time from time_args. When
    // ANY time arg was supplied we treat it as "the user explicitly
    // asked for a past moment" and pin the whole render to it: query
    // anchor, JSON `now`, "since" timestamps, and band suppression all
    // hang off `snapshot_time.is_some()`.
    let snapshot_time = resolve_snapshot_time(args)?;
    // da-apbrm: an hour unless `--context` says; checked before any output.
    let context_minutes = match args.context.as_deref() {
        Some(s) => {
            let d = datum_parse::time::dur::parse_duration(s)
                .map_err(|e| anyhow::anyhow!("invalid --context: '{s}': {e}"))?;
            d.as_secs().abs() as f64 / 60.0
        }
        None => 60.0,
    };

    // da-84cg + da-mpod: the snapshot is the single source of truth for
    // both the JSON wire path and the terminal renderer. Layered
    // disclosure is encoded in the `NowFilter` passed to
    // `db.current_now` — the JSON branch and the terminal branch
    // share the same construction so the two surfaces never drift.
    // Naming a field asks what it holds, off or ignored too.
    let named = !args.fields.is_empty();
    let filter = NowFilter {
        include_tracked_false: args.show_tracked || args.show_all || named,
        include_ignored: args.show_all || named,
        snapshot_time: snapshot_time.map(timestamp),
        fields: args.fields.clone(),
    };
    for field in &args.fields {
        if !db.field_exists(field)? {
            eprintln!("note: no field '{field}'");
        }
    }

    if args.show == ShowFlag::None {
        return Ok(());
    }

    if args.show == ShowFlag::Json {
        // `--show json` bypasses integrity warnings /
        // nowview band so the output is a single stable JSON document.
        let snapshot = db.current_now(&filter)?;
        let rendered = serde_json::to_string_pretty(&snapshot)?;
        println!("{rendered}");
        return Ok(());
    }

    // C4e: surface a top-line banner when there are unresolved integrity
    // warnings. Swallow read errors silently — the now view is still
    // useful even if the warning-count query trips (e.g., a future schema
    // migration hasn't run yet on this DB).
    if let Ok(n) = db.pending_integrity_count() {
        if n > 0 {
            print!("{}", render_pending_integrity_warning(n));
        }
    }

    let snapshot = db.current_now(&filter)?;
    let mut all_ignored = false;
    if !named
        && snapshot.active.is_empty()
        && snapshot.tracked_false.is_empty()
        && snapshot.ignored.is_empty()
    {
        // Discriminate "nothing tracked at all" and "everything ignored"
        // — the onboarding hints — from "tracked but holding no state"
        // (an occur field, da-k1q9o), which is `render_snapshot`'s sentinel.
        let tracked = db.get_tracked_fields(now_timestamp())?;
        if tracked.is_empty() {
            println!("No tracked fields. Use `datum track <field>` or log with `moment`/`on`.");
            return Ok(());
        }
        all_ignored = tracked.iter().all(|f| f.ignored);
    }

    let state_colors = db.get_all_state_colors()?;

    // da-coi0m, da-ky7m6: the list fits `--width`, else the terminal's
    // (`$COLUMNS` first); piped it prints whole. The band, which has no
    // whole, takes the same width, else `$COLUMNS`, else 80.
    let cols = crate::render::term_layout::row_width();

    // Overlap-count map is still computed per-field outside the
    // snapshot — `current_now` doesn't carry overlap state. Compute
    // only for the fields actually visible (active + tracked_false +
    // ignored) so the query cost scales with what we'll render.
    let mut overlap_counts = std::collections::HashMap::new();
    for a in &snapshot.active {
        let open = db.open_count_for_field(&a.field)?;
        if open >= 2 {
            overlap_counts.insert(a.field.clone(), open);
        }
    }
    for f in &snapshot.tracked_false {
        let open = db.open_count_for_field(&f.field)?;
        if open >= 2 {
            overlap_counts.insert(f.field.clone(), open);
        }
    }

    if all_ignored {
        println!("No tracked (non-ignored) fields. Use `datum track <field>`.");
    } else {
        print!(
            "{}",
            render_snapshot(
                &snapshot,
                &state_colors,
                &overlap_counts,
                !args.no_color && crate::render::colors::color_enabled(),
                cols,
            )
        );
    }

    // da-raz: `datum now` also renders a terminal nowview band beneath the
    // active-states list. `--bare` suppresses it (e.g. for piping). The
    // band spans `--context`, an hour by default, the terminal's view of
    // what the SVG `nowview` draws in pixels. A pinned snapshot_time
    // centres it on that instant (da-coi0m), as nowview's is.
    if !args.bare && context_minutes > 0.0 {
        let cols = cols.or_else(|| crate::render::term_layout::given_cols(20));
        let cols = cols.unwrap_or(80).min(u16::MAX as usize) as u16;
        print_now_band(args, db, cols, snapshot_time, context_minutes);
    }
    Ok(())
}

/// Resolve `-t/-d/-y/-q/-z` into a snapshot anchor. Returns `None` when
/// no timing flag was supplied (the legacy wall-clock-now path stays in
/// effect). Uses `DatumTime::now()` as the reference so relative
/// offsets (`-y`, `-t -1h`) compose against the host's wall-clock as a
/// user would expect.
fn resolve_snapshot_time(args: &NowArgs) -> Result<Option<chrono::DateTime<Utc>>> {
    let reference = DatumTime::now();
    let from = args
        .time
        .build(&reference)
        .map_err(|e| anyhow::anyhow!("invalid time args for `datum now`: {e}"))?;
    if from.unmodified {
        return Ok(None);
    }
    Ok(from.time.map(|dt| dt.utc()))
}

/// Render the terminal nowview band beneath `datum now`, spanning
/// `context` minutes.
///
/// `at` is the pinned snapshot time: the band is then centred on it, half
/// its window either side with the clock on the divider (da-coi0m), in
/// place of the history-then-now-panel it draws at the wall clock.
fn print_now_band(
    args: &NowArgs,
    db: &Db,
    cols: u16,
    at: Option<chrono::DateTime<Utc>>,
    context: f64,
) {
    use datum_layout::nowview_terminal::{render_nowview_terminal, TerminalConfig};

    use crate::commands::nowview::{build_fields, format_local_hh_mm};
    use crate::render::colors;

    const NOW_WIDTH_MINUTES: f64 = 5.0;

    let now = utc_now();
    let (pivot, history, after) = match at {
        Some(t) => (t, context / 2.0, context / 2.0),
        None => (now, context, 0.0),
    };
    let end = pivot + chrono::Duration::milliseconds((after * 60_000.0) as i64);
    let mut fields = match build_fields(db, end, context) {
        Ok(f) => f,
        Err(_) => return, // never block the state list on a band-render error
    };
    if !args.fields.is_empty() {
        fields.retain(|f| args.fields.contains(&f.field));
    }
    // da-tpny: the canonical color gate (NO_COLOR → FORCE_COLOR → TTY),
    // so the band colors exactly like the state list above it.
    let use_color = !args.no_color && colors::color_enabled();
    let cfg = TerminalConfig {
        end_ms: pivot.timestamp_millis(),
        now_ms: now.timestamp_millis(),
        history_minutes: history,
        now_width_minutes: NOW_WIDTH_MINUTES,
        after_minutes: after,
        cols,
        use_color,
        current_time_label: format_local_hh_mm(pivot),
    };
    let band = render_nowview_terminal(&fields, &cfg);
    println!("{band}");
}
