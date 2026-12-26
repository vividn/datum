//! Core entry type — the fundamental unit of data in datum.
//!
//! da-5ns time-shape pivot (2026-05-01): the entry's time/state shape is
//! `at` + `state` + `dur` + `following_state`, with `verb` stored
//! (not derived) as a classifier. Sub-bead 1 lands the schema and the
//! Rust struct; sub-beads 2/3 add derive_verb() and the strict CLI
//! parsing that fills these columns from user input. Until sub-bead 3
//! lands, `Entry::new` writes a stub `Verb::Point` for the verb column.

use jiff::{SignedDuration, Timestamp};
use rand::Rng;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value as JsonValue;

use datum_parse::entry_id;

use crate::dur::{Dur, DurSpan};
use crate::error::DatumError;
use crate::ids::{Hid, Slug};
use crate::time::rfc3339::serde_utc;
use crate::time::{now_timestamp, DatumTime};

/// The stored-shape classifier — re-exported from `datum-parse` so
/// `entry::Verb` remains a valid path. Definition (and the truth table
/// that derives it) live in `datum_parse::verb`.
pub use datum_parse::verb::Verb;

/// `extra_metadata._import.source` on a row `datum db v2import` wrote.
pub const V2_IMPORT_SOURCE: &str = "datum-v2-couchdb";

/// Granularity at which an uncertainty is meaningful — re-exported from
/// `datum-parse` so `entry::UncertaintyUnit` remains a valid path.
/// Definition lives in `datum_parse::time::uncertainty`.
pub use datum_parse::UncertaintyUnit;

fn deserialize_optional_nonempty_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.filter(|s| !s.is_empty()))
}

/// The dur-derived shape classifier. Defined in `datum-parse` alongside
/// the verb→visual truth table that reads it, because both are pure and
/// the browser needs them (da-t7ud); re-exported here so
/// `datum_core::entry::EntryShape` stays the path callers use.
pub use datum_parse::shape::EntryShape;

/// Length of the stored `hid` column (base36 characters).
pub use datum_parse::entry_id::HID_LEN;

/// Length of the short hid displayed in action output and used by `%uid%`.
pub const SHORT_HID_LEN: usize = 5;

/// Generate a new random 12-char base36 hid. The [0-9a-z] alphabet gives
/// ~36^12 ≈ 4.7 quintillion distinct values, so collisions under normal use
/// are astronomically unlikely; the DB still enforces uniqueness on the
/// column so an accidental collision simply forces a regeneration.
pub fn new_hid() -> Hid {
    let mut rng = rand::thread_rng();
    let bytes: [u8; HID_LEN] = std::array::from_fn(|_| rng.gen());
    Hid(entry_id::hid_from_bytes(&bytes))
}

/// How the `data` value under `key` READS (da-ult68). `comment` is always an
/// array, and one comment reads as itself — in the data block, a `%comment%`
/// id template, a `tail --column` and a `-o` format string alike; two or
/// more stay the list. Every other value is itself.
pub fn shown_data_value<'a>(key: &str, v: &'a JsonValue) -> &'a JsonValue {
    match v {
        JsonValue::Array(a) if key == "comment" && a.len() == 1 => &a[0],
        v => v,
    }
}

/// An entry is the core data unit. All user-logged data becomes an Entry.
///
/// Time-shape pivot (da-5ns): replaces start_time/end_time/entry_shape
/// /intent/value with at/state/dur/following_state plus a stored
/// `verb` classifier.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    /// Random 12-char base36 id — prefix-addressable, unique. PRIMARY KEY.
    ///
    /// **The durable identity, local and cross-device.** `upsert_lww` merges
    /// on `hid` and never rewrites it (da-zlug), so it is stable across a
    /// sync merge, and `entry_history` / `integrity_warnings` / prefix
    /// addressing can all key on it safely.
    pub hid: Hid,

    /// datum-compatible human reference (`field:timestamp` or similar).
    /// UNIQUE-indexed, derived at write time from field + id-keys.
    ///
    /// Human-facing, and **mutable**: it is derived from `field` +
    /// `at`, so `retime` rewrites it in place. Do not treat it as an
    /// identity — a sync merge sets it from the LWW winner. Two distinct
    /// entries may hold one slug, and that is not corruption: the loser of
    /// the contest keeps its own derived slug and steps out of the UNIQUE
    /// index via [`Entry::superseded_by`] (da-uxgv). Nothing but the
    /// derivation ever writes this column.
    pub slug: Slug,

    /// SHA-256 of the identity-defining fields for dedup.
    pub content_hash: String,

    // --- What ---
    pub field: String,
    /// Verb classification — stored, not derived (da-5ns). Sub-bead 2
    /// adds `derive_verb` which the insert/update path (sub-bead 3)
    /// calls; until then this is a stub `Verb::Point`.
    pub verb: Verb,
    /// Permissive JSON. `None` (column NULL) means undefined; on
    /// insert/update a switch-style verb promotes None to literal
    /// `true` (sub-bead 3).
    #[serde(default)]
    pub state: Option<JsonValue>,
    /// Duration intent (da-ju71.3). `None` = column NULL (legacy point /
    /// no-duration shape; new writes default to `Some(Dur::moment())` for
    /// occur). A zero span (`PT0S`) is an explicit zero.
    /// Serializes/deserializes as the storage string (`"MOMENT"`,
    /// `"UNKNOWN"`, or an ISO-8601 duration like `"PT30M"`) so the JSON
    /// wire format and SQL TEXT column round-trip unchanged. The duration's
    /// uncertainty rides inside it (`Dur::uncertainty`), not in a sibling
    /// field here — see [`Entry::dur_uncertainty`].
    #[serde(default)]
    pub dur: Option<Dur>,
    /// Trailing-edge state for switch-style verbs. Only meaningful when
    /// `dur` is set (the SQL CHECK enforces this).
    #[serde(default)]
    pub following_state: Option<JsonValue>,
    /// Arbitrarily nested JSON.
    pub data: Option<JsonValue>,

    // --- When ---
    /// When the event occurred. Required at the schema level (at
    /// is NOT NULL). Optional in Rust to keep the construction surface
    /// uniform — the insert path errors on None. The time's uncertainty
    /// rides inside it (`DatumTime::uncertainty`), not in a sibling field
    /// here — see [`Entry::at_uncertainty`].
    ///
    /// `occur_time` is the name it had before v76, read here from whatever was
    /// written then and kept: a history snapshot, a backup line, a signed op.
    #[serde(alias = "occur_time")]
    pub at: Option<DatumTime>,

    // --- Where ---
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub location: Option<String>,

    // --- Bookkeeping ---
    #[serde(with = "serde_utc")]
    pub create_time: Timestamp,
    #[serde(with = "serde_utc")]
    pub modify_time: Timestamp,
    pub client_id: String,

    // --- Template metadata (mirrors datum's meta.idStructure / meta.fieldStructure) ---
    /// Template used to produce the slug after its implicit `<field>:`
    /// prefix, e.g. `"%uid%"`.
    #[serde(default)]
    pub id_structure: Option<String>,
    /// Template used to produce `field`, e.g. `"%srcLang%"`.
    #[serde(default)]
    pub field_structure: Option<String>,

    /// Soft-delete tombstone. `None` = live row.
    #[serde(default, with = "serde_utc::option")]
    pub deleted_at: Option<Timestamp>,

    /// da-uxgv: the hid of the row that beat this one for an identity the
    /// table can only give to one row — a `slug`, or a live `(field,
    /// at)`. `None` (the normal case) means this row holds its own
    /// identity and is in the live stream.
    ///
    /// A superseded row is not deleted: it keeps its own naturally-derived
    /// slug, stays addressable by hid, and stays out of the live stream and
    /// out of both UNIQUE indexes. Under one slug it is merged into the
    /// winner, which shows both rows' content (da-04glw). Deleting the
    /// winner does **not** promote it — promotion means clearing this, and
    /// is always deliberate.
    ///
    /// **Local, and deliberately not on the wire** (`serde(skip)`).
    /// Supersession is a pure function of the rows a device holds, so every
    /// device derives the same answer itself; shipping the pointer instead
    /// would hide a loser on a peer that has not yet received the winner it
    /// names. A sync that supersedes *that* row points this one at the new
    /// winner too; elsewhere it is advisory, pointing at the row that won at
    /// the time.
    #[serde(skip)]
    pub superseded_by: Option<Hid>,

    /// What the entry's ops leave contested (da-05rkv): per key, each side's
    /// value, device, HLC and op. Derived by the sync fold on every copy, as
    /// `superseded_by` is, so it is never in an op and never shipped.
    #[serde(skip)]
    pub conflicts: Option<JsonValue>,

    // --- Intent capture ---
    /// Literal argv of the command that produced this entry. `None` for
    /// entries whose source path didn't carry an argv at all — e.g.
    /// legacy datum CouchDB imports, which never went through the
    /// daydumb parser. Was `String` with empty-string sentinel pre-§5;
    /// nullable now per vividn 2026-06-02 (polecat §5 #11).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_nonempty_string"
    )]
    pub raw_input: Option<String>,
    /// Chain of alias expansions applied before argv was parsed.
    #[serde(default)]
    pub alias_chain: Option<JsonValue>,
    /// Version of the parser that produced this entry.
    #[serde(default = "default_parser_version")]
    pub parser_version: u32,

    /// S6: explicit user assertion from `-l/--last-state=<v>` (or `-L`). Normalized JSON
    /// value recorded verbatim; `None` for the common case (no assertion).
    #[serde(default)]
    pub user_asserted_last_state: Option<JsonValue>,

    /// da-tsw: system-managed provenance (e.g. `_import` for datum-migrate
    /// rows). Strictly disjoint from `data`.
    #[serde(default)]
    pub extra_metadata: Option<JsonValue>,
}

/// Current parser version. Bump when parser behaviour changes so stored
/// entries can be replayed through the new parser if we ever discover a
/// parse bug and want to re-derive the canonical fields.
pub const CURRENT_PARSER_VERSION: u32 = 2;

/// Why `at` names no data key (da-o5bww).
pub const AT_RESERVED: &str =
    "`at` is the entry's time, so no key of your own can be named at; call it something else";

/// Whether an edit gives `after` a data key `at` that `before` lacks, which it
/// refuses: a row already holding one, which `datum check` names, stays editable.
pub fn gains_at_key(before: &Entry, after: &Entry) -> bool {
    let has = |e: &Entry| e.data.as_ref().is_some_and(|d| d.get("at").is_some());
    has(after) && !has(before)
}

/// Why an entry's `lat` or `lon` holding `v`, written as `shown`, is no place
/// on Earth (da-qpuh8): a latitude past ±90, a longitude past ±180. Every
/// writer of a location from outside asks it (da-4onoa).
pub fn off_the_earth(key: &str, v: f64, shown: impl std::fmt::Display) -> Option<String> {
    let most = match key {
        "lat" => 90.0,
        "lon" => 180.0,
        _ => unreachable!("`{key}` holds no degrees"),
    };
    (!(-most..=most).contains(&v)).then(|| format!("`{key}` is {shown}, outside -{most}…{most}"))
}

fn default_parser_version() -> u32 {
    CURRENT_PARSER_VERSION
}

impl Entry {
    /// Build a new entry with auto-generated hid, slug, and content_hash.
    ///
    /// **Stub for sub-bead 1.** The `verb` argument is currently ignored
    /// by the insert path which writes a literal `"point"` until
    /// sub-bead 3 wires `derive_verb`. Callers that pass a meaningful
    /// verb still see it round-tripped through the struct itself.
    // Entry construction is a hot path with eight load-bearing inputs;
    // grouping them into a builder hurts call-site readability without
    // shrinking the contract. Revisit if `Entry::new` itself grows.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        field: impl Into<String>,
        verb: Verb,
        state: Option<JsonValue>,
        data: Option<JsonValue>,
        at: Option<DatumTime>,
        dur: Option<Dur>,
        client_id: impl Into<String>,
    ) -> Self {
        let field = field.into();
        let client_id = client_id.into();
        let now = now_timestamp();

        let hid = new_hid();

        let occur_str = at
            .as_ref()
            .map(|t| t.utc().to_rfc3339())
            .unwrap_or_default();
        let dur_str = dur.as_ref().map(Dur::to_storage_string).unwrap_or_default();
        let data_str = data.as_ref().map(|v| v.to_string()).unwrap_or_default();
        let state_str = state.as_ref().map(|v| v.to_string()).unwrap_or_default();

        // `following_state` and `deleted_at` are always unset on a
        // freshly-built entry — callers that populate them do so after
        // construction and go through the insert path, which recomputes.
        let content_hash = compute_hash(&HashInputs {
            field: &field,
            occur: &occur_str,
            dur: &dur_str,
            state: &state_str,
            data: &data_str,
            following_state: "",
            deleted: false,
        });

        let slug = build_slug(&field, at.as_ref(), &now);

        Entry {
            hid,
            slug,
            content_hash,
            field,
            verb,
            state,
            dur,
            following_state: None,
            data,
            at,
            lat: None,
            lon: None,
            location: None,
            create_time: now,
            modify_time: now,
            client_id,
            id_structure: None,
            field_structure: None,
            deleted_at: None,
            superseded_by: None,
            conflicts: None,
            raw_input: None,
            alias_chain: None,
            parser_version: CURRENT_PARSER_VERSION,
            user_asserted_last_state: None,
            extra_metadata: None,
        }
    }

    /// Compatibility constructor mirroring the v=19 (start_time,
    /// end_time) signature. Computes `dur` from the time delta, maps
    /// `value` → `state`, and otherwise delegates to [`Self::new`].
    /// Sub-bead 8 sweeps remaining call sites onto the v=20
    /// signature; until then this keeps `datum-commands` compiling.
    ///
    /// da-zwct: a v=20 block stores its TRAILING edge in `at`
    /// (the duration precedes it), so a `(start, end)` pair lands as
    /// `at = end`. With no end — an open block, or a point —
    /// `start_time` is the row's only instant and becomes `at`.
    #[allow(clippy::too_many_arguments)]
    pub fn new_legacy(
        field: impl Into<String>,
        verb: Verb,
        value: Option<JsonValue>,
        data: Option<JsonValue>,
        start_time: Option<DatumTime>,
        end_time: Option<DatumTime>,
        client_id: impl Into<String>,
    ) -> Self {
        let dur = match (start_time.as_ref(), end_time.as_ref()) {
            (Some(s), Some(e)) => Some(Dur::of(e.since(s))),
            _ => None,
        };
        let at = end_time.or(start_time);
        Self::new(field, verb, value, data, at, dur, client_id)
    }

    /// How precisely `at` is known, as an ISO-8601 ± radius.
    ///
    /// `None` when the entry is timeless *or* when the uncertainty is
    /// unknown — the two are not distinguished here because a time that
    /// does not exist cannot be known to any precision. Reads the value off
    /// [`DatumTime::uncertainty`], which is where it lives since da-b8rs;
    /// the row column is `entries.at_uncertainty`.
    pub fn at_uncertainty(&self) -> Option<&str> {
        self.at.as_ref()?.uncertainty.as_deref()
    }

    /// Set (or clear) the uncertainty of `at`. A no-op on a
    /// timeless entry: there is no time for it to qualify.
    pub fn set_at_uncertainty(&mut self, iso: Option<String>) {
        if let Some(t) = self.at.as_mut() {
            t.uncertainty = iso;
        }
    }

    /// How precisely `dur` is known, as an ISO-8601 ± radius. `None` when
    /// the entry has no duration or the uncertainty is unknown. Stored in
    /// `entries.dur_uncertainty`.
    pub fn dur_uncertainty(&self) -> Option<&str> {
        self.dur.as_ref()?.uncertainty.as_deref()
    }

    /// Set (or clear) the uncertainty of `dur`. A no-op when the entry has
    /// no duration.
    pub fn set_dur_uncertainty(&mut self, iso: Option<String>) {
        if let Some(d) = self.dur.as_mut() {
            d.uncertainty = iso;
        }
    }

    /// A `datum flag` marker or a `datum meta` note: the Rust twin of
    /// [`crate::db::NOT_FLAG_OR_META_SQL`], negated (da-9p08z). That reads
    /// `json_extract(…) IS NOT 1`, which a JSON `1` matches as `true` does.
    pub fn is_flag_or_meta(&self) -> bool {
        self.is_marked("flag") || self.is_marked("meta")
    }

    /// `extra_metadata.<key>` is `true` (or `1`, as SQL reads it).
    pub(crate) fn is_marked(&self, key: &str) -> bool {
        let value = self.extra_metadata.as_ref().and_then(|m| m.get(key));
        value.is_some_and(|v| v.as_bool() == Some(true) || v.as_f64() == Some(1.0))
    }

    /// Drop the `tz_from` marker a log leaves on a zone it took from the
    /// neighbours (da-h8dvi): once the zone is stated, it is no guess
    /// (da-n79py). Saved like any edit, the marker's removal is in the op.
    pub fn zone_stated(&mut self) {
        if let Some(JsonValue::Object(m)) = self.extra_metadata.as_mut() {
            m.remove("tz_from");
            if m.is_empty() {
                self.extra_metadata = None;
            }
        }
    }

    /// The id template of a row imported from datum v2 that still leads with
    /// `%field%`, without it (da-ipwqb): v3's slug prefixes the field itself,
    /// so the stored template would name it twice. `v2import` strips it now;
    /// a row imported before loses it at its first edit, in that edit's own
    /// op. `None` for every other row.
    pub fn v2_id_template_repaired(&self) -> Option<&str> {
        let source = self.extra_metadata.as_ref()?.pointer("/_import/source")?;
        if source.as_str() != Some(V2_IMPORT_SOURCE) {
            return None;
        }
        crate::field_spec::strip_field_prefix(self.id_structure.as_deref()?)
    }

    /// Short hid — first [`SHORT_HID_LEN`] chars of the stored hid.
    pub fn short_uid(&self) -> String {
        self.hid.chars().take(SHORT_HID_LEN).collect()
    }

    /// Duration in seconds, a day as 24 h. Returns `None` for entries
    /// without a span (`None`, moment, unknown). What a full day's covers
    /// on the clock is [`Self::elapsed`].
    pub fn duration_seconds(&self) -> Option<i64> {
        self.dur.as_ref()?.as_seconds()
    }

    /// The instant a block BEGINS: `at - dur`, in UTC, and nothing
    /// else. `None` when either is unset (point/switch shapes have no span).
    ///
    /// `at` is the block's trailing edge and the duration is the
    /// span that PRECEDES it — the original datum's `durationBlocks` view
    /// (`blockBegin = occurTime - dur; blockEnd = occurTime`), and what
    /// `start posture 4` means: posture was happening for the past four
    /// minutes (da-zwct). Anything that needs a block's END wants
    /// `at` itself and no arithmetic at all.
    ///
    /// This is the door for anything that only needs the moment — a state
    /// probe, an overlap test. [`Self::computed_start_time`] is the door for
    /// anything that will *show* the start: it also re-derives the start's
    /// local offset from the entry's zone, which needs the IANA table and
    /// can fail on a zone name the table does not know.
    pub fn computed_start_utc(&self) -> Option<Timestamp> {
        self.dur.as_ref()?.as_seconds()?;
        self.leading_edge_utc()
    }

    /// `at` moved by `offset`. Returns `InvalidTime`, naming the entry, where
    /// that is past the calendar ([`DatumTime::shifted`]).
    pub fn shifted_at(&self, offset: SignedDuration) -> crate::error::Result<Option<DatumTime>> {
        let Some(at) = &self.at else {
            return Ok(None);
        };
        match at.shifted(offset) {
            Err(datum_parse::ParseError::InvalidTime(why)) => {
                Err(DatumError::InvalidTime(format!("{}: {why}", self.slug)))
            }
            moved => Ok(Some(moved?)),
        }
    }

    /// Returns `InvalidTime` where the start, `at` less `dur`, is past the
    /// calendar ([`DatumTime::end_after`]).
    pub fn check_start(&self) -> crate::error::Result<()> {
        if let (Some(at), Some(DurSpan::Of(d))) = (&self.at, self.dur.as_ref().map(|d| &d.span)) {
            at.end_after(-*d)?;
        }
        Ok(())
    }

    /// The instant this row's influence begins: [`Self::computed_start_utc`]
    /// for a row that spans a duration, `at` for one that does not.
    /// Unlike `computed_start_utc` this answers for EVERY timed row, which
    /// is what the leading-edge probes and the switch-region walk need — a
    /// point's leading edge is its own instant.
    pub fn leading_edge_utc(&self) -> Option<Timestamp> {
        let occur = self.at.as_ref()?;
        Some(match self.dur.as_ref().map(|d| &d.span) {
            Some(DurSpan::Of(d)) => occur.plus(-*d).timestamp(),
            _ => occur.timestamp(),
        })
    }

    /// The time from the leading edge to `at`: a full day's 23 or 25 h
    /// across a DST change, and zero for a row that spans none.
    pub fn elapsed(&self) -> SignedDuration {
        match (self.at.as_ref(), self.leading_edge_utc()) {
            (Some(at), Some(edge)) => at.timestamp() - edge,
            _ => SignedDuration::ZERO,
        }
    }

    /// Leading-edge timestamp derived from `at - dur`. `None`
    /// when either is unset (point/switch shapes have no span). Replaces
    /// the v=19 `start_time` column-as-field access in tests / render code.
    pub fn computed_start_time(&self) -> Option<DatumTime> {
        let occur = self.at.as_ref()?;
        // The offset at the start, which a DST change can part from the end's.
        // Render-only path — drop to None on unknown-tz.
        occur.at_utc(self.computed_start_utc()?).ok()
    }

    /// Coarse shape classifier derived from `dur`. Replaces the v=19
    /// `entry_shape` column-as-field: `Block` when `dur` carries a real
    /// span, `Point` otherwise (`None` / zero-span / `Moment` / `Unknown`).
    /// An open block is expressed via `verb`, not shape.
    pub fn shape(&self) -> EntryShape {
        EntryShape::from_dur(self.dur.as_ref())
    }

    /// Does this entry assert a state for its field?
    ///
    /// da-2fkr: the answer decides whether the entry has an *identity* at
    /// `(field, at)` — "the state of `field` at instant T" is a
    /// single fact, so two rows asserting it are undefined (da-ga8b), while
    /// two stateless points at one instant are simply two events (two
    /// transactions on one day) and both belong. The `entries_field_at_unique`
    /// UNIQUE index, the same-invocation merge and the sync apply are three
    /// spellings of that one rule; this is the pre-storage spelling.
    ///
    /// It mirrors what the storage layer will actually write: a switching
    /// verb with no explicit state is promoted to `true` on insert, so it
    /// asserts a state even though `self.state` is `None`. Keyed on the
    /// state *column*, not on the verb — a point may carry a state, and then
    /// it is the undefined case too.
    pub fn asserts_state(&self) -> bool {
        self.state.is_some() || crate::shape::is_switching_verb(self.verb)
    }

    /// Recompute the content_hash from the entry's current fields.
    pub fn expected_content_hash(&self) -> String {
        let occur_str = self
            .at
            .as_ref()
            .map(|t| t.utc().to_rfc3339())
            .unwrap_or_default();
        let dur_str = self
            .dur
            .as_ref()
            .map(Dur::to_storage_string)
            .unwrap_or_default();
        let data_str = self
            .data
            .as_ref()
            .map(|v| v.to_string())
            .unwrap_or_default();
        let state_str = self
            .state
            .as_ref()
            .map(|v| v.to_string())
            .unwrap_or_default();
        let following_str = self
            .following_state
            .as_ref()
            .map(|v| v.to_string())
            .unwrap_or_default();
        compute_hash(&HashInputs {
            field: &self.field,
            occur: &occur_str,
            dur: &dur_str,
            state: &state_str,
            data: &data_str,
            following_state: &following_str,
            deleted: self.deleted_at.is_some(),
        })
    }
}

pub(crate) use datum_parse::entry_id::{content_hash as compute_hash, HashInputs};

/// Stored `dur` text → seconds. Handles ISO-8601 spans (`PT5M`, `P1D`,
/// `P3W`) and the sentinel forms `MOMENT` / `UNKNOWN` (both → `None`,
/// they have no measurable duration). Used by callers that read raw
/// dur strings from SQL projections that bypass [`Entry`]'s typed
/// `Option<Dur>` (e.g. `views/duration_sum.rs`); for typed callers
/// prefer [`Dur::as_seconds`] directly.
pub(crate) fn compat_dur_secs(s: &str) -> Option<i64> {
    crate::dur::Dur::parse(s).and_then(|d| d.as_seconds())
}

/// Default slug for a directly-constructed entry, wrapped into [`Slug`].
/// The rule itself is [`datum_parse::entry_id::build_slug`]; the CLI
/// insert path overrides it with the field's `id_structure` template.
pub fn build_slug(field: &str, time: Option<&DatumTime>, create_time: &Timestamp) -> Slug {
    let precision = time.and_then(|t| t.uncertainty.as_deref());
    Slug(entry_id::build_slug(field, time, precision, *create_time))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::DatumTime;

    fn fixed_time() -> DatumTime {
        DatumTime::from_utc_and_tz(
            "2026-01-02T03:04:05Z".parse::<jiff::Timestamp>().unwrap(),
            "UTC",
        )
        .unwrap()
    }

    /// The SQL clause hides a row whose marker is JSON `true` or `1`, and
    /// the twin must count the same rows (da-9p08z).
    #[test]
    fn is_flag_or_meta_reads_the_marker_as_the_sql_clause_does() {
        let mut e = Entry::new("x", Verb::Point, None, None, None, None, "d");
        for (meta, marked) in [
            (serde_json::json!({ "flag": true }), true),
            (serde_json::json!({ "meta": 1 }), true),
            (serde_json::json!({ "flag": 1.0 }), true),
            (serde_json::json!({ "flag": false }), false),
            (serde_json::json!({ "flag": "1" }), false),
            (serde_json::json!({ "flag": 2 }), false),
            (serde_json::json!({}), false),
        ] {
            e.extra_metadata = Some(meta.clone());
            assert_eq!(e.is_flag_or_meta(), marked, "{meta}");
        }
    }

    #[test]
    fn test_entry_creation() {
        let t = DatumTime::now();
        let e = Entry::new(
            "coffee",
            Verb::Point,
            Some(serde_json::json!(2)),
            None,
            Some(t),
            None,
            "device-test",
        );
        assert_eq!(e.field, "coffee");
        assert_eq!(e.verb, Verb::Point);
        assert_eq!(e.hid.len(), HID_LEN);
        assert!(e
            .hid
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()));
        assert!(e.slug.starts_with("coffee:"));
    }

    #[test]
    fn test_verb_roundtrip() {
        for v in ["point", "switch", "block", "block-switch", "point-switch"] {
            let parsed: Verb = v.parse().unwrap();
            let displayed = format!("{parsed}");
            assert_eq!(displayed, v);
        }
    }

    #[test]
    fn test_verb_legacy_strings_rejected() {
        // da-8y2q.2: pre-v1 hard cut. The legacy verb names (`occur`,
        // `start`, `stop`, `end`, `add`, `note`) are command intent
        // (`Action`), not storage classification. They no longer parse
        // into `Verb`.
        for legacy in ["occur", "start", "stop", "end", "add", "note"] {
            assert!(
                legacy.parse::<Verb>().is_err(),
                "legacy verb '{legacy}' must no longer parse"
            );
        }
    }

    #[test]
    fn test_dedup_via_content_hash() {
        let t = DatumTime::now();
        let e1 = Entry::new(
            "mood",
            Verb::Switch,
            Some(serde_json::json!("happy")),
            None,
            Some(t.clone()),
            None,
            "d1",
        );
        let e2 = Entry::new(
            "mood",
            Verb::Switch,
            Some(serde_json::json!("happy")),
            None,
            Some(t.clone()),
            None,
            "d2",
        );
        assert_eq!(e1.content_hash, e2.content_hash);
    }

    #[test]
    fn short_uid_is_first_five_of_hid() {
        let t = DatumTime::now();
        let e = Entry::new("coffee", Verb::Point, None, None, Some(t), None, "d");
        let uid = e.short_uid();
        assert_eq!(uid.len(), SHORT_HID_LEN);
        assert!(e.hid.starts_with(&uid));
    }

    #[test]
    fn new_hid_is_base36_and_correct_length() {
        for _ in 0..100 {
            let h = new_hid();
            assert_eq!(h.len(), HID_LEN);
            assert!(h
                .chars()
                .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()));
        }
    }

    #[test]
    fn raw_input_none_is_omitted_from_json() {
        let entry = Entry::new(
            "coffee",
            Verb::Point,
            None,
            None,
            Some(fixed_time()),
            None,
            "d",
        );
        let json = serde_json::to_value(&entry).unwrap();
        assert!(
            json.get("raw_input").is_none(),
            "raw_input should be omitted when absent, got {json:?}"
        );
    }

    #[test]
    fn raw_input_some_is_serialized_to_json() {
        let mut entry = Entry::new(
            "coffee",
            Verb::Point,
            None,
            None,
            Some(fixed_time()),
            None,
            "d",
        );
        entry.raw_input = Some("datum occur coffee".to_string());
        let json = serde_json::to_value(&entry).unwrap();
        assert_eq!(
            json.get("raw_input"),
            Some(&serde_json::json!("datum occur coffee"))
        );
    }

    #[test]
    fn raw_input_empty_string_deserializes_to_none() {
        let mut json = serde_json::to_value(Entry::new(
            "coffee",
            Verb::Point,
            None,
            None,
            Some(fixed_time()),
            None,
            "d",
        ))
        .unwrap();
        json["raw_input"] = serde_json::json!("");
        let entry: Entry = serde_json::from_value(json).unwrap();
        assert_eq!(entry.raw_input, None);
    }

    /// Base entry for the hash-coverage tests: a block, so `following_state`
    /// is legal on it (the schema CHECK requires `dur IS NOT NULL`).
    fn hashable_block() -> Entry {
        let mut e = Entry::new(
            "project",
            Verb::Block,
            Some(serde_json::json!("writing")),
            None,
            Some(fixed_time()),
            Some(Dur::of_secs(1800)),
            "d",
        );
        e.content_hash = e.expected_content_hash();
        e
    }

    /// da-4vyw: `following_state` is the state a field changes *to* when the
    /// block ends — two entries that differ only there mean different things
    /// and must not share a dedup key.
    #[test]
    fn following_state_changes_the_content_hash() {
        let plain = hashable_block();
        let mut with_following = plain.clone();
        with_following.following_state = Some(serde_json::json!("resting"));

        assert_ne!(
            plain.expected_content_hash(),
            with_following.expected_content_hash(),
            "a block and a block-switch must not hash alike"
        );

        // …and two different targets must not collapse into each other.
        let mut other_target = plain.clone();
        other_target.following_state = Some(serde_json::json!("meeting"));
        assert_ne!(
            with_following.expected_content_hash(),
            other_target.expected_content_hash(),
            "distinct following_state values must not hash alike"
        );
    }

    /// da-4vyw: a tombstone must never read as identical content to the live
    /// row it replaced.
    #[test]
    fn deleted_ness_changes_the_content_hash() {
        let live = hashable_block();
        let mut dead = live.clone();
        dead.deleted_at = Some(now_timestamp());

        assert_ne!(
            live.expected_content_hash(),
            dead.expected_content_hash(),
            "a tombstone must not hash like its live counterpart"
        );
    }

    /// The deletion *instant* is deliberately not hashed — two devices that
    /// delete the same entry independently reach the same outcome and must
    /// reach the same hash.
    #[test]
    fn deletion_instant_does_not_change_the_content_hash() {
        let live = hashable_block();
        let mut dead_early = live.clone();
        dead_early.deleted_at = Some("2026-01-02T04:00:00Z".parse().unwrap());
        let mut dead_late = live.clone();
        dead_late.deleted_at = Some("2026-06-30T23:59:59Z".parse().unwrap());

        assert_eq!(
            dead_early.expected_content_hash(),
            dead_late.expected_content_hash(),
            "the deleted marker is hashed, not the instant"
        );
    }

    /// The `\x00` framing keeps field boundaries unambiguous: content that
    /// spans a boundary must not hash like the same bytes shifted across it.
    #[test]
    fn hash_framing_keeps_field_boundaries_unambiguous() {
        let shifted = compute_hash(&HashInputs {
            field: "ab",
            occur: "",
            dur: "",
            state: "",
            data: "",
            following_state: "",
            deleted: false,
        });
        let split = compute_hash(&HashInputs {
            field: "a",
            occur: "b",
            dur: "",
            state: "",
            data: "",
            following_state: "",
            deleted: false,
        });
        assert_ne!(shifted, split);
    }

    /// **Object keys must serialize sorted** (da-yira). `state` and `data`
    /// go into the preimage as `Value::to_string()`, so key order decides
    /// the bytes, the hash, and therefore which row wins a sync merge.
    ///
    /// Today that order is canonical *by default*: `serde_json::Map` is a
    /// `BTreeMap` unless the `preserve_order` feature is on. Cargo features
    /// are additive across a workspace, so any crate in the graph — including
    /// a transitive one nobody chose — flipping it on would switch every
    /// object to insertion order and silently change the `content_hash` of
    /// every structured entry. This asserts on the serialized bytes rather
    /// than a round-trip, which is what makes it fail in that case.
    ///
    /// Byte-level fixtures for whole entries live in
    /// `crates/datum-parity/goldens/hash/content_hash.toml`.
    #[test]
    fn json_object_keys_serialize_sorted() {
        const CANONICAL: &str = r#"{"alpha":{"a":3,"b":2},"zeta":1}"#;

        // Built in memory (the insert path).
        let built = serde_json::json!({"zeta": 1, "alpha": {"b": 2, "a": 3}});
        assert_eq!(built.to_string(), CANONICAL);

        // Read back from SQL text (the sync/merge path).
        let parsed: JsonValue =
            serde_json::from_str(r#"{"zeta":1,"alpha":{"b":2,"a":3}}"#).unwrap();
        assert_eq!(parsed.to_string(), CANONICAL);

        // And the hash follows the canonical form, not the input's order.
        let inputs = |state: &JsonValue| {
            compute_hash(&HashInputs {
                field: "workout",
                occur: "",
                dur: "",
                state: &state.to_string(),
                data: "",
                following_state: "",
                deleted: false,
            })
        };
        assert_eq!(inputs(&built), inputs(&parsed));
    }
}
