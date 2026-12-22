//! Views, kit commands, kit index definitions and a kit's own `[kit]` table
//! are ENTRIES (da-fwwtn, da-xnzc7),
//! following specs (da-lc26c) and aliases (da-b3752): each is the live entry
//! of its field at the slug its own data names, its data the definition's
//! JSON plus the `kit_id` of the kit that shipped it. So they back up, sync
//! and have a history like any doc.
//!
//! | field     | slug                   | data                          |
//! |-----------|------------------------|-------------------------------|
//! | `view`    | `view:<name>`          | [`ViewEntry`] (+ `kit_id`)    |
//! | `command` | `command:<name>`       | [`CommandEntry`] (+ `kit_id`) |
//! | `index`   | `index:<kit_id>/<name>`| [`IndexEntry`] + `kit_id`     |
//! | `kit`     | `kit:<name>`           | [`KitMeta`] + `kit_id`        |
//! | `setting` | `setting:<name>`       | [`SettingEntry`]              |
//! | `attachment` | `attachment:<sha256>` | [`AttachmentEntry`]          |
//!
//! A `setting` is the database's own (da-w6pp2): an entry, so every copy of
//! the database holds it, as vividn chose («yes it should sync»).
//!
//! An `attachment` is an image kept once by the SHA-256 of its bytes
//! (da-wgf4a): a text widget's `attachment:<sha256>` draws it, so no viewer
//! asks the host it came from. An entry, it syncs, backs up and is undone as
//! any is; written again, the same bytes are the same entry and write nothing.
//!
//! Only an index's DEFINITION travels: the SQLite index it describes is this
//! device's, derived from the definitions by [`Db::derive_kit_indices`].
//!
//! A write is held to the definition's SHAPE only. What it may DO is checked
//! where it acts: a view's SQL by `Db::execute_read_only` on every run, an
//! index's DDL by [`IndexEntry::build_ddl`] before it is built — so a
//! definition arriving by sync is screened exactly as a kit's is.

use rusqlite::{params, OptionalExtension};
use serde_json::Value as JsonValue;

use crate::dur::Dur;
use crate::entry::Entry;
use crate::error::{DatumError, Result};
use crate::ids::{Hid, Slug};
use crate::kit::{CommandEntry, IndexEntry, KitMeta, ViewEntry};
use crate::verb::Verb;

use super::types::LIVE_SQL;
use super::Db;

/// The field every view entry is logged under.
pub const VIEW_FIELD: &str = "view";
/// The field every kit command entry is logged under.
pub const COMMAND_FIELD: &str = "command";
/// The field every kit index definition is logged under.
pub const INDEX_FIELD: &str = "index";
/// The field a kit's `[kit]` table — its version and description — is
/// logged under, so `kit export` can write it back and `kit list` name the
/// version installed (da-xnzc7).
pub const KIT_FIELD: &str = "kit";
/// The field the database's settings are logged under, one entry each
/// (da-w6pp2).
pub const SETTING_FIELD: &str = "setting";

/// The settings a database takes: `auto_setup`, whether a write may create a
/// field (da-j04cq), a bool and true until set; and `timezone_follow`, what a
/// device in another zone than the `timezone` field does (da-mvt5i), `ask`
/// until set, or `auto`.
pub const SETTINGS: &[&str] = &["auto_setup", "icon", "timezone_follow"];

/// A database setting as its entry holds it.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SettingEntry {
    pub name: String,
    pub value: JsonValue,
}

/// The field an image kept by its hash is logged under (da-wgf4a).
pub const ATTACHMENT_FIELD: &str = "attachment";

/// The most bytes an attachment holds.
pub const ATTACHMENT_MAX: usize = 1 << 20;

/// An attachment as its entry holds it: `name` the SHA-256 of the bytes, in
/// hex, `type` the image type they are, `bytes` them in base64.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AttachmentEntry {
    pub name: String,
    #[serde(rename = "type")]
    pub media_type: String,
    pub bytes: String,
}

impl AttachmentEntry {
    /// As a `data:` URL, which an `<img>` draws.
    pub fn data_url(&self) -> String {
        format!("data:{};base64,{}", self.media_type, self.bytes)
    }
}

/// The image type `bytes` are, by their first bytes: png, jpeg, gif, webp or
/// svg, which datum.day draws only as an `<img>`, so a script in it never runs.
fn image_type(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ if is_svg(bytes) => Some("image/svg+xml"),
        _ => None,
    }
}

/// Whether `bytes` are an SVG document: UTF-8 whose root element is `<svg>`,
/// after a BOM and whatever a document puts before its root (an XML
/// declaration, comments, a doctype).
fn is_svg(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let mut rest = text.trim_start_matches('\u{feff}');
    loop {
        rest = rest.trim_start();
        let past = |open: &str, close: &str| Some(rest.strip_prefix(open)?.split_once(close)?.1);
        match past("<?", "?>")
            .or_else(|| past("<!--", "-->"))
            .or_else(|| past("<!", ">"))
        {
            Some(after) => rest = after,
            None => {
                return rest.strip_prefix("<svg").is_some_and(|after| {
                    after.starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/')
                })
            }
        }
    }
}

/// The bytes `input` holds: a `data:` URL's (`data:image/png;base64,…`), as
/// a page hands one over, else `input` itself.
fn unwrapped(input: &[u8]) -> Result<std::borrow::Cow<'_, [u8]>> {
    let Some(url) = std::str::from_utf8(input)
        .ok()
        .and_then(|t| t.trim().strip_prefix("data:"))
    else {
        return Ok(input.into());
    };
    let Some((_, b64)) = url.split_once(";base64,") else {
        return Err(DatumError::Other(
            "a data: URL is kept from its base64 (`data:<type>;base64,…`), and this one has none"
                .into(),
        ));
    };
    data_encoding::BASE64
        .decode(b64.as_bytes())
        .map(Into::into)
        .map_err(|e| DatumError::Other(format!("the data: URL's base64 does not read: {e}")))
}

/// `bytes` as an attachment, or why they cannot be one.
fn attachment_of(bytes: &[u8]) -> Result<AttachmentEntry> {
    use sha2::{Digest, Sha256};
    if bytes.len() > ATTACHMENT_MAX {
        return Err(DatumError::Other(format!(
            "this image is {:.1} MB, and an attachment holds at most {} MB",
            bytes.len() as f64 / (1 << 20) as f64,
            ATTACHMENT_MAX >> 20
        )));
    }
    let Some(media_type) = image_type(bytes) else {
        return Err(DatumError::Other(
            "an attachment is an image: png, jpeg, gif, webp or svg, and this is none".into(),
        ));
    };
    Ok(AttachmentEntry {
        name: data_encoding::HEXLOWER.encode(&Sha256::digest(bytes)),
        media_type: media_type.into(),
        bytes: data_encoding::BASE64.encode(bytes),
    })
}

/// The data key naming the kit that shipped a definition, as for specs.
pub(crate) const KIT_KEY: &str = "kit_id";

/// The slug's tail for each definition field, as an `id_structure` and as
/// SQL over `data` — an index is its kit's, so two kits may share a name.
fn slug_shape(field: &str) -> (&'static str, &'static str) {
    if field == INDEX_FIELD {
        (
            "%kit_id%/%name%",
            "json_extract(data, '$.kit_id') || '/' || json_extract(data, '$.name')",
        )
    } else {
        ("%name%", "json_extract(data, '$.name')")
    }
}

/// The slug `data` belongs at under `field`.
fn definition_slug(field: &str, data: &JsonValue) -> String {
    let name = data["name"].as_str().unwrap_or_default();
    match data[KIT_KEY].as_str() {
        Some(kit) if field == INDEX_FIELD => format!("{field}:{kit}/{name}"),
        _ => format!("{field}:{name}"),
    }
}

/// `data` without its null, `[]` and `{}` keys, which every definition
/// reads back as its default — so an entry holds what was said, no more.
fn compact(mut data: JsonValue) -> JsonValue {
    if let Some(obj) = data.as_object_mut() {
        obj.retain(|_, v| match v {
            JsonValue::Null => false,
            JsonValue::Array(a) => !a.is_empty(),
            JsonValue::Object(o) => !o.is_empty(),
            _ => true,
        });
    }
    data
}

/// `def` as a definition entry's data, marked with `kit_id`.
pub(crate) fn definition_data<T: serde::Serialize>(
    def: &T,
    kit_id: Option<&str>,
) -> Result<JsonValue> {
    let mut data = compact(serde_json::to_value(def)?);
    if let (Some(kit), Some(obj)) = (kit_id, data.as_object_mut()) {
        obj.insert(KIT_KEY.into(), kit.into());
    }
    Ok(data)
}

/// A new `field` entry for `data`, at the slug its data names.
pub(crate) fn new_definition_entry(field: &str, data: JsonValue, client_id: &str) -> Entry {
    let slug = definition_slug(field, &data);
    let mut row = Entry::new(
        field,
        Verb::Point,
        None,
        Some(data),
        Some(super::spec::meta_at()),
        Some(Dur::moment()),
        client_id,
    );
    row.slug = Slug::new(slug);
    // As an alias's: the slug follows the data's name through every edit.
    row.id_structure = Some(slug_shape(field).0.into());
    row.content_hash = row.expected_content_hash();
    row
}

/// Refuse a write that would store something other than a definition under
/// `view`, `command`, `index`, `kit` or `setting` — a malformed one, one at a
/// slug its data does not name, or a plain log like `occur view`. Tombstones
/// pass.
pub(crate) fn check_definition_entry(
    slug: &str,
    entry: &Entry,
    data: Option<&JsonValue>,
) -> Result<()> {
    let field = entry.field.as_str();
    if ![
        VIEW_FIELD,
        COMMAND_FIELD,
        INDEX_FIELD,
        KIT_FIELD,
        SETTING_FIELD,
        ATTACHMENT_FIELD,
    ]
    .contains(&field)
        || entry.deleted_at.is_some()
    {
        return Ok(());
    }
    let refuse = |why: String| Err(DatumError::Other(format!("`{slug}`: {why}")));
    let Some(data) = data.filter(|d| d.is_object()) else {
        let (what, see) = match field {
            KIT_FIELD => ("kits' `[kit]` tables".to_string(), "datum kit install"),
            SETTING_FIELD => ("the database's settings".to_string(), "datum db config"),
            ATTACHMENT_FIELD => (
                "images kept by their hash".to_string(),
                "datum db attachment",
            ),
            _ => (format!("kit {field}s"), "datum kit install"),
        };
        return refuse(format!(
            "`{field}` is reserved for {what}, and this entry carries none (see `{see}`)"
        ));
    };
    let parsed = match field {
        VIEW_FIELD => serde_json::from_value::<ViewEntry>(data.clone()).map(|v| v.name),
        COMMAND_FIELD => serde_json::from_value::<CommandEntry>(data.clone()).map(|c| c.name),
        KIT_FIELD => serde_json::from_value::<KitMeta>(data.clone()).map(|k| k.name),
        SETTING_FIELD => serde_json::from_value::<SettingEntry>(data.clone()).map(|s| s.name),
        ATTACHMENT_FIELD => match serde_json::from_value::<AttachmentEntry>(data.clone()) {
            // Its name, type and size are its bytes', checked on every
            // write, a copy's by sync too.
            Ok(a) => match data_encoding::BASE64.decode(a.bytes.as_bytes()) {
                Ok(bytes) => match attachment_of(&bytes) {
                    Ok(kept) if kept.name == a.name && kept.media_type == a.media_type => {
                        Ok(a.name)
                    }
                    Ok(_) => return refuse("its name and type are not its bytes'".into()),
                    Err(e) => return refuse(e.to_string()),
                },
                Err(e) => return refuse(format!("its bytes are not base64: {e}")),
            },
            Err(e) => Err(e),
        },
        _ => serde_json::from_value::<IndexEntry>(data.clone()).map(|i| i.name),
    };
    let name = match parsed {
        Ok(name) => name,
        Err(e) => return refuse(format!("not a valid {field}: {e}")),
    };
    if name.is_empty() {
        return refuse(format!("a {field} needs a name"));
    }
    if field == SETTING_FIELD && !SETTINGS.contains(&name.as_str()) {
        return refuse(format!(
            "no setting `{name}` (there are: {})",
            SETTINGS.join(", ")
        ));
    }
    if field == INDEX_FIELD && data[KIT_KEY].as_str().is_none() {
        return refuse("an index belongs to a kit, and this one names none".into());
    }
    let home = definition_slug(field, data);
    if slug != home {
        return refuse(format!("this {field} lives at `{home}`"));
    }
    Ok(())
}

impl Db {
    /// The keys in which the live `field` definition `name` (a view, a
    /// command, an alias) differs from `def`, its kit and shadow marks
    /// aside: what a `kit install` that skips it says (da_w1gmow9v).
    pub fn definition_differs<T: serde::Serialize>(
        &self,
        field: &str,
        name: &str,
        def: &T,
    ) -> Result<Vec<String>> {
        let Some(mut stored) = self
            .definition_entry(&format!("{field}:{name}"))?
            .and_then(|e| e.data)
        else {
            return Ok(Vec::new());
        };
        if let Some(obj) = stored.as_object_mut() {
            obj.remove(KIT_KEY);
            obj.remove(super::alias::ALIAS_SHADOW_KEY);
        }
        // An alias is written uncompacted (`write_alias_entry`), a view or a command compacted.
        let (yours, kits) = (compact(stored), definition_data(def, None)?);
        let mut keys: Vec<String> = [&yours, &kits]
            .into_iter()
            .filter_map(|v| v.as_object())
            .flat_map(|o| o.keys().cloned())
            .filter(|k| yours.get(k) != kits.get(k))
            .collect();
        keys.sort();
        keys.dedup();
        Ok(keys)
    }

    /// The live `field` entry at `slug`, if there is one.
    pub(super) fn definition_entry(&self, slug: &str) -> Result<Option<Entry>> {
        Ok(self
            .conn
            .query_row(
                &format!("SELECT * FROM entries WHERE slug = ?1 AND {LIVE_SQL}"),
                params![slug],
                super::row_mapper::row_to_entry,
            )
            .optional()?)
    }

    /// The data of every live `field` definition, in slug order — only
    /// those of `kit_id` when one is given. A row not at the slug its data
    /// names (a peer's plain log from before v40) is not a definition.
    pub(super) fn definitions(&self, field: &str, kit_id: Option<&str>) -> Result<Vec<JsonValue>> {
        let body = slug_shape(field).1;
        let mut stmt = self.conn.prepare(&format!(
            "SELECT data FROM entries
             WHERE field = ?1 AND {LIVE_SQL} AND slug = ?1 || ':' || {body}
               AND (?2 IS NULL OR json_extract(data, '$.kit_id') = ?2)
             ORDER BY slug"
        ))?;
        let rows = stmt.query_map(params![field, kit_id], |row| row.get::<_, String>(0))?;
        rows.map(|r| Ok(serde_json::from_str(&r.map_err(DatumError::Db)?)?))
            .collect()
    }

    /// Write `data` as its `field` entry: an update of the live one (a new
    /// version in its history, nothing at all when unchanged), else an
    /// insert — which revives a deleted one's tombstone in place.
    pub(super) fn write_definition(&self, field: &str, data: JsonValue) -> Result<Hid> {
        match self.definition_entry(&definition_slug(field, &data))? {
            Some(row) if row.data.as_ref() == Some(&data) => Ok(row.hid),
            Some(mut row) => {
                row.data = Some(data);
                self.save_existing_entry(&row)?;
                Ok(row.hid)
            }
            None => {
                let client = self.client_id.get().map_or("local", String::as_str);
                let row = new_definition_entry(field, data, client);
                self.insert_entry(&row)?;
                Ok(self.get_entry(&row.slug)?.hid)
            }
        }
    }

    /// The database's setting `name` (da-w6pp2): `None` until set.
    pub fn setting(&self, name: &str) -> Result<Option<JsonValue>> {
        let Some(row) = self.definition_entry(&format!("{SETTING_FIELD}:{name}"))? else {
            return Ok(None);
        };
        Ok(row
            .data
            .and_then(|d| serde_json::from_value::<SettingEntry>(d).ok())
            .map(|s| s.value))
    }

    /// Set the database's setting `name`, as its entry, so it syncs.
    pub fn set_setting(&self, name: &str, value: JsonValue) -> Result<Hid> {
        let data = definition_data(
            &SettingEntry {
                name: name.into(),
                value,
            },
            None,
        )?;
        self.write_definition(SETTING_FIELD, data)
    }

    /// Keep `bytes`, an image or a `data:` URL of one, as the attachment named by their hash
    /// (da-wgf4a): the name, and whether this wrote it. The same bytes kept
    /// again are the entry already there, and write nothing.
    pub fn keep_attachment(&self, bytes: &[u8]) -> Result<(String, bool)> {
        let kept = attachment_of(&unwrapped(bytes)?)?;
        let held = self.attachment(&kept.name)?.is_some();
        if !held {
            self.write_definition(ATTACHMENT_FIELD, definition_data(&kept, None)?)?;
        }
        Ok((kept.name, !held))
    }

    /// The attachment named `name`, the SHA-256 of its bytes in hex.
    pub fn attachment(&self, name: &str) -> Result<Option<AttachmentEntry>> {
        let Some(row) = self.definition_entry(&format!("{ATTACHMENT_FIELD}:{name}"))? else {
            return Ok(None);
        };
        Ok(row.data.and_then(|d| serde_json::from_value(d).ok()))
    }

    /// Install a kit's `field` definitions (each `(name, data)`), marked
    /// with `kit_id`. An existing one of the same slug is kept unless
    /// `force` — the person's own and another kit's alike — and reported as
    /// `Some(its kit)`; an installed one is reported as `None`.
    pub(super) fn install_definitions(
        &self,
        field: &str,
        kit_id: &str,
        defs: Vec<(String, JsonValue)>,
        force: bool,
    ) -> Result<Vec<(String, Option<Option<String>>)>> {
        let mut outcomes = Vec::with_capacity(defs.len());
        for (name, mut data) in defs {
            if let Some(obj) = data.as_object_mut() {
                obj.insert(KIT_KEY.into(), kit_id.into());
            }
            if !force {
                if let Some(row) = self.definition_entry(&definition_slug(field, &data))? {
                    let kit = row.data.as_ref().and_then(|d| d[KIT_KEY].as_str());
                    outcomes.push((name, Some(kit.map(str::to_string))));
                    continue;
                }
            }
            self.write_definition(field, data)?;
            outcomes.push((name, None));
        }
        Ok(outcomes)
    }

    /// Delete (softly, so it travels) every `field` definition marked with
    /// `kit_id`. Returns the names removed.
    pub(super) fn uninstall_definitions(&self, field: &str, kit_id: &str) -> Result<Vec<String>> {
        let mut names = Vec::new();
        for data in self.definitions(field, Some(kit_id))? {
            self.soft_delete_entry(&definition_slug(field, &data))?;
            names.push(data["name"].as_str().unwrap_or_default().to_string());
        }
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(name: &str, expression: &str, unique: bool) -> IndexEntry {
        IndexEntry {
            name: name.into(),
            on: "entries".into(),
            expression: expression.into(),
            where_clause: None,
            unique,
        }
    }

    fn built(db: &Db, name: &str) -> bool {
        db.conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = ?1",
                [name],
                |r| r.get::<_, i64>(0),
            )
            .unwrap()
            > 0
    }

    /// A definition that arrives past the install screen — by sync, by an
    /// edit — is built only through the install's own validation: one that
    /// fails it is reported and never built, the rest still are, and a
    /// definition deleted takes its index with it. A `unique` one, from a
    /// copy that installed it before kits were refused one, is never built
    /// on any copy, so none can refuse a row another accepted (da-9lo90).
    #[test]
    fn an_index_definition_is_built_only_through_its_validation() {
        let db = Db::open_in_memory().unwrap();
        let evil = index("evil", "field); DROP TABLE entries; --", false);
        for ix in [
            &evil,
            &index("ok", "field", false),
            &index("one", "field", true),
        ] {
            db.write_definition(INDEX_FIELD, definition_data(ix, Some("k")).unwrap())
                .unwrap();
        }
        let failed = db.derive_kit_indices().unwrap();
        assert_eq!(
            failed.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(),
            ["index:k/evil", "index:k/one"]
        );
        assert!(built(&db, "kit_k__ok") && !built(&db, "kit_k__evil") && !built(&db, "kit_k__one"));
        // Nor does the bad one stop the kit being read or uninstalled.
        let listed = db.load_indices_by_kit("k").unwrap();
        assert_eq!(
            listed
                .iter()
                .map(|i| i.index_name.as_str())
                .collect::<Vec<_>>(),
            ["ok"]
        );

        db.uninstall_kit("k").unwrap();
        assert!(!built(&db, "kit_k__ok"));
        assert!(db.definitions(INDEX_FIELD, None).unwrap().is_empty());
    }

    /// An index that will not build (an expression naming no column): the
    /// install fails, and the kit's indices are left as they were — none on
    /// a first install, the working one on a re-install — so nothing is
    /// retried on every open. Indices go first, so no spec has been written
    /// (da-45amw).
    #[test]
    fn an_index_that_will_not_build_fails_the_install() {
        let db = Db::open_in_memory().unwrap();
        let spec = |f: &str| crate::test_util::spec_builder(f).build();
        let broken = index("one", "no_such_column", false);
        let err = db
            .install_kit("k", &[spec("a")], std::slice::from_ref(&broken), false)
            .unwrap_err()
            .to_string();
        assert!(err.contains("no_such_column"), "{err}");
        assert!(db.load_indices_by_kit("k").unwrap().is_empty());
        assert!(!built(&db, "kit_k__one"));
        assert!(db.load_spec("a").unwrap().is_none());

        let working = index("one", "field", false);
        db.install_kit("k", &[], std::slice::from_ref(&working), false)
            .unwrap();
        db.install_kit("k", &[spec("b")], &[broken], false)
            .unwrap_err();
        let kept = db.load_indices_by_kit("k").unwrap();
        assert_eq!(
            kept.iter().map(|i| &i.entry).collect::<Vec<_>>(),
            [&working]
        );
        assert!(built(&db, "kit_k__one"));
        assert!(db.load_spec("b").unwrap().is_none());
    }

    /// An image kept twice is one entry, named by its hash; one over the cap
    /// or not an image is refused, and a row whose name is not its bytes'
    /// hash is refused as it is written, as a copy's would be by sync
    /// (da-wgf4a).
    #[test]
    fn an_attachment_is_kept_once_by_its_hash() {
        let db = Db::open_in_memory().unwrap();
        let png = b"\x89PNG\r\n\x1a\n a picture";
        let (name, new) = db.keep_attachment(png).unwrap();
        assert!(new);
        assert_eq!(name.len(), 64);
        let (again, new) = db.keep_attachment(png).unwrap();
        assert_eq!((again.as_str(), new), (name.as_str(), false));
        let rows: i64 = db
            .conn
            .query_row(
                "SELECT COUNT(*) FROM entries WHERE field = 'attachment'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rows, 1);
        let kept = db.attachment(&name).unwrap().unwrap();
        assert_eq!(kept.media_type, "image/png");
        assert_eq!(
            data_encoding::BASE64.decode(kept.bytes.as_bytes()).unwrap(),
            png
        );

        let big = [&png[..], &vec![0u8; ATTACHMENT_MAX][..]].concat();
        let err = db.keep_attachment(&big).unwrap_err().to_string();
        assert!(err.contains("at most 1 MB"), "{err}");
        let err = db.keep_attachment(b"hello").unwrap_err().to_string();
        assert!(err.contains("an image"), "{err}");
        assert!(db
            .keep_attachment(
                b"<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\"/>"
            )
            .is_ok());
        for not_svg in [
            &b"<html><body><svg/></body></html>"[..],
            b"<!-- <svg> --><svgx/>",
        ] {
            assert!(db.keep_attachment(not_svg).is_err());
        }
        let err = db
            .keep_attachment(b"data:image/svg+xml,<svg/>")
            .unwrap_err()
            .to_string();
        assert!(err.contains("base64"), "{err}");
        let long = format!("<!-- {} -->\n<!DOCTYPE svg>\n<svg/>", "x".repeat(2000));
        assert!(db.keep_attachment(long.as_bytes()).is_ok());

        let mut forged = kept.clone();
        forged.name = "0".repeat(64);
        let err = db
            .write_definition(ATTACHMENT_FIELD, definition_data(&forged, None).unwrap())
            .unwrap_err()
            .to_string();
        assert!(err.contains("not its bytes'"), "{err}");
    }
}
