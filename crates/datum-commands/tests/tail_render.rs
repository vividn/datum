//! Renderer-level tests for `datum tail` (da-n1q):
//!
//! - Relative-day prefix appears on rows from a different calendar day.
//! - Today rows keep the bare `HH:MM:SS+TZ` form.
//! - The state cell goes through the canonical `format_state_group` →
//!   `datum switch`-shaped left/state/right group.
//!
//! We hit the renderer entry points directly with synthetic entries so the
//! tests don't depend on the SQLite layer or wall-clock drift.
use datum_commands::render::{
    colors::strip_ansi, format_info_line_at, format_state_group, format_table_with,
    table_columns_with, RenderContext, TableArgs, TimeMetricCol,
};
use datum_core::{
    entry::{Entry, Verb},
    ids::QuickRef,
    time::DatumTime,
};
use datum_test_util::{color_scope, no_color_scope};
use serde_json::json;

fn dt(y: i32, mo: u32, d: u32, h: u32, m: u32) -> DatumTime {
    let utc: jiff::Timestamp = format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:00Z")
        .parse::<jiff::Timestamp>()
        .unwrap();
    DatumTime::from_stored(utc, 0, Some("UTC"))
}

fn entry_at(field: &str, verb: Verb, value: Option<serde_json::Value>, t: DatumTime) -> Entry {
    Entry::new(field, verb, value, None, Some(t), None, "test-device")
}

fn entry_no_time(field: &str, verb: Verb, value: Option<serde_json::Value>) -> Entry {
    Entry::new(field, verb, value, None, None, None, "test-device")
}

#[test]
fn tail_today_row_has_no_date_prefix() {
    let _g = no_color_scope();
    let now = dt(2026, 4, 22, 17, 0);
    let e = entry_at("coffee", Verb::Point, None, dt(2026, 4, 22, 9, 15));
    let line = strip_ansi(&format_info_line_at(
        &e,
        None,
        &RenderContext::default(),
        &now,
    ));
    assert!(
        line.starts_with("09:15:00"),
        "today entries omit the date prefix: {line:?}"
    );
    assert!(!line.contains("-1d"));
    assert!(!line.contains("-2d"));
}

#[test]
fn tail_yesterday_row_has_minus_one_d_prefix() {
    let _g = no_color_scope();
    let now = dt(2026, 4, 22, 17, 0);
    let e = entry_at("coffee", Verb::Point, None, dt(2026, 4, 21, 9, 15));
    let line = strip_ansi(&format_info_line_at(
        &e,
        None,
        &RenderContext::default(),
        &now,
    ));
    assert!(
        line.starts_with("-1d "),
        "yesterday → '-1d ' prefix: {line:?}"
    );
}

#[test]
fn tail_three_day_old_row_uses_relative_d_prefix() {
    let _g = no_color_scope();
    let now = dt(2026, 4, 22, 17, 0);
    let e = entry_at("coffee", Verb::Point, None, dt(2026, 4, 19, 9, 15));
    let line = strip_ansi(&format_info_line_at(
        &e,
        None,
        &RenderContext::default(),
        &now,
    ));
    assert!(
        line.starts_with("-3d "),
        "3 days back → '-3d ' prefix: {line:?}"
    );
}

#[test]
fn tail_old_row_uses_iso_date_prefix() {
    let _g = no_color_scope();
    let now = dt(2026, 4, 22, 17, 0);
    let e = entry_at("coffee", Verb::Point, None, dt(2024, 12, 13, 9, 15));
    let line = strip_ansi(&format_info_line_at(
        &e,
        None,
        &RenderContext::default(),
        &now,
    ));
    assert!(
        line.starts_with("2024-12-13 "),
        "rows older than 3 days → ISO-date prefix: {line:?}"
    );
}

#[test]
fn tail_future_row_uses_plus_d_prefix() {
    let _g = no_color_scope();
    let now = dt(2026, 4, 22, 17, 0);
    let e = entry_at("plan", Verb::Point, None, dt(2026, 4, 24, 9, 15));
    let line = strip_ansi(&format_info_line_at(
        &e,
        None,
        &RenderContext::default(),
        &now,
    ));
    assert!(
        line.starts_with("+2d "),
        "2 days ahead → '+2d ' prefix: {line:?}"
    );
}

/// da-pdne: the future-underline marker must compare against the passed
/// `now`, not the wall clock — a batch rendered against a pinned reference
/// underlines exactly the rows past that reference. Both instants here are
/// in the past at real run time, so this only passes via `now`.
#[test]
fn tail_future_underline_uses_passed_now() {
    let _g = color_scope();
    const UNDERLINE: &str = "\x1b[4m";
    let now = dt(2026, 4, 22, 17, 0);
    let just_after = entry_at("plan", Verb::Point, None, dt(2026, 4, 22, 17, 1));
    let line = format_info_line_at(&just_after, None, &RenderContext::default(), &now);
    assert!(
        line.contains(UNDERLINE),
        "row 1m past the pinned now must be underlined: {line:?}"
    );
    let just_before = entry_at("plan", Verb::Point, None, dt(2026, 4, 22, 16, 59));
    let line = format_info_line_at(&just_before, None, &RenderContext::default(), &now);
    assert!(
        !line.contains(UNDERLINE),
        "row 1m before the pinned now must not be underlined: {line:?}"
    );
}

#[test]
fn tail_state_cell_uses_lead_state_trail_group() {
    // Per da-fck: a `switch happy` row with prior `tired` renders as
    // `[LEAD][state cell][TRAIL]` — bg-coloured slots, no arrows.
    let _g = no_color_scope();
    let e = entry_at(
        "mood",
        Verb::Switch,
        Some(json!("happy")),
        dt(2026, 4, 22, 9, 15),
    );
    let ctx = RenderContext {
        lead_state: Some(json!("tired")),
        trail_state: Some(json!("happy")),
        prior_state_ignored: false,
        ..Default::default()
    };
    let group = format_state_group(&e, None, &ctx).expect("state group");
    let stripped = strip_ansi(&group);
    assert!(
        stripped.contains("happy"),
        "current state badge: {stripped:?}"
    );
    assert!(
        !stripped.contains("←"),
        "no left arrow in new layout: {stripped:?}"
    );
    assert!(
        !stripped.contains("→"),
        "no right arrow in new layout: {stripped:?}"
    );
}

#[test]
fn tail_state_cell_for_start_uses_bg_slots() {
    // `datum start` writes a Switch row with state=true (legacy `Verb::Start`
    // collapsed in da-8y2q.2). The canonical group emits the `start` badge,
    // with LEAD/TRAIL slots coloured by surrounding state.
    let _g = no_color_scope();
    let e = entry_at(
        "workout",
        Verb::Switch,
        Some(serde_json::json!(true)),
        dt(2026, 4, 22, 9, 15),
    );
    let ctx = RenderContext::default();
    let group = format_state_group(&e, None, &ctx).expect("state group");
    let stripped = strip_ansi(&group);
    assert!(stripped.contains("on"), "on label: {stripped:?}");
    assert!(
        !stripped.contains("→"),
        "no arrows in new layout: {stripped:?}"
    );
    // Default ctx → both slots are empty → two IGNORED-bg two-column
    // slots flanking the state body, flush against it (da-25l, da-pc7x7).
    // Stripped form is exactly "  on  " — two spaces on each side.
    assert_eq!(
        stripped, "  on  ",
        "two IGNORED slots flank the state cell flush: {stripped:?}"
    );
    assert!(
        !stripped.contains("∅"),
        "no ∅ glyph in slots post-da-25l: {stripped:?}"
    );
}

#[test]
fn tail_row_with_at_has_no_c_prefix() {
    // ITEM B (da-7jl): rows with an at render their timestamp
    // bare, no creation prefix.
    let _g = no_color_scope();
    let now = dt(2026, 4, 22, 17, 0);
    let e = entry_at("coffee", Verb::Point, None, dt(2026, 4, 22, 9, 15));
    let line = strip_ansi(&format_info_line_at(
        &e,
        None,
        &RenderContext::default(),
        &now,
    ));
    assert!(
        line.starts_with("09:15:00"),
        "occur row: bare time: {line:?}"
    );
    assert!(
        !line.starts_with('c'),
        "occur row must not be prefixed with 'c': {line:?}"
    );
}

#[test]
fn tail_row_without_at_uses_create_time_with_grey_c_prefix() {
    // ITEM B (da-7jl): when the row has neither start_time nor end_time,
    // hybrid mode falls back to create_time prefixed by a gray 'c' so the
    // time column is never empty. Mirrors the table renderer's
    // `format_grey_prefix("c", ...)` path in render/mod.rs.
    let _g = no_color_scope();
    let now = dt(2026, 4, 22, 17, 0);
    let mut e = entry_no_time("person", Verb::Point, Some(json!({"name": "john"})));
    // Pin create_time deterministically to today so the relative-day
    // prefix is suppressed and the row starts with the bare 'c' marker.
    e.create_time = "2026-04-22T09:15:00Z".parse::<jiff::Timestamp>().unwrap();

    let line = strip_ansi(&format_info_line_at(
        &e,
        None,
        &RenderContext::default(),
        &now,
    ));
    assert!(
        line.starts_with('c'),
        "no-occur-time row: must start with 'c' creation prefix: {line:?}"
    );
    // The body after 'c' is an HH:MM:SS stamp in the host's local zone;
    // we only assert the prefix shape — exact local time depends on tz.
    assert!(
        line.contains(":"),
        "stamp digits follow the 'c' prefix: {line:?}"
    );
}

// ─── da-qfv0: repeated-state `!` warning marker ─────────────────────────────

/// A switch whose state matches the prior state (most often the user forgot
/// to log an intermediate transition) paints a literal `!` in the LEAD slot,
/// its second column beside the state, so the no-op is visible at a glance.
#[test]
fn tail_state_repeat_emits_warning_glyph_in_lead_slot() {
    let _g = no_color_scope();
    let e = entry_at(
        "body",
        Verb::Switch,
        Some(json!("vertical")),
        dt(2026, 4, 22, 14, 30),
    );
    let ctx = RenderContext {
        lead_state: Some(json!("vertical")),
        trail_state: Some(json!("vertical")),
        is_state_repeat: true,
        ..Default::default()
    };
    let stripped = strip_ansi(&format_state_group(&e, None, &ctx).expect("state group"));
    assert!(
        stripped.starts_with(" !vertical"),
        "LEAD slot must carry the `!` marker: {stripped:?}"
    );
    assert!(
        stripped.contains("vertical"),
        "state cell still renders the value: {stripped:?}"
    );
}

/// A normal transition (different prior state) leaves the LEAD slot alone —
/// no `!`, just the prior-state coloured space.
#[test]
fn tail_normal_transition_has_no_warning_glyph() {
    let _g = no_color_scope();
    let e = entry_at(
        "body",
        Verb::Switch,
        Some(json!("vertical")),
        dt(2026, 4, 22, 14, 30),
    );
    let ctx = RenderContext {
        lead_state: Some(json!("sit")),
        trail_state: Some(json!("vertical")),
        is_state_repeat: false,
        ..Default::default()
    };
    let stripped = strip_ansi(&format_state_group(&e, None, &ctx).expect("state group"));
    assert!(
        !stripped.contains('!'),
        "no `!` on a state change: {stripped:?}"
    );
}

/// A repeated `off` (the prior slot `Bool(false)`, uncoloured) still gets
/// the `!`, on the terminal's own background (da-jvnrm, vividn, 2026-11-07:
/// «a repeated 'off' no longer gets a yellow ! and it should»).
#[test]
fn tail_state_repeat_marker_when_prior_field_ended() {
    let _g = no_color_scope();
    let e = entry_at(
        "workout",
        Verb::Switch,
        Some(serde_json::json!(false)),
        dt(2026, 4, 22, 14, 30),
    );
    let ctx = RenderContext {
        lead_state: Some(serde_json::json!(false)),
        trail_state: Some(serde_json::json!(false)),
        is_state_repeat: true,
        ..Default::default()
    };
    let stripped = strip_ansi(&format_state_group(&e, None, &ctx).expect("state group"));
    assert!(stripped.contains("!off"), "{stripped:?}");
}

// ─── da-8sx8: the `_N` quickId column ───────────────────────────────────────

/// Render a table with no width budget, one context per entry.
fn render_table_with_ctxs(entries: &[Entry], ctxs: &[RenderContext]) -> String {
    let args = TableArgs {
        metric: TimeMetricCol::At,
        ..Default::default()
    };
    let now = dt(2026, 5, 22, 17, 0);
    strip_ansi(&format_table_with(entries, Some(ctxs), Some(&now), None, &args).unwrap_or_default())
}

#[test]
fn tail_table_shows_quick_ordinals() {
    let _g = no_color_scope();
    let entries = [
        entry_at("mood", Verb::Point, None, dt(2026, 5, 22, 9, 15)),
        entry_at("coffee", Verb::Point, None, dt(2026, 5, 22, 10, 15)),
        entry_at("tea", Verb::Point, None, dt(2026, 5, 22, 11, 15)),
    ];
    let ctxs = [
        RenderContext {
            quick_ordinal: Some(QuickRef {
                future: false,
                n: 7,
            }),
            ..Default::default()
        },
        RenderContext {
            quick_ordinal: Some(QuickRef {
                future: false,
                n: 2,
            }),
            ..Default::default()
        },
        RenderContext {
            quick_ordinal: Some(QuickRef { future: true, n: 1 }),
            ..Default::default()
        },
    ];
    let table = render_table_with_ctxs(&entries, &ctxs);
    let mut lines = table.lines();
    assert!(
        lines.next().unwrap_or("").starts_with("ref "),
        "header carries the column: {table:?}"
    );
    assert!(lines.next().unwrap_or("").starts_with("_7 "), "{table:?}");
    assert!(lines.next().unwrap_or("").starts_with("_2 "), "{table:?}");
    // An entry after now (da-xxmhn).
    assert!(lines.next().unwrap_or("").starts_with("_+1 "), "{table:?}");
    assert!(
        !table.contains(&entries[0].hid.0[..5]),
        "no hid column: {table:?}"
    );
}

#[test]
fn tail_table_refs_a_row_without_an_ordinal_by_its_hid() {
    // Preview surfaces (`get` / `del` / `update`) pass contexts with no
    // ordinal: the ref column is the hid (da-kjikt).
    let _g = no_color_scope();
    let entries = [entry_at("mood", Verb::Point, None, dt(2026, 5, 22, 9, 15))];
    let ctxs = [RenderContext::default()];
    let table = render_table_with_ctxs(&entries, &ctxs);
    let mut lines = table.lines();
    assert!(lines.next().unwrap_or("").starts_with("ref "), "{table:?}");
    let hid = &entries[0].hid.0[..5];
    assert!(lines.next().unwrap_or("").starts_with(hid), "{table:?}");
    assert!(!table.contains("_n") && !table.contains("hid"), "{table:?}");
}

#[test]
fn tail_table_refs_rows_past_the_cap_by_their_hid() {
    // A row the map doesn't cover is its hid in the ref column; the rows
    // around it keep their own ordinals.
    let _g = no_color_scope();
    let entries = [
        entry_at("mood", Verb::Point, None, dt(2026, 5, 22, 9, 15)),
        entry_at("mood", Verb::Point, None, dt(2026, 5, 22, 10, 15)),
    ];
    let ctxs = [
        RenderContext::default(),
        RenderContext {
            quick_ordinal: Some(QuickRef {
                future: false,
                n: 1,
            }),
            ..Default::default()
        },
    ];
    let table = render_table_with_ctxs(&entries, &ctxs);
    let mut lines = table.lines();
    assert!(lines.next().unwrap_or("").starts_with("ref "), "{table:?}");
    let past = lines.next().unwrap_or("");
    assert!(past.starts_with(&entries[0].hid.0[..5]), "{table:?}");
    assert!(lines.next().unwrap_or("").starts_with("_1 "), "{table:?}");
}

// ─── da-431c: the ref (`_n`) is the first column ────────────────────────────

/// A switch row with a duration, and the context that numbers it `_1`.
fn numbered_block() -> (Entry, RenderContext) {
    let e = Entry::new(
        "posture",
        Verb::BlockSwitch,
        Some(json!("standing")),
        None,
        Some(dt(2026, 5, 22, 9, 15)),
        Some(datum_parse::Dur::of_secs(1800)),
        "test-device",
    );
    let ctx = RenderContext {
        quick_ordinal: Some(QuickRef {
            future: false,
            n: 1,
        }),
        ..Default::default()
    };
    (e, ctx)
}

/// The header's words, in the order the terminal prints them.
fn header_words(entries: &[Entry], ctxs: &[RenderContext]) -> Vec<String> {
    let table = render_table_with_ctxs(entries, ctxs);
    let header = table.lines().next().unwrap_or("");
    // `(+0) time` carries its offset; keep the word.
    header
        .split_whitespace()
        .filter(|w| !w.starts_with('('))
        .map(str::to_string)
        .collect()
}

/// The keys `--json` hands the browser, in its order.
fn column_keys(entries: &[Entry], ctxs: &[RenderContext]) -> Vec<String> {
    let args = TableArgs {
        metric: TimeMetricCol::At,
        ..Default::default()
    };
    let now = dt(2026, 5, 22, 17, 0);
    table_columns_with(entries, Some(ctxs), Some(&now), None, &args)
        .into_iter()
        .map(|c| c.key)
        .collect()
}

#[test]
fn quick_column_leads_the_table_with_and_without_dur() {
    let _g = no_color_scope();
    let (block, ctx) = numbered_block();
    assert_eq!(
        header_words(std::slice::from_ref(&block), std::slice::from_ref(&ctx)),
        ["ref", "time", "field", "state", "dur"]
    );
    assert_eq!(
        column_keys(std::slice::from_ref(&block), std::slice::from_ref(&ctx)),
        ["ref", "time", "field", "state", "dur"]
    );

    let point = entry_at("coffee", Verb::Point, None, dt(2026, 5, 22, 9, 15));
    assert_eq!(
        header_words(std::slice::from_ref(&point), std::slice::from_ref(&ctx)),
        ["ref", "time", "field", "s"]
    );
    assert_eq!(
        column_keys(std::slice::from_ref(&point), std::slice::from_ref(&ctx))[0],
        "ref"
    );
}

/// da-ftg8p: a TRACK document in the window adds no column of its own.
/// The `action` word it used to write was the only thing that ever filled
/// one in a table, so a single declaration conjured a column into being
/// and every other row's cells slid sideways to pay for it. vividn: "that is
/// really jarring and unneccessary… the null sign already indicates well
/// that something was IGNORED before".
#[test]
fn a_track_row_adds_no_column_of_its_own() {
    let _g = no_color_scope();
    let (block, ctx) = numbered_block();
    // da-gvcen: `datum attend` is what writes a TRACK row now — a first log
    // declares its field in its own `following_state` instead — so the row
    // is built the way that command builds it, at an instant of its own.
    let track = datum_core::track::track_entry(
        &block.field,
        datum_core::action::Action::Switch,
        dt(2026, 5, 22, 8, 45),
        "test-device",
    );
    let track_ctx = RenderContext {
        quick_ordinal: Some(QuickRef {
            future: false,
            n: 2,
        }),
        ..Default::default()
    };
    let alone = [block.clone()];
    let alone_ctxs = [ctx.clone()];
    let with_track = [track, block];
    let with_track_ctxs = [track_ctx, ctx];

    // The same columns, in the same order, with the same header words.
    assert_eq!(
        header_words(&with_track, &with_track_ctxs),
        header_words(&alone, &alone_ctxs)
    );
    assert_eq!(
        column_keys(&with_track, &with_track_ctxs),
        column_keys(&alone, &alone_ctxs)
    );
    assert!(
        !column_keys(&with_track, &with_track_ctxs).contains(&"action".to_string()),
        "no action column"
    );

    // And the shared row is laid out identically — same widths, so the
    // cells fall in the same columns whether the declaration is in the
    // window or a narrower `-n` has cut it off.
    let table = render_table_with_ctxs(&with_track, &with_track_ctxs);
    let alone_table = render_table_with_ctxs(&alone, &alone_ctxs);
    assert_eq!(
        table.lines().last(),
        alone_table.lines().last(),
        "{table:?} vs {alone_table:?}"
    );
    // The action WORD: the row's state cell says ATTENDED (da_d2hmrs7h).
    assert!(
        !table.contains(datum_core::track::track_action_label(
            datum_core::action::Action::Switch
        )),
        "the declaration names no action in a table: {table:?}"
    );
}

#[test]
fn narrow_terminal_still_squeezes_the_state_not_the_quick_column() {
    // The width budget sacrifices by column KIND — state takes what is
    // left, field shrinks toward its floor — so moving `_n` to the front
    // changes nothing about which column gives way.
    let _g = no_color_scope();
    let e = entry_at(
        "body",
        Verb::Switch,
        Some(json!(["vertical", "sit", "sofa", "office", "kitchen"])),
        dt(2026, 5, 22, 9, 15),
    );
    let ctx = RenderContext {
        quick_ordinal: Some(QuickRef {
            future: false,
            n: 1,
        }),
        ..Default::default()
    };
    let args = TableArgs {
        metric: TimeMetricCol::At,
        max_total_width: Some(36),
        ..Default::default()
    };
    let now = dt(2026, 5, 22, 17, 0);
    let table = strip_ansi(
        &format_table_with(
            std::slice::from_ref(&e),
            Some(std::slice::from_ref(&ctx)),
            Some(&now),
            None,
            &args,
        )
        .unwrap_or_default(),
    );
    let row = table.lines().nth(1).unwrap_or("");
    assert!(row.starts_with("_1  "), "{table:?}");
    assert!(row.contains("body"), "{table:?}");
    assert!(
        !row.contains("vertical,sit,sofa,office,kitchen"),
        "{table:?}"
    );
    assert_no_row_wider_than(&table, 36);
}

// ─── da-ftw3: per-state and per-field truncation in the table path ──────────

fn render_table(entries: &[Entry], total_width: usize) -> String {
    let args = TableArgs {
        metric: TimeMetricCol::At,
        max_total_width: Some(total_width),
        ..Default::default()
    };
    let now = dt(2026, 5, 22, 17, 0);
    format_table_with(entries, None, Some(&now), None, &args).unwrap_or_default()
}

/// Every emitted row stays within the budget — the hard rule (no wrap).
fn assert_no_row_wider_than(table: &str, budget: usize) {
    for line in table.lines() {
        let w = datum_commands::render::visible_width(line);
        assert!(
            w <= budget,
            "row exceeds budget {budget}: width={w}, line={line:?}"
        );
    }
}

#[test]
fn tail_table_per_state_truncates_long_array_states() {
    let _g = no_color_scope();
    let e = entry_at(
        "body",
        Verb::Switch,
        Some(json!(["vertical", "sit", "sofa"])),
        dt(2026, 5, 22, 9, 15),
    );
    let table = strip_ansi(&render_table(std::slice::from_ref(&e), 40));
    // Every parallel state should appear at least in its truncated form
    // — `ve…`, `sit`, `so…` — when the column squeezes them. The exact
    // body width depends on the rest of the layout, but the row must
    // never wrap and the truncation marker must be present.
    let data_line = table.lines().nth(1).unwrap_or("");
    assert!(data_line.contains("body"), "field cell: {data_line:?}");
    assert!(
        data_line.contains('…') || data_line.contains("vertical,sit,sofa"),
        "either full or per-state-truncated: {data_line:?}"
    );
    assert_no_row_wider_than(&table, 40);
}

#[test]
fn tail_table_drop_mode_with_plus_k_marker() {
    let _g = no_color_scope();
    // Five long states force drop-mode at narrow budgets.
    let e = entry_at(
        "body",
        Verb::Switch,
        Some(json!(["vertical", "sit", "sofa", "office", "kitchen"])),
        dt(2026, 5, 22, 9, 15),
    );
    let table = strip_ansi(&render_table(std::slice::from_ref(&e), 30));
    let data_line = table.lines().nth(1).unwrap_or("");
    assert!(
        data_line.contains('+'),
        "drop-mode `+k` marker present: {data_line:?}"
    );
    assert_no_row_wider_than(&table, 30);
}

#[test]
fn tail_table_field_capped_with_ellipsis() {
    let _g = no_color_scope();
    // `environment` is 11 chars, over the 10-char cap.
    let e = entry_at(
        "environment",
        Verb::Switch,
        Some(json!("ambient")),
        dt(2026, 5, 22, 9, 15),
    );
    let table = strip_ansi(&render_table(std::slice::from_ref(&e), 50));
    let data_line = table.lines().nth(1).unwrap_or("");
    assert!(
        data_line.contains("environme…"),
        "field truncated at cap=10: {data_line:?}"
    );
    assert!(
        !data_line.contains("environment "),
        "no full field name after cap: {data_line:?}"
    );
    assert_no_row_wider_than(&table, 50);
}

#[test]
fn tail_table_no_wrap_under_very_narrow_budget() {
    let _g = no_color_scope();
    // Long field + long parallel states + a very narrow terminal —
    // the hard rule says: no row may wrap. We don't constrain the
    // exact content; we only enforce the invariant.
    let e = entry_at(
        "brushteeth",
        Verb::Switch,
        Some(json!(["vertical", "sit", "sofa", "office"])),
        dt(2026, 5, 22, 9, 15),
    );
    let table = strip_ansi(&render_table(std::slice::from_ref(&e), 30));
    assert_no_row_wider_than(&table, 30);
}

// ─── da-lkji: header reference offset + grey ± uncertainty suffix ────────────

fn dt_off(y: i32, mo: u32, d: u32, h: u32, m: u32, offset_minutes: i32, tz: &str) -> DatumTime {
    DatumTime::from_stored(
        format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:00Z")
            .parse::<jiff::Timestamp>()
            .unwrap(),
        offset_minutes,
        Some(tz),
    )
}

/// Mixed-offset batch: the most common UTC offset moves to the header;
/// only the off-offset row carries its `(±off)`, in a `tz` column; only the uncertain
/// row carries a `±` in its seconds' place; plain rows are bare `HH:MM:SS`.
#[test]
fn tail_table_offset_in_header_tz_column_only_when_differing() {
    let _g = no_color_scope();
    // now: 2026-04-22 17:00 in +2 — all rows land on "today".
    let now = dt_off(2026, 4, 22, 15, 0, 120, "Europe/Berlin");
    let plain = entry_at(
        "coffee",
        Verb::Point,
        None,
        dt_off(2026, 4, 22, 20, 55, 120, "Europe/Berlin"),
    );
    let mut uncertain = entry_at(
        "coffee",
        Verb::Point,
        None,
        dt_off(2026, 4, 22, 19, 0, 120, "Europe/Berlin"),
    );
    uncertain.set_at_uncertainty(Some("PT3M".to_string()));
    let off_offset = entry_at(
        "coffee",
        Verb::Point,
        None,
        dt_off(2026, 4, 22, 8, 15, 60, "Europe/London"),
    );
    let entries = vec![plain, uncertain, off_offset];

    let args = TableArgs {
        metric: TimeMetricCol::At,
        ..Default::default()
    };
    let table = strip_ansi(&format_table_with(&entries, None, Some(&now), None, &args).unwrap());
    let lines: Vec<&str> = table.lines().collect();
    assert!(
        lines[0].contains("(+2) time"),
        "header carries the reference offset: {:?}",
        lines[0]
    );

    let plain_line = lines[1];
    assert!(plain_line.contains("22:55:00"), "{plain_line:?}");
    assert!(
        !plain_line.contains('(') && !plain_line.contains('±'),
        "same-offset exact row is bare HH:MM:SS: {plain_line:?}"
    );

    let uncertain_line = lines[2];
    // The time cell alone: the row's random hid, its leading ref cell
    // (da-kjikt), may hold "3m" (da-ovved).
    let uncertain_time = uncertain_line
        .split_once(' ')
        .unwrap()
        .1
        .split("coffee")
        .next()
        .unwrap();
    assert!(
        uncertain_time.contains("21:00:± ") && !uncertain_time.contains("3m"),
        "uncertain row: ± in its seconds' place, no amount: {uncertain_line:?}"
    );
    assert!(
        !uncertain_line.contains('('),
        "same-offset row's tz cell is empty: {uncertain_line:?}"
    );

    let off_line = lines[3];
    assert!(
        off_line.contains(" (+1)   09:15:00 ") && lines[0].contains(" tz "),
        "differing row's offset is in the tz column: {table}"
    );
    assert!(
        !off_line.contains('±'),
        "exact row carries no ± suffix: {off_line:?}"
    );

    // HH:MM columns stay aligned: every clock ends at the same column,
    // the ± as wide as the seconds (da-dj8v0,
    // da-d4xhl).
    let clock_end = |line: &str, clock: &str| line.find(clock).map(|i| i + clock.len());
    let e1 = clock_end(plain_line, "22:55");
    let e2 = clock_end(uncertain_line, "21:00");
    let e3 = clock_end(off_line, "09:15");
    assert!(
        e1.is_some() && e1 == e2 && e2 == e3,
        "clock alignment: {table}"
    );
}

/// da_hkoe2fc2: a relative day, a date and another zone in one table leave
/// every clock at one column; a table all in one zone has no `tz` column.
#[test]
fn tail_table_clocks_align_across_days_and_zones() {
    let _g = no_color_scope();
    let now = dt_off(2026, 4, 22, 15, 0, 60, "Europe/London");
    let row = |day, h, offset, tz| {
        entry_at(
            "tea",
            Verb::Point,
            None,
            dt_off(2026, 4, day, h, 0, offset, tz),
        )
    };
    let mut entries = vec![
        row(2, 7, 60, "Europe/London"),
        row(20, 7, 60, "Europe/London"),
        row(20, 12, -300, "America/Chicago"),
        row(22, 10, 60, "Europe/London"),
    ];
    let args = TableArgs {
        metric: TimeMetricCol::At,
        ..Default::default()
    };
    let table = |entries: &[Entry]| {
        strip_ansi(&format_table_with(entries, None, Some(&now), None, &args).unwrap())
    };
    let mixed = table(&entries);
    let lines: Vec<&str> = mixed.lines().collect();
    assert!(lines[0].contains(" tz "), "{mixed}");
    let clocks: Vec<_> = lines[1..].iter().map(|l| l.find(":00:00")).collect();
    assert!(clocks[0].is_some(), "{mixed}");
    assert!(clocks.iter().all(|c| *c == clocks[0]), "{mixed}");
    let zoned: Vec<_> = lines[1..].iter().map(|l| l.contains("(-5) ")).collect();
    assert_eq!(zoned, [false, false, true, false], "{mixed}");
    assert!(lines[3].contains(" -2d 07:00:00 "), "{mixed}");

    entries.remove(2);
    let one = table(&entries);
    assert!(!one.contains(" tz ") && one.contains("(+1) time"), "{one}");
}

/// Two offsets tied on count and on their newest instant (one instant logged
/// in two zones) pick the offset of the row listed last, every time: the
/// votes are a HashMap, whose order is seeded per map (da-2grmc).
#[test]
fn tail_table_header_offset_tie_at_one_instant_is_the_row_listed_last() {
    let _g = no_color_scope();
    let now = dt_off(2026, 4, 22, 15, 0, 120, "Europe/Berlin");
    let utc = entry_at(
        "coffee",
        Verb::Point,
        None,
        dt_off(2026, 4, 22, 7, 0, 0, "UTC"),
    );
    let berlin = entry_at(
        "walk",
        Verb::Point,
        None,
        dt_off(2026, 4, 22, 7, 0, 120, "Europe/Berlin"),
    );
    let args = TableArgs {
        metric: TimeMetricCol::At,
        ..Default::default()
    };
    for (entries, want) in [
        (vec![utc.clone(), berlin.clone()], "(+2) time"),
        (vec![berlin, utc], "(+0) time"),
    ] {
        for _ in 0..32 {
            let table =
                strip_ansi(&format_table_with(&entries, None, Some(&now), None, &args).unwrap());
            let header = table.lines().next().unwrap();
            assert!(header.contains(want), "want {want}: {header:?}");
        }
    }
}

/// The tz column's `(±off)` and an uncertain time's `±` are grey (GREY_FG);
/// the clock stays unpainted.
#[test]
fn tail_table_tz_cell_and_uncertainty_suffix_are_grey() {
    let _g = color_scope();
    const GREY: &str = "\x1b[90m";
    const RESET: &str = "\x1b[0m";
    // The wire bytes, not the renderer's constants (which tests/ cannot
    // see): the claim is that these exact escapes reach the terminal.
    let now = dt_off(2026, 4, 22, 15, 0, 120, "Europe/Berlin");
    let mut uncertain = entry_at(
        "coffee",
        Verb::Point,
        None,
        dt_off(2026, 4, 22, 19, 0, 120, "Europe/Berlin"),
    );
    uncertain.set_at_uncertainty(Some("PT3M".to_string()));
    let off_offset = entry_at(
        "coffee",
        Verb::Point,
        None,
        dt_off(2026, 4, 22, 8, 15, 60, "Europe/London"),
    );
    // Two +2 stamps (one via `now`-independent majority: uncertain + a plain
    // +2 row) keep the reference at +2.
    let plain = entry_at(
        "coffee",
        Verb::Point,
        None,
        dt_off(2026, 4, 22, 20, 55, 120, "Europe/Berlin"),
    );
    let entries = vec![plain, uncertain, off_offset];
    let args = TableArgs {
        metric: TimeMetricCol::At,
        ..Default::default()
    };
    let table = format_table_with(&entries, None, Some(&now), None, &args).unwrap();
    assert!(
        table.contains(&format!("21:00:{GREY}±{RESET} ")),
        "± grey in the seconds' place, clock unpainted: {table:?}"
    );
    assert!(
        table.contains(&format!("{GREY}(+1){RESET}   09:15:00")),
        "tz cell grey, clock unpainted: {table:?}"
    );
}
