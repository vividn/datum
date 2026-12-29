//! Worked-example fixtures for da-fck — the state-transition group.
//!
//! Each fixture mirrors a worked example from the bead description:
//!
//! 1. `datum switch emotion happy 5` (block) on a field currently `sad`.
//!    LEAD = `sad` colour, TRAIL = `sad` colour (resumes after block).
//! 2. `datum switch emotion happy` (point) on a field currently `sad`.
//!    LEAD = `sad` colour, TRAIL = `happy` colour (continues forward).
//! 3. First-ever switch on a field. LEAD = IGNORED-grey, TRAIL = state colour.
//! 4. Block on an IGNORED field. LEAD = IGNORED-grey, TRAIL = IGNORED-grey.
//!
//! The asserts pin the bg-colour sequence around the state cell. Colour
//! values come from the renderer's MD5 + YIQ derivation; the test names
//! the expected colours rather than hard-coding RGB bytes so a future
//! palette tweak only affects one place.

use datum_test_util::TmpDb;
use std::path::PathBuf;

fn tmp_db() -> TmpDb {
    TmpDb::new("datum-render-state-group")
}

/// Run `datum <args>` with the colour-on test environment so the rendered
/// rows carry truecolor bg escapes that we can assert on.
fn run_color(db: &PathBuf, args: &[&str]) -> String {
    run(db, args, true)
}

/// Run `datum <args>` with colour off, as a pipe gets it.
fn run_plain(db: &PathBuf, args: &[&str]) -> String {
    run(db, args, false)
}

fn run(db: &PathBuf, args: &[&str], color: bool) -> String {
    let mut cmd = crate::common::datum();
    cmd.env("DATUM_DB", db);
    if color {
        cmd.env("FORCE_COLOR", "1").env_remove("NO_COLOR");
    } else {
        cmd.env("NO_COLOR", "1").env_remove("FORCE_COLOR");
    }
    let out = cmd.args(args).output().expect("run datum");
    assert!(
        out.status.success(),
        "datum {:?} failed: stderr={}",
        args,
        String::from_utf8_lossy(&out.stderr),
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// MD5-derived RGB triple for `name`, mirroring `render::colors::md5_rgb`.
/// Hard-coded here so the test asserts on absolute byte values without
/// depending on the renderer crate's internals.
fn md5_rgb(name: &str) -> [u8; 3] {
    let out = datum_core::md5::digest(name.as_bytes());
    [out[0], out[1], out[2]]
}

/// ANSI bg escape for an MD5-derived colour.
fn bg_escape(name: &str) -> String {
    let [r, g, b] = md5_rgb(name);
    format!("\x1b[48;2;{r};{g};{b}m")
}

/// ANSI fg escape for an MD5-derived colour. Moment-state labels paint the
/// state name as fg text (no bg chip), matching datumv2's point-case.
fn fg_escape(name: &str) -> String {
    let [r, g, b] = md5_rgb(name);
    format!("\x1b[38;2;{r};{g};{b}m")
}

/// `Rgb::GREY = #888888` per `render/colors.rs` — bg of LEAD/TRAIL
/// slots when there's no prior or continuing state to depict (da-25l).
const IGNORED_BG_ESC: &str = "\x1b[48;2;136;136;136m";

/// Pull the info line out of the two-line `CREATE` output — the line
/// under the action header. A field's FIRST log prints the TRACK document
/// that declares it (da-c8mh) first, so the ENTRY's header is the last one.
fn info_line(stdout: &str) -> String {
    let lines: Vec<&str> = stdout.lines().collect();
    match lines.iter().rposition(|l| l.contains("CREATE")) {
        Some(i) => lines.get(i + 1).copied().unwrap_or_default().to_string(),
        None => lines.get(1).copied().unwrap_or_default().to_string(),
    }
}

/// Find positions of every state-cell badge body and the surrounding LEAD
/// / TRAIL bg escapes. `state_body` is the bare state label (no padding) —
/// per da-yiy the cell is `paint_bg(rgb, label)` with no inline space
/// padding, and a single uncoloured space separates it from each slot.
fn assert_lead_then_state_then_trail_bg(
    rendered: &str,
    state_body: &str,
    expected_lead_bg: &str,
    expected_state_bg: &str,
    expected_trail_bg: &str,
) {
    // The output structure for the trio is (da-25l):
    //   <lead_bg><lead_fg> <RESET><state_bg><state_fg>body<RESET><trail_bg><trail_fg> <RESET>
    // LEAD/cell/TRAIL are flush — no whitespace between escape groups.
    let lead_idx = rendered
        .find(expected_lead_bg)
        .unwrap_or_else(|| panic!("LEAD bg {expected_lead_bg:?} not found in:\n{rendered:?}"));
    let body_idx = rendered[lead_idx..]
        .find(state_body)
        .map(|i| lead_idx + i)
        .unwrap_or_else(|| {
            panic!("state body {state_body:?} not found after LEAD in:\n{rendered:?}")
        });
    // The state-cell bg escape sits between LEAD and the body.
    let between = &rendered[lead_idx..body_idx];
    assert!(
        between.contains(expected_state_bg),
        "expected state-cell bg {expected_state_bg:?} between LEAD and body, got:\n{between:?}"
    );
    // The TRAIL bg sits after the body.
    let after = &rendered[body_idx + state_body.len()..];
    assert!(
        after.contains(expected_trail_bg),
        "expected TRAIL bg {expected_trail_bg:?} after body, got:\n{after:?}"
    );
}

// ─── Worked example 1 — block over prior `sad` ───────────────────────────────

#[test]
fn switch_block_resumes_prior_state() {
    let db = tmp_db();

    // Seed prior state: switch emotion sad. Place it well in the past so
    // the (-5min) block fixture sits cleanly after it.
    run_color(&db, &["switch", "emotion", "sad", "-yy"]);

    // Now: 5-minute happy block. A trailing `5m` closes the block at end_time
    // = now, with start_time = now - 5min.
    let out = run_color(&db, &["switch", "emotion", "happy", "5m"]);
    let line = info_line(&out);

    // LEAD = sad colour, state cell = happy colour, TRAIL = sad colour
    // (sad resumes after the 5-minute block closes).
    assert_lead_then_state_then_trail_bg(
        &line,
        "happy",
        &bg_escape("sad"),
        &bg_escape("happy"),
        &bg_escape("sad"),
    );
}

// ─── Worked example 2 — switch point continuing forward ──────────────────────

#[test]
fn switch_point_trail_uses_new_state_color() {
    let db = tmp_db();

    run_color(&db, &["switch", "emotion", "sad", "-yy"]);

    // Switch to happy with no duration (point).
    let out = run_color(&db, &["switch", "emotion", "happy"]);
    let line = info_line(&out);

    // LEAD = sad, state cell = happy, TRAIL = happy (continues forward).
    assert_lead_then_state_then_trail_bg(
        &line,
        "happy",
        &bg_escape("sad"),
        &bg_escape("happy"),
        &bg_escape("happy"),
    );
}

// ─── Worked example 3 — first-ever entry on a field ──────────────────────────

#[test]
fn first_switch_uses_empty_lead_slot() {
    let db = tmp_db();

    let out = run_color(&db, &["switch", "mood", "happy"]);
    let line = info_line(&out);

    // LEAD = IGNORED-grey (no prior tracked state), state cell = happy,
    // TRAIL = happy.
    assert_lead_then_state_then_trail_bg(
        &line,
        "happy",
        IGNORED_BG_ESC,
        &bg_escape("happy"),
        &bg_escape("happy"),
    );
}

// ─── Worked example 4 — block on an IGNORED field ───────────────────────────

#[test]
fn block_on_ignored_field_uses_empty_trail_slot() {
    let db = tmp_db();

    // Mark the field as IGNORED in the past so both lead and trail
    // resolve to the IGNORED sentinel.
    run_color(&db, &["switch", "task", "IGNORED", "-yy"]);

    // 5-minute block on an IGNORED field.
    let out = run_color(&db, &["switch", "task", "doing", "5m"]);
    let line = info_line(&out);

    // LEAD = IGNORED-grey (IGNORED collapses), state cell = doing,
    // TRAIL = IGNORED-grey (IGNORED resumes after block ends).
    assert_lead_then_state_then_trail_bg(
        &line,
        "doing",
        IGNORED_BG_ESC,
        &bg_escape("doing"),
        IGNORED_BG_ESC,
    );
}

/// da-6fvys: an ATTEND row is TRACKED whatever the field's verb, and
/// `tail` draws it as the marker of where an ignoring ends: ATTENDED in grey,
/// with no chip, so it does not read as a state somebody picked. A switch
/// or span field used to get `false` here, drawn `end`.
#[test]
fn a_track_row_is_a_grey_marker_for_every_verb() {
    let db = tmp_db();
    for verb in ["occur", "add", "switch", "start"] {
        let field = format!("f{verb}");
        run_color(&db, &["setup", &field, "--verb", verb]);
        run_color(&db, &["ignore", &field]);
        run_color(&db, &["attend", &field]);
        let tail = run_color(&db, &["tail", &field]);
        let row = tail.lines().nth(2).unwrap_or_default();
        assert!(
            row.contains("\x1b[90mATTENDED\x1b[0m"),
            "{verb}: the marker is grey text: {row:?}"
        );
        assert!(
            !row.contains(&bg_escape("ATTENDED")),
            "{verb}: the marker has no chip: {row:?}"
        );
    }

    // The first real state after it draws as any first state does.
    run_color(&db, &["switch", "fswitch", "happy"]);
    let tail = run_color(&db, &["tail", "fswitch"]);
    let row = tail.lines().nth(3).unwrap_or_default();
    assert_lead_then_state_then_trail_bg(
        row,
        "happy",
        IGNORED_BG_ESC,
        &bg_escape("happy"),
        &bg_escape("happy"),
    );
}

/// da-ycbyx: the lead lookup reads declarations, so the row after a track
/// row comes from TRACKED, not from untracked: `previous_state` says so,
/// and an occur dot there draws `●` with no `∅`. A first log on a field
/// nothing declared still draws `∅●`.
#[test]
fn the_row_after_a_track_row_comes_from_tracked() {
    let db = tmp_db();
    // The field's newest row: its `previous_state`, and the row as drawn.
    let last = |field: &str| {
        let json = run_color(&db, &["tail", field, "--json"]);
        let json: serde_json::Value = serde_json::from_str(&json).expect("tail json");
        let rows = json["rows"].as_array().expect("rows");
        let previous = rows.last().expect("a row")["previous_state"].clone();
        let table = run_color(&db, &["tail", field]);
        let row = table.lines().last().unwrap_or_default().to_string();
        (previous, row)
    };

    run_color(&db, &["track", "coffee", "--verb", "occur"]);
    // `track` un-ignores a field, and the dot after it says so too.
    run_color(&db, &["ignore", "coffee"]);
    run_color(&db, &["track", "coffee"]);
    run_color(&db, &["occur", "coffee"]);
    let (previous, row) = last("coffee");
    assert_eq!(previous, "TRACKED", "{row:?}");
    assert!(row.contains('●') && !row.contains('∅'), "{row:?}");

    for (field, verb, log) in [
        ("mood", "switch", &["switch", "mood", "happy"][..]),
        ("work", "start", &["start", "work"]),
    ] {
        run_color(&db, &["ignore", field]);
        run_color(&db, &["track", field, "--verb", verb]);
        run_color(&db, log);
        assert_eq!(last(field).0, "TRACKED", "{field}");
    }

    run_color(&db, &["occur", "tea"]);
    let (previous, row) = last("tea");
    assert_eq!(previous, "IGNORED", "{row:?}");
    assert!(row.contains('∅') && row.contains('●'), "{row:?}");
}

// ─── Cross-cutting: no directional arrow glyphs anywhere ─────────────────────

#[test]
fn rendered_rows_carry_no_arrow_glyphs() {
    let db = tmp_db();

    // Exercise the verbs that previously emitted arrows.
    run_color(&db, &["switch", "f", "a", "-yy"]);
    let switch_out = run_color(&db, &["switch", "f", "b"]);
    let block_out = run_color(&db, &["switch", "f", "c", "5m"]);
    let start_out = run_color(&db, &["start", "g"]);
    let stop_out = run_color(&db, &["stop", "g"]);

    let tail_out = run_color(&db, &["tail"]);

    for src in [&switch_out, &block_out, &start_out, &stop_out, &tail_out] {
        for arrow in ["→", "←", "↑", "↓", "▶"] {
            assert!(
                !src.contains(arrow),
                "rendered output carries forbidden arrow {arrow:?}:\n{src}"
            );
        }
    }
}

/// da-ck55: a moment-state (`switch <field> <state> --moment`) is a
/// `Verb::Point` row that still carries a state. datumv2 renders the dot
/// immediately followed by the state name painted in the state's colour as
/// **fg** text (no bg chip). v3 previously showed the bare dot only. Pin
/// the state name's presence and its fg colouring (and the absence of a
/// state bg chip) on both the CREATE info line and the `tail` row.
#[test]
fn moment_state_renders_state_name_as_fg_text() {
    let db = tmp_db();

    let create_out = run_color(&db, &["switch", "mood", "happy", "--moment"]);
    let line = info_line(&create_out);

    let fg = fg_escape("happy");
    let bg = bg_escape("happy");
    assert!(
        line.contains(&format!("{fg}happy")),
        "moment-state should render the state name in its fg colour; got:\n{line:?}"
    );
    assert!(
        !line.contains(&format!("{bg}happy")),
        "moment-state must NOT render the state name as a bg chip; got:\n{line:?}"
    );
    // The dot precedes the label (point shape, not a transition group): a
    // change field's mark, its kind's glyph (da_2phqitig).
    assert!(
        line.contains('▨'),
        "moment-state keeps its occur dot:\n{line:?}"
    );

    // The same label rides through to the `tail` row.
    let tail_out = run_color(&db, &["tail"]);
    assert!(
        tail_out.contains(&format!("{fg}happy")),
        "tail should carry the moment-state name in fg colour; got:\n{tail_out:?}"
    );
}

/// A plain `occur` (no state) keeps the bare dot — adding the moment-state
/// label must not synthesize a state name onto stateless points.
#[test]
fn plain_occur_renders_bare_dot_without_state_name() {
    let db = tmp_db();

    let create_out = run_color(&db, &["occur", "coffee"]);
    let line = info_line(&create_out);
    assert!(line.contains('●'), "occur renders a dot:\n{line:?}");
    assert!(
        !line.contains("start") && !line.contains("end"),
        "stateless occur must not synthesize a state name:\n{line:?}"
    );
}

/// A point on an on/off field with no symbol of its own is drawn with its
/// kind's glyph, in `tail` too.
#[test]
fn a_moment_on_an_on_off_field_is_the_kinds_square_in_tail() {
    let db = tmp_db();
    run_color(&db, &["setup", "work", "--kind", "on/off"]);
    run_color(&db, &["moment", "work"]);
    let tail = run_color(&db, &["tail", "work"]);
    assert!(tail.contains('■'), "{tail:?}");
}

// ─── Compound switch — the TRAIL is the state it switches TO ─────────────────

/// `switch activity end 14m , switch activity researching` is ONE
/// block-switch row carrying `following_state = "researching"`. Its TRAIL
/// paints `researching` — what continues past it — and not `writing`, the
/// state the block interrupted, which it painted before da-qxmqe. Pinned on
/// the action echo and on `tail`, flush against the `end` body.
#[test]
fn compound_switch_trail_is_the_state_it_switches_to() {
    let db = tmp_db();

    run_color(&db, &["switch", "activity", "writing", "-t", "-60"]);
    let echo = info_line(&run_color(
        &db,
        &[
            "switch",
            "activity",
            "end",
            "14m",
            ",",
            "switch",
            "activity",
            "researching",
        ],
    ));
    let tail = run_color(&db, &["tail", "activity"]);
    let tail = tail.lines().last().unwrap_or_default();

    for (what, line) in [("echo", echo.as_str()), ("tail", tail)] {
        assert!(
            line.contains(&format!("off{}", bg_escape("researching"))),
            "{what}: TRAIL must paint researching, not the interrupted writing:\n{line:?}"
        );
    }
}

// ─── da-pc7x7: two-column slots, occur symbols, split multi-state slots ─────
//
// vividn, 2026-10-28, an intentional drift from v2: LEAD and TRAIL are two
// columns; an occur draws its field's symbol, a two-column one where a
// transition's LEAD sits and a one-column one in the LEAD's second column;
// a multi-state slot is two cells split diagonally, up to four colours.

const RESET: &str = "\x1b[0m";

/// The text of every run `line` paints on `bg`, its escapes dropped.
fn painted_on(line: &str, bg: &str) -> Vec<String> {
    line.match_indices(bg)
        .map(|(i, _)| {
            let run = &line[i..];
            let end = run.find(RESET).unwrap_or(run.len());
            strip(&run[..end])
        })
        .collect()
}

fn strip(s: &str) -> String {
    let mut out = String::new();
    let mut esc = false;
    for c in s.chars() {
        match (esc, c) {
            (false, '\x1b') => esc = true,
            (true, 'm') => esc = false,
            (false, c) => out.push(c),
            _ => {}
        }
    }
    out
}

#[test]
fn slots_are_two_columns_on_a_tty_and_plain() {
    let db = tmp_db();
    let line = info_line(&run_color(&db, &["switch", "mood", "happy"]));
    assert_eq!(painted_on(&line, IGNORED_BG_ESC), ["  "], "LEAD: {line:?}");
    assert_eq!(
        painted_on(&line, &bg_escape("happy")),
        ["happy", "  "],
        "the chip, then TRAIL: {line:?}"
    );
    let line = info_line(&run_plain(&db, &["switch", "mood", "calm"]));
    assert!(line.ends_with(" mood   calm  "), "{line:?}");
    assert!(!line.contains('\x1b'), "{line:?}");
}

/// A one-column symbol stands in the LEAD's second column: after `∅` when
/// the field was IGNORED before it, after a space when it was not.
#[test]
fn a_one_column_symbol_stands_in_the_second_column() {
    let db = tmp_db();
    run_plain(&db, &["setup", "tick", "--verb", "occur", "--symbol", "✓"]);
    run_plain(&db, &["ignore", "tick"]);
    let first = info_line(&run_color(&db, &["occur", "tick"]));
    assert!(strip(&first).ends_with(" tick ∅✓"), "{first:?}");
    let again = info_line(&run_plain(&db, &["occur", "tick"]));
    assert!(again.ends_with(" tick  ✓"), "{again:?}");
    assert!(!again.contains('●'), "the symbol, not the dot: {again:?}");
}

/// A two-column symbol fills both columns where a transition's LEAD sits,
/// so it lines up with the previous state of a switch row, and draws no
/// `∅` (vividn: okay). A one-column one stands one column in.
#[test]
fn an_emoji_symbol_fills_the_lead_and_lines_up_with_it() {
    let db = tmp_db();
    run_plain(
        &db,
        &["setup", "coffee", "--verb", "occur", "--symbol", "☕"],
    );
    run_plain(&db, &["setup", "tick", "--verb", "occur", "--symbol", "✓"]);
    run_plain(&db, &["switch", "mood", "happy", "-t", "-20"]);
    let echo = info_line(&run_plain(&db, &["occur", "coffee", "-t", "-10"]));
    assert!(
        echo.ends_with(" coffee ☕"),
        "a first log, and no ∅: {echo:?}"
    );
    run_plain(&db, &["occur", "tick", "-t", "-5"]);

    let tail = run_plain(&db, &["tail"]);
    let col = |needle: &str| {
        let row = tail.lines().find(|l| l.contains(needle)).unwrap();
        row[..row.find(needle).unwrap()].chars().count()
    };
    let lead = col("happy") - 2;
    assert_eq!(col("☕"), lead, "the emoji sits where LEAD does:\n{tail}");
    assert_eq!(col("∅✓"), lead, "∅ in the first column:\n{tail}");
}

/// A parallel set's slot is two cells on the `/` diagonal: with two
/// states `◢` B over A, `◤` B over A; with three `◢` B over A, `◤` B over C,
/// B one continuous band; with four `◢` B over A, `◢` D over C.
#[test]
fn a_multi_state_slot_is_split_diagonally_in_up_to_four_colors() {
    let db = tmp_db();
    let cell = |bg: &str, fg: &str, glyph: &str| {
        format!("{}{}{glyph}{RESET}", bg_escape(bg), fg_escape(fg))
    };
    for (field, set, slot, plain) in [
        (
            "two",
            "a,b",
            cell("a", "b", "◢") + &cell("a", "b", "◤"),
            "◢◤x",
        ),
        (
            "three",
            "a,b,c",
            cell("a", "b", "◢") + &cell("c", "b", "◤"),
            "◢◤x",
        ),
        (
            "four",
            "a,b,c,d",
            cell("a", "b", "◢") + &cell("c", "d", "◢"),
            "◢◢x",
        ),
    ] {
        run_plain(&db, &["switch", field, set, "-t", "-10"]);
        let line = info_line(&run_color(&db, &["switch", field, "x", "-t", "-5"]));
        assert!(
            line.contains(&format!("{slot}{}", bg_escape("x"))),
            "{field}: the LEAD before the chip:\n{line:?}"
        );
        let tail = run_plain(&db, &["tail", field]);
        assert!(tail.contains(plain), "{field}: plain:\n{tail}");
        // The set's own row carries the same slot as its TRAIL.
        let row = run_color(&db, &["tail", field]);
        let row = row.lines().nth(1).unwrap_or_default();
        assert!(row.contains(&slot), "{field}: TRAIL:\n{row:?}");
    }
}
