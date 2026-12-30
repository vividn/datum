//! `datum kit` — installable, exportable, shareable bundles of field specs
//! and (slice 5) custom indices.
//!
//! Subcommands:
//! - `install <path|-> [--force] [--yes] [--dry-run]` — parse a kit TOML
//!   (from stdin when the path is `-`) and upsert each `[[field]]` as a
//!   `spec` entry whose data carries `kit_id = <kit name>`. Existing specs
//!   for the same field win unless `--force` is passed. If the kit declares `[[index]]`
//!   blocks, the user is prompted for trust unless `--yes`. Every section
//!   is screened before the first write, so a refused kit writes nothing;
//!   `--dry-run` runs the same screens, prints what the kit brings and
//!   writes nothing. URLs are blocked until
//!   the signed-registry hook lands.
//! - `export <name> [<path>]` — round-trip the rows installed by this kit
//!   back to TOML. None path → stdout.
//! - `list` — installed kits with their version and per-kit counts.
//! - `show <name>` — one kit's version, description and installed contents, for reading (export is
//!   the TOML round-trip), with each index that fails to build here and why.
//!
//! A kit may also carry `[[layout]]` blocks (da-gg0v). Those do not go to
//! a table of their own: each becomes an ordinary entry of field `layout`
//! in THIS database, which is how a layout syncs with the data it belongs
//! to and how the web reads it beside the person's own — see
//! `datum_core::db::kit_layout`. Its `[[widget]]` blocks (da-gh37k) go in
//! the kit's own `kit:<name>` entry, beside its `[kit]` table.
//! - `uninstall <name>` — drop every row tagged with this kit's id and
//!   `DROP INDEX` every kit-owned index.

use std::fs;
use std::io::{self, Read};

use crate::commands::question::{is_yes, Question};
use std::path::Path;

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use datum_core::db::{validate_command, Db, ALIAS_FIELD, COMMAND_FIELD, VIEW_FIELD};
use datum_core::field_spec::{detect_anchor_cycles, format_cycle, shadow_warning, FieldSpec};
use datum_core::kit::{
    validate_layout_entry, validate_widget_entry, FieldEntry, IndexEntry, KitMeta, KitToml,
};
use datum_core::kit_color::resolve_color;
use datum_core::visible::visible;

use crate::args::{KitCommand, KitExportArgs, KitInstallArgs, KitUninstallArgs};
use crate::config::client_id;

pub fn kit(cmd: KitCommand, db: &Db) -> Result<()> {
    match cmd {
        KitCommand::Install(args) => install(args, db, &mut StdIoTrust),
        KitCommand::Export(args) => export(args, db),
        KitCommand::List => list(db),
        KitCommand::Uninstall(args) => uninstall(args, db),
        KitCommand::Show { name } => show(&name, db),
    }
}

/// Source from which a kit is being installed. Drives the trust check:
/// local files prompt the user; URLs are gated on a (future) signed
/// registry. Detected by [`classify_source`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KitSource {
    /// Filesystem path. Trust is interactive (or `--yes`).
    Local,
    /// HTTP/HTTPS URL. Blocked until signed-registry support lands.
    Url,
    /// `-`: the TOML on stdin, as `db restore -` reads its backup — what the
    /// browser, which has no filesystem, hands the file its dialog chose.
    Stdin,
}

/// Trust callback surface. Production wires `StdIoTrust` (reads stdin /
/// honors `--yes`); tests substitute a scripted impl. The single method
/// is asked once per install, after the kit is parsed but before any DB
/// writes — implementations can prompt, log, or short-circuit.
pub trait TrustGate {
    /// Decide whether to allow installing the kit's `[[index]]` blocks.
    /// Implementations receive the kit name + the proposed entries so
    /// they can render them in whatever format suits the surface.
    /// Returning `Ok(false)` aborts the install with a clean error.
    fn approve_indices(
        &mut self,
        kit_name: &str,
        indices: &[IndexEntry],
        is_reinstall: bool,
        assume_yes: bool,
    ) -> Result<bool>;
}

/// Production trust gate: prints the proposed DDL to stderr and reads
/// y/N from stdin. Honors `--yes` (skip the prompt and approve). The
/// default is no: a non-interactive shell that didn't pre-authorize
/// indices fails loudly rather than silently approving.
pub struct StdIoTrust;

impl TrustGate for StdIoTrust {
    fn approve_indices(
        &mut self,
        kit_name: &str,
        indices: &[IndexEntry],
        is_reinstall: bool,
        assume_yes: bool,
    ) -> Result<bool> {
        if assume_yes {
            return Ok(true);
        }
        let prefix = if is_reinstall { "Re-installing" } else { "Kit" };
        let mut text = format!(
            "{prefix} '{kit_name}' wants to create {} index/indices:\n",
            indices.len()
        );
        for ix in indices {
            text += &format!("  - {}\n", summarize_index(ix));
        }
        text += "Allow?";
        let question = Question::yes_no(text, "install", Some(false));
        Ok(is_yes(&question.ask()?))
    }
}

fn summarize_index(ix: &IndexEntry) -> String {
    let unique = if ix.unique { "UNIQUE " } else { "" };
    match &ix.where_clause {
        Some(w) => format!(
            "{unique}{name} ON {on}({expr}) WHERE {w}",
            name = ix.name,
            on = ix.on,
            expr = ix.expression
        ),
        None => format!(
            "{unique}{name} ON {on}({expr})",
            name = ix.name,
            on = ix.on,
            expr = ix.expression
        ),
    }
}

/// Classify a kit-source string as a local path or a remote URL.
///
/// We treat `http://`, `https://`, and any `<scheme>://` prefix that
/// isn't `file://` as remote. `file://` is collapsed back to local —
/// today it's mostly used in tests but it semantically refers to the
/// local filesystem. This function is `pub(crate)` so the trust-gate
/// tests can drive it directly.
pub(crate) fn classify_source(s: &str) -> KitSource {
    if s == "-" {
        return KitSource::Stdin;
    }
    if let Some(rest) = s.strip_prefix("file://") {
        let _ = rest;
        return KitSource::Local;
    }
    if s.contains("://") {
        return KitSource::Url;
    }
    KitSource::Local
}

/// Public entry-point with a pluggable trust gate, used by integration
/// tests that need to script the y/N answer. Production paths go
/// through [`kit`].
pub fn install(args: KitInstallArgs, db: &Db, trust: &mut impl TrustGate) -> Result<()> {
    match classify_source(&args.path) {
        KitSource::Url => {
            // The signed-registry hook is intentionally a stub for
            // slice 5 (see the bead's "future" callout). Until a
            // signed manifest format ships, URL installs are blocked
            // unconditionally — there's no safe code path that would
            // accept arbitrary remote DDL.
            anyhow::bail!(
                "URL kit installs are not yet supported. \
                 Download the kit to a local file and install from there. \
                 (signed-registry trust hook is a planned future feature.)"
            );
        }
        KitSource::Stdin => {
            let mut src = String::new();
            io::stdin()
                .read_to_string(&mut src)
                .context("read kit TOML from stdin")?;
            return install_toml(&src, "stdin", args, db, trust);
        }
        KitSource::Local => {}
    }

    let path_str = args.path.strip_prefix("file://").unwrap_or(&args.path);
    let path = Path::new(path_str);
    let src =
        fs::read_to_string(path).with_context(|| format!("read kit TOML at {}", path.display()))?;
    install_toml(&src, &path.display().to_string(), args, db, trust)
}

/// Install the kit TOML `src`, read from `from` (a path, or `stdin`).
fn install_toml(
    src: &str,
    from: &str,
    args: KitInstallArgs,
    db: &Db,
    trust: &mut impl TrustGate,
) -> Result<()> {
    let kit = KitToml::from_str(src)?;
    for w in datum_core::kit::deprecated_keys(src) {
        eprintln!("{w}");
    }

    if kit.kit.name.trim().is_empty() {
        anyhow::bail!("kit TOML at {from} is missing [kit].name");
    }
    // Its parameters filled in before any screen reads what they make: a
    // reinstall takes the values the last one used unless `--set` names
    // others (da-netk8).
    let kept = db.load_kit_params(&kit.kit.name)?;
    let (kit, values) = kit.fill_params(src, &args.set, &kept)?;
    let params_line = || {
        let shown: Vec<String> = values
            .iter()
            .map(|(k, v)| match kept.get(k) {
                Some(old) if old != v => format!("{k}={v} (was {old})"),
                _ => format!("{k}={v}"),
            })
            .collect();
        if !shown.is_empty() {
            println!("Parameters: {}", shown.join(" "));
        }
    };

    // A `[[field]]` declares a name as `setup` does, so it keeps the same
    // rule, or the kit makes a field nothing can log to (da-o6a0d).
    for entry in &kit.fields {
        datum_parse::field_name::check_declared(&entry.name)
            .with_context(|| format!("kit '{}' at {from}", kit.kit.name))?;
    }
    // An `[[alias]]` is named as `alias set` would take it (da-uqv4r).
    for a in &kit.aliases {
        if let Err(e) = datum_parse::alias::check_alias_name(&a.name) {
            anyhow::bail!("kit '{}' at {from}: {e}", kit.kit.name);
        }
    }

    // Trust gate runs BEFORE any DB writes so a "no" answer leaves the
    // DB untouched. Index DDL is also validated up front so the user
    // sees a malformed kit before being asked to approve it — and a dry
    // run, which asks nothing, still fails on it.
    for ix in &kit.indices {
        // The string is recomputed inside install_kit.
        let _ = ix.build_ddl(&kit.kit.name)?;
    }
    // Layouts are screened here too, so a kit whose tree is not JSON fails
    // before the trust prompt and before a dry run reports anything.
    for layout in &kit.layouts {
        let _ = validate_layout_entry(layout)?;
    }
    // A widget's command reads: a kit command it names, the kit's own or
    // one installed here, runs a view, and its tap reads the columns it shows.
    let installed = db.list_kit_commands()?;
    let kit_commands: Vec<(&str, Option<&[String]>)> = kit
        .commands
        .iter()
        .map(|c| (c.name.as_str(), c.view.as_ref().map(|_| &c.columns[..])))
        .chain(installed.iter().map(|c| {
            (
                c.name.as_str(),
                c.view_name.as_ref().map(|_| &c.columns[..]),
            )
        }))
        .collect();
    for widget in &kit.widgets {
        validate_widget_entry(widget, &kit_commands)?;
    }
    // Views and commands too: each installer screens its own, but only
    // after the sections before it have written, which left a kit with a
    // bad colour rule half-installed and a dry run blind to it (da-45amw).
    db.check_kit_views(&kit.views)?;
    for c in &kit.commands {
        validate_command(c)?;
    }
    if !kit.indices.is_empty() && !args.dry_run {
        let is_reinstall = !db.load_indices_by_kit(&kit.kit.name)?.is_empty();
        let approved =
            trust.approve_indices(&kit.kit.name, &kit.indices, is_reinstall, args.assume_yes)?;
        if !approved {
            anyhow::bail!(
                "kit '{}' install declined: index DDL not approved (--yes approves it)",
                kit.kit.name
            );
        }
    }

    // Convert each [[field]] entry into a stored FieldSpec, resolving any
    // user-supplied color at install time so the saved row carries hex. A
    // missing color stays `None` — the renderer derives one at paint time
    // via the datum-compatible `md5_rgb` (first three bytes of md5(name)).
    // A state's colour resolves the same way, seeded by the state's name as
    // the renderer's fallback for it is (da-uokdb).
    let mut specs = Vec::with_capacity(kit.fields.len());
    for mut entry in kit.fields {
        let resolved = resolve_color(entry.color.as_deref(), &entry.name)
            .with_context(|| format!("kit field '{}'", entry.name))?;
        for (state, s) in &mut entry.states {
            // A status is no state (da-af1u7): each one derives a one-word
            // alias, so a bare `IGNORED` would ignore the field.
            super::spec::check_state_name(&entry.name, state)
                .with_context(|| format!("kit '{}' field '{}'", kit.kit.name, entry.name))?;
            s.color = resolve_color(s.color.as_deref(), state)
                .with_context(|| format!("kit field '{}' state '{state}'", entry.name))?;
        }
        let entry_with_resolved = FieldEntry {
            color: resolved.clone(),
            ..entry
        };
        let mut spec = entry_with_resolved.into_spec(resolved)?;
        super::spec::check_presentation(&mut spec)
            .with_context(|| format!("kit field '{}'", spec.field))?;
        specs.push(spec);
    }

    // A field's word, the kit's or one already here, is expanded before a
    // command is looked up: a command of its name would never run, and
    // typing it would log to the field (da-9leah). An alias row of the name,
    // here or the kit's, takes the word first, and is a clash below.
    let rows: HashSet<String> = (db.list_user_aliases()?.into_iter().map(|a| a.name))
        .chain(kit.aliases.iter().map(|a| a.name.clone()))
        .collect();
    for c in kit.commands.iter().filter(|c| !rows.contains(&c.name)) {
        let kit_word = specs.iter().find_map(|s| s.word(&c.name));
        let word = match kit_word {
            Some(to) => Some(to),
            None => db.field_word(&c.name)?.map(|a| a.expands_to),
        };
        if let Some(to) = word {
            let field = datum_parse::alias::shell_split(&to)
                .into_iter()
                .nth(1)
                .unwrap_or_default();
            anyhow::bail!(
                "kit command '{}': typing '{}' logs to the field '{field}' (datum {to}), so the command would never run; give it another name",
                c.name,
                c.name
            );
        }
    }

    // Cycle detection on the kit's own anchor graph. Cycles abort install —
    // there's no sensible interpretation of `A relative_to B relative_to A`.
    // Checked across the kit's specs alone (cross-kit anchors fall through to
    // the missing-anchor warning instead, which is non-fatal).
    let spec_map: HashMap<String, _> = specs.iter().map(|s| (s.field.clone(), s.clone())).collect();
    let cycles = detect_anchor_cycles(&spec_map);
    if !cycles.is_empty() {
        let rendered: Vec<String> = cycles.iter().map(|c| format_cycle(c)).collect();
        anyhow::bail!(
            "Cycle detected in field positioning: {}",
            rendered.join("; ")
        );
    }

    // Missing-anchor diagnostics: anchors that point at fields not in this
    // kit (and not already in the DB) get a warning. The dependent will
    // fall back to absolute positioning at render time.
    let mut missing: Vec<(String, String)> = Vec::new();
    for spec in &specs {
        if let Some(anchor) = spec.presentation.relative_to.as_deref() {
            if !spec_map.contains_key(anchor) && db.load_spec(anchor)?.is_none() {
                missing.push((spec.field.clone(), anchor.to_string()));
            }
        }
    }
    if !missing.is_empty() {
        for (field, anchor) in &missing {
            eprintln!(
                "warning: field '{}' references missing anchor '{}'; falling back to absolute positioning",
                field, anchor
            );
        }
    }

    if args.dry_run {
        println!(
            "Would install kit '{}': {} field(s), {} alias(es), {} view(s), {} command(s), {} layout(s), {} widget(s), {} index/indices",
            kit.kit.name,
            specs.len(),
            kit.aliases.len(),
            kit.views.len(),
            kit.commands.len(),
            kit.layouts.len(),
            kit.widgets.len(),
            kit.indices.len()
        );
        params_line();
        return Ok(());
    }

    // An alias and a command are both a word typed first, and the alias
    // takes it, expanded before a command is looked up: so a name taken in
    // the other kind is skipped as one taken in its own, and `--force`
    // installs it and says what is hidden (da-jp6ji).
    let alias_kits = db.alias_kits()?;
    let alias_owners: HashMap<String, Option<String>> = db
        .list_user_aliases()?
        .into_iter()
        .map(|a| {
            let kit = alias_kits.get(&a.name).cloned();
            (a.name, kit)
        })
        .collect();
    let command_owners: HashMap<String, Option<String>> = installed
        .iter()
        .map(|c| (c.name.clone(), c.kit_id.clone()))
        .collect();
    let (aliases, alias_clashes, alias_notes) = clashes(
        kit.aliases,
        |a| &a.name,
        &command_owners,
        "command",
        "hides",
        args.force,
    );
    let (commands, cmd_clashes, cmd_notes) = clashes(
        kit.commands,
        |c| &c.name,
        &alias_owners,
        "alias",
        "hidden by",
        args.force,
    );

    // Everything below was screened above; what can still fail is an index
    // that will not build on this data, which install_kit tries first and
    // undoes, and the database itself (da-45amw).
    db.set_client_id(&client_id()?);
    let report = db.install_kit(&kit.kit.name, &specs, &kit.indices, args.force)?;
    let view_report = db.install_kit_views(&kit.kit.name, &kit.views, args.force)?;
    // Aliases (slice 3): same pattern. Tagged with the kit's id so
    // uninstall removes only what this kit owns.
    let alias_report = db.install_kit_aliases(&kit.kit.name, &aliases, args.force)?;
    // Slice 6: kit-defined commands.
    let cmd_report = db.install_kit_commands(&kit.kit.name, &commands, args.force)?;
    // Layouts (da-gg0v) land as ENTRIES in this very database, not in a
    // table of their own — so they sync with the data, and the web reads
    // them beside the person's own layouts in `_internal`.
    let layout_report =
        db.install_kit_layouts(&kit.kit.name, &kit.layouts, &client_id()?, args.force)?;
    // The `[kit]` table itself, so export writes it back and list names the
    // version installed (da-xnzc7) — once the kit owns a row: a kit whose
    // every row was skipped installed nothing. Its widgets go in it
    // (da-gh37k), so a kit of widgets alone owns that row, and a parameter
    // given a new value is kept for the next install whatever it wrote. A
    // `no_sync` kit's table is a row of its own, the database's refusal to
    // sync (da-6cvrd).
    let widgets_installed = if kit.kit.no_sync
        || (!kept.is_empty() && values != kept)
        || report.installed().next().is_some()
        || !report.indices_installed.is_empty()
        || view_report.installed().next().is_some()
        || alias_report.installed().next().is_some()
        || cmd_report.installed().next().is_some()
        || layout_report.installed().next().is_some()
        || !kit.widgets.is_empty()
    {
        db.install_kit_meta(&kit.kit, &kit.widgets, &values, args.force)?
    } else {
        Vec::new()
    };
    let widgets_skipped: Vec<&str> = kit
        .widgets
        .iter()
        .map(|w| w.name.as_str())
        .filter(|w| !widgets_installed.iter().any(|i| i == w))
        .collect();
    crate::cmd::stamp_batch(db);

    let installed: Vec<&str> = report.installed().collect();
    let skipped: Vec<&str> = report.skipped().collect();
    let views_installed: Vec<&str> = view_report.installed().collect();
    let views_skipped: Vec<&str> = view_report.skipped().collect();
    let aliases_installed: Vec<&str> = alias_report.installed().collect();
    let aliases_skipped: Vec<String> = alias_report
        .skipped()
        .map(String::from)
        .chain(alias_clashes)
        .collect();
    let cmds_installed: Vec<&str> = cmd_report.installed().collect();
    let cmds_skipped: Vec<String> = cmd_report
        .skipped()
        .map(String::from)
        .chain(cmd_clashes)
        .collect();
    let layouts_installed: Vec<&str> = layout_report.installed().collect();
    let layouts_skipped: Vec<&str> = layout_report.skipped().collect();

    if !installed.is_empty() {
        println!(
            "Installed kit '{}': {} field(s)",
            kit.kit.name,
            installed.len()
        );
        for f in &installed {
            println!("  + {f}");
        }
    } else if kit.indices.is_empty()
        && views_installed.is_empty()
        && aliases_installed.is_empty()
        && cmds_installed.is_empty()
        && layouts_installed.is_empty()
    {
        println!("Installed kit '{}' (no new fields)", kit.kit.name);
    }
    params_line();
    if !skipped.is_empty() {
        println!(
            "Skipped {} field(s) (existing rows kept; use --force to overwrite):",
            skipped.len()
        );
        for f in &skipped {
            let kit_spec = specs.iter().find(|s| s.field == *f);
            let differs = match (db.load_spec(f)?, kit_spec) {
                (Some(yours), Some(kits)) => spec_differences(&yours, kits)?,
                _ => Vec::new(),
            };
            if differs.is_empty() {
                println!("  - {f}");
            }
            for (key, yours, kits) in differs {
                println!(
                    "  - {f}: your {key} differs from the kit's (yours: {yours}, kit's: {kits}); kept yours, --force takes the kit's"
                );
            }
        }
    }
    if !views_installed.is_empty() {
        println!("Installed {} view(s):", views_installed.len());
        for v in &views_installed {
            println!("  + {v}");
        }
    }
    if !views_skipped.is_empty() {
        println!(
            "Skipped {} view(s) (existing rows kept; use --force to overwrite):",
            views_skipped.len()
        );
        for v in &views_skipped {
            let kits = kit.views.iter().find(|k| k.name == *v);
            println!("  - {v}{}", differs(db, VIEW_FIELD, v, kits)?);
        }
    }
    if !aliases_installed.is_empty() {
        println!("Installed {} alias(es):", aliases_installed.len());
        for a in &aliases_installed {
            println!("  + {a}{}", alias_notes.get(*a).map_or("", String::as_str));
            if let Some(w) = shadow_warning(a) {
                eprintln!("{w}");
            }
        }
    }
    if !aliases_skipped.is_empty() {
        println!(
            "Skipped {} alias(es) (existing rows kept; use --force to overwrite):",
            aliases_skipped.len()
        );
        for a in &aliases_skipped {
            let kits = aliases.iter().find(|k| k.name == *a);
            println!("  - {a}{}", differs(db, ALIAS_FIELD, a, kits)?);
        }
    }
    if !report.indices_dropped.is_empty() {
        println!(
            "Replaced {} previously-installed index/indices.",
            report.indices_dropped.len()
        );
    }
    if !report.indices_installed.is_empty() {
        println!(
            "Installed {} index/indices for kit '{}':",
            report.indices_installed.len(),
            kit.kit.name
        );
        for ix in &report.indices_installed {
            println!("  + {ix}");
        }
    }
    if !cmds_installed.is_empty() {
        println!("Installed {} command(s):", cmds_installed.len());
        for c in &cmds_installed {
            println!("  + {c}{}", cmd_notes.get(*c).map_or("", String::as_str));
        }
    }
    if !cmds_skipped.is_empty() {
        println!(
            "Skipped {} command(s) (existing rows kept; use --force to overwrite):",
            cmds_skipped.len()
        );
        for c in &cmds_skipped {
            let kits = commands.iter().find(|k| k.name == *c);
            println!("  - {c}{}", differs(db, COMMAND_FIELD, c, kits)?);
        }
    }
    if !layouts_installed.is_empty() {
        println!("Installed {} layout(s):", layouts_installed.len());
        for l in &layouts_installed {
            println!("  + {l}");
        }
    }
    if !layouts_skipped.is_empty() {
        println!(
            "Skipped {} layout(s) (existing entries kept; use --force to overwrite):",
            layouts_skipped.len()
        );
        for l in &layouts_skipped {
            println!("  - {l}");
        }
    }
    if !widgets_installed.is_empty() {
        println!("Installed {} widget(s):", widgets_installed.len());
        for w in &widgets_installed {
            println!("  + {w}");
        }
    }
    if !widgets_skipped.is_empty() {
        println!(
            "Skipped {} widget(s) (existing widgets kept; use --force to overwrite):",
            widgets_skipped.len()
        );
        for w in &widgets_skipped {
            println!("  - {w}");
        }
    }
    // What is stored now is the file's, unless an earlier install's was kept.
    if let Some(stored) = db.load_kit_meta(&kit.kit.name)? {
        let mut kept = Vec::new();
        if stored.version != kit.kit.version {
            let show = |v: &Option<String>| v.clone().unwrap_or_else(|| "unset".to_string());
            kept.push(format!(
                "version {} (the file's is {})",
                show(&stored.version),
                show(&kit.kit.version)
            ));
        }
        if stored.description != kit.kit.description {
            kept.push("the stored description (the file's differs)".to_string());
        }
        if !kept.is_empty() {
            println!(
                "kit {}: kept {}; --force takes the file's",
                kit.kit.name,
                kept.join(" and ")
            );
        }
    }
    Ok(())
}

/// What a skipped view, command or alias's line adds: the keys in which
/// yours differs from the kit's `def`, or nothing where they agree or it
/// was skipped for a clash (`def` none).
fn differs<T: serde::Serialize>(
    db: &Db,
    field: &str,
    name: &str,
    def: Option<&T>,
) -> Result<String> {
    let keys = match def {
        Some(def) => db.definition_differs(field, name, def)?,
        None => Vec::new(),
    };
    Ok(if keys.is_empty() {
        String::new()
    } else {
        format!(
            ": differs from the kit's (its {}); kept yours, --force takes the kit's",
            keys.join(", ")
        )
    })
}

/// Each key a skipped field's spec in the database gives differently from
/// the kit's (da-twvn0), as `(key, yours, kit's)`, a key one side leaves
/// out reading `unset`: a reinstall keeps yours, and says so.
fn spec_differences(yours: &FieldSpec, kits: &FieldSpec) -> Result<Vec<(String, String, String)>> {
    let (yours, kits) = (serde_json::to_value(yours)?, serde_json::to_value(kits)?);
    let show = |v: Option<&serde_json::Value>| v.map_or("unset".to_string(), |v| v.to_string());
    let mut keys: Vec<&String> = yours
        .as_object()
        .into_iter()
        .chain(kits.as_object())
        .flat_map(|o| o.keys())
        .filter(|k| *k != "field")
        .collect();
    keys.sort();
    keys.dedup();
    Ok(keys
        .into_iter()
        .filter(|k| yours.get(k) != kits.get(k))
        .map(|k| (k.clone(), show(yours.get(k)), show(kits.get(k))))
        .collect())
}

/// Split a kit's `items` by whether each name is taken in the other kind,
/// `owners` (the kit owning each, `None` for the person's own): what to
/// install, a skip line for each taken one, and under `force` instead the
/// note its installed line carries, `: <verb> the <kind> of kit <k>`.
fn clashes<T>(
    items: Vec<T>,
    name: impl Fn(&T) -> &String,
    owners: &HashMap<String, Option<String>>,
    kind: &str,
    verb: &str,
    force: bool,
) -> (Vec<T>, Vec<String>, HashMap<String, String>) {
    let (mut keep, mut skipped, mut notes) = (Vec::new(), Vec::new(), HashMap::new());
    for item in items {
        let Some(owner) = owners.get(name(&item)) else {
            keep.push(item);
            continue;
        };
        let what = match owner {
            Some(kit) => format!("the {kind} of kit {kit}"),
            None => format!("your own {kind}"),
        };
        if force {
            notes.insert(name(&item).clone(), format!(": {verb} {what}"));
            keep.push(item);
        } else {
            skipped.push(format!("{}: {what}", name(&item)));
        }
    }
    (keep, skipped, notes)
}

fn export(args: KitExportArgs, db: &Db) -> Result<()> {
    let specs = db.load_specs_by_kit(&args.name)?;
    let views = db.load_views_by_kit(&args.name)?;
    let aliases = db.load_aliases_by_kit(&args.name)?;
    let installed_indices = db.load_indices_by_kit(&args.name)?;
    let commands = db.load_commands_by_kit(&args.name)?;
    let layouts = db.load_layouts_by_kit(&args.name)?;
    let widgets = db.load_kit_widgets(&args.name)?;
    let meta = db.load_kit_meta(&args.name)?;
    if meta.is_none()
        && specs.is_empty()
        && views.is_empty()
        && aliases.is_empty()
        && installed_indices.is_empty()
        && commands.is_empty()
        && layouts.is_empty()
    {
        anyhow::bail!("no installed kit named '{}'", args.name);
    }
    let view_count = views.len();
    let alias_count = aliases.len();
    let cmd_count = commands.len();
    let layout_count = layouts.len();
    let index_count = installed_indices.len();
    let indices: Vec<IndexEntry> = installed_indices.into_iter().map(|row| row.entry).collect();
    // A kit installed before da-xnzc7 has no stored table: its name alone.
    let meta = meta.unwrap_or_else(|| KitMeta {
        name: args.name.clone(),
        ..KitMeta::default()
    });
    let kit = KitToml::from_kit_rows(
        meta, &specs, views, &aliases, &indices, commands, layouts, widgets,
    );
    let toml = kit.to_toml()?;

    match args.path.as_deref() {
        Some(p) => {
            fs::write(p, &toml).with_context(|| format!("write kit TOML to {p}"))?;
            println!(
                "Exported kit '{}' ({} field(s), {} view(s), {} alias(es), {} index/indices, {} command(s), {} layout(s)) → {p}",
                args.name,
                specs.len(),
                view_count,
                alias_count,
                index_count,
                cmd_count,
                layout_count
            );
        }
        None => print!("{toml}"),
    }
    Ok(())
}

fn list(db: &Db) -> Result<()> {
    let kits = db.list_kits()?;
    if kits.is_empty() {
        println!("No kits installed.");
        return Ok(());
    }
    // The parameters' column only where a kit has any (da-netk8).
    let any_params = kits.iter().any(|k| !k.params.is_empty());
    use crate::render::term_layout::{grid, Give};
    let mut heads = vec![
        "kit", "version", "fields", "views", "aliases", "indices", "cmds", "layouts",
    ];
    let mut give = vec![Give::Field, Give::Whole];
    give.extend([Give::Whole; 6]);
    let mut right = vec![false, false];
    right.extend([true; 6]);
    if any_params {
        heads.push("params");
        give.push(Give::Text);
    }
    let rows: Vec<Vec<String>> = kits
        .iter()
        .map(|k| {
            let mut row = vec![
                k.kit_id.clone(),
                k.version.clone().unwrap_or_else(|| "-".into()),
            ];
            row.extend(
                [
                    k.field_count,
                    k.view_count,
                    k.alias_count,
                    k.index_count,
                    k.command_count,
                    k.layout_count,
                ]
                .map(|n| n.to_string()),
            );
            if any_params {
                let params: Vec<String> =
                    k.params.iter().map(|(n, v)| format!("{n}={v}")).collect();
                row.push(params.join(" "));
            }
            row
        })
        .collect();
    for line in grid(&heads, &give, &right, &rows, false) {
        println!("{}", visible(line.trim_end()));
    }
    Ok(())
}

fn show(name: &str, db: &Db) -> Result<()> {
    let specs = db.load_specs_by_kit(name)?;
    let aliases = db.load_aliases_by_kit(name)?;
    let views = db.load_views_by_kit(name)?;
    let commands = db.load_commands_by_kit(name)?;
    let layouts = db.load_layouts_by_kit(name)?;
    let widgets = db.load_kit_widgets(name)?;
    let indices = db.kit_index_status(name)?;
    let meta = db.load_kit_meta(name)?;
    let values = db.load_kit_params(name)?;
    if meta.is_none()
        && specs.is_empty()
        && aliases.is_empty()
        && views.is_empty()
        && commands.is_empty()
        && layouts.is_empty()
        && indices.is_empty()
    {
        anyhow::bail!("no installed kit named '{name}'");
    }
    // The DDL of each index that validates, for the line that names it.
    let built = db.load_indices_by_kit(name)?;
    println!("kit '{name}'");
    let declared = meta.as_ref().map(|m| m.params.clone()).unwrap_or_default();
    if let Some(meta) = meta {
        if let Some(v) = meta.version {
            println!("version {v}");
        }
        if let Some(d) = meta.description {
            println!("{d}");
        }
    }
    section(
        "parameters",
        values.iter().map(
            |(k, v)| match declared.get(k).and_then(|p| p.description.as_deref()) {
                Some(d) => format!("{k} = {v:?} — {d}"),
                None => format!("{k} = {v:?}"),
            },
        ),
    );
    section(
        "fields",
        specs.iter().map(|s| {
            let color = s.color.as_deref().unwrap_or("(auto)");
            format!("{:<16} {:<7} {color}", s.field, s.verb.kind())
        }),
    );
    section(
        "aliases",
        aliases
            .iter()
            .map(|a| format!("{:<16} {}", a.name, a.expands_to)),
    );
    section("views", views.iter().map(|v| v.name.clone()));
    section(
        "commands",
        commands
            .iter()
            .map(|c| format!("{:<16} {}", c.name, c.help.as_deref().unwrap_or(""))),
    );
    section("layouts", layouts.iter().map(|l| l.name.clone()));
    section(
        "widgets",
        widgets
            .iter()
            .map(|w| format!("{:<16} {}", w.name, w.command)),
    );
    section(
        "indices",
        indices.iter().map(|(ix, err)| {
            let ddl = built
                .iter()
                .find(|b| b.index_name == *ix)
                .map_or_else(|| ix.clone(), |b| summarize_index(&b.entry));
            match err {
                None => format!("✓ {ddl}"),
                Some(e) => format!("✗ {ddl}\n      not built on this device: {e}"),
            }
        }),
    );
    Ok(())
}

/// One `kit show` section: its title and count, then a line per item — or
/// nothing, for a kind the kit does not carry.
fn section(title: &str, lines: impl ExactSizeIterator<Item = String>) {
    if lines.len() == 0 {
        return;
    }
    println!("{title} ({}):", lines.len());
    for line in lines {
        println!("  {}", line.trim_end());
    }
}

fn uninstall(args: KitUninstallArgs, db: &Db) -> Result<()> {
    // Capture index ownership before the call so we can report it after
    // (uninstall_kit removes the definitions and drops the indices).
    let indices_before = db.load_indices_by_kit(&args.name)?;
    let removed = db.uninstall_kit(&args.name)?;
    let removed_views = db.uninstall_kit_views(&args.name)?;
    let removed_aliases = db.uninstall_kit_aliases(&args.name)?;
    let removed_cmds = db.uninstall_kit_commands(&args.name)?;
    // A layout is an entry, so its removal is a SOFT delete — the deletion
    // has to reach the other devices of this database (da-gg0v).
    let removed_layouts = db.uninstall_kit_layouts(&args.name)?;
    crate::cmd::stamp_batch(db);
    if removed.is_empty()
        && removed_views.is_empty()
        && removed_aliases.is_empty()
        && indices_before.is_empty()
        && removed_cmds.is_empty()
        && removed_layouts.is_empty()
    {
        println!(
            "No fields, views, aliases, indices, commands, or layouts tagged with kit '{}'.",
            args.name
        );
    } else {
        println!(
            "Uninstalled kit '{}': {} field(s), {} view(s), {} alias(es), {} index/indices, {} command(s), {} layout(s)",
            args.name,
            removed.len(),
            removed_views.len(),
            removed_aliases.len(),
            indices_before.len(),
            removed_cmds.len(),
            removed_layouts.len()
        );
        for f in &removed {
            println!("  - field {f}");
        }
        for v in &removed_views {
            println!("  - view  {v}");
        }
        for a in &removed_aliases {
            println!("  - alias {a}");
        }
        for ix in &indices_before {
            println!("  - index {}", ix.index_name);
        }
        for c in &removed_cmds {
            println!("  - cmd   {c}");
        }
        for l in &removed_layouts {
            println!("  - layout {l}");
        }
    }
    Ok(())
}
