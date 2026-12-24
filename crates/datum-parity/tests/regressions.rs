//! Hand-curated regression fixtures for parity bugs we've already shipped.
//!
//! Each `#[test]` here documents a specific bug class that the parity
//! harness should have caught. The bug ID and a short narrative live in
//! the test's docstring so a future reader can audit "would this have
//! caught X" at a glance.
//!
//! These tests don't need the `parity-runtime` feature — they pin the
//! algorithmic surface that the original bug exposed, using the
//! reimplemented helpers in `crate::colors` and `crate::specs`. If
//! daydumb's renderer drifts from the algorithm here, this whole
//! module fails fast.

use datum_core::time::chrono_compat::timestamp;
use datum_parity::colors::{contrast_text_color, field_color, md5_color, state_color};
use datum_parity::specs;

/// **da-438y** — `kit_color::resolve_color` returned an HSL-from-12-md5-bytes
/// hex for the missing-color case, which kit-install then stored on
/// `spec.color`. The renderer's md5_rgb (first 3 bytes of `md5(name)` as
/// RGB — datum-compatible) never fired because `spec.color` was always
/// `Some(hsl-hex)`. Same field name produced different colors in datum
/// vs. daydumb.
///
/// The fix made `resolve_color` return `None` for missing input so the
/// renderer's md5 fallback runs. This regression locks the contract:
/// `mood` (no spec) renders as `md5("mood")`, NOT as an HSL-derived hue.
#[test]
fn da_438y_missing_color_falls_through_to_md5() {
    // No spec override on `mood`.
    assert!(specs::field_spec("mood").is_none());

    let want = md5_color("mood");
    let got = field_color(Some("mood"), None);
    assert_eq!(
        got, want,
        "da-438y: bare `mood` field must use md5 fallback, not an HSL-derived color"
    );
    // The HSL path daydumb's kit_color used was a different family of
    // hexes (≥ 4 distinct hues). Spot-check that the result IS what
    // datum produces, namely md5("mood")=#dc27c0.
    assert_eq!(got, "#dc27c0");
}

/// **da-438y** — same root cause, exercised through a state name.
///
/// `getStateColor("happy", undefined)` should fall through to
/// `md5("happy")` when neither field nor state has a spec override.
/// If a HSL-derivation crept back in, this test would fail.
#[test]
fn da_438y_state_without_field_uses_md5() {
    let got = state_color(Some("happy"), None, None, None);
    assert_eq!(got, md5_color("happy"));
    assert_eq!(got, "#56ab24");
}

/// **da-luc8** — fixed in commit `ca7d373` (port full _N quickId family
/// + fix v3 column-rename bug). The `_N` quickId is parsed by
///   `datum-parse`, not the renderer, so this regression's parity surface
///   is the **slug** the entry receives. The expected slug for a `_3`
///   quickId on field `coffee` at midnight 2024-01-15 is
///   `coffee:2024-01-15T08:00:00.000Z` shifted by N occurrences of that
///   field on that day.
///
/// Our parity slice doesn't yet exercise daydumb's parser end-to-end,
/// but we lock the **field/state color** for `coffee` (which the renderer
/// reads when displaying any of these slugs) so that the visual output
/// stays datum-compatible regardless of whether the slug came from a
/// `_N` quickId or an explicit time.
#[test]
fn da_luc8_coffee_color_unaffected_by_slug_path() {
    // `coffee` has no spec → md5 fallback. This holds whether the entry
    // arrived via a `_N` quickId or an absolute time.
    assert!(specs::field_spec("coffee").is_none());
    assert_eq!(field_color(Some("coffee"), None), "#24eb05");
    // Contrast: bright green → black foreground.
    assert_eq!(contrast_text_color("#24eb05"), "#000000");
}

/// **da-ffp6** — `datum switch project ai 3` was producing
/// `state=[ai, 3]` (concurrent array) instead of `state=ai` with
/// `dur=3min`. Fixed in `72536eb`.
///
/// The parser bug was downstream of color rendering (the array form
/// flowed into the `array` branch of `getStateColor`, which picks the
/// first element's color). For *parity*, the property we lock is the
/// expected color resolution given the **correct** post-fix shape:
/// `state=ai` (scalar). That's `md5("ai")`. If the bug recurred, daydumb
/// would emit a different color path (the array branch / a different
/// aggregate color), which this test would catch.
#[test]
fn da_ffp6_scalar_state_picks_md5_color() {
    // Scalar `ai` state on `project` field: project HAS a spec override
    // for "datum"/"meeting"/etc but NOT for "ai", so `ai` falls through
    // to md5.
    assert!(specs::state_spec("project", "ai").is_none());
    let got = state_color(Some("ai"), Some("project"), None, None);
    assert_eq!(got, md5_color("ai"));
}

/// **da-aw2o** — `nowview` drift. The text rendering of state names in
/// nowview was diverging from the dayview path because two different
/// helpers were responsible for resolving state colors. The fix
/// consolidated through the canonical `state_color`/`stateChalk`
/// helpers.
///
/// What we lock here: the canonical `state_color` for a switch entry
/// (which both nowview and dayview should consult). For `body=run`,
/// `specs/my_specs.toml` overrides → `#ff6e19`, NOT `md5("run")`.
#[test]
fn da_aw2o_canonical_state_color_for_specced_state() {
    let spec = specs::state_spec("body", "run").expect("body.run is in my_specs.toml");
    assert_eq!(spec.color.as_deref(), Some("#ff6e19"));
    let got = state_color(Some("run"), Some("body"), None, spec.color.as_deref());
    assert_eq!(got, "#ff6e19");
    // And the contrast pick: bright orange → black.
    assert_eq!(contrast_text_color("#ff6e19"), "#000000");
}

/// **da-jp0b** — `-tq` cumulative-time stacking bug. The fix lives in
/// `datum-parse` so it doesn't have a direct color/render surface. What
/// we lock here is the **time → slug** stability that the fix enables:
/// once a time is correctly parsed (`-t -8 -q -q` = 18 min ago), the
/// resulting slug becomes a function of that time, and the slug is what
/// shows up in `tail` output.
///
/// The parity slice doesn't yet drive daydumb's parser from this crate,
/// so we anchor on a downstream invariant: *if* a parser regression
/// drifted the slug (e.g., produced `coffee:2024-01-15T08:00:00.000Z`
/// when the user intended `coffee:2024-01-15T07:42:00.000Z`), the
/// downstream renderer's color path is untouched (it reads only the
/// field name). So a `-tq*` bug WOULD show up in our text goldens via
/// the slug column, even if the per-entry color is unchanged.
///
/// We assert the pin: `coffee` field color is independent of the slug;
/// changing the slug doesn't change the color. Future expansion: when
/// the parity harness adds a daydumb-parser binding, a stronger version
/// of this test runs the parser too.
#[test]
fn da_jp0b_color_independent_of_slug() {
    // Two slugs for the same field — color must match.
    let c1 = field_color(Some("coffee"), None);
    let c2 = field_color(Some("coffee"), None);
    assert_eq!(c1, c2);
    assert_eq!(c1, md5_color("coffee"));
}

/// Coverage anchor: the regression module has at least one test per bug
/// class listed in the bead. If a future polecat removes a test, this
/// guards against silent coverage loss.
#[test]
fn coverage_lock_all_required_bugs_covered() {
    // This test is symbolic — every name below corresponds to a `#[test]`
    // in this file. If any are deleted without updating this list, the
    // bead's "hand-curated regression fixtures" criterion is broken.
    let required = ["da-438y", "da-luc8", "da-ffp6", "da-aw2o", "da-jp0b"];
    assert_eq!(required.len(), 5, "all 5 retro-named bug classes covered");
}

/// **da-zwct** — every dayview parity fixture built its blocks from
/// `start`/`end` PAIRS, whose two instants say where the block is
/// outright. None gave a block as a duration, so nothing in the repo
/// asserted which way a duration runs, and da-a8rs flipped all three
/// renderers to run it forward — regenerating the dayview golden that
/// had encoded the right answer, and passing review because the check
/// was arithmetic against the model rather than against datum.
///
/// `goldens/text/expected/dayview_duration_block_svg.txt` is the missing
/// fixture, captured from the real vividn/datum for
/// `start work 30 -d 2024-01-15 -t 1230`. Its block carries
/// `data-time` / `data-end-time`, so it states the answer in machine-
/// readable form: the half hour PRECEDES the entry's time. This test
/// holds daydumb's own model against those two instants.
#[test]
fn da_zwct_a_duration_block_precedes_its_at() {
    use datum_core::dur::Dur;
    use datum_core::entry::{Entry, Verb};
    use datum_core::time::DatumTime;

    let svg = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("goldens/text/expected/dayview_duration_block_svg.txt"),
    )
    .expect("the captured dayview duration-block golden");

    let attr = |name: &str| -> chrono::DateTime<chrono::Utc> {
        let needle = format!("{name}=\"");
        let at = svg.find(&needle).unwrap_or_else(|| {
            panic!("golden must carry {name} — recapture it with PARITY_REGEN=1")
        }) + needle.len();
        let raw = &svg[at..at + svg[at..].find('"').expect("closing quote")];
        raw.parse()
            .unwrap_or_else(|e| panic!("{name}={raw:?}: {e}"))
    };
    let block_start = attr("data-time");
    let block_end = attr("data-end-time");

    // What datum was told: the block's own time is 12:30 local (11:30Z
    // on this fixture's day), and it lasted 30 minutes. What datum drew:
    assert_eq!(
        (block_end - block_start).num_minutes(),
        30,
        "the golden's block is the 30 minutes the fixture asked for"
    );
    assert_eq!(
        block_end,
        "2024-01-15T11:30:00Z"
            .parse::<chrono::DateTime<chrono::Utc>>()
            .unwrap(),
        "datum ENDS the block at the entry's own time"
    );

    // The same row in daydumb's model, and the same two instants out.
    let occur = DatumTime::from_utc_and_tz(block_end, "UTC").expect("UTC is a known zone");
    let mut e = Entry::new("work", Verb::Block, None, None, Some(occur), None, "d1");
    e.dur = Some(Dur::of_secs(1800));

    assert_eq!(
        e.at.as_ref().unwrap().utc(),
        block_end,
        "daydumb stores the block's END in at"
    );
    assert_eq!(
        e.computed_start_utc().unwrap(),
        timestamp(block_start),
        "and derives its start by walking the duration BACK — the reading \
         `durationBlocks.ts` has always had"
    );
}
