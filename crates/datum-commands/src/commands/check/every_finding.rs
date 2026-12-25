//! A named checker lists every finding of every category it reports
//! (da-80t1i). For each category in [`CATEGORIES`], two are planted in a
//! database of their own, the checker is named, and both must be in the lines
//! printed under the category. A category with no way to plant two says why
//! here, and a new one fails until it is given either.

use datum_core::action::Action;
use datum_core::db::Db;
use datum_core::entry::{Entry, Verb};
use datum_core::field_spec::{Alias, FieldSpec};
use datum_core::time::DatumTime;
use datum_core::visible::visible;
use serde_json::json;

use super::{render_human, render_summary, report, CheckArgs, Report, CATEGORIES};

/// How two of a category are planted, each named by a word printed under it;
/// or why two cannot be.
enum Plant {
    Two(fn(&Db) -> [String; 2]),
    Cannot(&'static str),
    /// A category this test has not been given either for.
    Unknown,
}

fn plant(category: &str) -> Plant {
    use Plant::{Cannot, Two};
    match category {
        "time_end_before_start" => {
            Cannot("nothing can: a row is `at` and `dur`, and the query finds none (da-5ns)")
        }
        "reserved_data_key" => Two(|db| {
            two(|field| {
                let mut e = log(field, "x");
                e.data = Some(json!({ "at": "noon" }));
                db.insert_entry(&e).unwrap();
            })
        }),
        "content_hash_mismatch" => Two(|db| {
            let both = two(|field| {
                db.insert_entry(&log(field, "x")).unwrap();
            });
            let sql = "UPDATE entries SET content_hash = 'deadbeef'";
            db.conn().execute(sql, []).unwrap();
            both
        }),
        "unknown_field" => Two(|db| {
            two(|field| {
                db.insert_entry(&log(field, "x")).unwrap();
            })
        }),
        "orphaned_extra_data_key" => Two(|db| {
            two(|field| {
                let mut spec = FieldSpec::new(field, Action::Switch);
                spec.only_listed_keys = true;
                db.save_field_spec(&spec).unwrap();
                let mut e = log(field, "x");
                e.data = Some(json!({ "weather": "sunny" }));
                db.insert_entry(&e).unwrap();
            })
        }),
        "mistyped_data_value" => Two(|db| {
            two(|field| {
                let mut e = log(field, "x");
                e.data = Some(json!({ "wake_time": "banana" }));
                db.insert_entry(&e).unwrap();
            })
        }),
        "kit_index_unbuilt" => Two(|db| {
            let both = two(|_| {});
            let indices: Vec<datum_core::kit::IndexEntry> = (both.iter())
                .map(|name| datum_core::kit::IndexEntry {
                    name: name.clone(),
                    on: "entries".into(),
                    expression: "field".into(),
                    where_clause: None,
                    unique: false,
                })
                .collect();
            db.install_kit("k", &[], &indices, false).unwrap();
            // No kit may declare a unique one any more (da-9lo90).
            let sql = "UPDATE entries SET data = json_set(data, '$.unique', json('true'))
                       WHERE field = 'index'";
            db.conn().execute(sql, []).unwrap();
            both
        }),
        "verb_corruption" => Two(|db| {
            two(|field| {
                db.insert_entry(&log(field, "x")).unwrap();
                let sql = "UPDATE entries SET dur = '-PT5M' WHERE field = ?1";
                db.conn().execute(sql, [field]).unwrap();
            })
        }),
        "verb_drift" => Two(|db| {
            two(|field| {
                let e = log(field, "x");
                db.insert_entry(&e).unwrap();
                db.set_entry_verb(e.hid.as_str(), "block").unwrap();
            })
        }),
        "slug_drift" => Two(|db| {
            two(|field| {
                let mut e = log(field, "x");
                e.id_structure = Some("%at%".to_string());
                e.slug = datum_core::ids::Slug(format!("{field}:{}", e.short_uid()));
                db.insert_entry(&e).unwrap();
            })
        }),
        "slug_not_under_field" => Cannot(
            "it is a writer's signed op in a chain: two clocks of it are planted in datum-cli's \
             `a_writers_takeover_from_before_the_refusal_is_listed`, each listed",
        ),
        "alias_state_collision" => Two(|db| {
            for field in ["owner", "loser"] {
                let mut spec = FieldSpec::new(field, Action::Switch);
                spec.allowed_states = Some(vec!["sa".into(), "sb".into()]);
                db.save_field_spec(&spec).unwrap();
            }
            ["'sa'".into(), "'sb'".into()]
        }),
        "alias_legacy_double_dash" => Two(|db| two(|name| alias(db, name, "note x -- y"))),
        "spec_states_stale" => Two(|db| {
            let mut spec = FieldSpec::new("mood", Action::Switch);
            spec.allowed_states = Some(vec!["sa".into(), "sb".into()]);
            db.save_field_spec(&spec).unwrap();
            let sql = "DELETE FROM spec_states WHERE name IN ('sa', 'sb')";
            db.conn().execute(sql, []).unwrap();
            ["'sa'".into(), "'sb'".into()]
        }),
        "alias_name_not_plain" => Two(|db| {
            for name in ["x;rm", "x;touch"] {
                alias(db, name, "occur coffee");
            }
            ["'x;rm'".into(), "'x;touch'".into()]
        }),
        // A kit's alias is below the commands; the person's own is above
        // them only with its shadow mark (da-zhlz0).
        "alias_shadowed_by_command" => Two(|db| {
            let entries: Vec<datum_core::kit::AliasEntry> = ["stats", "tail"]
                .map(|name| datum_core::kit::AliasEntry {
                    name: name.into(),
                    expands_to: "occur coffee".into(),
                    description: None,
                })
                .into();
            db.install_kit_aliases("k", &entries, false).unwrap();
            ["'stats'".into(), "'tail'".into()]
        }),
        "alias_over_command" => Two(|db| {
            for name in ["stats", "tail"] {
                let alias = Alias {
                    name: name.into(),
                    expands_to: "occur coffee".into(),
                    description: None,
                };
                db.save_shadowing_alias(&alias).unwrap();
            }
            ["'stats'".into(), "'tail'".into()]
        }),
        "kit_command_shadowed_by_field" => Two(|db| {
            let both = two(|_| {});
            let commands: Vec<datum_core::kit::CommandEntry> = (both.iter())
                .map(|n| toml::from_str(&format!("name = '{n}'\nexpands_to = 'tail'")).unwrap())
                .collect();
            db.install_kit_commands("k", &commands, false).unwrap();
            for name in &both {
                db.save_field_spec(&FieldSpec::new(name, Action::Occur))
                    .unwrap();
            }
            both
        }),
        // `kit install` refuses a built-in's name: installed as an older
        // build had it, the name no command took then. A command's name is
        // never a planted one, so each is in what it expands to.
        "kit_command_shadowed_by_command" => Two(|db| {
            let mut named = ["stats", "tail"].into_iter();
            two(|name| {
                let to = json!({ "expands_to": format!("occur {name}") });
                super::aliases::tests::older_kit_command(db, named.next().unwrap(), to);
            })
        }),
        "alias_orphan" => Two(|db| two(|name| alias(db, name, &format!("{name}_gone")))),
        // An alias's own name inside it is no cycle (da-zhlz0): two that
        // name each other are.
        "alias_cycle" => Two(|db| {
            alias(db, "firstone", "secondone");
            alias(db, "secondone", "firstone");
            ["firstone".into(), "secondone".into()]
        }),
        "repeated_state" => Two(|db| {
            two(|field| {
                for h in [1, 2] {
                    let mut e = log(field, "same");
                    e.at = Some(DatumTime::from_utc_and_tz(hour(h), "UTC").unwrap());
                    db.insert_entry(&e).unwrap();
                }
            })
        }),
        // A FINISHED written before an entry already after it, as a sync brings one.
        "integrity_after_finished" => Two(|db| {
            two(|field| {
                for (h, state) in [(2, "later"), (1, datum_core::shape::FINISHED_STATE_VALUE)] {
                    let mut e = log(field, state);
                    e.at = Some(DatumTime::from_utc_and_tz(hour(h), "UTC").unwrap());
                    db.insert_entry(&e).unwrap();
                }
            })
        }),
        "integrity_warning_unreadable" => {
            Two(|db| two(|id| warn(db, id, &log("x", "x"), "not json", "double_open")))
        }
        // Judged again at check (da_i7rc3i1k): two real opens, filed at insert.
        "integrity_double_open" => Two(|db| {
            two(|field| {
                for h in [1, 2] {
                    let mut e = log(field, "x");
                    e.state = Some(json!(true));
                    e.at = Some(DatumTime::from_utc_and_tz(hour(h), "UTC").unwrap());
                    db.insert_entry(&e).unwrap();
                }
            })
        }),
        // Each stored kind is judged again at check (da_awwi17n3): real
        // rows, the finding filed at insert.
        "integrity_orphan_end" => Two(|db| {
            two(|field| {
                let mut e = log(field, "x");
                e.state = Some(json!(false));
                db.insert_entry(&e).unwrap();
            })
        }),
        "integrity_overlap" => Two(|db| {
            two(|field| {
                for (from, to) in [(1, 3), (2, 4)] {
                    let at = |h| Some(DatumTime::from_utc_and_tz(hour(h), "UTC").unwrap());
                    let e =
                        Entry::new_legacy(field, Verb::Block, None, None, at(from), at(to), "d1");
                    db.insert_entry(&e).unwrap();
                }
            })
        }),
        "integrity_last_state_mismatch" => Two(|db| {
            two(|field| {
                for (h, asserted) in [(1, None), (2, Some(json!("elsewhere")))] {
                    let mut e = log(field, "x");
                    e.at = Some(DatumTime::from_utc_and_tz(hour(h), "UTC").unwrap());
                    e.user_asserted_last_state = asserted;
                    db.insert_entry(&e).unwrap();
                }
            })
        }),
        "sync_conflict" => Two(|db| {
            two(|field| {
                db.insert_entry(&log(field, "x")).unwrap();
                let sql = r#"UPDATE entries SET conflicts = '{"state":[]}' WHERE field = ?1"#;
                db.conn().execute(sql, [field]).unwrap();
            })
        }),
        "key_drift" => Two(|db| {
            two(|field| {
                for (min, has, base) in [
                    (0, json!(["a"]), json!([])),
                    (20, json!(["a", "b"]), json!(["a"])),
                    (10, json!(["a", "c"]), json!(["a"])),
                ] {
                    let at = DatumTime::from_utc_and_tz(
                        hour(0) + jiff::SignedDuration::from_mins(min),
                        "UTC",
                    )
                    .unwrap();
                    let moment = Some(datum_core::dur::Dur::moment());
                    let mut e = Entry::new(
                        field,
                        Verb::Point,
                        None,
                        Some(json!({ "k": has })),
                        Some(at),
                        moment,
                        "t",
                    );
                    e.extra_metadata = Some(json!({ "asserted_base": { "k": base } }));
                    db.insert_entry(&e).unwrap();
                }
            })
        }),
        // Two rows of one field referring to one slug are one issue.
        "dangling_state_ref" => Two(|db| refer(db, "book:gone", None)),
        "dangling_data_ref" => {
            Two(|db| refer(db, "x", Some(json!({ "needs": "ref://issue:gone" }))))
        }
        "stats_cache_drift" => Two(|db| {
            let _now = datum_core::test_util::freeze_time("2026-06-15T12:00:00Z");
            for (t, state) in [
                ("2026-06-10T09:00:00Z", "coding"),
                ("2026-06-11T09:00:00Z", "meeting"),
                ("2026-06-12T09:00:00Z", "coding"),
            ] {
                datum_core::test_util::entry_builder("activity")
                    .verb(Verb::Switch)
                    .state(json!(state))
                    .time_start_utc(t.parse().unwrap())
                    .insert(db);
            }
            let args = crate::args::StatsArgs::default();
            crate::commands::stats::compute_all_fields(&args, db).unwrap();
            let sql = "UPDATE stats_cache SET seconds = seconds + 60 WHERE field = 'activity'
                       AND day IN ('2026-06-10', '2026-06-11')";
            db.conn().execute(sql, []).unwrap();
            ["2026-06-10".into(), "2026-06-11".into()]
        }),
        "sync_orphan_ops" => Two(|db| {
            two(|field| {
                db.insert_entry(&log(field, "x")).unwrap();
                db.conn()
                    .execute("DELETE FROM entries WHERE field = ?1", [field])
                    .unwrap();
            })
        }),
        "sync_stale_row" => Two(|db| {
            two(|field| {
                db.insert_entry(&log(field, "x")).unwrap();
                let sql = r#"UPDATE entries SET data = '{"cups":5}' WHERE field = ?1"#;
                db.conn().execute(sql, [field]).unwrap();
            })
        }),
        "sync_unfoldable" => Two(|db| {
            two(|field| {
                let e = log(field, "x");
                db.insert_entry(&e).unwrap();
                let sql = "UPDATE ops SET body = json_set(body, '$.effect.create.verb', 'bogus') WHERE hid = ?1";
                db.conn().execute(sql, [e.hid.as_str()]).unwrap();
            })
        }),
        "sync_chained_merge" => Two(|db| {
            two(|field| {
                let rows = [1, 2, 3].map(|h| {
                    let mut e = log(field, "x");
                    e.at = Some(DatumTime::from_utc_and_tz(hour(h), "UTC").unwrap());
                    db.insert_entry(&e).unwrap();
                    e
                });
                let sql = "UPDATE entries SET superseded_by = ?2 WHERE hid = ?1";
                for pair in rows.windows(2) {
                    let (below, above) = (pair[0].hid.as_str(), pair[1].hid.as_str());
                    db.conn().execute(sql, [below, above]).unwrap();
                }
            })
        }),
        "sync_no_op" => Two(|db| {
            let genesis = json!({"type": "genesis", "chain": "c1", "admins": [], "label": "a"});
            db.sync_chain_write(genesis, true).unwrap();
            two(|field| {
                let e = log(field, "x");
                db.insert_entry(&e).unwrap();
                db.conn()
                    .execute("DELETE FROM ops WHERE hid = ?1", [e.hid.as_str()])
                    .unwrap();
            })
        }),
        "sync_refused" => Two(|db| notices(db, "refused")),
        "sync_unwritten" => Two(|db| notices(db, "unwritten")),
        "sync_unlocked" => Two(|db| notices(db, "unlock")),
        "sync_wiped" => Two(|db| notices(db, "wipe")),
        "sync_two_places" => Two(|db| notices(db, "two_places")),
        "sync_new_member" => Two(|db| notices(db, "endpoint")),
        "sync_upgrade" | "sync_unsent" => Cannot(
            "each finding is an issue of its own, printed whole: a member's newer schema, \
             and this copy's changes no other member holds",
        ),
        "flagged_entry" => Two(|db| {
            two(|field| {
                let mut e = log(field, "x");
                e.extra_metadata = Some(json!({ "flag": true }));
                db.insert_entry(&e).unwrap();
            })
        }),
        "timezone_state_not_a_zone" => Two(|db| {
            two(|state| {
                db.insert_entry(&log("timezone", state)).unwrap();
            })
        }),
        "tz_offset_mismatch" => Two(|db| {
            let both = two(|field| zoned(db, field, 0, "America/Chicago"));
            db.conn()
                .execute("UPDATE entries SET at_offset = 0", [])
                .unwrap();
            both
        }),
        "unknown_timezone" => Two(|db| {
            let both = two(|field| zoned(db, field, 0, "Europe/Berlin"));
            let sql = "UPDATE entries SET at_tz = 'Mars/Olympus_Mons'";
            db.conn().execute(sql, []).unwrap();
            both
        }),
        "tz_off_neighbours" => Two(|db| {
            for (h, z) in "BBBTBBBBTBBB".chars().enumerate() {
                match (z, h) {
                    ('B', _) => zoned(db, "work", h, "Europe/Berlin"),
                    (_, 3) => zoned(db, "firstone", h, "Asia/Tokyo"),
                    _ => zoned(db, "secondone", h, "Asia/Tokyo"),
                }
            }
            ["firstone".into(), "secondone".into()]
        }),
        "tz_off_declared" => Two(|db| {
            let at = DatumTime::from_utc_and_tz(hour(0), "Europe/Berlin").unwrap();
            let mut declared = log("timezone", "Europe/Berlin");
            declared.at = Some(at);
            db.insert_entry(&declared).unwrap();
            let mut h = 0;
            two(|field| {
                h += 1;
                zoned(db, field, h, "Asia/Tokyo");
            })
        }),
        "spool_stuck" => {
            Cannot("one queued change is stuck, the first, which it names: the rest wait behind it")
        }
        "spool_waiting" => Cannot(
            "one finding, the queue waiting for the lock, counted: the next command lands it",
        ),
        "spool_set_aside" => Two(|db| {
            let both = [".spool.torn", ".spool.rejected"].map(String::from);
            for ext in &both {
                let mut file = db.path().unwrap().as_os_str().to_owned();
                file.push(ext);
                std::fs::write(file, "{}\n").unwrap();
            }
            both
        }),
        "install_completion_missing"
        | "install_update"
        | "install_update_check"
        | "install_daemon_missing"
        | "install_daemon_binary"
        | "install_daemon_stale"
        | "backup_daemon_missing"
        | "backup_daemon_failed" => Cannot(
            "what `datum install` set up, or a systemd unit, is no database's: each finding \
             is an issue of its own, printed whole",
        ),
        "db_index" => Two(|db| {
            two(|index| {
                db.insert_entry(&log(index, "x")).unwrap();
                let sql = format!("CREATE INDEX \"{index}\" ON entries (modify_time_ms)");
                db.conn().execute_batch(&sql).unwrap();
                super::db::unindexed(
                    db,
                    index,
                    "UPDATE entries SET modify_time = '2001-01-01T00:00:00Z' WHERE rowid = (SELECT max(rowid) FROM entries)",
                );
            })
        }),
        "db_malformed" => Cannot(
            "it is one issue naming each line SQLite's integrity_check says of the file but an \
             index's, a page spoiled on disk by datum-cli's \
             `check_db_names_a_malformed_page_outside_datums_tables`",
        ),
        _ => Plant::Unknown,
    }
}

thread_local! {
    /// The names [`two`] plants.
    static NAMES: std::cell::Cell<[&'static str; 2]> =
        const { std::cell::Cell::new(["firstone", "secondone"]) };
    /// What [`log`] adds to the state `x`, which no plant means anything by.
    static STATED: std::cell::Cell<&'static str> = const { std::cell::Cell::new("") };
}

/// `f` run with each of two names, which are returned.
fn two(mut f: impl FnMut(&str)) -> [String; 2] {
    NAMES.get().map(|name| {
        f(name);
        name.to_string()
    })
}

fn log(field: &str, state: &str) -> Entry {
    let at = Some(DatumTime::now());
    Entry::new_legacy(
        field,
        Verb::Switch,
        Some(match state {
            "x" => json!(format!("x{}", STATED.get())),
            _ => json!(state),
        }),
        None,
        at,
        None,
        "d1",
    )
}

/// The hour `h` of a day in 2024.
fn hour(h: usize) -> jiff::Timestamp {
    let day: jiff::Timestamp = "2024-01-15T00:00:00Z".parse().unwrap();
    day + jiff::SignedDuration::from_hours(h as i64)
}

/// A moment of `field` at the hour `h`, in `zone`.
fn zoned(db: &Db, field: &str, h: usize, zone: &str) {
    let at = DatumTime::from_utc_and_tz(hour(h), zone).unwrap();
    let e = Entry::new_legacy(field, Verb::Point, None, None, Some(at), None, "d1");
    db.insert_entry(&e).unwrap();
}

/// Two `media` entries an hour apart, of `state` and `data`, by their hids
/// as a check shows them.
fn refer(db: &Db, state: &str, data: Option<serde_json::Value>) -> [String; 2] {
    [1, 2].map(|h| {
        let mut e = log("media", state);
        e.at = Some(DatumTime::from_utc_and_tz(hour(h), "UTC").unwrap());
        e.data = data.clone();
        db.insert_entry(&e).unwrap();
        super::short(e.hid.as_str())
    })
}

/// A stored integrity warning of `kind` on `e`, its `local_entry` as given.
fn warn(db: &Db, id: &str, e: &Entry, local: &str, kind: &str) {
    let sql = "INSERT INTO integrity_warnings
        (id, hid, entry_slug, local_entry, detected_at, detected_by, kind)
        VALUES (?1, ?2, ?3, ?4, '2026-10-01T00:00:00Z', 'local_validator', ?5)";
    let row = [id, e.hid.as_str(), e.slug.as_str(), local, kind];
    db.conn().execute(sql, row).unwrap();
}

/// Two sync notices of `kind`, labeled by their names.
fn notices(db: &Db, kind: &str) -> [String; 2] {
    two(|label| {
        let sql = "INSERT INTO sync_notices (subject, kind, label, at, via)
            VALUES (?1, ?2, ?1, '2026-10-01T09:00:00Z', '/tmp/x')";
        db.conn().execute(sql, [label, kind]).unwrap();
    })
}

fn alias(db: &Db, name: &str, to: &str) {
    let alias = Alias {
        name: name.to_string(),
        expands_to: to.to_string(),
        description: None,
    };
    db.save_alias(&alias).unwrap();
}

/// The lines a named run prints under each issue of `category`: its own
/// line, the message's lines after it and the block.
fn listed(shown: &str, category: &str) -> String {
    let mut inside = false;
    let mut out = String::new();
    for line in shown.lines().filter(|l| !l.is_empty()) {
        if !line.starts_with(' ') {
            inside = line.contains(&format!("] {category} (x"));
        }
        if inside {
            out += line;
            out += "\n";
        }
    }
    out
}

#[test]
fn a_named_checker_lists_every_finding() {
    let wrong = each_category(false, |found, category, both| {
        let shown = &render_human(found);
        let under = listed(shown, category);
        let missing: Vec<&String> = both.iter().filter(|one| !under.contains(*one)).collect();
        (under.is_empty() || !missing.is_empty()).then(|| format!("lists no {missing:?}"))
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Stored text a finding prints is drawn by `visible`, in every category
/// (da-478t6): each name planted holds an ESC, which a terminal would obey,
/// and the text shows its escape and no ESC of its own. A plant whose
/// names do not reach what it prints shows neither, and is told apart by
/// the first test. A plant whose writes refuse such a name (a spec's field)
/// is passed over: a sync or an import brings one there.
#[test]
fn a_finding_draws_its_stored_text_and_obeys_none() {
    NAMES.set(["first\u{1b}[8mone", "second\u{1b}[8mone"]);
    STATED.set("\u{1b}[8m");
    let (mut planted, mut states) = (0, 0);
    let wrong = each_category(true, |found, category, both| {
        let shown = &render_human(found);
        let under = listed(shown, category);
        let drawn = both.iter().filter(|n| n.contains('\u{1b}'));
        let drawn: Vec<String> = drawn.map(|n| visible(n).into_owned()).collect();
        planted += drawn.iter().filter(|n| under.contains(n.as_str())).count();
        states += usize::from(under.contains("x\\u{1b}[8m"));
        let missing: Vec<&String> = drawn
            .iter()
            .filter(|n| !under.contains(n.as_str()))
            .collect();
        let summed = render_summary(&Report {
            named: false,
            ..found.clone()
        });
        match (
            (shown.to_owned() + &summed).contains('\u{1b}'),
            missing.is_empty(),
        ) {
            (true, _) => Some("prints an ESC".to_string()),
            (_, false) => Some(format!("does not draw {missing:?}")),
            _ => None,
        }
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(
        planted > 20,
        "only {planted} names planted reached a finding"
    );
    assert!(states > 10, "only {states} categories drew a state planted");
}

/// The categories whose plants this copy refuses names holding an ESC (a
/// saved spec's field, a kit's index or command). Each is planted under plain
/// names and renamed in place, as a sync or an import lands a row no write
/// here takes: so each is drawn-tested too, and a change to which refuse
/// fails until this list says it (ístina, on #2289).
const REFUSED: [&str; 3] = [
    "orphaned_extra_data_key",
    "kit_index_unbuilt",
    "kit_command_shadowed_by_field",
];

/// Every row of `db` naming a plain name names `escaped` instead, the text
/// columns holding its bytes and the JSON ones its JSON escape.
fn renamed_as_synced(db: &Db, plain: [&str; 2], escaped: [&str; 2]) {
    for (plain, escaped) in plain.iter().zip(escaped) {
        let json = escaped.replace('\u{1b}', "\\u001b");
        let sql = "UPDATE entries SET field = replace(field, ?1, ?2),
            slug = replace(slug, ?1, ?2), state = replace(state, ?1, ?3),
            data = replace(data, ?1, ?3)";
        db.conn()
            .execute(sql, [plain, &escaped, &json.as_str()])
            .unwrap();
    }
}

/// Each category planted, its checker named and run, and `judge` given its
/// report and the two planted: what is wrong, each with its own. With
/// `refused`, a plant that panics is one of [`REFUSED`], planted again by
/// [`renamed_as_synced`].
fn each_category(
    refused: bool,
    mut judge: impl FnMut(&Report, &str, &[String; 2]) -> Option<String>,
) -> Vec<String> {
    let _plain = crate::render::colors::ColorOverride::set(false);
    let mut wrong = Vec::new();
    for (checker, categories) in CATEGORIES {
        for category in *categories {
            let plant = match plant(category) {
                Plant::Two(plant) => plant,
                Plant::Cannot(why) => {
                    assert!(!why.is_empty(), "say why nobody can plant two `{category}`");
                    continue;
                }
                Plant::Unknown => {
                    wrong.push(format!(
                        "plant two `{category}` here, or say why nobody can"
                    ));
                    continue;
                }
            };
            let dir = tempfile::tempdir().unwrap();
            let open = |name: &str| Db::open(dir.path().join(name).to_str().unwrap()).unwrap();
            let db = open("every.db");
            let planted = match refused {
                true => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| plant(&db))),
                false => Ok(plant(&db)),
            };
            let listed = refused && REFUSED.contains(category);
            let (db, both) = match planted {
                Ok(_) if listed => {
                    wrong.push(format!("{category} takes the names: out of REFUSED"));
                    continue;
                }
                Ok(both) => (db, both),
                Err(_) if !listed => {
                    wrong.push(format!("{category} refuses the names: into REFUSED"));
                    continue;
                }
                Err(_) => {
                    let escaped = NAMES.replace(["firstone", "secondone"]);
                    let db = open("synced.db");
                    plant(&db);
                    renamed_as_synced(&db, NAMES.replace(escaped), escaped);
                    (db, escaped.map(String::from))
                }
            };
            let args = CheckArgs {
                checkers: vec![checker.to_string()],
                ..Default::default()
            };
            let (found, _) = report(&args, &db).unwrap();
            if let Some(says) = judge(&found, category, &both) {
                let shown = render_human(&found);
                wrong.push(format!(
                    "`check {checker}` {says} under {category}:\n{shown}"
                ));
            }
        }
    }
    wrong
}
