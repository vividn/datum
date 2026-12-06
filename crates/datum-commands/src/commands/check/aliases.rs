//! The `aliases` checker: what a line's first word reads otherwise than its
//! name says — states two fields list, aliases and words a command takes,
//! orphaned chains and cycles.

use anyhow::Result;
use datum_core::db::Db;
use datum_parse::alias::{shell_split, KNOWN_SUBCOMMANDS, MAX_ALIAS_HOPS};

use super::{lines, Domain, Issue, IssueExample, Severity};

#[derive(Debug, Default)]
pub(super) struct AliasReport {
    pub(super) issues: Vec<Issue>,
    /// User/kit aliases walked for orphans and cycles.
    pub(super) aliases: usize,
}

/// Walk every field spec and every user/kit alias to surface what the first
/// word, read by level (da-zhlz0), reads otherwise than its name says:
///
/// * `alias_state_collision` — two fields list the same state. Its word
///   changes the field whose spec was set up first, by the spec's own
///   create time, unless another's spec takes it (`setup <field>
///   --take-word <state>`, da-wsvvv); the other's state is reached as
///   `change <field> <state>`.
/// * `alias_orphan` — a user/kit alias's expansion chain ends in a name
///   that is no known subcommand, kit command or other resolvable alias.
///   Typical cause: a field the chain names was deleted.
/// * `alias_cycle` — expanding a user/kit alias revisits a name in the
///   chain. The `expand_argv` pre-pass would bail at
///   [`MAX_ALIAS_HOPS`], but the cycle would otherwise go undetected.
/// * `alias_shadowed_by_command` — a kit's alias, or a field's or a state's
///   word, whose name a command takes, which runs instead (da-kba2e); each
///   is listed with the full form that still reaches it. So is the person's
///   own with no shadow mark (da-zhlz0). Read against this build's
///   commands, so the word a newer build's command takes is listed as soon
///   as it runs (da-rt1zo).
/// * `alias_over_command` — the person's own alias with the shadow mark,
///   which runs in the command's place (vividn, 2026-12-03): set by `alias
///   set` once confirmed, or arrived by a sync or a restore.
/// * `kit_command_shadowed_by_field` — a kit command whose name is a
///   field's word, made after the install; typing it logs to the field
///   (da-9leah).
/// * `kit_command_shadowed_by_command` — a kit command whose name a newer
///   build's command takes, which runs instead; each is listed with the
///   form that still reaches it, where one does (da-iyw3t).
/// * `spec_states_stale` — an error: `spec_states`, which a state's word is
///   read by, lacks a row a fill writes or holds one it does not.
///
/// No spec stores an alias list any more (da-oklbf), so a writer's spec can
/// carry none for a reader to run: `spec_alias_not_derived` (da-sg215), which
/// listed one applied before the bounds refused it, went with the list.
///
/// `--fix` (`fix = true`) refills `spec_states`, and annotates
/// state-collision examples with the explicit first-set-up-wins
/// resolution, which is already deterministic. Orphans and cycles need
/// user judgment per the bead direction and are report-only.
pub(super) fn collect_alias_drift(db: &Db, fix: bool) -> Result<AliasReport> {
    let mut issues: Vec<Issue> = Vec::new();

    // 1. A state two fields list: its word changes the first set up, or the
    // one that takes it, and `--take-word` on another gives it that one.
    let collisions = db.state_word_collisions()?;
    if let Some((name, fields)) = collisions.first() {
        let said = |(name, fields): &(String, Vec<String>)| {
            let (first, rest) = (&fields[0], &fields[1..]);
            let rest = rest.iter().map(|f| format!("'{f}'")).collect::<Vec<_>>();
            match fix {
                true => format!(
                    "state '{name}' kept by '{first}' (first-set-up-wins, or \
                     `setup {first} --take-word {name}`); not {}",
                    rest.join(", ")
                ),
                false => format!(
                    "state '{name}' changes '{first}'; {} reached as `change <field> {name}`, \
                     and `datum setup <field> --take-word {name}` gives it the word",
                    rest.join(", ")
                ),
            }
        };
        issues.push(Issue {
            domain: Domain::Aliases,
            severity: Severity::Warning,
            category: "alias_state_collision",
            message: format!(
                "{n} state{s} more than one field lists (the first set up changes)",
                n = collisions.len(),
                s = if collisions.len() == 1 { "" } else { "s" },
            ),
            count: collisions.len(),
            example: Some(IssueExample {
                id: None,
                field: fields.get(1).cloned(),
                detail: Some(said(&(name.clone(), fields.clone()))),
            }),
            entries: Vec::new(),
            rendered_block: lines(collisions.iter().map(said)),
        });
    }

    // 1b. Spec-v2 migration (docs/trailing-and-slots.md): a literal `--`
    // in a stored alias body used to mean promote-to-all; it now means
    // unix end-of-flags. Flag any body still carrying one so the user
    // can decide whether it wants a `,,` rewrite.
    {
        let legacy: Vec<datum_core::field_spec::Alias> = db
            .list_user_aliases()?
            .into_iter()
            .filter(|a| {
                datum_parse::alias::shell_split(&a.expands_to)
                    .iter()
                    .any(|t| t == "--")
            })
            .collect();
        if !legacy.is_empty() {
            let first = &legacy[0];
            let said = |a: &datum_core::field_spec::Alias| {
                format!("alias '{}' → datum {}", a.name, a.expands_to)
            };
            issues.push(Issue {
                domain: Domain::Aliases,
                severity: Severity::Warning,
                category: "alias_legacy_double_dash",
                message: format!(
                    "{n} alias bod{ies} contain{s} `--`, which is now unix \
                     end-of-flags (spec v2); rewrite with `,,` if shared \
                     trailing was intended",
                    n = legacy.len(),
                    ies = if legacy.len() == 1 { "y" } else { "ies" },
                    s = if legacy.len() == 1 { "s" } else { "" },
                ),
                count: legacy.len(),
                example: Some(IssueExample {
                    id: None,
                    field: None,
                    detail: Some(said(first)),
                }),
                entries: Vec::new(),
                rendered_block: lines(legacy.iter().map(said)),
            });
        }
    }

    // 1c. `spec_states`, the states a command's first word is read by,
    // against the specs: a migration that rebuilt `entries` and did not
    // fill it again leaves a state's word that resolves to nothing.
    let drift = db.spec_states_drift()?;
    if !drift.is_empty() {
        let row = |what: &str, (name, spec): &(String, i64)| {
            format!("'{name}' of spec row {spec} {what}")
        };
        let found: Vec<String> = (drift.missing.iter().map(|r| row("missing", r)))
            .chain(drift.stale.iter().map(|r| row("stale", r)))
            .collect();
        if fix {
            db.refill_spec_states()?;
        }
        issues.push(Issue {
            domain: Domain::Aliases,
            severity: Severity::Error,
            category: "spec_states_stale",
            message: format!(
                "spec_states disagrees with the specs in {n} place{s}{fixed}",
                n = found.len(),
                s = if found.len() == 1 { "" } else { "s" },
                fixed = if fix {
                    " (refilled)"
                } else {
                    " (--fix refills it)"
                },
            ),
            count: found.len(),
            example: Some(IssueExample {
                id: None,
                field: None,
                detail: Some(found[0].clone()),
            }),
            entries: Vec::new(),
            rendered_block: lines(found.iter().cloned()),
        });
    }

    let user_aliases = db.list_user_aliases()?;

    // 1d. A name `alias set` and `kit install` now refuse, stored before
    // they did (da-uqv4r): nothing can type it as a first word.
    let unplain: Vec<&str> = user_aliases
        .iter()
        .map(|a| a.name.as_str())
        .filter(|n| !datum_parse::alias::is_plain_alias_name(n))
        .collect();
    if let Some(first) = unplain.first() {
        issues.push(Issue {
            domain: Domain::Aliases,
            severity: Severity::Warning,
            category: "alias_name_not_plain",
            message: format!(
                "{n} alias name{s} not a plain word; `datum alias remove` {it} \
                 and set {it} again under one",
                n = unplain.len(),
                s = if unplain.len() == 1 { " is" } else { "s are" },
                it = if unplain.len() == 1 { "it" } else { "them" },
            ),
            count: unplain.len(),
            example: Some(IssueExample {
                id: None,
                field: Some(first.to_string()),
                detail: Some(
                    unplain
                        .iter()
                        .map(|n| format!("'{n}'"))
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
            }),
            entries: Vec::new(),
            rendered_block: lines(unplain.iter().map(|n| format!("'{n}'"))),
        });
    }

    // 1e. An alias or a word a command took the name of (da-kba2e): the
    // command runs instead, so a kit's alias, or a state's, a field's own
    // word, never fires by its name.
    let shadowed: Vec<datum_core::field_spec::Alias> = {
        // The person's own alias with its shadow mark runs before the
        // command (da-zhlz0), so it is listed below as over the command;
        // a kit's or an unmarked one is shadowed. A user or kit row takes
        // a field's or a state's word of its name, as the first word reads
        // them, so that word is lost to the row, not to the command.
        let over: Vec<String> = (db.aliases_over_commands()?.into_iter())
            .map(|(a, _)| a.name)
            .collect();
        let mut named: std::collections::BTreeMap<String, datum_core::field_spec::Alias> =
            (user_aliases.iter())
                .filter(|a| !over.contains(&a.name))
                .filter(|a| KNOWN_SUBCOMMANDS.contains(&a.name.as_str()))
                .map(|a| (a.name.clone(), a.clone()))
                .collect();
        for name in KNOWN_SUBCOMMANDS {
            if user_aliases.iter().any(|a| a.name == *name) {
                continue;
            }
            if let Some(word) = db.field_word(name)? {
                named.insert(name.to_string(), word);
            }
        }
        named.into_values().collect()
    };
    if let Some(first) = shadowed.first() {
        let line = |a: &datum_core::field_spec::Alias| {
            format!(
                "'{name}' → datum {to}: `datum {name}` runs the command; type `datum {to}`",
                name = a.name,
                to = a.expands_to,
            )
        };
        issues.push(Issue {
            domain: Domain::Aliases,
            severity: Severity::Warning,
            category: "alias_shadowed_by_command",
            message: format!(
                "{n} alias{es} or word{s} named like a command, which runs instead \
                 (a newer datum may add the command)",
                n = shadowed.len(),
                es = if shadowed.len() == 1 { "" } else { "es" },
                s = if shadowed.len() == 1 { "" } else { "s" },
            ),
            count: shadowed.len(),
            example: Some(IssueExample {
                id: None,
                field: Some(first.name.clone()),
                detail: Some(line(first)),
            }),
            entries: Vec::new(),
            rendered_block: lines(shadowed.iter().map(line)),
        });
    }

    // 1e'. The aliases that run in a command's place: the person's own,
    // marked so by `alias set` once confirmed, or by whoever wrote the
    // entry another copy synced or a backup restored (vividn, 2026-12-03),
    // so a mark that came from elsewhere is seen.
    // Each says what it runs and who its writer says wrote it: a member's
    // alias may have put it there. The `author` is the writing copy's claim,
    // which nothing verifies (sync.rs `claimed`), so it is shown as one.
    let over = db.aliases_over_commands()?;
    if let Some((first, _)) = over.first() {
        let line = |(a, author): &(datum_core::field_spec::Alias, Option<String>)| {
            let by = (author.as_deref())
                .map(|w| format!(" (its writer says {w})"))
                .unwrap_or_default();
            format!(
                "'{name}' → datum {to}: `datum {name}` runs the alias{by}; \
                 `datum '\\{name}'` runs the command",
                name = a.name,
                to = a.expands_to,
            )
        };
        issues.push(Issue {
            domain: Domain::Aliases,
            severity: Severity::Warning,
            category: "alias_over_command",
            message: format!(
                "{n} alias{es} run in the place of a command of {its} name",
                n = over.len(),
                es = if over.len() == 1 { "" } else { "es" },
                its = if over.len() == 1 { "its" } else { "their" },
            ),
            count: over.len(),
            example: Some(IssueExample {
                id: None,
                field: Some(first.name.clone()),
                detail: Some(line(&over[0])),
            }),
            entries: Vec::new(),
            rendered_block: over.iter().map(|o| line(o) + "\n").collect(),
        });
    }

    // 1f. A kit command a field took the name of, made after the install
    // refused one (da-9leah): the field's word is expanded first, so typing
    // the command logs to the field. A user or kit alias row of the name
    // takes the word before the field does, as lookup reads it.
    let mut dead: Vec<(String, String)> = Vec::new();
    for c in db.list_kit_commands()? {
        // A command takes the word before a field's does: listed below.
        if user_aliases.iter().any(|a| a.name == c.name)
            || KNOWN_SUBCOMMANDS.contains(&c.name.as_str())
        {
            continue;
        }
        if let Some(a) = db.field_word(&c.name)? {
            dead.push((c.name, a.expands_to));
        }
    }
    if let Some((first, _)) = dead.first() {
        let line = |(name, to): &(String, String)| {
            format!("'{name}': `datum {name}` runs `datum {to}`, not the kit command")
        };
        issues.push(Issue {
            domain: Domain::Aliases,
            severity: Severity::Warning,
            category: "kit_command_shadowed_by_field",
            message: format!(
                "{n} kit command{s} named like a field's word, which logs to the field instead",
                n = dead.len(),
                s = if dead.len() == 1 { "" } else { "s" },
            ),
            count: dead.len(),
            example: Some(IssueExample {
                id: None,
                field: Some(first.clone()),
                detail: Some(line(&dead[0])),
            }),
            entries: Vec::new(),
            rendered_block: lines(dead.iter().map(line)),
        });
    }

    // 1g. A kit command a newer build's command took the name of (da-iyw3t):
    // `kit install` refuses a built-in's name, so only an upgrade makes one.
    // The command is read before a kit command's expansion, and a view or a
    // script runs only for a word no command takes, so the built-in runs;
    // the person's own alias over the command, listed above, runs before both.
    let mut taken: Vec<(String, String)> = Vec::new();
    for c in db.list_kit_commands()? {
        if !KNOWN_SUBCOMMANDS.contains(&c.name.as_str())
            || (db.stored_alias(&c.name)?).is_some_and(|s| s.above_commands())
        {
            continue;
        }
        let reach = match (&c.expands_to, &c.view_name) {
            (Some(to), _) => format!("type `datum {to}`"),
            (None, Some(view)) if c.args.is_empty() && c.switches.is_empty() => {
                format!(
                    "`datum view {view}` runs its view, without the command's columns and colors"
                )
            }
            _ => format!(
                "no other form runs it: rename it in kit '{}' and install that again",
                c.kit_id.as_deref().unwrap_or("?"),
            ),
        };
        taken.push((c.name, reach));
    }
    if let Some((first, _)) = taken.first() {
        let line = |(name, reach): &(String, String)| {
            format!(
                "'{name}': `datum {name}` runs the built-in command, not the kit command; {reach}"
            )
        };
        issues.push(Issue {
            domain: Domain::Aliases,
            severity: Severity::Warning,
            category: "kit_command_shadowed_by_command",
            message: format!(
                "{n} kit command{s} named like a built-in command, which runs instead \
                 (a newer datum added the command)",
                n = taken.len(),
                s = if taken.len() == 1 { "" } else { "s" },
            ),
            count: taken.len(),
            example: Some(IssueExample {
                id: None,
                field: Some(first.clone()),
                detail: Some(line(&taken[0])),
            }),
            entries: Vec::new(),
            rendered_block: lines(taken.iter().map(line)),
        });
    }

    // 2 + 3. Orphans and cycles in user/kit alias chains. A field's and a
    // state's words never need this walk: each begins with a command.
    let (mut orphans, mut cycles): (Vec<IssueExample>, Vec<IssueExample>) = Default::default();

    for alias in &user_aliases {
        match analyze_chain(db, &alias.name)? {
            ChainOutcome::Resolved => {}
            ChainOutcome::Orphan { broken_at, chain } => orphans.push(IssueExample {
                id: None,
                field: Some(alias.name.clone()),
                detail: Some(format!(
                    "{path} → '{broken_at}' (no known alias, subcommand or kit command)",
                    path = chain.join(" → "),
                )),
            }),
            ChainOutcome::Cycle(path) => cycles.push(IssueExample {
                id: None,
                field: Some(alias.name.clone()),
                detail: Some(format!("cycle: {}", path.join(" → "))),
            }),
        }
    }

    // Each alias's line is its detail, which names it first.
    let said = |found: &[IssueExample]| lines(found.iter().filter_map(|x| x.detail.clone()));
    let (orphan_count, cycle_count) = (orphans.len(), cycles.len());
    if orphan_count > 0 {
        issues.push(Issue {
            domain: Domain::Aliases,
            severity: Severity::Warning,
            category: "alias_orphan",
            message: format!(
                "{n} user/kit alias{s} reference an unknown name (likely a deleted spec)",
                n = orphan_count,
                s = if orphan_count == 1 { "" } else { "es" },
            ),
            count: orphan_count,
            example: orphans.first().cloned(),
            entries: Vec::new(),
            rendered_block: said(&orphans),
        });
    }
    if cycle_count > 0 {
        issues.push(Issue {
            domain: Domain::Aliases,
            severity: Severity::Warning,
            category: "alias_cycle",
            message: format!(
                "{n} user/kit alias chain{s} form a cycle",
                n = cycle_count,
                s = if cycle_count == 1 { "" } else { "s" },
            ),
            count: cycle_count,
            example: cycles.first().cloned(),
            entries: Vec::new(),
            rendered_block: said(&cycles),
        });
    }

    Ok(AliasReport {
        issues,
        aliases: user_aliases.len(),
    })
}

/// Outcome of walking a single alias's expansion chain.
#[derive(Debug, Clone)]
enum ChainOutcome {
    /// Chain reaches a known subcommand, a kit command's view or a positional
    /// placeholder.
    Resolved,
    /// Chain terminates at an unresolvable name partway through.
    Orphan {
        broken_at: String,
        chain: Vec<String>,
    },
    /// Chain re-visits a name. `path` is the visited list with the
    /// repeated name appended at the end.
    Cycle(Vec<String>),
}

/// Walk an alias's chain by repeatedly looking up the head of each
/// expansion. Stops on a known subcommand, a kit command's view, a positional
/// placeholder, an unresolved name, a revisited name, or after
/// [`MAX_ALIAS_HOPS`] hops
/// (which we treat as a cycle — a chain that long is unreachable in
/// practice).
fn analyze_chain(db: &Db, start: &str) -> Result<ChainOutcome> {
    let mut visited: Vec<String> = vec![start.to_string()];
    let mut current = start.to_string();
    for _ in 0..MAX_ALIAS_HOPS {
        // An alias of the name takes the word first, then a kit command's
        // expansion, as the resolver reads them; a kit command with none
        // runs its view.
        let expands_to = if let Some(alias) = db.lookup_alias(&current)? {
            alias.expands_to
        } else if let Some(command) = db.get_kit_command(&current)? {
            let Some(expands_to) = command.expands_to else {
                return Ok(ChainOutcome::Resolved);
            };
            expands_to
        } else {
            // The starting alias is guaranteed resolvable by its caller (we
            // just enumerated it), so a None here means we hit an unresolved
            // hop mid-walk.
            return Ok(ChainOutcome::Orphan {
                broken_at: current,
                chain: visited,
            });
        };
        let tokens = shell_split(&expands_to);
        let Some(head) = tokens.first() else {
            return Ok(ChainOutcome::Resolved);
        };
        // An alias's own name in its body, or a `\word`, reads past the
        // aliases to the command or the field (da-zhlz0).
        let escaped = datum_parse::alias::unescaped(head);
        if escaped.is_some() || *head == current {
            let word = escaped.unwrap_or(head);
            if KNOWN_SUBCOMMANDS.contains(&word) || db.field_word(word)?.is_some() {
                return Ok(ChainOutcome::Resolved);
            }
            visited.push(head.clone());
            return Ok(ChainOutcome::Orphan {
                broken_at: word.to_string(),
                chain: visited,
            });
        }
        // Only an alias read above the commands takes a command's name.
        let above = db.stored_alias(head)?.is_some_and(|s| s.above_commands());
        if KNOWN_SUBCOMMANDS.contains(&head.as_str()) && !above {
            return Ok(ChainOutcome::Resolved);
        }
        if head.starts_with('$') {
            // Positional placeholder; substitution happens at expansion
            // time, the chain is well-formed.
            return Ok(ChainOutcome::Resolved);
        }
        if visited.iter().any(|v| v == head) {
            visited.push(head.clone());
            return Ok(ChainOutcome::Cycle(visited));
        }
        visited.push(head.clone());
        current = head.clone();
    }
    // Hit the hop budget without resolving — treat as cycle.
    Ok(ChainOutcome::Cycle(visited))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use datum_core::action::Action;
    use datum_core::field_spec::{Alias, FieldSpec};
    use serde_json::json;

    /// A state's word, a kit's alias, and the person's own with no shadow mark,
    /// named like a command, are each listed with the full form that still
    /// reaches it (da-kba2e). The person's own with the mark runs before the
    /// command, and is listed as over it instead (da-zhlz0).
    #[test]
    fn alias_named_after_a_command_is_listed() {
        let db = Db::open_in_memory().unwrap();
        let mut payment = FieldSpec::new("payment", Action::Switch);
        payment.allowed_states = Some(vec!["cash".into(), "check".into()]);
        db.save_field_spec(&payment).unwrap();
        let kit = datum_core::kit::AliasEntry {
            name: "stats".to_string(),
            expands_to: "occur coffee".to_string(),
            description: None,
        };
        db.install_kit_aliases("k", &[kit], false).unwrap();
        let own = |name: &str, to: &str| Alias {
            name: name.to_string(),
            expands_to: to.to_string(),
            description: None,
        };
        db.save_alias(&own("tail", "tail -n 3")).unwrap();
        db.save_shadowing_alias(&own("head", "head -n 3")).unwrap();

        let report = collect_alias_drift(&db, false).unwrap();
        let found = |category: &str| {
            report
                .issues
                .iter()
                .find(|i| i.category == category)
                .unwrap_or_else(|| panic!("{category} must be reported"))
        };
        let issue = found("alias_shadowed_by_command");
        assert_eq!(issue.severity, Severity::Warning);
        assert_eq!(issue.count, 3);
        assert_eq!(
            issue.rendered_block,
            "'check' → datum change payment check: `datum check` runs the command; \
             type `datum change payment check`\n\
             'stats' → datum occur coffee: `datum stats` runs the command; \
             type `datum occur coffee`\n\
             'tail' → datum tail -n 3: `datum tail` runs the command; \
             type `datum tail -n 3`\n"
        );
        let over = found("alias_over_command");
        assert_eq!(over.count, 1);
        // The author is the writer's claim, which may be anyone's: the line
        // says it is one.
        let forge = "UPDATE entries SET author = 'vividn@laptop' WHERE slug = 'alias:head'";
        db.conn().execute(forge, []).unwrap();
        let issues = collect_alias_drift(&db, false).unwrap().issues;
        let over = issues.iter().find(|i| i.category == "alias_over_command");
        assert_eq!(
            over.unwrap().rendered_block,
            "'head' → datum head -n 3: `datum head` runs the alias \
             (its writer says vividn@laptop); `datum '\\head'` runs the command\n"
        );
    }

    /// An alias's own name inside it reads past the alias (da-zhlz0), so
    /// `a → a` is no cycle: it resolves where `a` is a field, and is an
    /// orphan where it is none.
    #[test]
    fn alias_self_reference_reaches_the_field() {
        let db = Db::open_in_memory().unwrap();
        db.save_alias(&Alias {
            name: "a".to_string(),
            expands_to: "a , tail".to_string(),
            description: None,
        })
        .unwrap();
        let categories = |db: &Db| -> Vec<&'static str> {
            let report = collect_alias_drift(db, false).unwrap();
            report.issues.iter().map(|i| i.category).collect()
        };
        assert_eq!(categories(&db), ["alias_orphan"]);
        db.save_field_spec(&FieldSpec::new("a", Action::Occur))
            .unwrap();
        assert_eq!(categories(&db), Vec::<&str>::new());
        // Only the alias's own name: `b` → `c` → `b` is a cycle though `b`
        // is a field too, as the expansion refuses it.
        db.save_field_spec(&FieldSpec::new("b", Action::Occur))
            .unwrap();
        for (name, to) in [("b", "c"), ("c", "b")] {
            db.save_alias(&Alias {
                name: name.to_string(),
                expands_to: to.to_string(),
                description: None,
            })
            .unwrap();
        }
        assert_eq!(categories(&db), ["alias_cycle"]);
    }

    /// A field made after a kit command of its name lists the command,
    /// which its word now hides (da-9leah).
    #[test]
    fn kit_command_named_like_a_later_field_is_listed() {
        let db = Db::open_in_memory().unwrap();
        let vocab: datum_core::kit::CommandEntry =
            toml::from_str("name = \"vocab\"\nexpands_to = \"tail word\"").unwrap();
        db.install_kit_commands("k", &[vocab], false).unwrap();
        let found = |db: &Db| {
            collect_alias_drift(db, false)
                .unwrap()
                .issues
                .into_iter()
                .find(|i| i.category == "kit_command_shadowed_by_field")
        };
        assert!(found(&db).is_none());

        db.save_field_spec(&FieldSpec::new("vocab", Action::Occur))
            .unwrap();
        let issue = found(&db).expect("the hidden command must be reported");
        assert_eq!(issue.count, 1);
        assert_eq!(
            issue.rendered_block,
            "'vocab': `datum vocab` runs `datum moment vocab`, not the kit command\n"
        );

        // A user's alias of the name takes the word before the field does.
        db.save_alias(&Alias {
            name: "vocab".to_string(),
            expands_to: "tail word".to_string(),
            description: None,
        })
        .unwrap();
        assert!(found(&db).is_none());
    }

    /// A kit command a newer build's command took the name of is listed,
    /// with the form that still reaches it where one does (da-iyw3t).
    #[test]
    fn kit_command_named_like_a_newer_command_is_listed() {
        let db = Db::open_in_memory().unwrap();
        older_kit_command(&db, "stats", json!({ "expands_to": "tail word" }));
        older_kit_command(&db, "fields", json!({ "view": "v" }));
        older_kit_command(&db, "grep", json!({ "view": "v", "args": ["n"] }));
        older_kit_command(&db, "count", json!({ "script": "tail" }));
        // A field of the name: the command still takes the word first.
        db.save_field_spec(&FieldSpec::new("stats", Action::Occur))
            .unwrap();
        let found = |db: &Db, category: &str| {
            collect_alias_drift(db, false)
                .unwrap()
                .issues
                .into_iter()
                .find(|i| i.category == category)
        };
        assert!(found(&db, "kit_command_shadowed_by_field").is_none());
        let issue = found(&db, "kit_command_shadowed_by_command").expect("must be reported");
        assert_eq!(issue.count, 4);
        let runs = "runs the built-in command, not the kit command";
        assert_eq!(
            issue.rendered_block,
            format!(
                "'count': `datum count` {runs}; no other form runs it: \
                 rename it in kit 'k' and install that again\n\
                 'fields': `datum fields` {runs}; `datum view v` runs its view, \
                 without the command's columns and colors\n\
                 'grep': `datum grep` {runs}; no other form runs it: \
                 rename it in kit 'k' and install that again\n\
                 'stats': `datum stats` {runs}; type `datum tail word`\n"
            )
        );

        // The person's own alias over the command runs before both.
        for name in ["count", "fields", "grep", "stats"] {
            db.save_shadowing_alias(&Alias {
                name: name.to_string(),
                expands_to: "tail".to_string(),
                description: None,
            })
            .unwrap();
        }
        assert!(found(&db, "kit_command_shadowed_by_command").is_none());
    }

    /// `name`, a kit command of kit `k` with `body`'s keys, as a build before
    /// the command of its name installed it: `kit install` now refuses the name.
    pub(in crate::commands::check) fn older_kit_command(
        db: &Db,
        name: &str,
        body: serde_json::Value,
    ) {
        let mut entry = body;
        entry["name"] = format!("older_{name}").into();
        let entry = serde_json::from_value(entry).unwrap();
        db.install_kit_commands("k", &[entry], false).unwrap();
        let sql = "UPDATE entries SET slug = 'command:' || ?1, \
                   data = json_set(data, '$.name', ?1) WHERE slug = 'command:older_' || ?1";
        db.conn().execute(sql, [name]).unwrap();
    }

    /// An alias reaching a kit command, directly or through another alias,
    /// is no orphan, and one reaching nothing still is, through a kit
    /// command's expansion too (da-sunqa).
    #[test]
    fn alias_to_a_kit_command_is_no_orphan() {
        let db = Db::open_in_memory().unwrap();
        let command = |name: &str, expands_to: &str| -> datum_core::kit::CommandEntry {
            toml::from_str(&format!("name = \"{name}\"\nexpands_to = \"{expands_to}\"")).unwrap()
        };
        db.install_kit_commands(
            "k",
            &[
                command("ll", "tail"),
                command("broken", "nothing"),
                toml::from_str("name = \"seen\"\nview = \"v\"").unwrap(),
            ],
            false,
        )
        .unwrap();
        for (name, expands_to) in [
            ("лл", "ll"),
            ("l2", "лл --flag"),
            ("gone", "nothing"),
            ("via", "broken"),
            ("view", "seen"),
        ] {
            db.save_alias(&Alias {
                name: name.to_string(),
                expands_to: expands_to.to_string(),
                description: None,
            })
            .unwrap();
        }

        let report = collect_alias_drift(&db, false).unwrap();
        let issue = report
            .issues
            .iter()
            .find(|i| i.category == "alias_orphan")
            .expect("the alias to nothing must be reported");
        assert_eq!(issue.count, 2);
        let orphans: Vec<_> = db
            .list_user_aliases()
            .unwrap()
            .into_iter()
            .filter(|a| {
                matches!(
                    analyze_chain(&db, &a.name).unwrap(),
                    ChainOutcome::Orphan { .. }
                )
            })
            .map(|a| a.name)
            .collect();
        assert_eq!(orphans, ["gone", "via"]);
    }
}
