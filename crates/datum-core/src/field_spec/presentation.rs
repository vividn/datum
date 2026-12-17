//! [`PresentationSpec`] — visual layout + per-surface visibility for a field.
//!
//! Renderer concerns live here, intentionally separated from
//! [`super::FieldSpec`]'s shape/state/aliases. `PresentationSpec` carries:
//!
//! - **Position triple** (`y`, `height`, `z_index`) — fractional positions of
//!   a field's row in a dayview/nowview surface.
//! - **Anchor triple** (`relative_to`, `anchor_pos_ratio`, `anchor_size_ratio`)
//!   — chains a field's effective position off another field's resolved
//!   position.
//! - **`render`** — per-surface visibility (hide on `dayview` only, etc.).
//! - **Symbol triple** (`symbol`, `state_symbols`, `symbol_by`) — what an
//!   occur dot draws instead of a circle (da-gzowt), in the same shape as
//!   `color` / `state_colors`. Named `glyph`, `state_glyphs`, `glyph_by`
//!   until da-yc5vi, which the ops in a history still carry (see
//!   [`GLYPH_KEYS`]).
//!
//! Stored inline in [`super::FieldSpec`] via `#[serde(flatten)]` so a spec is
//! still a single JSON blob with a single SQL row; the split is structural
//! (Rust-side) rather than persistence-level. Visual renderers consume
//! `&PresentationSpec` directly (`spec.presentation.resolve_position(...)`)
//! instead of reaching through the full [`super::FieldSpec`].

use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;

use crate::action::Action;
use crate::timezone_field::TIMEZONE_FIELD;
use crate::track::kind_symbol;
use std::collections::BTreeMap;

/// Visual layout + visibility for a single field.
///
/// Held as `FieldSpec.presentation` and flattened into the spec's JSON form,
/// so on-disk and wire shapes are unchanged from when these fields lived
/// directly on [`super::FieldSpec`].
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PresentationSpec {
    /// Vertical position of the field's row, expressed as a fraction
    /// (0.0 = top, 1.0 = bottom) of the dayview's data area: the row's
    /// CENTRE when `height` is unset, its top edge when `height` is set, as
    /// in v2 (see [`PresentationSpec::resolve_position`]). When None,
    /// `resolve_position` falls back to a deterministic hash of the field
    /// name (port of original datum's
    /// `parseInt(md5(field).slice(0, 8), 16) / Math.pow(2, 32)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,

    /// Vertical height of the field's row, expressed as a fraction
    /// (0.0 to 1.0) of the dayview's data area. When None, defaults to 0.12
    /// (matching original datum's default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,

    /// Stacking order. Higher values render on top. When None, defaults to
    /// the resolved `y` value, the band's top edge whether or not `height`
    /// is set (so lower-positioned fields render above higher ones by
    /// default — matches original's `spec.zIndex ?? pY` behavior).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z_index: Option<f64>,

    /// Name of an anchor field whose resolved position drives this field's
    /// effective `y`/`height`. When set, callers must use the batch
    /// [`super::resolve_positions`] API; the single-spec
    /// [`PresentationSpec::resolve_position`] degrades to absolute (hash) fallback
    /// because it has no view of the anchor's spec.
    ///
    /// Invariant: `relative_to.is_some() == anchor_pos_ratio.is_some() ==
    /// anchor_size_ratio.is_some()`. Refused where a spec is saved (`setup`,
    /// `--from-json` or flags, and a kit's install) and where its doc is
    /// edited (`update spec:<field>`, `merge`, `edit`), template merged, by
    /// [`PresentationSpec::validate_anchor_triple`]. A half triple stored by
    /// other means (an older datum, a peer's row, a template's edit leaving a
    /// field it covers half) is drawn free at its name's hash, named in the
    /// render's [`super::PositionResolution`] `malformed`, which no renderer
    /// prints.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative_to: Option<String>,

    /// Offset ratio along the anchor's perpendicular axis. Effective y is
    /// `anchor.y + anchor.height * anchor_pos_ratio`. Allowed to be negative
    /// or > 1.0 (stacked layouts above/below an anchor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor_pos_ratio: Option<f64>,

    /// Size ratio against the anchor's height. Effective height is
    /// `anchor.height * anchor_size_ratio`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor_size_ratio: Option<f64>,

    /// Per-surface render visibility. `None` means visible on every surface
    /// (the implicit default — most fields don't need an explicit setting).
    /// `Some(Render::All(false))` hides the field everywhere visual; a
    /// `PerSurface` map names individual surfaces (`dayview`, `nowview`,
    /// future renderers) and treats absent surfaces as visible. Affects
    /// only visual presentation: data still flows through `tail`, `get`,
    /// `grep`, `view`, sync, and export. Unset = visible everywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render: Option<Render>,

    /// The character an occur dot of this field draws in place of the
    /// circle (da-gzowt). `None` draws the circle, byte for byte as before.
    /// The field-level fallback of [`PresentationSpec::own_symbol`], as
    /// `color` is `state_colors`' fallback.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,

    /// Per-state symbol overrides, keyed by state name — `state_colors`'
    /// shape, for the states where the mark carries meaning.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub state_symbols: BTreeMap<String, String>,

    /// A symbol chosen by the value of one data key: `coffee size=large`
    /// draws `map["large"]`. A value the map does not name falls through
    /// to [`PresentationSpec::symbol`] — the field's symbol IS the default,
    /// so there is one default and not two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol_by: Option<SymbolBy>,

    /// The symbol keys under their old names ([`GLYPH_KEYS`]), read and
    /// never written: [`PresentationSpec::read`] folds them into the new
    /// ones, so nothing else reads them. `pub(crate)` only so `FieldEntry::from_spec`
    /// can name them in a pattern with no `..` (da-r6ksc); so are `key_above` and
    /// `key_below`.
    #[serde(default, rename = "glyph", skip_serializing)]
    pub(crate) glyph: Option<String>,
    #[serde(default, rename = "state_glyphs", skip_serializing)]
    pub(crate) state_glyphs: Option<BTreeMap<String, String>>,
    #[serde(default, rename = "glyph_by", skip_serializing)]
    pub(crate) glyph_by: Option<SymbolBy>,
    #[serde(default, rename = "glyph_scale", skip_serializing)]
    pub(crate) glyph_scale: Option<f64>,
    #[serde(default, rename = "glyph_aspect", skip_serializing)]
    pub(crate) glyph_aspect: Option<f64>,

    /// A custom SVG icon (da-45wgz): the whole `<svg>` element, vetted and
    /// size-capped by `setup`. The dayview draws it where the field's
    /// symbol would stand; the terminal band cannot draw an image, so there
    /// the dot keeps its symbol, which is `●` unless one is named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,

    /// How tall an occur dot's mark is drawn, as a multiple of the standard
    /// dot's height whatever its lane (da-c05v1, da-ijjjn): the same
    /// fraction of the day in the dayview and the nowview at any size. `None` is 1. Points only: a
    /// block's size is its lane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol_scale: Option<f64>,

    /// The mark's width over its height (da-c05v1): 2 draws it twice as
    /// wide at the same height. `None` is 1, and blocks ignore it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol_aspect: Option<f64>,

    /// What the field's marks print beside them, and where (da-cepjy): a
    /// dot's or a bar's labels, in order. See [`Label`] and
    /// [`PresentationSpec::label_texts`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<Label>,
    /// The two labels a spec named before `labels` (da-ro5xm): a data key
    /// printed over each dot and one under it. Read and never written:
    /// [`PresentationSpec::read`] folds them into `labels`.
    #[serde(default, skip_serializing)]
    pub(crate) key_above: Option<String>,
    #[serde(default, skip_serializing)]
    pub(crate) key_below: Option<String>,

    /// Other fields may be placed relative to this one (da-w5ruf): datum.day's
    /// setup offers only such a field, or one already anchoring another, as
    /// an anchor. The resolver does not read it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub anchorable: bool,
}

/// One label on a field's marks (da-cepjy, vividn, 2026-11-11: «you can add
/// multiple labels / each label has a dropdown for things it can labeled
/// with»): what it shows and where it stands.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Label {
    /// One of the field's data keys, or [`LABEL_FIELD`], [`LABEL_AT`] or
    /// [`LABEL_STATE`].
    pub show: String,
    /// Where, relative to TIME, so it holds when a view runs vertically:
    /// one of [`DOT_LABEL_POSITIONS`] or [`BAR_LABEL_POSITIONS`]. A dot reads a
    /// bar's position as the side it is on, and a bar a dot's.
    pub at: String,
}

/// What a [`Label`] may show besides a data key: the field's name, the
/// entry's time and its state.
pub const LABEL_FIELD: &str = "field";
pub const LABEL_AT: &str = "at";
pub const LABEL_STATE: &str = "state";

/// Where a dot's label may stand: over or under it across time, before or
/// after it along time.
pub const DOT_LABEL_POSITIONS: [&str; 4] = ["over", "under", "before", "after"];
/// Where a bar's label may stand (vividn: «three snap points above them for
/// above, above begin, above middle and above end», «both inside and
/// outside of each edge»).
pub const BAR_LABEL_POSITIONS: [&str; 10] = [
    "over-start",
    "over-middle",
    "over-end",
    "under-start",
    "under-middle",
    "under-end",
    "outside-start",
    "inside-start",
    "inside-end",
    "outside-end",
];

/// [`PresentationSpec::symbol_by`]: the data key to read and the symbol for
/// each of its values.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SymbolBy {
    pub key: String,
    /// Sorted, so a kit exports it the same way every time.
    #[serde(default)]
    pub map: BTreeMap<String, String>,
}

/// The keys a spec's symbols were stored under before da-yc5vi, each with
/// its new name. The v72→v73 migration has every stored spec renamed; the
/// ops in a history keep the old names, and a copy that joins later folds
/// them, so they are read for good.
pub const GLYPH_KEYS: [(&str, &str); 5] = [
    ("glyph", "symbol"),
    ("state_glyphs", "state_symbols"),
    ("glyph_by", "symbol_by"),
    ("glyph_scale", "symbol_scale"),
    ("glyph_aspect", "symbol_aspect"),
];

/// Visibility setting for a [`super::FieldSpec`] across visual surfaces.
///
/// Two acceptable shapes:
/// - [`Render::All`] — bool applied to every surface. `Render::All(false)`
///   hides the field on all visual renderers.
/// - [`Render::PerSurface`] — map keyed by surface name; missing keys
///   default to visible (`true`).
///
/// Untagged so the TOML form `render = false` parses as [`Render::All`]
/// and `render.dayview = false` parses as [`Render::PerSurface`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Render {
    All(bool),
    PerSurface(BTreeMap<String, bool>),
}

impl Render {
    /// True when this setting permits drawing on the named surface.
    /// Per-surface maps treat absent keys as visible.
    pub fn is_visible_on(&self, surface: &str) -> bool {
        match self {
            Render::All(b) => *b,
            Render::PerSurface(map) => map.get(surface).copied().unwrap_or(true),
        }
    }
}

/// Resolved triple of `(y, height, z_index)` after applying defaults and the
/// deterministic-hash fallback for missing `y`. Consumed by dayview/nowview
/// layout in `datum-layout`.
///
/// THE vertical anchor convention (da-1r506): a resolved `y` is always the
/// band's NEAR (top) edge and `height` its extent, so the band spans
/// `[y, y + height]`, and a field's occur dots sit on its centre line,
/// `y + height / 2`. Every renderer — dayview, nowview, datum.day's field
/// widget via `fields --json` — reads it so; the spec's own `y` is turned
/// into it here, and nowhere else.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedPosition {
    pub y: f64,
    pub height: f64,
    pub z_index: f64,
}

/// Default row height when [`PresentationSpec::height`] is unset. Matches
/// original datum's `DEFAULT_HEIGHT`.
pub const DEFAULT_FIELD_HEIGHT: f64 = 0.12;

/// The `timezone` field's band, unless its spec places it (da-yw6o2): very
/// thin, right at the top of the day, and over every lane.
const TIMEZONE_BAND: ResolvedPosition = ResolvedPosition {
    y: 0.0,
    height: 0.05,
    z_index: 2.0,
};

/// Deterministic-hash fallback for a field's `y` position. Stable across runs
/// and platforms so unconfigured fields land at the same vertical position
/// every time. Direct port of the original datum:
/// `parseInt(md5(field).slice(0, 8), 16) / Math.pow(2, 32)` — takes the first
/// 4 bytes of md5(field) as a big-endian u32 and divides by 2^32 to get a
/// value in `[0.0, 1.0)`.
pub(super) fn hash_y(field: &str) -> f64 {
    let digest = crate::md5::digest(field.as_bytes());
    let n = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]);
    f64::from(n) / (f64::from(u32::MAX) + 1.0)
}

impl PresentationSpec {
    /// Read as [`super::FieldSpec`] flattens it: a key under its old name
    /// ([`GLYPH_KEYS`]) as its new one. A row holding both — an op signed
    /// before the rename, folded with the rename's own — reads the new, the
    /// later of the two, and a state's symbol from the old map where the new
    /// names none.
    pub(super) fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut p = Self::deserialize(d)?;
        p.symbol = p.symbol.or(p.glyph.take());
        p.symbol_by = p.symbol_by.or(p.glyph_by.take());
        p.symbol_scale = p.symbol_scale.or(p.glyph_scale.take());
        p.symbol_aspect = p.symbol_aspect.or(p.glyph_aspect.take());
        for (state, symbol) in p.state_glyphs.take().unwrap_or_default() {
            p.state_symbols.entry(state).or_insert(symbol);
        }
        // `labels` wins where a row holds both: it is what a datum since
        // them writes, so the old keys beside it are an older copy's.
        let old = [(p.key_above.take(), "over"), (p.key_below.take(), "under")];
        if p.labels.is_empty() {
            p.labels = (old.into_iter())
                .filter_map(|(key, at)| Some(Label::new(key?, at)))
                .collect();
        }
        Ok(p)
    }

    /// Refused unless every label shows something, at a position there is.
    pub fn validate_labels(&self, field_name: &str) -> std::result::Result<(), String> {
        for l in &self.labels {
            if l.show.trim().is_empty() {
                return Err(format!("field '{field_name}': a label shows nothing"));
            }
            if !DOT_LABEL_POSITIONS.contains(&l.at.as_str())
                && !BAR_LABEL_POSITIONS.contains(&l.at.as_str())
            {
                return Err(format!(
                    "field '{field_name}': no label position '{}': a dot's are {}, a bar's {}",
                    l.at,
                    DOT_LABEL_POSITIONS.join(", "),
                    BAR_LABEL_POSITIONS.join(", "),
                ));
            }
        }
        Ok(())
    }

    /// True if any anchor field is set. Used for cycle and well-formedness
    /// checks.
    pub fn has_anchor(&self) -> bool {
        self.relative_to.is_some()
            || self.anchor_pos_ratio.is_some()
            || self.anchor_size_ratio.is_some()
    }

    /// Validate that the anchor-triple invariant holds: either all three of
    /// `relative_to` / `anchor_pos_ratio` / `anchor_size_ratio` are set, or
    /// all three are unset. `field_name` is interpolated into the error
    /// message (presentation has no view of its owning field's name).
    pub fn validate_anchor_triple(&self, field_name: &str) -> std::result::Result<(), String> {
        let r = self.relative_to.is_some();
        let p = self.anchor_pos_ratio.is_some();
        let s = self.anchor_size_ratio.is_some();
        if r == p && p == s {
            return Ok(());
        }
        Err(format!(
            "field '{field_name}': anchor triple inconsistent (relative_to={r}, anchor_pos_ratio={p}, anchor_size_ratio={s}); \
             all three must be set together or all three left unset",
        ))
    }

    /// Resolve `(y, height, z_index)` for this field, applying defaults and
    /// the deterministic-hash fallback for an unset `y`. The `field_name`
    /// argument exists so the resolver can compute the hash fallback without
    /// the spec carrying its own name.
    ///
    /// A spec with no `height` names its band's centre, hashed or set, and
    /// one with a `height` names its top edge, as v2's `allFieldsSvg` does
    /// (`pY = specY - defaultHeight / 2` only when `spec.height` is unset).
    pub fn resolve_position(&self, field_name: &str) -> ResolvedPosition {
        if field_name == TIMEZONE_FIELD && self.y.is_none() && self.height.is_none() {
            return ResolvedPosition {
                z_index: self.z_index.unwrap_or(TIMEZONE_BAND.z_index),
                ..TIMEZONE_BAND
            };
        }
        let y = self.y.unwrap_or_else(|| hash_y(field_name));
        let (y, height) = match self.height {
            Some(height) => (y, height),
            None => (y - DEFAULT_FIELD_HEIGHT / 2.0, DEFAULT_FIELD_HEIGHT),
        };
        let z_index = self.z_index.unwrap_or(y);
        ResolvedPosition { y, height, z_index }
    }

    /// True when this presentation permits drawing on `surface`. `None` (the
    /// default) means visible on every surface. Used by visual renderers
    /// (`dayview`, `nowview`) to skip emitting a band; non-visual paths
    /// (`tail`, `get`, `grep`, `view`, sync) ignore this setting.
    pub fn renders_on(&self, surface: &str) -> bool {
        self.render
            .as_ref()
            .map(|r| r.is_visible_on(surface))
            .unwrap_or(true)
    }

    /// The symbol an entry with this `state` and `data` draws: the one the
    /// spec sets ([`PresentationSpec::own_symbol`]), else its field kind's
    /// glyph ([`kind_symbol`]), the one default (da_2phqitig).
    pub fn symbol_for(
        &self,
        kind: Action,
        state: Option<&JsonValue>,
        data: Option<&JsonValue>,
    ) -> &str {
        self.own_symbol(state, data)
            .unwrap_or_else(|| kind_symbol(kind))
    }

    /// The symbol the spec sets for an entry with this `state` and `data`,
    /// or `None` where it sets none. Precedence: the state's own symbol,
    /// then the `symbol_by` key's mapped value, then the field's symbol.
    pub fn own_symbol(&self, state: Option<&JsonValue>, data: Option<&JsonValue>) -> Option<&str> {
        self.symbol_override(state, data)
            .or(self.symbol.as_ref())
            .map(String::as_str)
    }

    /// The icon an occur dot draws in the dayview (da-45wgz): the field's
    /// icon stands where the field's symbol would, so a state's or a key's
    /// own symbol still wins over it.
    pub fn icon_for(&self, state: Option<&JsonValue>, data: Option<&JsonValue>) -> Option<&str> {
        self.icon
            .as_deref()
            .filter(|_| self.symbol_override(state, data).is_none())
    }

    /// What each of [`PresentationSpec::labels`] prints on a mark of an
    /// entry of `field` holding `state` and `data`, at the clock `at`, with
    /// the label's position: a data key's value, a list's items joined by
    /// commas, the state as it prints, the field's name or the time, cut
    /// with `…` to [`LABEL_MAX`] characters. One that would print nothing
    /// (a key the entry lacks, or holding an object, an empty string or
    /// nothing) is left out.
    pub fn label_texts<'a>(
        &'a self,
        field: &str,
        state: Option<&JsonValue>,
        data: Option<&JsonValue>,
        at: Option<&str>,
    ) -> Vec<(String, &'a str)> {
        let text = |v: &JsonValue| match v {
            JsonValue::Array(items) => {
                let items: Vec<_> = items.iter().filter_map(scalar_key).collect();
                Some(items.join(","))
            }
            _ => scalar_key(v),
        };
        let shown = |show: &str| match show {
            LABEL_FIELD => Some(field.to_string()),
            LABEL_AT => at.map(str::to_string),
            LABEL_STATE => state.and_then(text),
            key => data?.get(key).and_then(text),
        };
        (self.labels.iter())
            .filter_map(|l| {
                let t = shown(&l.show).filter(|t| !t.is_empty())?;
                Some((cut_label(&t, LABEL_MAX), l.at.as_str()))
            })
            .collect()
    }

    /// The state's symbol, else the `symbol_by` key's mapped value.
    fn symbol_override(
        &self,
        state: Option<&JsonValue>,
        data: Option<&JsonValue>,
    ) -> Option<&String> {
        let by_state = state
            .and_then(scalar_key)
            .and_then(|s| self.state_symbols.get(&s));
        let by_key = || {
            let gb = self.symbol_by.as_ref()?;
            let v = data?.get(&gb.key).and_then(scalar_key)?;
            gb.map.get(&v)
        };
        by_state.or_else(by_key)
    }
}

/// The most characters a mark's label prints, its `…` included
/// ([`PresentationSpec::label_texts`]).
pub const LABEL_MAX: usize = 10;

/// `text` cut with `…` to `max` characters, the `…` one of them; nothing
/// where `max` is 0, as the layout's own cut inside a bar.
pub fn cut_label(text: &str, max: usize) -> String {
    match (max, text.chars().count() > max) {
        (0, _) => String::new(),
        (_, false) => text.to_string(),
        (_, true) => text.chars().take(max - 1).chain(['…']).collect(),
    }
}

impl Label {
    pub fn new(show: impl Into<String>, at: impl Into<String>) -> Self {
        Label {
            show: show.into(),
            at: at.into(),
        }
    }
}

/// A scalar JSON value as the word a symbol map is keyed by — a string as
/// itself, a number or bool as it prints. Arrays and objects name nothing.
fn scalar_key(v: &JsonValue) -> Option<String> {
    match v {
        JsonValue::String(s) => Some(s.clone()),
        JsonValue::Number(_) | JsonValue::Bool(_) => Some(v.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_position_uses_explicit_values_when_set() {
        let pres = PresentationSpec {
            y: Some(0.05),
            height: Some(0.20),
            z_index: Some(7.0),
            ..PresentationSpec::default()
        };
        let r = pres.resolve_position("sleep");
        assert_eq!(r.y, 0.05);
        assert_eq!(r.height, 0.20);
        assert_eq!(r.z_index, 7.0);
    }

    #[test]
    fn resolve_position_falls_back_to_hash_y_and_default_height() {
        let pres = PresentationSpec::default();
        let r = pres.resolve_position("coffee");
        assert_eq!(r.y, hash_y("coffee") - DEFAULT_FIELD_HEIGHT / 2.0);
        assert_eq!(r.height, DEFAULT_FIELD_HEIGHT);
        assert_eq!(r.z_index, r.y);
    }

    /// da-1r506: v2's rule. A `y` with no `height` is the default band's
    /// centre; with a `height` it is the band's top edge.
    #[test]
    fn y_names_the_centre_without_a_height_and_the_top_with_one() {
        let centred = PresentationSpec {
            y: Some(0.5),
            ..PresentationSpec::default()
        };
        let r = centred.resolve_position("alarm");
        assert_eq!(
            (r.y + r.height / 2.0, r.height),
            (0.5, DEFAULT_FIELD_HEIGHT)
        );
        let topped = PresentationSpec {
            y: Some(0.5),
            height: Some(0.2),
            ..PresentationSpec::default()
        };
        assert_eq!(topped.resolve_position("meditate").y, 0.5);
    }

    #[test]
    fn resolve_position_z_index_defaults_to_y_when_y_is_explicit() {
        let pres = PresentationSpec {
            y: Some(0.42),
            ..PresentationSpec::default()
        };
        let r = pres.resolve_position("focus");
        assert_eq!(r.y, 0.42 - DEFAULT_FIELD_HEIGHT / 2.0);
        assert_eq!(r.height, DEFAULT_FIELD_HEIGHT);
        assert_eq!(r.z_index, r.y);
    }

    #[test]
    fn resolve_position_partial_overrides() {
        let pres = PresentationSpec {
            height: Some(0.30),
            ..PresentationSpec::default()
        };
        let r = pres.resolve_position("dream");
        assert_eq!(r.height, 0.30);
        assert!(r.y >= 0.0 && r.y < 1.0);
        assert_eq!(r.z_index, r.y);

        let pres = PresentationSpec {
            z_index: Some(99.0),
            ..PresentationSpec::default()
        };
        let r = pres.resolve_position("dream");
        assert_eq!(r.z_index, 99.0);
        assert_eq!(r.height, DEFAULT_FIELD_HEIGHT);
    }

    #[test]
    fn hash_y_is_deterministic_and_in_range() {
        let a = hash_y("sleep");
        let b = hash_y("sleep");
        assert_eq!(a, b);
        assert!((0.0..1.0).contains(&a));
        assert_ne!(hash_y("sleep"), hash_y("coffee"));
        assert_ne!(hash_y("coffee"), hash_y("project"));
    }

    #[test]
    fn hash_y_matches_original_datum_reference_value() {
        // md5("sleep") = c9fab33e9458412c527c3fe8a13ee37d → 0xc9fab33e
        let got = hash_y("sleep");
        let expected = f64::from(0xc9fa_b33e_u32) / (f64::from(u32::MAX) + 1.0);
        assert!(
            (got - expected).abs() < 1e-12,
            "got {got}, expected {expected}"
        );
    }

    #[test]
    fn overlap_resolves_with_explicit_z_index_on_top() {
        let sleep = PresentationSpec {
            y: Some(0.05),
            height: Some(0.20),
            z_index: Some(1.0),
            ..PresentationSpec::default()
        };
        let focus = PresentationSpec {
            y: Some(0.05),
            height: Some(0.20),
            z_index: Some(2.0),
            ..PresentationSpec::default()
        };
        let rs = sleep.resolve_position("sleep");
        let rf = focus.resolve_position("focus");
        assert_eq!(rs.y, rf.y);
        assert_eq!(rs.height, rf.height);
        assert!(rf.z_index > rs.z_index);
    }

    // ─── Render visibility ───────────────────────────────────────────────────

    #[test]
    fn renders_on_defaults_to_true_when_render_is_none() {
        let pres = PresentationSpec::default();
        assert!(pres.renders_on("dayview"));
        assert!(pres.renders_on("nowview"));
        assert!(pres.renders_on("future_surface"));
    }

    #[test]
    fn render_all_false_hides_every_surface() {
        let pres = PresentationSpec {
            render: Some(Render::All(false)),
            ..PresentationSpec::default()
        };
        assert!(!pres.renders_on("dayview"));
        assert!(!pres.renders_on("nowview"));
        assert!(!pres.renders_on("anything"));
    }

    #[test]
    fn render_all_true_shows_every_surface() {
        let pres = PresentationSpec {
            render: Some(Render::All(true)),
            ..PresentationSpec::default()
        };
        assert!(pres.renders_on("dayview"));
        assert!(pres.renders_on("nowview"));
    }

    #[test]
    fn render_per_surface_hides_only_named_surface() {
        let mut map = BTreeMap::new();
        map.insert("dayview".to_string(), false);
        let pres = PresentationSpec {
            render: Some(Render::PerSurface(map)),
            ..PresentationSpec::default()
        };
        assert!(!pres.renders_on("dayview"));
        assert!(pres.renders_on("nowview"));
        assert!(pres.renders_on("future"));
    }

    #[test]
    fn render_per_surface_explicit_overrides() {
        let mut map = BTreeMap::new();
        map.insert("dayview".to_string(), false);
        map.insert("nowview".to_string(), false);
        let pres = PresentationSpec {
            render: Some(Render::PerSurface(map)),
            ..PresentationSpec::default()
        };
        assert!(!pres.renders_on("dayview"));
        assert!(!pres.renders_on("nowview"));
    }

    #[test]
    fn validate_anchor_triple_accepts_all_unset_or_all_set() {
        let mut pres = PresentationSpec::default();
        assert!(pres.validate_anchor_triple("a").is_ok());
        pres.relative_to = Some("b".into());
        pres.anchor_pos_ratio = Some(0.5);
        pres.anchor_size_ratio = Some(0.2);
        assert!(pres.validate_anchor_triple("a").is_ok());
        pres.anchor_size_ratio = None;
        assert!(pres.validate_anchor_triple("a").is_err());
    }

    // ─── Glyphs (da-gzowt) ───────────────────────────────────────────────────

    fn coffee() -> PresentationSpec {
        PresentationSpec {
            symbol: Some("●".into()),
            state_symbols: BTreeMap::from([("decaf".into(), "○".into())]),
            symbol_by: Some(SymbolBy {
                key: "size".into(),
                map: BTreeMap::from([("small".into(), "•".into()), ("large".into(), "☕".into())]),
            }),
            ..PresentationSpec::default()
        }
    }

    #[test]
    fn symbol_for_draws_the_kind_glyph_where_no_symbol_is_set() {
        let bare = PresentationSpec::default();
        let set = PresentationSpec {
            symbol: Some("◆".into()),
            ..coffee()
        };
        for (kind, glyph) in [
            (Action::Occur, "●"),
            (Action::Start, "▬"),
            (Action::Switch, "▨"),
            (Action::Add, "¢"),
            (Action::AllDay, "▤"),
        ] {
            assert_eq!(bare.symbol_for(kind, None, None), glyph, "{kind:?}");
            assert_eq!(set.symbol_for(kind, None, None), "◆", "{kind:?}");
            let decaf = Some(&"decaf".into());
            assert_eq!(set.symbol_for(kind, decaf, None), "○", "{kind:?}");
        }
    }

    #[test]
    fn own_symbol_is_none_without_a_symbol() {
        let pres = PresentationSpec::default();
        assert_eq!(
            pres.own_symbol(
                Some(&"x".into()),
                Some(&serde_json::json!({"size": "large"}))
            ),
            None
        );
    }

    #[test]
    fn own_symbol_maps_the_named_key_and_an_unmapped_value_draws_the_field_symbol() {
        let pres = coffee();
        let data = |v: JsonValue| serde_json::json!({ "size": v });
        assert_eq!(
            pres.own_symbol(None, Some(&data("large".into()))),
            Some("☕")
        );
        assert_eq!(
            pres.own_symbol(None, Some(&data("small".into()))),
            Some("•")
        );
        assert_eq!(
            pres.own_symbol(None, Some(&data("medium".into()))),
            Some("●")
        );
        assert_eq!(
            pres.own_symbol(None, Some(&serde_json::json!({}))),
            Some("●")
        );
        assert_eq!(pres.own_symbol(None, None), Some("●"));
        // With no field symbol, the unmapped value draws the circle.
        let bare = PresentationSpec {
            symbol: None,
            ..coffee()
        };
        assert_eq!(bare.own_symbol(None, Some(&data("medium".into()))), None);
    }

    #[test]
    fn own_symbol_state_override_wins_and_other_states_draw_the_field_symbol() {
        let pres = coffee();
        let large = serde_json::json!({ "size": "large" });
        assert_eq!(
            pres.own_symbol(Some(&"decaf".into()), Some(&large)),
            Some("○")
        );
        assert_eq!(pres.own_symbol(Some(&"espresso".into()), None), Some("●"));
    }

    #[test]
    fn symbol_keys_round_trip_and_an_old_spec_loads_without_them() {
        let pres = coffee();
        let json = serde_json::to_value(&pres).unwrap();
        assert_eq!(json["symbol_by"]["map"]["large"], "☕");
        assert_eq!(
            serde_json::from_value::<PresentationSpec>(json).unwrap(),
            pres
        );
        let old: PresentationSpec = serde_json::from_str(r#"{"y": 0.5}"#).unwrap();
        assert_eq!(old.own_symbol(None, None), None);
        let back = serde_json::to_string(&old).unwrap();
        assert_eq!(
            back, r#"{"y":0.5}"#,
            "no symbol key is written for a field with none"
        );
    }

    /// da-yc5vi: the old keys read as the new, whichever ops a row was
    /// folded from; a row holding both reads the new; none is written.
    #[test]
    fn the_old_symbol_keys_read_as_the_new() {
        let read = |mut json: JsonValue| {
            json["field"] = "coffee".into();
            json["verb"] = "occur".into();
            serde_json::from_value::<super::super::FieldSpec>(json)
                .unwrap()
                .presentation
        };
        let old = serde_json::json!({"glyph": "●",
            "state_glyphs": {"decaf": "○"},
            "glyph_by": {"key": "size", "map": {"large": "☕", "small": "•"}},
            "glyph_scale": 2.0, "glyph_aspect": 0.5});
        let want = PresentationSpec {
            symbol_scale: Some(2.0),
            symbol_aspect: Some(0.5),
            ..coffee()
        };
        assert_eq!(read(old.clone()), want, "the old keys read as the new");
        let written = serde_json::to_value(read(old.clone())).unwrap();
        for (old_key, new_key) in GLYPH_KEYS {
            assert_eq!(written[new_key], old[old_key], "{new_key}");
            assert!(written.get(old_key).is_none(), "{old_key} is not written");
        }
        let mut both = written;
        both["glyph"] = "▲".into();
        both["state_glyphs"] = serde_json::json!({"decaf": "△", "espresso": "◇"});
        let mut merged = want.clone();
        merged.state_symbols.insert("espresso".into(), "◇".into());
        assert_eq!(
            read(both),
            merged,
            "the new keys win; a state the new map lacks is the old's"
        );
    }

    /// da-cepjy: each label prints what it shows, nothing for a key its
    /// entry lacks, and a long value cut to ten characters.
    #[test]
    fn each_label_prints_what_it_shows() {
        let pres = PresentationSpec {
            labels: vec![
                Label::new("weight", "over"),
                Label::new("note", "under"),
                Label::new("field", "after"),
                Label::new("state", "before"),
                Label::new("at", "over-start"),
            ],
            ..PresentationSpec::default()
        };
        let data = serde_json::json!({"weight": 75.2, "note": "after the long run"});
        let texts =
            |state: Option<&JsonValue>, data: Option<&JsonValue>| -> Vec<(String, String)> {
                (pres
                    .label_texts("weight", state, data, Some("07:12"))
                    .into_iter())
                .map(|(t, at)| (t, at.to_string()))
                .collect()
            };
        let two = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            texts(Some(&serde_json::json!(["a", 2])), Some(&data)),
            [
                two("75.2", "over"),
                two("after the…", "under"),
                two("weight", "after"),
                two("a,2", "before"),
                two("07:12", "over-start"),
            ]
        );
        assert_eq!("after the…".chars().count(), LABEL_MAX);
        let cuts = ["", "…", "a…", "abc"].map(String::from);
        assert_eq!([0, 1, 2, 3].map(|max| cut_label("abc", max)), cuts);
        let short = serde_json::json!({"note": "ok", "weight": {"kg": 75}});
        assert_eq!(
            texts(None, Some(&short))[..2],
            [two("ok", "under"), two("weight", "after")]
        );
        let empty = serde_json::json!({"weight": "", "note": []});
        assert_eq!(
            texts(None, Some(&empty)).len(),
            2,
            "an empty value prints nothing"
        );
        assert!(PresentationSpec::default()
            .label_texts("weight", None, Some(&data), None)
            .is_empty());
    }

    /// A spec's labels are stored as `labels`, and one that named
    /// `key_above` / `key_below` reads as two labels, over and under, and
    /// is written back as them: nothing set is lost.
    #[test]
    fn the_old_label_keys_read_as_labels_and_save_as_them() {
        #[derive(Deserialize)]
        struct Wrap {
            #[serde(flatten, deserialize_with = "PresentationSpec::read")]
            p: PresentationSpec,
        }
        let read = |v: JsonValue| serde_json::from_value::<Wrap>(v).unwrap().p;
        let old = read(serde_json::json!({"key_above": "weight", "key_below": "note"}));
        let want = vec![Label::new("weight", "over"), Label::new("note", "under")];
        assert_eq!(old.labels, want);
        let json = serde_json::to_value(&old).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"labels": [
                {"show": "weight", "at": "over"},
                {"show": "note", "at": "under"},
            ]})
        );
        assert_eq!(read(json).labels, want, "and reads back the same");
        let below = read(serde_json::json!({"key_below": "note"}));
        assert_eq!(below.labels, [Label::new("note", "under")]);
        assert!(serde_json::to_value(PresentationSpec::default())
            .unwrap()
            .get("labels")
            .is_none());
    }

    #[test]
    fn a_label_must_show_something_at_a_position_there_is() {
        let with = |l: Label| PresentationSpec {
            labels: vec![l],
            ..PresentationSpec::default()
        };
        for at in DOT_LABEL_POSITIONS.iter().chain(&BAR_LABEL_POSITIONS) {
            assert!(
                with(Label::new("k", *at)).validate_labels("f").is_ok(),
                "{at}"
            );
        }
        assert!(with(Label::new("k", "above")).validate_labels("f").is_err());
        assert!(with(Label::new(" ", "over")).validate_labels("f").is_err());
    }
}
