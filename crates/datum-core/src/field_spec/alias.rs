//! Aliases — the person's own and a kit's ([`Alias`]) — and the in-memory
//! [`SpecRegistry`] that pairs them with [`FieldSpec`]s.
//!
//! An [`Alias`] is a pre-filled argument set that resolves to a full datum
//! command — `vbp` → `note word srcLang=pt pos=verb`. A field's own word
//! and its states' words are none: the first word reads them live from the
//! spec, and no spec stores them (da-oklbf).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::FieldSpec;

/// A user-defined alias. Example: `vbp` → `note word srcLang=pt pos=verb`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alias {
    pub name: String,
    /// The expansion, without the leading "datum ".
    /// E.g. "note word srcLang=pt pos=verb"
    pub expands_to: String,
    pub description: Option<String>,
}

impl Alias {
    /// Expand this alias with the given trailing args.
    /// Returns a Vec<String> as if they were argv (without "datum").
    pub fn expand(&self, trailing: &[String]) -> Vec<String> {
        let mut parts: Vec<String> = self
            .expands_to
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();
        parts.extend_from_slice(trailing);
        parts
    }
}

/// The fields an expansion relates to, and why there may be others where the
/// line alone can't say (da_xd6shjmp).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Related {
    pub fields: Vec<String>,
    pub unresolved: Option<String>,
}

// ─── `datum alias <sub>`, decided without a database ─────────────────────

/// What one `datum alias` invocation does: the row to write (if any) and
/// the text to print.
///
/// Kept apart from the writing: the CLI loads the rows from SQLite and
/// performs the effect against the same connection (da-5kbj).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AliasEffect {
    /// Print `text`. Nothing is stored.
    Say(String),
    /// Store `alias` (an upsert on its name), then print `text`. A
    /// `warning` says the name is a command's: the alias is saved with the
    /// shadow mark once the person confirms it, and not at all otherwise.
    Save {
        alias: Alias,
        text: String,
        warning: Option<String>,
    },
    /// Delete the row named `name`, then print `text`.
    Delete { name: String, text: String },
    /// Refuse, with the message the CLI would have failed with.
    Refuse(String),
    /// Print nothing, store nothing — `alias list --show none` (da-qt6z).
    Nothing,
}

/// The guards every user-alias write goes through, and the alias it
/// produces: an empty name is refused, and so is one that is not a plain
/// word (da-uqv4r), and a name a built-in command has comes with what to
/// confirm: the alias would run in the command's place, `\name` still
/// reaching the command (da-zhlz0; vividn, 2026-12-03).
pub fn user_alias_to_save(
    name: &str,
    expands_to: String,
) -> std::result::Result<(Alias, Option<String>), String> {
    if name.is_empty() {
        return Err("alias name must be non-empty".to_string());
    }
    datum_parse::alias::check_alias_name(name)?;
    if name == crate::timezone_field::TIMEZONE_FIELD {
        return Err(format!(
            "'{name}' is reserved: it logs the field of that name"
        ));
    }
    let alias = Alias {
        name: name.to_string(),
        expands_to,
        description: None,
    };
    let warning = datum_parse::alias::KNOWN_SUBCOMMANDS
        .contains(&name)
        .then(|| format!(
            "alias '{name}' takes the place of the built-in command; `datum '\\{name}'` runs the command"
        ));
    Ok((alias, warning))
}

/// The warning for a kit's alias a built-in subcommand shadows, which
/// `kit install` prints (da-ny2p7): a kit's alias is below the commands
/// (da-zhlz0).
pub fn shadow_warning(name: &str) -> Option<String> {
    datum_parse::alias::KNOWN_SUBCOMMANDS
        .contains(&name)
        .then(|| format!(
            "warning: alias '{name}' shadows a built-in subcommand and will not fire when a command is expected"
        ))
}

/// Decide `sub` against the alias rows (`user`, in name order, a kit's
/// among them). `words` are the fields' and states' words, read live
/// (da-oklbf), each by its field: for `list` every one a line's first word
/// reaches, for `show` and `remove` `sub`'s name's, which `show` says and
/// `remove` names when no alias has the name. `spell` writes out the keys and remainder of the fields an
/// expansion logs to, for `show`, as `--help` says them (da-11xdd); `list`
/// keeps the stored words. `related` says the fields an expansion relates
/// to, for `list`'s JSON and its `--field`.
pub fn alias_effect(
    sub: &datum_parse::cli::AliasCommand,
    user: &[Alias],
    kits: &HashMap<String, String>,
    words: &[(String, Alias)],
    spell: &dyn Fn(&str) -> String,
    related: &dyn Fn(&str) -> Related,
) -> AliasEffect {
    let word = words.first().map(|(_, a)| a);
    use datum_parse::cli::AliasCommand;
    use datum_parse::input::Show;

    /// `NAME → datum EXPANSION`, then the kit it came from and, on a line
    /// of its own, its description (da-wxan9).
    fn line(a: &Alias, kit: Option<&String>, description: Option<&str>, indent: &str) -> String {
        let mut s = format!("{indent}{} → datum {}", a.name, a.expands_to);
        if let Some(kit) = kit {
            s.push_str(&format!("  (kit {kit})"));
        }
        if let Some(d) = description {
            s.push_str(&format!("\n{indent}    {d}"));
        }
        s
    }

    match sub {
        AliasCommand::Show { name } => AliasEffect::Say(
            match user.iter().find(|a| &a.name == name).or(word) {
                Some(a) => {
                    let spelled = Alias {
                        expands_to: spell(&a.expands_to),
                        ..a.clone()
                    };
                    line(&spelled, kits.get(name), a.description.as_deref(), "")
                }
                None => format!("No alias '{name}'"),
            },
        ),
        // One object per alias with its `fields`, `unresolved` where there may
        // be others, and its `kit` and `description` when it has them, then
        // each word, `derived`.
        AliasCommand::List { show: Show::Json, .. } => AliasEffect::Say(
            serde_json::Value::Array(
                (user.iter())
                    .map(|a| {
                        let related = related(&a.expands_to);
                        let mut o = serde_json::json!({ "name": a.name, "expansion": a.expands_to, "source": "user", "fields": related.fields });
                        if let Some(why) = related.unresolved {
                            o["unresolved"] = why.into();
                        }
                        if let Some(kit) = kits.get(&a.name) {
                            o["kit"] = kit.as_str().into();
                        }
                        if let Some(d) = &a.description {
                            o["description"] = d.as_str().into();
                        }
                        o
                    })
                    .chain(words.iter().map(|(field, a)| {
                        serde_json::json!({ "name": a.name, "expansion": a.expands_to, "source": "derived", "fields": [field] })
                    }))
                    .collect(),
            )
            .to_string(),
        ),
        // `--show none` asks for silence, and an empty `Say` is it.
        AliasCommand::List { show: Show::None, .. } => AliasEffect::Nothing,
        AliasCommand::List { field, .. } => {
            if user.is_empty() && words.is_empty() {
                return AliasEffect::Say(match field {
                    Some(f) => format!("No alias relates to '{f}'."),
                    None => "No aliases defined.".to_string(),
                });
            }
            let aliases = user.iter().map(|a| {
                let mut s = line(a, kits.get(&a.name), a.description.as_deref(), "  ");
                // Listed for what it may relate to: said, never dropped.
                let why = field.as_ref().and_then(|f| {
                    let r = related(&a.expands_to);
                    r.unresolved.filter(|_| !r.fields.contains(f))
                });
                if let Some(why) = why {
                    s.push_str(&format!("\n      field unknown: {why}"));
                }
                s
            });
            let words = words.iter().map(|(_, a)| line(a, None, None, "  "));
            AliasEffect::Say(aliases.chain(words).collect::<Vec<_>>().join("\n"))
        }
        // `alias set` IS the explicit edit, so it overwrites silently —
        // unlike the inline `--alias` flag, which wants `--alias-overwrite`.
        AliasCommand::Set {
            name, expansion, ..
        } => {
            match user_alias_to_save(name, expansion.clone()) {
                Ok((alias, warning)) => AliasEffect::Save {
                    alias,
                    text: format!("✓ Alias '{name}' saved."),
                    warning,
                },
                Err(message) => AliasEffect::Refuse(message),
            }
        }
        AliasCommand::Remove { name } => {
            if user.iter().any(|a| &a.name == name) {
                return AliasEffect::Delete {
                    name: name.clone(),
                    text: format!("✓ Alias '{name}' removed"),
                };
            }
            // A field's or a state's word is the spec's, with no row to
            // remove: say where the name comes from.
            if let Some(word) = word {
                let what = word.description.as_deref().unwrap_or("a field's word");
                return AliasEffect::Refuse(format!(
                    "'{name}' is no alias but {what}; set up the field to change it"
                ));
            }
            AliasEffect::Refuse(format!("no user alias '{name}'"))
        }
        // The shell's side: no rows to decide on (`commands/alias.rs`).
        AliasCommand::Install { .. } | AliasCommand::Uninstall { .. } => AliasEffect::Nothing,
    }
}

/// In-memory registry of field specs and aliases.
/// In production this is backed by the database; this struct is used for
/// in-process resolution.
#[derive(Debug, Default)]
pub struct SpecRegistry {
    pub fields: HashMap<String, FieldSpec>,
    pub aliases: HashMap<String, Alias>,
}

impl SpecRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_field(&mut self, spec: FieldSpec) {
        self.fields.insert(spec.field.clone(), spec);
    }

    pub fn register_alias(&mut self, alias: Alias) {
        self.aliases.insert(alias.name.clone(), alias);
    }

    /// Resolve an alias name, returning expanded argv or None.
    pub fn resolve_alias(&self, name: &str, trailing: &[String]) -> Option<Vec<String>> {
        self.aliases.get(name).map(|a| a.expand(trailing))
    }

    /// Look up a field spec by name.
    pub fn field_spec(&self, field: &str) -> Option<&FieldSpec> {
        self.fields.get(field)
    }

    /// Returns the list of required subfield names for a field.
    pub fn required_subfields(&self, field: &str) -> Vec<String> {
        self.fields
            .get(field)
            .map(|spec| {
                spec.subfields
                    .iter()
                    .filter(|(_, s)| s.required)
                    .map(|(name, _)| name.clone())
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{SubfieldSpec, SubfieldType};
    use super::*;
    use crate::action::Action;

    fn word_spec() -> FieldSpec {
        let mut subfields = std::collections::BTreeMap::new();
        subfields.insert(
            "srcLang".to_string(),
            SubfieldSpec {
                required: true,
                value_type: SubfieldType::String,
                in_slug: true,
                default: None,
            },
        );
        subfields.insert(
            "pos".to_string(),
            SubfieldSpec {
                required: false,
                value_type: SubfieldType::String,
                in_slug: false,
                default: None,
            },
        );
        subfields.insert(
            "translations".to_string(),
            SubfieldSpec {
                required: true,
                value_type: SubfieldType::Array,
                in_slug: false,
                default: None,
            },
        );
        let mut spec = FieldSpec::new("word", Action::Add);
        spec.subfields = subfields;
        spec.description = Some("Vocabulary word in a foreign language".to_string());
        spec
    }

    #[test]
    fn test_alias_expansion() {
        let alias = Alias {
            name: "vbp".to_string(),
            expands_to: "note word srcLang=pt pos=verb".to_string(),
            description: None,
        };
        let trailing = vec!["correr".to_string(), "to run".to_string()];
        let expanded = alias.expand(&trailing);
        assert_eq!(
            expanded,
            vec!["note", "word", "srcLang=pt", "pos=verb", "correr", "to run"]
        );
    }

    #[test]
    fn test_registry_resolves_alias() {
        let mut reg = SpecRegistry::new();
        reg.register_alias(Alias {
            name: "vbp".to_string(),
            expands_to: "note word srcLang=pt pos=verb".to_string(),
            description: None,
        });
        reg.register_field(word_spec());

        let expanded = reg.resolve_alias("vbp", &["correr".to_string()]).unwrap();
        assert_eq!(expanded[0], "note");
        assert_eq!(expanded[1], "word");

        let required = reg.required_subfields("word");
        assert!(required.contains(&"srcLang".to_string()));
        assert!(required.contains(&"translations".to_string()));
        assert!(!required.contains(&"pos".to_string()));
    }
}
