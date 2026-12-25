//! da-vmjh: the size curve. vividn's ask was "almost all data queries run
//! in normal operation will be operating on the last 3 days, so it would
//! be good to keep that data fresh and quickly available" — and the
//! corollary, "why would more data make this slower".
//!
//! So this measures the same read on two stores that differ ONLY in how
//! much history sits behind the window, and reports the ratio. Flat is
//! the pass. A tiny store proves nothing (trap 2), which is why the
//! small size is already 2k rows.
//!
//! The stopwatch is `#[ignore]`: a loaded runner makes wall-clock lie.
//! The gate is [`a_write_and_the_reads_after_it_do_not_grow_with_the_history`],
//! which counts what SQLite DOES (VM steps) on the commands themselves,
//! and the query-plan tests next to the queries
//! (`datum-core`'s `state_reads_stop_at_their_limit`,
//! `distinct_fields_seeks_and_never_scans_entries`,
//! `the_render_window_read_is_index_bounded`). Run it with:
//!
//! ```text
//! cargo test --release -p datum-commands --test state_read_scaling -- --ignored --nocapture
//! ```
use datum_core::db::Db;
use datum_core::entry::{Entry, Verb};
use datum_core::time::DatumTime;
use datum_parse::time::now_timestamp;

/// The instant every read below is anchored to. Fixed so the two stores
/// are asked exactly the same question.
fn anchor() -> jiff::Timestamp {
    "2026-09-14T12:00:00Z".parse::<jiff::Timestamp>().unwrap()
}

fn datum_time(utc: jiff::Timestamp) -> DatumTime {
    DatumTime::from_stored(utc, 0, Some("UTC"))
}

/// `n` rows spread over `fields` fields at one row per 10 minutes,
/// walking backwards from `anchor()`. Same density at both sizes, so the
/// last-few-days window holds the same number of rows either way and the
/// ONLY difference between the stores is the length of the history
/// behind it.
fn store(n: usize, fields: usize) -> Db {
    let db = Db::open_in_memory().unwrap();
    fill(&db, anchor(), n, fields);
    db
}

/// [`store`]'s rows, `n` of them back from `base`, into `db`.
fn fill(db: &Db, base: jiff::Timestamp, n: usize, fields: usize) {
    for i in 1..=n {
        let field = format!("f{}", i % fields);
        let t = base - jiff::SignedDuration::from_mins(10 * i as i64);
        // Alternate a real switch with a bare occur so both the state
        // timeline and the point renderer have something to chew on.
        let (verb, state) = if i % 3 == 2 {
            (Verb::Point, serde_json::json!(true))
        } else if i % 2 == 0 {
            (Verb::Switch, serde_json::json!("on"))
        } else {
            (Verb::Switch, serde_json::json!("off"))
        };
        let dur = (verb == Verb::Point).then(datum_core::dur::Dur::moment);
        db.insert_entry(&Entry::new(
            &field,
            verb,
            Some(state),
            None,
            Some(datum_time(t)),
            dur,
            "bench",
        ))
        .unwrap();
    }
}

/// Median wall-clock of `runs` calls, in milliseconds.
fn median_ms(runs: usize, mut f: impl FnMut()) -> f64 {
    let mut samples: Vec<f64> = (0..runs)
        .map(|_| {
            let t = std::time::Instant::now();
            f();
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    samples.sort_by(f64::total_cmp);
    samples[runs / 2]
}

#[test]
#[ignore = "stopwatch, not a gate — see the module docs"]
fn the_cost_of_a_normal_read_does_not_grow_with_the_history() {
    const FIELDS: usize = 26;
    let small = store(2_000, FIELDS);
    let large = store(50_000, FIELDS);
    let at = anchor();

    // The commands a click in the browser makes, driven at their real
    // entry points and told to write their SVG to a throwaway file so
    // the measurement covers the whole read path, not a chosen slice of
    // it. Plus the two store-level reads the bead named directly.
    let out = tempfile::tempdir().unwrap();
    let svg = out.path().join("o.svg").to_string_lossy().into_owned();
    let at_str = "2026-09-14T12:00:00Z".to_string();

    let nowview_args = |history: &str| datum_commands::args::NowviewArgs {
        history: Some(history.to_string()),
        time: datum_parse::input::TimeArgs {
            time: Some(at_str.clone()),
            ..Default::default()
        },
        width: Some(400.0),
        height: Some(300.0),
        output_file: Some(svg.clone()),
        ..Default::default()
    };

    #[allow(clippy::type_complexity)]
    let reads: Vec<(&str, Box<dyn Fn(&Db)>)> = vec![
        (
            "nowview --history 30m",
            Box::new(|db: &Db| {
                datum_commands::commands::nowview::nowview(nowview_args("30m"), db).unwrap();
            }),
        ),
        (
            "nowview --history 0",
            Box::new(|db: &Db| {
                datum_commands::commands::nowview::nowview(nowview_args("0"), db).unwrap();
            }),
        ),
        (
            "dayview",
            Box::new(|db: &Db| {
                datum_commands::commands::dayview::dayview(
                    datum_commands::args::DayviewArgs {
                        end_date: Some("2026-09-14".to_string()),
                        width: Some(400.0),
                        height: Some(300.0),
                        output_file: Some(svg.clone()),
                        ..Default::default()
                    },
                    db,
                )
                .unwrap();
            }),
        ),
        (
            "now snapshot (--json's read)",
            Box::new(|db: &Db| {
                db.current_now(&datum_core::db::NowFilter {
                    include_tracked_false: true,
                    include_ignored: true,
                    snapshot_time: Some(at),
                    fields: Vec::new(),
                })
                .unwrap();
            }),
        ),
        (
            "batch_state_at (all fields)",
            Box::new(|db: &Db| {
                let names = db.distinct_fields().unwrap();
                let refs: Vec<&str> = names.iter().map(String::as_str).collect();
                db.batch_state_at(&refs, at).unwrap();
            }),
        ),
        (
            "distinct_fields",
            Box::new(|db: &Db| {
                db.distinct_fields().unwrap();
            }),
        ),
    ];

    println!("\n{:<30} {:>10} {:>10} {:>8}", "read", "2k", "50k", "ratio");
    let mut worst: (f64, &str) = (0.0, "");
    for (label, f) in &reads {
        let s = median_ms(7, || f(&small));
        let l = median_ms(7, || f(&large));
        let ratio = l / s.max(0.001);
        println!("{label:<30} {s:>9.2}ms {l:>9.2}ms {ratio:>7.1}x");
        if ratio > worst.0 {
            worst = (ratio, label);
        }
    }
    println!(
        "\nworst: {} at {:.1}x — 25x more history behind the same window\n",
        worst.1, worst.0
    );
}

/// SQLite VM steps, in hundreds, that `argv` costs on `db` — the rows a
/// command visits, and nothing a loaded runner can move.
fn vm_steps(db: &Db, argv: &[&str]) -> usize {
    let steps = std::cell::Cell::new(0);
    let count = || {
        steps.set(steps.get() + 1);
        false
    };
    let argv = std::iter::once("datum").chain(argv.iter().copied());
    datum_core::db::with_progress(db.conn(), 100, count, || {
        datum_commands::cmd::dispatch_argv(argv.map(String::from).collect(), db).unwrap()
    });
    steps.get()
}

/// da-asgt4: on five years of data `tail -n 10` was ×26 slower than on a
/// day of it, for ten rows either way; `now`, `fields` and a one-day
/// `dayview` slower too, and the write itself. A write and the commands
/// datum.day runs after it, on two stores with the same recent days and
/// four times the history behind them, must cost the same — a field of
/// nothing but occur dots among them, which is the one "the newest state
/// row before T" finds nothing in, and a field of blocks, which reads
/// back further.
#[test]
fn a_write_and_the_reads_after_it_do_not_grow_with_the_history() {
    let stores = [2_000, 8_000].map(|n| {
        let db = store(n, 8);
        for i in 0..n / 8 {
            let t = anchor() - jiff::SignedDuration::from_mins(80 * i as i64 + 5);
            let dot = Entry::new(
                "coffee",
                Verb::Point,
                None,
                None,
                Some(datum_time(t)),
                None,
                "bench",
            );
            db.insert_entry(&dot).unwrap();
            let nap = Entry::new(
                "nap",
                Verb::Block,
                None,
                None,
                Some(datum_time(t - jiff::SignedDuration::from_mins(40))),
                datum_core::dur::Dur::parse("PT30M"),
                "bench",
            );
            db.insert_entry(&nap).unwrap();
        }
        db
    });
    let svg = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
    let svg = svg.path().to_str().unwrap();
    let commands: [&[&str]; 5] = [
        &["switch", "f1", "on", "-t", "2026-09-14T12:05:00Z"],
        &["tail", "-n", "10", "--json"],
        &["now", "--json"],
        &["fields", "--json"],
        &["dayview", "-d", "2026-09-14", "--width", "400", "-o", svg],
    ];
    for argv in commands {
        let [small, large] = [&stores[0], &stores[1]].map(|db| vm_steps(db, argv));
        assert!(
            large <= small + small / 10,
            "`{}` visits more with more history behind the same days: \
             {small} hundred VM steps on 2k rows, {large} on 8k",
            argv.join(" "),
        );
    }
}

/// da-mzhxw: a key operator reads the key as the field's record holds it
/// where the entry lands, which was every entry of the field before it, and
/// is now the newest one holding the key.
#[test]
fn a_key_edit_does_not_grow_with_the_fields_history() {
    let stores = [2_000, 8_000].map(|n| {
        let db = store(0, 1);
        for i in 1..=n {
            let t = anchor() - jiff::SignedDuration::from_mins(10 * i as i64);
            let tags = serde_json::json!({ "tags": [format!("t{i}")] });
            let e = Entry::new(
                "issue",
                Verb::Point,
                None,
                Some(tags),
                Some(datum_time(t)),
                None,
                "bench",
            );
            db.insert_entry(&e).unwrap();
        }
        db
    });
    let argv = ["occur", "issue", "tags+=new", "-t", "2026-09-14T12:05:00Z"];
    let [small, large] = [&stores[0], &stores[1]].map(|db| vm_steps(db, &argv));
    assert!(
        large <= small + small / 10,
        "`tags+=new` visits more with more of the field behind it: \
         {small} hundred VM steps on 2k entries, {large} on 8k"
    );
}

/// da-e853a: a state read looks ahead for a block still running at its
/// instant, and on a field with no later block that walked every later row
/// to find none, so a day in the past cost by its distance from now. Both
/// stores hold the same fortnight two months back, without a block; the
/// larger has six weeks more after it.
#[test]
fn a_past_day_does_not_grow_with_the_history_after_it() {
    let past = anchor() - jiff::SignedDuration::from_hours(24 * 60);
    let stores = [0, 6_000].map(|after| {
        let db = store(0, 8);
        fill(&db, past, 2_000, 8);
        fill(&db, anchor(), after, 8);
        db
    });
    let svg = tempfile::NamedTempFile::with_suffix(".svg").unwrap();
    let svg = svg.path().to_str().unwrap();
    let day = (past - jiff::SignedDuration::from_hours(24))
        .strftime("%Y-%m-%d")
        .to_string();
    let argv = ["dayview", "-d", &day, "--width", "400", "-o", svg];
    let [small, large] = [&stores[0], &stores[1]].map(|db| vm_steps(db, &argv));
    assert!(
        large <= small + small / 10,
        "a past dayview visits more with more history after it: \
         {small} hundred VM steps with none, {large} with 6k rows"
    );
}

/// da-l8240: `stats` of a past day read the zone history from its window
/// on to now, so it cost by its distance back. Both stores hold the same
/// fortnight two years back; the larger has 6k rows a year after it, which
/// neither the window, its periods line nor the read of the last year
/// reaches. Each is counted on its second run: the cache's first fill runs
/// to today by design.
#[test]
fn a_past_days_stats_do_not_grow_with_the_history_after_it() {
    let now = now_timestamp();
    let past = now - jiff::SignedDuration::from_hours(24 * 800);
    let stores = [0, 6_000].map(|after| {
        let db = Db::open_in_memory().unwrap();
        fill(&db, past, 2_000, 8);
        fill(
            &db,
            past + jiff::SignedDuration::from_hours(24 * 400),
            after,
            8,
        );
        db
    });
    let day = (past - jiff::SignedDuration::from_hours(24))
        .strftime("%Y-%m-%d")
        .to_string();
    let commands: [&[&str]; 2] = [&["stats", "f1", "-d", &day], &["stats", "-d", &day]];
    for argv in commands {
        let [small, large] = [&stores[0], &stores[1]].map(|db| {
            vm_steps(db, argv);
            vm_steps(db, argv)
        });
        assert!(
            large <= small + small / 10,
            "`{}` visits more with more history after the day: \
             {small} hundred VM steps with none, {large} with 6k rows",
            argv.join(" "),
        );
    }
}

/// da-cwpr1: `stats` with a period read the zone history and every field's
/// states outside it from the first entry on — `stats --today` was 423 ms
/// on five years against 11 ms on a day. It costs the period now: the
/// window, and for one field the year its periods line reaches back (365 d,
/// YTD). So both stores hold the same last fortnight, the larger with a
/// year of nothing and then three times as much history behind it, a
/// field of occur dots among it.
#[test]
fn stats_with_a_period_does_not_grow_with_the_history() {
    let now = now_timestamp();
    let stores = [0, 6_000].map(|behind| {
        let db = Db::open_in_memory().unwrap();
        fill(&db, now, 2_000, 8);
        let old = now - jiff::SignedDuration::from_hours(24 * 400);
        fill(&db, old, behind, 8);
        let dots = (0..250)
            .map(|i| now - jiff::SignedDuration::from_mins(80 * i + 5))
            .chain(
                (0..behind as i64 / 8).map(|i| old - jiff::SignedDuration::from_mins(80 * i + 5)),
            );
        for t in dots {
            let dot = Entry::new(
                "coffee",
                Verb::Point,
                None,
                None,
                Some(datum_time(t)),
                None,
                "bench",
            );
            db.insert_entry(&dot).unwrap();
        }
        db
    });
    let commands: [&[&str]; 3] = [
        &["stats", "--today"],
        &["stats", "f1", "--today"],
        &["stats", "coffee", "--today"],
    ];
    for argv in commands {
        let [small, large] = [&stores[0], &stores[1]].map(|db| vm_steps(db, argv));
        assert!(
            large <= small + small / 10,
            "`{}` visits more with more history behind the same days: \
             {small} hundred VM steps on 2k rows, {large} on 8k",
            argv.join(" "),
        );
    }
}

/// da-qctsr: a command's first write drops the redo tail, `DELETE FROM
/// undo_actions WHERE undone = 1`, which visited every action this copy
/// ever made: a write behind 16k of them must cost what it does behind 1k.
#[test]
fn a_write_does_not_grow_with_the_undo_stack() {
    let stores = [1_000, 16_000].map(|n| {
        let db = store(200, 8);
        db.conn()
            .execute(
                "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?1)
                 INSERT INTO undo_actions (time) SELECT '2026-09-14T12:00:00Z' FROM n",
                [n],
            )
            .unwrap();
        db
    });
    let argv = ["switch", "f1", "on", "-t", "2026-09-14T12:05:00Z"];
    let [small, large] = [&stores[0], &stores[1]].map(|db| vm_steps(db, &argv));
    assert!(
        large <= small + small / 10,
        "a write visits more behind a longer undo stack: \
         {small} hundred VM steps behind 1k actions, {large} behind 16k",
    );
}

/// da-ulu8f: a command cost time in the number of FIELDS the database
/// holds, those it never named too — every log and `tail` parsed every
/// spec (the whole registry, for the one spec it renders), and a bare field
/// word read every spec to find the alias it is. Two stores the same but
/// for ten times the fields, and the writes that made them: the commands
/// must cost the same.
#[test]
fn a_command_does_not_grow_with_the_fields_it_does_not_name() {
    let stores = [100, 1_000].map(|n| {
        let db = Db::open_in_memory().unwrap();
        for i in 0..n {
            let field = format!("issue__{i}");
            let argv = ["datum", "add", &field, "--id", "doc", "title=x"];
            datum_commands::cmd::dispatch_argv(argv.map(String::from).to_vec(), &db).unwrap();
        }
        db
    });
    let commands: [&[&str]; 9] = [
        &["occur", "tea"],
        &["tea"],
        &["switch", "mood", "calm"],
        &["mood", "happy"],
        &["tail", "-n", "1"],
        &["get", "_LAST"],
        &["update", "_LAST", "x=1"],
        &["delete", "_LAST"],
        &["setup", "tea", "--color", "red"],
    ];
    for argv in commands {
        let [small, large] = [&stores[0], &stores[1]].map(|db| vm_steps(db, argv));
        assert!(
            large <= small + small / 10,
            "`{}` visits more with more fields: {small} hundred VM steps \
             with 100 fields, {large} with 1,000",
            argv.join(" "),
        );
    }
}

/// da-38obu: a template spec costs a command nothing in the number of
/// fields it covers — they hold no spec rows, and a read finds the
/// templates by their own index. The same name is covered in both stores.
#[test]
fn a_template_costs_nothing_in_the_fields_it_covers() {
    let run = |db: &Db, argv: &[&str]| {
        let argv = std::iter::once("datum").chain(argv.iter().copied());
        datum_commands::cmd::dispatch_argv(argv.map(String::from).collect(), db).unwrap();
    };
    let stores = [100, 1_000].map(|n| {
        let db = Db::open_in_memory().unwrap();
        let states = ["--states", "queued,done"];
        run(
            &db,
            &[
                &["setup", "issue__%hid:8%", "--verb", "switch"][..],
                &states,
            ]
            .concat(),
        );
        for _ in 0..n {
            run(&db, &["add", "issue__%hid:8%", "--id", "doc", "title=x"]);
        }
        db
    });
    let commands: [&[&str]; 6] = [
        &["switch", "issue__aaaaaaaa", "queued"],
        &["issue__aaaaaaaa", "done"],
        &["occur", "tea"],
        &["tail", "-n", "1"],
        &["get", "_LAST"],
        &["setup", "issue__aaaaaaaa", "--color", "red"],
    ];
    for argv in commands {
        let [small, large] = [&stores[0], &stores[1]].map(|db| vm_steps(db, argv));
        assert!(
            large <= small + small / 10,
            "`{}` visits more with more covered fields: {small} hundred VM steps \
             with 100, {large} with 1,000",
            argv.join(" "),
        );
    }
}
