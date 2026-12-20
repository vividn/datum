//! Color derivation and ANSI painting for the visual-parity renderer.
//!
//! See `docs/visual-parity-analysis.md` §§1, 5, 8.
//!
//! * Fields and named states derive a stable RGB from the MD5 of their name
//!   (`r = hash[0]`, `g = hash[1]`, `b = hash[2]`) unless a spec override
//!   (`FieldSpec.color` / `state_colors`) is present.
//! * YIQ brightness picks black / white as the contrast foreground so the
//!   badge text is readable regardless of the derived background.
//! * Escapes are emitted as ANSI truecolor (`48;2;R;G;B` for bg,
//!   `38;2;R;G;B` for fg).

use datum_core::field_spec::FieldSpec;
use datum_core::shape::{is_hidden_state, is_off_state};
use datum_core::visible::visible;
use serde_json::Value as JsonValue;
use std::cell::Cell;
use std::marker::PhantomData;
use unicode_width::UnicodeWidthChar;

// ─── ANSI primitives ─────────────────────────────────────────────────────────

pub(crate) const RESET: &str = "\x1b[0m";
pub(crate) const BOLD: &str = "\x1b[1m";
pub(crate) const UNDERLINE: &str = "\x1b[4m";
pub(crate) const GREY_FG: &str = "\x1b[90m";

// ─── RGB + YIQ ───────────────────────────────────────────────────────────────

/// RGB color triple.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };
    pub const WHITE: Rgb = Rgb {
        r: 255,
        g: 255,
        b: 255,
    };
    /// `#888888` — the renderer's neutral grey. Not IGNORED's own: IGNORED
    /// and null both paint with it (§8), as do the empty LEAD/TRAIL slot
    /// and a parallel member with no colour of its own.
    pub const GREY: Rgb = Rgb {
        r: 0x88,
        g: 0x88,
        b: 0x88,
    };
    /// `#ff0000` — a repeated state's `!` (da_28zov822), the red of the
    /// pictures' integrity line (`ERROR_COLOR` in datum-layout) and of
    /// datum.day's `--repeat`. Yellow is «now»'s.
    pub const RED: Rgb = Rgb { r: 255, g: 0, b: 0 };
    /// `#666666` — the word painted over [`Rgb::GREY`] (IGNORED's, null's) per §5.
    pub const DARK_GREY: Rgb = Rgb {
        r: 0x66,
        g: 0x66,
        b: 0x66,
    };

    pub fn fg(self) -> String {
        format!("\x1b[38;2;{};{};{}m", self.r, self.g, self.b)
    }
    pub fn bg(self) -> String {
        format!("\x1b[48;2;{};{};{}m", self.r, self.g, self.b)
    }
    /// `#rrggbb`. The same colour the escapes above carry, spelled the way
    /// a stylesheet wants it — for surfaces that are not a terminal.
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

/// YIQ perceived brightness, matching datum's `getColorBrightness`.
fn brightness(rgb: Rgb) -> u32 {
    (rgb.r as u32 * 299 + rgb.g as u32 * 587 + rgb.b as u32 * 114) / 1000
}

/// Pick black or white to contrast against `bg`, matching datum's
/// `getContrastTextColor` default path.
pub(crate) fn contrast_fg(bg: Rgb) -> Rgb {
    if brightness(bg) > 128 {
        Rgb::BLACK
    } else {
        Rgb::WHITE
    }
}

/// Warning-yellow foreground over `bg`, mirroring v2's
/// `getContrastTextColor(bg, "warning")` (utils/colorUtils.ts:38-43): bright
/// `#ffd700` over normal bgs, darker `#bb8000` when the bg is already
/// yellow-ish (both R and G above 200) to keep the glyph legible.
pub(crate) fn warning_fg(bg: Rgb) -> Rgb {
    if bg.r > 200 && bg.g > 200 {
        Rgb {
            r: 0xbb,
            g: 0x80,
            b: 0x00,
        }
    } else {
        Rgb {
            r: 0xff,
            g: 0xd7,
            b: 0x00,
        }
    }
}

/// A repeat's `!` over `bg` (da_28zov822): [`Rgb::RED`], or black or white
/// by [`contrast_fg`] where `bg` is reddish, red on red being no mark at all.
pub(crate) fn repeat_fg(bg: Rgb) -> Rgb {
    if bg.r >= 0x80 && bg.g < 0x80 && bg.b < 0x80 {
        contrast_fg(bg)
    } else {
        Rgb::RED
    }
}

pub(crate) fn parse_hex(s: &str) -> Option<Rgb> {
    let s = s.trim_start_matches('#');
    // `#rrggbbaa`, which a colour may be (`kit_color::resolve_color`), draws
    // its `#rrggbb`.
    if !matches!(s.len(), 6 | 8) || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(Rgb {
        r: u8::from_str_radix(&s[0..2], 16).ok()?,
        g: u8::from_str_radix(&s[2..4], 16).ok()?,
        b: u8::from_str_radix(&s[4..6], 16).ok()?,
    })
}

/// Derive a stable RGB color from `md5(name)` — §1. No re-rolling; every MD5
/// output is a valid background.
pub(crate) fn md5_rgb(name: &str) -> Rgb {
    let hash = datum_core::md5::digest(name.as_bytes());
    Rgb {
        r: hash[0],
        g: hash[1],
        b: hash[2],
    }
}

/// ANSI-256 cube index → approximate RGB. Used when a spec's `color` was
/// stored as a legacy ANSI-256 number instead of a hex string.
fn ansi256_rgb(n: u8) -> Rgb {
    if n < 16 {
        return Rgb {
            r: 128,
            g: 128,
            b: 128,
        };
    }
    if n >= 232 {
        let v = 8 + (n - 232) * 10;
        return Rgb { r: v, g: v, b: v };
    }
    let idx = n - 16;
    let r = idx / 36;
    let g = (idx % 36) / 6;
    let b = idx % 6;
    let q = |c: u8| -> u8 {
        if c == 0 {
            0
        } else {
            55 + 40 * c
        }
    };
    Rgb {
        r: q(r),
        g: q(g),
        b: q(b),
    }
}

/// Resolve a stored color string (hex / ANSI-256 number) or fall back to
/// `md5(fallback_name)`. Returns an RGB triple suitable for both fg and bg.
pub(crate) fn resolve_rgb(stored: Option<&str>, fallback_name: &str) -> Rgb {
    if let Some(s) = stored {
        if let Some(rgb) = parse_hex(s) {
            return rgb;
        }
        if let Ok(n) = s.trim_start_matches('#').parse::<u8>() {
            return ansi256_rgb(n);
        }
    }
    md5_rgb(fallback_name)
}

/// Resolve a field's RGB color: stored spec override → md5(field).
pub(crate) fn field_rgb(field: &str, spec: Option<&FieldSpec>) -> Rgb {
    resolve_rgb(spec.and_then(|s| s.color.as_deref()), field)
}

/// Resolve the RGB color of a named/scalar state per §5.
///
/// Precedence: per-state spec override → md5(state). Note that the field's
/// color is **not** used as the fallback — the original TS `getStateColor`
/// for named states always hashes the state name (see fieldColor.ts:47).
pub(crate) fn state_rgb(state: &str, spec: Option<&FieldSpec>) -> Rgb {
    if let Some(s) = spec {
        if let Some(c) = s.state_colors.get(state) {
            return resolve_rgb(Some(c.as_str()), state);
        }
    }
    md5_rgb(state)
}

/// Resolve an arbitrary JSON state value to its `getStateColor` result per §5.
/// Returns `None` for `Bool(false)` — the "field has ended" sentinel — so
/// LEAD/TRAIL slots can render terminal-default whitespace instead of a
/// solid black bg cell. See `action::render_slot` for how the `None` case
/// flows into [`SlotKind::FieldEnded`].
///
/// For [`StateValue::Structured`] objects (da-ju71), the chip background
/// color is hashed by the object's `.id` field only — so `{id: "bob",
/// format: "audio"}` and `{id: "bob", format: "video"}` share a color
/// (rule 2 of da-gvj1). Objects without an `.id` fall back to hashing the
/// full serialized form so behaviour stays deterministic.
pub(crate) fn state_value_rgb(
    value: &JsonValue,
    field: &str,
    spec: Option<&FieldSpec>,
) -> Option<Rgb> {
    match value {
        JsonValue::Null => Some(Rgb::GREY),
        JsonValue::Bool(true) => Some(field_rgb(field, spec)),
        v if is_off_state(v) => None,
        v if is_hidden_state(v) => Some(Rgb::GREY),
        JsonValue::String(s) => Some(state_rgb(s, spec)),
        JsonValue::Array(items) => {
            // Array → first element recursive; §5.
            items.first().and_then(|v| state_value_rgb(v, field, spec))
        }
        JsonValue::Object(obj) => Some(structured_state_rgb(obj, spec)),
        _ => Some(state_rgb(&value.to_string(), spec)),
    }
}

/// The hex a field's badge is painted with — [`field_rgb`] for a caller
/// that renders to something other than a terminal (the tail table in the
/// browser, da-6ec2). One derivation, two spellings.
pub fn field_hex(field: &str, spec: Option<&FieldSpec>) -> String {
    field_rgb(field, spec).hex()
}

/// The hex a state chip is painted with, or `None` where the state paints
/// none — `Bool(false)`, the "field has ended" sentinel. [`state_value_rgb`]
/// for a non-terminal caller.
pub fn state_hex(value: &JsonValue, field: &str, spec: Option<&FieldSpec>) -> Option<String> {
    state_value_rgb(value, field, spec).map(Rgb::hex)
}

/// Resolve a structured (`{id, …}`) state to its chip background color.
/// Hashing the `.id` field alone — independent of `.title`, `.format`,
/// etc. — gives the visual stability rule 2 of da-gvj1 requires. When the
/// object has no string `.id`, fall back to hashing the full serialized
/// form so the color stays deterministic for that degenerate shape.
pub(crate) fn structured_state_rgb(
    obj: &serde_json::Map<String, JsonValue>,
    spec: Option<&FieldSpec>,
) -> Rgb {
    match obj.get("id").and_then(JsonValue::as_str) {
        Some(id) => state_rgb(id, spec),
        None => {
            let ser = JsonValue::Object(obj.clone()).to_string();
            state_rgb(&ser, spec)
        }
    }
}

/// Resolve a JSON state value to one [`Rgb`] per parallel-state member.
///
/// Per da-9vop, a parallel state set (`switch body vertical,sit`) lands in
/// the entry as a JSON array; each member must keep its own colour rather
/// than the renderer borrowing only the first state's hue. Returns:
///
/// * Array → one `Rgb` per resolvable member (unresolvable members like
///   `Bool(false)` are skipped, so a 2-element array with one bogus value
///   degrades to a 1-element vec).
/// * Scalar → 1-element vec, or empty when the scalar resolves to `None`
///   (only `Bool(false)` does today).
pub(crate) fn state_value_colors(
    value: &JsonValue,
    field: &str,
    spec: Option<&FieldSpec>,
) -> Vec<Rgb> {
    match value {
        JsonValue::Array(items) => items
            .iter()
            .filter_map(|v| state_value_rgb(v, field, spec))
            .collect(),
        _ => state_value_rgb(value, field, spec).into_iter().collect(),
    }
}

// ─── TTY / color gating ──────────────────────────────────────────────────────

thread_local! {
    /// The in-thread override, ahead of every environment answer. `0` is
    /// unset, `1` forced on, `2` forced off — see [`ColorOverride`].
    ///
    /// A caller that must paint regardless of the environment and
    /// `is_terminal()` sets this and drops the guard when it is done: the
    /// CLI for its `--color always|never`, a render that needs both forms.
    ///
    /// Thread-local, not process-wide: a threaded `cargo test` runs renders concurrently,
    /// and a process-wide gate let one test's forced colour decide what
    /// another test painted.
    static COLOR_OVERRIDE: Cell<u8> = const { Cell::new(0) };
}

/// Force the colour gate on or off for as long as the guard lives.
///
/// Scoped to the calling thread, the one that renders: it is what
/// `--color always|never` sets, so it sits ahead of `NO_COLOR`,
/// `CLICOLOR_FORCE` / `FORCE_COLOR` and the tty. Restores whatever was in force when it drops, so a nested
/// override — or a panic partway through a render — cannot leave the gate
/// stuck open for the next call.
#[must_use = "the override lasts only as long as the guard"]
pub struct ColorOverride(u8, PhantomData<*const ()>);

impl ColorOverride {
    /// Force colour on (`true`) or off (`false`) until the guard drops.
    pub fn set(on: bool) -> Self {
        let prev = COLOR_OVERRIDE.with(|c| c.replace(if on { 1 } else { 2 }));
        Self(prev, PhantomData)
    }
}

impl Drop for ColorOverride {
    fn drop(&mut self) {
        COLOR_OVERRIDE.with(|c| c.set(self.0));
    }
}

fn color_override() -> Option<bool> {
    match COLOR_OVERRIDE.with(Cell::get) {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// Whether to paint, by the conventions every other tool reads.
///
/// Precedence: [`ColorOverride`] (what `--color always|never` sets) →
/// `NO_COLOR` (no-color.org: any non-empty value turns colour off) →
/// `CLICOLOR_FORCE` / `FORCE_COLOR` (any value but empty, `0` or `false`
/// turns it on through a pipe) → whether stdout is a terminal.
pub(crate) fn color_enabled() -> bool {
    if let Some(forced) = color_override() {
        return forced;
    }
    color_decision(
        env_truthy("NO_COLOR"),
        env_truthy("CLICOLOR_FORCE") || env_truthy("FORCE_COLOR"),
        super::term_layout::is_stdout_tty(),
    )
}

/// Pure precedence core, split out for tests — the forcing branch can't be
/// exercised by mutating the live env without racing concurrent no-color
/// tests under threaded `cargo test`.
fn color_decision(no_color: bool, force: bool, tty: bool) -> bool {
    !no_color && (force || tty)
}

/// `var` holds a value that says yes: not empty, `0` or `false`.
fn env_truthy(var: &str) -> bool {
    std::env::var(var).is_ok_and(|v| !matches!(v.as_str(), "" | "0" | "false"))
}

/// Paint `body` with an ANSI sequence if color is enabled. A painter's body
/// is a leaf of text, often a value, so each painter draws its control and
/// bidi characters visibly ([`visible`], da-0z8cb).
pub(crate) fn paint(code: &str, body: &str) -> String {
    let body = visible(body);
    if !color_enabled() || code.is_empty() {
        body.to_string()
    } else {
        format!("{code}{body}{RESET}")
    }
}

/// `body` dim, where color is on: `readline`'s clock (da-1lnm4).
pub fn dim(body: &str) -> String {
    paint("\x1b[2m", body)
}

/// Paint with bg + contrast-derived fg. The "background is primary" style.
pub(crate) fn paint_bg(bg: Rgb, body: &str) -> String {
    let body = visible(body);
    if !color_enabled() {
        return body.to_string();
    }
    let fg = contrast_fg(bg);
    format!("{}{}{}{}", bg.bg(), fg.fg(), body, RESET)
}

/// Paint with both explicit bg + fg (no contrast derivation). Used for a
/// parallel slot's split columns, where fg and bg are both meaningful
/// state colors.
pub(crate) fn paint_bg_fg(bg: Rgb, fg: Rgb, body: &str) -> String {
    let body = visible(body);
    if !color_enabled() {
        return body.to_string();
    }
    format!("{}{}{}{}", bg.bg(), fg.fg(), body, RESET)
}

// ─── ANSI helpers (round-trip safe for tests) ────────────────────────────────

/// Strip all ANSI escape sequences. Used by fixture tests to assert plain
/// layout independent of color.
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_esc = false;
    for c in s.chars() {
        if in_esc {
            if c == 'm' {
                in_esc = false;
            }
            continue;
        }
        if c == '\x1b' {
            in_esc = true;
            continue;
        }
        out.push(c);
    }
    out
}

/// One run of painted text and the colour it reads as (da-yu9s).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnsiSegment {
    /// The run's text, ANSI-free.
    pub text: String,
    /// `#rrggbb`, or `None` where the run was left unpainted.
    pub color: Option<String>,
    /// The foreground of a run painted on a background, which `color`
    /// names: a chip's text, the second colour of a parallel slot's split
    /// cell (da-pc7x7). `None` otherwise.
    pub fg: Option<String>,
}

/// Split a painted string into runs of one colour — the renderer's own
/// palette handed to a surface that is not a terminal (da-yu9s).
///
/// A run's colour is its BACKGROUND where it has one, since that is what a
/// bg-painted chip (the field badge, the state cell, a LEAD/TRAIL slot)
/// reads as, and its foreground otherwise. The bright-grey the renderer
/// paints slugs and markers with is [`Rgb::GREY`], the same `#888888` it
/// uses for the ignored state.
///
/// Escapes are dropped exactly as [`strip_ansi`] drops them, so
/// `ansi_segments(s)`'s texts concatenated always equal `strip_ansi(s)` —
/// which is what keeps a caller's coloured form from drifting from its
/// plain one.
pub fn ansi_segments(s: &str) -> Vec<AnsiSegment> {
    let mut out: Vec<AnsiSegment> = Vec::new();
    let (mut fg, mut bg) = (None, None);
    let mut rest = s;
    while let Some(esc) = rest.find('\x1b') {
        push_run(&mut out, &rest[..esc], &fg, &bg);
        let after = &rest[esc..];
        // Everything up to the first `m` is the sequence; an unterminated
        // one swallows the tail, as `strip_ansi` does.
        match after.find('m') {
            Some(end) => {
                apply_sgr(&after[..end], &mut fg, &mut bg);
                rest = &after[end + 1..];
            }
            None => rest = "",
        }
    }
    push_run(&mut out, rest, &fg, &bg);
    out
}

/// Append `text` to the last run when it carries the same colour, so a
/// sequence of escapes that does not change the colour does not split one
/// run into several.
fn push_run(out: &mut Vec<AnsiSegment>, text: &str, fg: &Option<String>, bg: &Option<String>) {
    if text.is_empty() {
        return;
    }
    let color = bg.clone().or_else(|| fg.clone());
    let fg = bg.as_ref().and(fg.clone());
    match out.last_mut() {
        Some(last) if last.color == color && last.fg == fg => last.text.push_str(text),
        _ => out.push(AnsiSegment {
            text: text.to_string(),
            color,
            fg,
        }),
    }
}

/// Apply one SGR sequence's parameters to the running fg / bg. Parameters
/// this renderer never emits (bold, underline, the basic colours other than
/// bright black) are skipped: they say nothing about the run's colour.
fn apply_sgr(sequence: &str, fg: &mut Option<String>, bg: &mut Option<String>) {
    let body = sequence
        .trim_start_matches('\x1b')
        .trim_start_matches('[')
        .trim_end_matches(|c: char| !c.is_ascii_digit() && c != ';');
    let params: Vec<u16> = body
        .split(';')
        .map(|p| p.parse::<u16>().unwrap_or(0))
        .collect();
    let mut i = 0;
    while i < params.len() {
        match params[i] {
            0 => {
                *fg = None;
                *bg = None;
            }
            90 => *fg = Some(Rgb::GREY.hex()),
            code @ (38 | 48) => {
                let slot = if code == 38 { &mut *fg } else { &mut *bg };
                match params.get(i + 1) {
                    Some(2) => {
                        if let (Some(&r), Some(&g), Some(&b)) =
                            (params.get(i + 2), params.get(i + 3), params.get(i + 4))
                        {
                            *slot = Some(
                                Rgb {
                                    r: r as u8,
                                    g: g as u8,
                                    b: b as u8,
                                }
                                .hex(),
                            );
                        }
                        i += 4;
                    }
                    Some(5) => {
                        if let Some(&n) = params.get(i + 2) {
                            *slot = Some(ansi256_rgb(n as u8).hex());
                        }
                        i += 2;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        i += 1;
    }
}

/// Count visible terminal columns, ignoring ANSI escapes. Width is the
/// Unicode display width (da-dhtp): emoji / CJK count 2 columns,
/// combining marks and other zero-width chars count 0 — so layout math
/// matches what the terminal actually renders.
pub fn visible_width(s: &str) -> usize {
    let mut in_esc = false;
    let mut width = 0usize;
    for c in s.chars() {
        if in_esc {
            if c == 'm' {
                in_esc = false;
            }
            continue;
        }
        if c == '\x1b' {
            in_esc = true;
            continue;
        }
        width += UnicodeWidthChar::width(c).unwrap_or(0);
    }
    width
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_rgb_is_deterministic() {
        assert_eq!(md5_rgb("coffee"), md5_rgb("coffee"));
        assert_ne!(md5_rgb("coffee"), md5_rgb("tea"));
    }

    #[test]
    fn md5_rgb_matches_first_three_hash_bytes() {
        // md5("") = d41d8cd98f00b204e9800998ecf8427e → r=0xd4, g=0x1d, b=0x8c
        let rgb = md5_rgb("");
        assert_eq!(
            rgb,
            Rgb {
                r: 0xd4,
                g: 0x1d,
                b: 0x8c
            }
        );
    }

    #[test]
    fn contrast_flips_on_yiq_boundary() {
        assert_eq!(contrast_fg(Rgb::WHITE), Rgb::BLACK);
        assert_eq!(contrast_fg(Rgb::BLACK), Rgb::WHITE);
    }

    /// `warning_fg` matches v2's `getContrastTextColor(bg, "warning")` —
    /// bright `#ffd700` over normal bgs, the dimmer `#bb8000` orange when
    /// the bg is already yellowish (R and G both > 200) to keep the glyph
    /// from washing out.
    #[test]
    fn warning_fg_picks_bright_yellow_on_normal_bg() {
        let bg = Rgb { r: 0, g: 0, b: 0 };
        assert_eq!(
            warning_fg(bg),
            Rgb {
                r: 0xff,
                g: 0xd7,
                b: 0x00
            }
        );
    }

    #[test]
    fn repeat_fg_is_red_on_a_bg_that_is_not_reddish() {
        for bg in ["#000000", "#a5979a", "#ffff00", "#26a269"] {
            assert_eq!(repeat_fg(parse_hex(bg).unwrap()), Rgb::RED, "{bg}");
        }
    }

    #[test]
    fn repeat_fg_contrasts_on_a_reddish_bg() {
        for (bg, fg) in [
            ("#ff0000", Rgb::WHITE),
            ("#b00000", Rgb::WHITE),
            ("#f4645a", Rgb::BLACK),
        ] {
            assert_eq!(repeat_fg(parse_hex(bg).unwrap()), fg, "{bg}");
        }
    }

    #[test]
    fn warning_fg_picks_dim_yellow_on_yellowish_bg() {
        let bg = Rgb {
            r: 0xff,
            g: 0xff,
            b: 0x00,
        };
        assert_eq!(
            warning_fg(bg),
            Rgb {
                r: 0xbb,
                g: 0x80,
                b: 0x00
            }
        );
    }

    #[test]
    fn parse_hex_accepts_prefix() {
        assert_eq!(
            parse_hex("#ff6600"),
            Some(Rgb {
                r: 0xff,
                g: 0x66,
                b: 0x00
            })
        );
        assert_eq!(
            parse_hex("ff6600"),
            Some(Rgb {
                r: 0xff,
                g: 0x66,
                b: 0x00
            })
        );
        assert_eq!(parse_hex("xxx"), None);
        assert_eq!(parse_hex("#ff660080"), parse_hex("ff6600"));
        assert_eq!(parse_hex("ff6600zz"), None);
    }

    #[test]
    fn strip_ansi_preserves_plain_text() {
        assert_eq!(strip_ansi("\x1b[32mhi\x1b[0m"), "hi");
    }

    /// The chip's BACKGROUND is what the run reads as, its foreground
    /// beside it; a fg-only run reports its foreground, and unpainted text
    /// reports nothing.
    #[test]
    fn ansi_segments_report_the_colour_a_run_reads_as() {
        let _painted = ColorOverride::set(true);
        let line = format!(
            "{}{}{}",
            "12:00:00",
            paint(GREY_FG, "+2"),
            paint_bg(Rgb { r: 1, g: 2, b: 3 }, "coffee")
        );
        assert_eq!(
            ansi_segments(&line),
            vec![
                AnsiSegment {
                    text: "12:00:00".into(),
                    color: None,
                    fg: None,
                },
                AnsiSegment {
                    text: "+2".into(),
                    color: Some(Rgb::GREY.hex()),
                    fg: None,
                },
                AnsiSegment {
                    text: "coffee".into(),
                    color: Some("#010203".into()),
                    fg: Some(contrast_fg(Rgb { r: 1, g: 2, b: 3 }).hex()),
                },
            ]
        );
    }

    /// The contract every caller leans on: the segments are the string,
    /// escapes removed — so a coloured form cannot drift from its plain one.
    #[test]
    fn ansi_segments_rebuild_the_stripped_string() {
        for line in [
            "",
            "plain",
            "\x1b[38;2;1;2;3mfg\x1b[0m plain \x1b[48;2;4;5;6mbg\x1b[0m",
            "\x1b[4m\x1b[90m-1d\x1b[0m 09:15:00\x1b[0m",
            "\x1b[1m\x1b[48;2;9;9;9m\x1b[38;2;255;215;0m!\x1b[0m",
            "trailing \x1b[38;2;7;7;7",
        ] {
            let joined: String = ansi_segments(line).into_iter().map(|s| s.text).collect();
            assert_eq!(joined, strip_ansi(line), "segments must rebuild {line:?}");
        }
    }

    /// Runs the escapes split but the colour does not stay split.
    #[test]
    fn ansi_segments_merge_runs_of_one_colour() {
        let merged = ansi_segments("\x1b[38;2;1;2;3ma\x1b[38;2;1;2;3mb\x1b[0m");
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].text, "ab");
    }

    #[test]
    fn visible_width_ignores_escapes() {
        assert_eq!(visible_width("\x1b[32m●\x1b[0m"), 1);
    }

    /// da-dhtp: width is terminal display columns, not char count —
    /// emoji and CJK occupy two columns each, zero-width chars none.
    #[test]
    fn visible_width_counts_display_columns() {
        assert_eq!(visible_width("😊"), 2);
        assert_eq!(visible_width("日本"), 4);
        assert_eq!(visible_width("\x1b[32m😊\x1b[0m"), 2);
        // 'e' + combining acute (U+0301) renders as one column.
        assert_eq!(visible_width("e\u{301}"), 1);
    }

    /// Per da-9vop, a parallel state set (`["vertical","sit"]`) must yield
    /// one [`Rgb`] per member so each state renders in its own colour
    /// rather than collapsing onto the first state's hue.
    #[test]
    fn state_value_colors_returns_one_per_parallel_member() {
        let value = JsonValue::Array(vec![
            JsonValue::String("vertical".into()),
            JsonValue::String("sit".into()),
        ]);
        let cs = state_value_colors(&value, "body", None);
        assert_eq!(cs.len(), 2, "two-member array → two colours");
        assert_eq!(cs[0], state_rgb("vertical", None), "first → vertical");
        assert_eq!(cs[1], state_rgb("sit", None), "second → sit");
        assert_ne!(cs[0], cs[1], "different states → different colours");
    }

    /// Single scalar input degrades to a one-element vec — the same
    /// rendering surface as today's solid-block path.
    #[test]
    fn state_value_colors_for_scalar_returns_single_element() {
        let value = JsonValue::String("happy".into());
        let cs = state_value_colors(&value, "mood", None);
        assert_eq!(cs.len(), 1);
        assert_eq!(cs[0], state_rgb("happy", None));
    }

    /// `Bool(false)` (the "field has ended" sentinel) resolves to no
    /// colour at all, matching `state_value_rgb`'s `None` return.
    #[test]
    fn state_value_colors_for_field_ended_is_empty() {
        let cs = state_value_colors(&JsonValue::Bool(false), "f", None);
        assert!(cs.is_empty(), "Bool(false) → no colour");
    }

    /// da-r15mq: the gate's precedence table — `NO_COLOR` beats a forcing
    /// variable and the tty; a forcing variable paints through a pipe;
    /// bare tty detection is the final word.
    #[test]
    fn color_decision_precedence() {
        assert!(!color_decision(true, true, true));
        assert!(color_decision(false, true, false));
        assert!(color_decision(false, false, true));
        assert!(!color_decision(false, false, false));
    }

    /// da-r15mq: env wiring — `CLICOLOR_FORCE` and `FORCE_COLOR` open the
    /// gate off a terminal (as `cargo test` runs) unless they say no, and
    /// an empty `NO_COLOR` is no `NO_COLOR` (no-color.org).
    #[test]
    fn color_enabled_reads_the_conventional_variables() {
        let _lock = datum_test_util::env_lock();
        let _nc = datum_test_util::ScopedEnv::remove("NO_COLOR");
        let _cf = datum_test_util::ScopedEnv::remove("CLICOLOR_FORCE");
        let _fc = datum_test_util::ScopedEnv::remove("FORCE_COLOR");
        assert!(!color_enabled(), "stdout is not a terminal under test");
        for var in ["CLICOLOR_FORCE", "FORCE_COLOR"] {
            for (v, on) in [
                ("1", true),
                ("3", true),
                ("0", false),
                ("false", false),
                ("", false),
            ] {
                let _on = datum_test_util::ScopedEnv::set(var, v);
                assert_eq!(color_enabled(), on, "{var}={v:?}");
            }
        }
        let _on = datum_test_util::ScopedEnv::set("FORCE_COLOR", "1");
        let _nc = datum_test_util::ScopedEnv::set("NO_COLOR", "");
        assert!(color_enabled(), "an empty NO_COLOR says nothing");
        let _nc = datum_test_util::ScopedEnv::set("NO_COLOR", "1");
        assert!(!color_enabled(), "NO_COLOR outranks FORCE_COLOR");
    }

    /// da-6ec2: the override sits ahead of the whole environment table —
    /// which is the point of it. `NO_COLOR` is the strongest thing the
    /// environment says on its own, and a browser that asked for colour
    /// still gets colour over it; a browser that asked for none gets none
    /// even where `FORCE_COLOR` would have forced it on.
    ///
    /// On the shared env lock for the same reason as the test above: it
    /// mutates process-wide state every other colour test reads.
    #[test]
    fn the_override_outranks_no_color_in_both_directions() {
        let _lock = datum_test_util::env_lock();
        let _nc = datum_test_util::ScopedEnv::set("NO_COLOR", "1");
        assert!(!color_enabled(), "NO_COLOR alone still shuts the gate");
        {
            let _on = ColorOverride::set(true);
            assert!(color_enabled(), "the override outranks NO_COLOR");
        }
        assert!(!color_enabled(), "and the gate closes again when it drops");

        let _nc = datum_test_util::ScopedEnv::remove("NO_COLOR");
        let _dc = datum_test_util::ScopedEnv::set("FORCE_COLOR", "1");
        assert!(color_enabled(), "FORCE_COLOR reopens it");
        let _off = ColorOverride::set(false);
        assert!(!color_enabled(), "the override outranks FORCE_COLOR too");
    }

    /// The gate is a request bit, not a global left on: a nested guard
    /// restores what it displaced rather than the unset default, so one
    /// render cannot change what the render around it paints.
    #[test]
    fn a_nested_override_restores_the_one_it_displaced() {
        let _outer = ColorOverride::set(true);
        {
            let _inner = ColorOverride::set(false);
            assert!(!color_enabled());
        }
        assert!(color_enabled(), "the outer override came back");
    }

    /// da-6ec2: the override is one thread's, not the process's. Wasm is
    /// single-threaded so the two read alike there, but a threaded
    /// `cargo test` renders concurrently, and a process-wide gate let one
    /// test's forced colour decide what another test painted — the flake
    /// this pins shut.
    #[test]
    fn the_override_does_not_reach_another_thread() {
        let _off = ColorOverride::set(false);
        assert!(!color_enabled());
        std::thread::scope(|s| {
            s.spawn(|| {
                let _on = ColorOverride::set(true);
                assert!(color_enabled(), "the other thread sets its own gate");
            });
        });
        assert!(!color_enabled(), "and ours never moved");
    }

    /// The hex spelling is the escape's own colour, for a caller that
    /// paints with CSS rather than SGR.
    #[test]
    fn hex_is_the_colour_the_escapes_carry() {
        assert_eq!(Rgb::GREY.hex(), "#888888");
        assert_eq!(field_hex("coffee", None), md5_rgb("coffee").hex());
        assert_eq!(
            state_hex(&JsonValue::String("happy".into()), "mood", None).as_deref(),
            Some(&*state_rgb("happy", None).hex())
        );
        // `false` is "the field has ended" — no chip, so no colour.
        assert_eq!(state_hex(&JsonValue::Bool(false), "work", None), None);
    }
}
