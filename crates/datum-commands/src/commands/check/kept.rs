//! What a run keeps for the next (da-3zq6g): each checker's findings, and
//! the change it read through (`datum-core`'s `check_kept.sql`). A finding
//! of these checkers is one entry's, read with the field specs, so an entry
//! that was clean and has not changed is clean still: a second run reads
//! again only the entries found last time and those changed since. Where a
//! finding is a field's (`integrity`'s repeats), it reads again only the
//! fields changed since; `stats`' is a cached day's, kept as `field day`, and
//! it reads again those and the days around the rows changed since
//! (da-6jzmr). A field's changed spec reads that field's rows
//! again, the one meta row these findings read; a template's spec, a kit, a
//! chain record, a checker's changed rule, another schema or id delimiter,
//! `--fix`, or a mark the log's cap or another stamp's prune has passed
//! (da-4a3cv, da-tuhig) reads every one, as a changed `timezone` row does for
//! `tz`.

use std::collections::{BTreeMap, BTreeSet};

use datum_core::db::{chain::CHAIN_HID, Db, SPEC_FIELD};
use datum_core::timezone_field::TIMEZONE_FIELD;

use super::Issue;

/// Rows changed since a run: `(hid, field, at)`.
pub(super) type Changed = Vec<(String, String, String)>;

/// Each checker's rule, as a number (da-v2jay): what it kept is stamped with
/// it, the schema and the id delimiter, and not with the build, so an upgrade
/// that changes no checker reads nothing again, and one that changes a
/// checker reads that one's from scratch. Bump a checker's on any change to
/// which rows it finds for the same database, its code's or what it calls;
/// `the_rules_are_fingerprinted` fails until a change to its code is either
/// bumped here or recorded as none. A migration changes the schema, so every
/// checker reads from scratch after one. A checker missing here keeps nothing,
/// and one here that no longer keeps holds the change log at its last mark:
/// a checker removed takes its rule with it.
pub(super) const RULES: &[(&str, u32)] = &[
    ("entries", 1),
    ("verbs", 1),
    ("slugs", 2),
    ("integrity", 1),
    ("integrity_finished", 1),
    ("flags", 1),
    ("tz", 1),
    ("refs", 1),
    ("stats", 1),
    ("sync", 1),
];

/// Which change this run reads through, and what each checker runs as. No
/// `through` where none can be kept: `--fix`, or a file holding no change log.
pub(super) struct Plan {
    through: Option<i64>,
    stamps: BTreeMap<String, String>,
}

impl Plan {
    pub(super) fn new(db: &Db, fix: bool) -> Plan {
        let delim = crate::config::resolve_id_delimiter(None);
        let schema = db.schema_version().unwrap_or_default();
        let stamp = |rule| format!("r{rule} v{schema} {delim}");
        Plan {
            through: (!fix).then(|| db.check_through().ok()).flatten(),
            stamps: (RULES.iter())
                .map(|(checker, rule)| (checker.to_string(), stamp(rule)))
                .collect(),
        }
    }

    /// What `checker` kept, and the rows changed since, `(hid, field,
    /// at)`, an op's field and time `''`: `None` where it must read
    /// everything.
    pub(super) fn since(&self, db: &Db, checker: &str) -> Option<(Vec<String>, Changed)> {
        self.through?;
        let kept = db.check_kept(checker).ok()??;
        if Some(&kept.stamp) != self.stamps.get(checker) {
            return None;
        }
        let mut changed = db.check_changed(kept.through).ok()??;
        // Another run that kept since moved the mark and may have pruned the
        // log under it: what was read of it is not the whole.
        if db.check_kept(checker).ok()??.through != kept.through {
            return None;
        }
        let mut specs = BTreeSet::new();
        for (hid, field, _) in &changed {
            match (hid.as_str(), field.as_str()) {
                (CHAIN_HID, _) | (_, "kit") => return None,
                // What the field declares reaches every row after it, which
                // no change of theirs says (da-wpgrm).
                (_, TIMEZONE_FIELD) if checker == "tz" => return None,
                (_, SPEC_FIELD) => {
                    specs.insert(hid.clone());
                }
                _ => {}
            }
        }
        // A spec is read by its field's rows: they are read again, with no
        // instant, as no row of them moved. A template's covers fields by
        // name (two `%`, as the `entries_spec_templates` index reads one),
        // and a spec row gone names no field.
        let specs: Vec<String> = specs.into_iter().collect();
        let specs_read = db.entries_of(&specs).ok()?;
        if specs_read.len() < specs.len() {
            return None;
        }
        for spec in specs_read {
            let of = spec.slug.as_str().strip_prefix("spec:")?;
            if of.matches('%').count() >= 2 {
                return None;
            }
            let rows = db.check_field_hids(of).ok()?.into_iter();
            changed.extend(rows.map(|hid| (hid, of.to_string(), String::new())));
        }
        Some((kept.kept, changed))
    }

    /// The hids `checker` must read again: those it kept and those changed
    /// since. `None` is every one.
    pub(super) fn again(&self, db: &Db, checker: &str) -> Option<BTreeSet<String>> {
        let (kept, changed) = self.since(db, checker)?;
        Some(
            kept.into_iter()
                .chain(changed.into_iter().map(|(hid, ..)| hid))
                .collect(),
        )
    }

    /// Keep `kept` as what `checker` found. Kept or not, the run's answer is
    /// the same: a write that cannot land now makes the next run read all.
    pub(super) fn keep(&self, db: &Db, checker: &str, kept: impl IntoIterator<Item = String>) {
        let Some(through) = self.through else {
            return;
        };
        let kept: Vec<String> = kept
            .into_iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let _ = db.check_keep(checker, &self.stamps, through, &kept);
    }
}

/// The hids `issues` name.
pub(super) fn named(issues: &[Issue]) -> impl Iterator<Item = String> + '_ {
    issues
        .iter()
        .flat_map(|i| &i.entries)
        .map(|e| e.hid.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    /// The code each checker's findings are decided by, against what it was
    /// at its rule in [`RULES`] (da-v2jay). A change to it fails here, naming
    /// the checker: if the same database can now give it a row it did not
    /// find, or not one it found, bump its rule, so every copy reads it from
    /// scratch once; then record the hash beside the rule either way.
    ///
    /// A source with no items is its file up to its tests; an item runs from
    /// its line to the first `}` in the first column. A line that is a
    /// comment is left out. What it does not name it does not see: a file or
    /// item a checker comes to call joins its list.
    #[test]
    fn the_rules_are_fingerprinted() {
        const CHECK: &str = include_str!("../check.rs");
        /// A file's text and the items read of it, none for all of it.
        type Source = (&'static str, &'static [&'static str]);
        const SOURCES: &[(&str, &[Source])] = &[
            ("entries", &[(CHECK, &["fn collect_issues"])]),
            ("verbs", &[(CHECK, &["fn collect_verb_drift"])]),
            (
                "slugs",
                &[
                    (CHECK, &["fn collect_slug_drift"]),
                    (include_str!("slugs.rs"), &[]),
                    (
                        include_str!("../../../../datum-core/src/db/sync/writer.rs"),
                        &[],
                    ),
                ],
            ),
            ("flags", &[(CHECK, &["fn collect_pending_flags"])]),
            ("tz", &[(include_str!("tz.rs"), &[])]),
            ("refs", &[(include_str!("refs.rs"), &[])]),
            (
                "stats",
                &[
                    (CHECK, &["fn collect_stats_cache_drift"]),
                    (include_str!("../stats/cache.rs"), &[]),
                ],
            ),
            (
                "integrity",
                &[
                    (include_str!("integrity.rs"), &[]),
                    (include_str!("../../../../datum-core/src/integrity.rs"), &[]),
                ],
            ),
            ("integrity_finished", &[(include_str!("integrity.rs"), &[])]),
            (
                "sync",
                &[
                    (include_str!("sync.rs"), &[]),
                    (include_str!("../sync_diagnose.rs"), &[]),
                    (
                        include_str!("../../../../datum-core/src/db/sync/diagnose.rs"),
                        &[],
                    ),
                ],
            ),
        ];
        const RECORDED: &[(&str, u32, &str)] = &[
            (
                "entries",
                1,
                "cc518271dc0503aadb8e8445bc966f85ff064bf8c8d47fc5cba07834f5b0087a",
            ),
            (
                "verbs",
                1,
                "61adaa3c99018062fb9f8431a9a9550636f4580e3175bcecd917d438968b2ffb",
            ),
            (
                "slugs",
                2,
                "ce533d1cab905aa500578c3578c45bc0ed7fdf5e63cadb45cf8affeac204c359",
            ),
            (
                "integrity",
                1,
                "e992cbb86a1f245b806f977efbb3145ecb6fd770d40f6b9b92813c5d5da45a41",
            ),
            (
                "integrity_finished",
                1,
                "cc8579df2256adb9ed854e3605bf3e73132c19671e84e232c9a3bb51069dc811",
            ),
            (
                "flags",
                1,
                "c61b7e2f720225f335b416b5196ac50a89da9e0d6b66c176a91bc32501af0081",
            ),
            (
                "tz",
                1,
                "8407f267384316d23eb443e0158af388f7e82f330171c0c6a109409bbbdd639e",
            ),
            (
                "refs",
                1,
                "8db081412b5d7d36e900c9e1a554e5f690733c39140db7cf851fbbf4cf2e806f",
            ),
            (
                "stats",
                1,
                "15a7697253e3ff2ebb8d78bb5ec6817cb51cc458dbccfd651d6ae2071f45deb3",
            ),
            (
                "sync",
                1,
                "787c6eb48c87949f1aad48485bf4a9edf7f4a79b5cdddc50b5631c8d60fde4c5",
            ),
        ];
        let code = |source: &str, items: &[&str]| -> String {
            let source = source.split("\n#[cfg(test)]\nmod tests").next().unwrap();
            let lines: Vec<&str> = source.lines().collect();
            let spans: Vec<&[&str]> = match items {
                [] => vec![&lines[..]],
                items => (items.iter())
                    .map(|item| {
                        let start = (lines.iter())
                            .position(|l| {
                                l.split_once("fn ").is_some_and(|(_, f)| {
                                    item[3..] == *f.split('(').next().unwrap()
                                })
                            })
                            .unwrap_or_else(|| panic!("`{item}` is gone: name what replaced it"));
                        let len = lines[start..].iter().position(|l| *l == "}").unwrap();
                        &lines[start..=start + len]
                    })
                    .collect(),
            };
            (spans.concat().iter())
                .filter(|l| !l.trim_start().starts_with("//"))
                .map(|l| format!("{l}\n"))
                .collect()
        };
        let now: Vec<(&str, u32, String)> = (RULES.iter())
            .map(|&(checker, rule)| {
                let (_, sources) = (SOURCES.iter())
                    .find(|(c, _)| *c == checker)
                    .unwrap_or_else(|| panic!("name `{checker}`'s code in SOURCES"));
                let all: String = sources.iter().map(|(s, items)| code(s, items)).collect();
                (checker, rule, format!("{:x}", Sha256::digest(all)))
            })
            .collect();
        let changed: Vec<String> = (now.iter())
            .filter(|(c, r, h)| !RECORDED.contains(&(c, *r, h.as_str())))
            .map(|(c, r, h)| format!("(\"{c}\", {r}, \"{h}\"),"))
            .collect();
        assert!(
            changed.is_empty() && RECORDED.len() == RULES.len(),
            "these checkers' code changed: bump each one's rule in RULES if \
             it can now find other rows, then record it here:\n{}",
            changed.join("\n")
        );
    }

    /// No stamp names the build, and a checker kept under an older rule of
    /// its own reads from scratch while every other reads on (da-v2jay).
    #[test]
    fn a_changed_rule_reads_its_checker_alone() {
        let db = Db::open_in_memory().unwrap();
        let plan = Plan::new(&db, false);
        assert!(!(plan.stamps.values()).any(|s| s.contains(datum_core::build())));
        let mut before = Plan::new(&db, false);
        before.stamps.insert("tz".into(), "r0 v1 .".into());
        for (checker, _) in RULES {
            before.keep(&db, checker, []);
        }
        for (checker, _) in RULES {
            assert_eq!(plan.since(&db, checker).is_none(), *checker == "tz");
        }
    }
}
