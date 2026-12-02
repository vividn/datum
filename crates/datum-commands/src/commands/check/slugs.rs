//! The `slugs` checker's `slug_not_under_field` (da-k2o3x): an applied op a
//! writer signed that put its row at a slug under another field, which every
//! copy refuses since da-rfax1 but a copy that applied one before still holds.
//! Read from `ops`, by the refusal's own predicate, since at an earlier create
//! time the writer's hid keeps the identity of a member's alias and the row
//! shows the alias, under its own field. Each is named by its hid, the row it
//! shows in, the writer's endpoint, which its signature binds, and the field
//! and slug its effect gave; never rekeyed: what to do is the owner's call.

use std::collections::BTreeSet;

use anyhow::Result;
use datum_core::db::writer::Misplaced;
use datum_core::db::Db;
use datum_core::entry::Entry;

use super::{rows_under, short, Domain, FlaggedEntry, Issue, IssueExample, Severity};

/// The [`Misplaced`] ops of the entries walked.
pub(super) fn misplaced(db: &Db, entries: &[Entry]) -> Result<Vec<Misplaced>> {
    let hids: BTreeSet<String> = entries.iter().map(|e| e.hid.to_string()).collect();
    Ok(db.sync_writer_misplaced(&hids.into_iter().collect::<Vec<_>>())?)
}

/// `found` as one warning.
pub(super) fn not_under_field(db: &Db, found: &[Misplaced]) -> Result<Option<Issue>> {
    let Some(first) = found.first() else {
        return Ok(None);
    };
    let shown: Vec<String> = found.iter().map(|m| m.row.clone()).collect();
    let rows = db.entries_of(&shown)?;
    let mut under = Vec::new();
    for m in found {
        let detail = format!(
            "op {}#{} set field={} slug={}, of {}, shown in {}",
            m.endpoint,
            m.seq,
            m.field,
            m.slug,
            short(&m.hid),
            short(&m.row)
        );
        if let Some(row) = rows.iter().find(|e| e.hid.as_str() == m.row) {
            under.push((row.clone(), detail));
        }
    }
    let n = found.len();
    Ok(Some(Issue {
        domain: Domain::Entries,
        severity: Severity::Warning,
        category: "slug_not_under_field",
        message: format!(
            "{n} op{} a writer signed put an entry at a slug under another field, \
             which every copy refuses since da-rfax1 (no --fix: the owner decides)",
            if n == 1 { "" } else { "s" },
        ),
        count: n,
        example: Some(IssueExample {
            id: Some(short(&first.hid)),
            field: Some(first.field.clone()),
            detail: Some(format!("slug={}  endpoint={}", first.slug, first.endpoint)),
        }),
        entries: (found.iter())
            .map(|m| FlaggedEntry {
                hid: m.hid.clone(),
                field: m.field.clone(),
                state: m.slug.clone(),
            })
            .collect(),
        rendered_block: rows_under(db, &under),
    }))
}

#[cfg(test)]
mod tests {
    use super::super::tests::t_at;
    use super::*;
    use datum_core::entry::Verb;
    use datum_core::ids::Slug;

    /// vremya's falsifier on #2273: field-half drift (the field re-derived
    /// from its template, the slug's prefix still the old field) is offered
    /// its rekey, as before: the slug's shape alone lists nothing.
    #[test]
    fn field_half_drift_is_offered_its_rekey() {
        let db = Db::open_in_memory().unwrap();
        let mut entry = Entry::new_legacy(
            "word_de",
            Verb::Point,
            None,
            None,
            Some(t_at("2024-01-01T10:00:00+00:00")),
            None,
            "d1",
        );
        entry.field_structure = Some("word_de".to_string());
        entry.slug = Slug(format!("word_de:{}", entry.short_uid()));
        db.insert_entry(&entry).unwrap();
        let stale = format!("word_en:{}", entry.short_uid());
        let sql = "UPDATE entries SET slug = ?1 WHERE hid = ?2";
        db.conn()
            .execute(sql, [stale, entry.hid.to_string()])
            .unwrap();
        let all = db.list_including_deleted().unwrap();
        let report = super::super::collect_slug_drift(&db, &all, ":").unwrap();
        assert_eq!(report.fixes.len(), 1, "{:?}", report.issues);
        let cats: Vec<_> = report.issues.iter().map(|i| i.category).collect();
        assert_eq!(cats, ["slug_drift"]);
    }
}
