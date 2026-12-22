//! Alias-expansion pre-pass.
//!
//! Ported from `datum-commands::args::try_expand_alias*`. The logic is
//! DB-agnostic: callers implement [`Resolver`] for their backing store
//! (SQLite on native, in-memory map in tests and in the WASM frontend).
//!
//! The expansion is argv-level: given the raw argv (e.g.
//! `["datum", "vbp", "correr"]`), we look up `argv[1]` in the resolver.
//! If it's an alias, we splice the expansion in, keeping `argv[0]`
//! intact. We keep looping until we hit a known subcommand, a missing
//! alias, or [`MAX_ALIAS_HOPS`].
//!
//! ## Positional placeholders
//!
//! An alias's `expands_to` may reference positional arguments via `$N`
//! or `${N}` (1-based). At expansion time, the highest referenced index
//! is consumed from the trailing argv and substituted into the alias
//! tokens before the remaining args are spliced in. Example:
//!
//! ```text
//! alias 'chore' → 'alias set $1 "occur -k next_date done=true $1"'
//! datum chore laundry  →  datum alias set laundry "occur -k next_date done=true laundry"
//! ```
//!
//! Substitution applies inside tokens (so `$1` inside a quoted string
//! resolves correctly). If `$N` references a position with no
//! corresponding argv entry, expansion fails with [`ParseError::InvalidArg`](crate::ParseError::InvalidArg).

/// Maximum number of alias-expansion hops before we give up (guard
/// against user-defined cycles).
pub const MAX_ALIAS_HOPS: usize = 16;

/// One resolved alias: the definition we got back from the resolver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAlias {
    /// The expansion string, as stored by the user (e.g.
    /// `"note word srcLang=pt pos=verb"`).
    pub expands_to: String,
    /// Already-tokenised version of `expands_to`, spliced into argv in
    /// place of the alias name. `datum-commands` supplies this via a
    /// shell-style splitter.
    pub tokens: Vec<String>,
}

/// Lookup interface for alias resolution, one method a level of the first
/// word (da-zhlz0): [`Resolver::lookup`] the person's own aliases, above
/// the commands; [`Resolver::kit_alias`] a kit's, below them; and
/// [`Resolver::word`] a field's or a state's word, below both. Each
/// returns `None` where the name means nothing at its level. Errors are
/// swallowed (treated as "no alias") to match the pre-R2 behaviour.
pub trait Resolver {
    /// The person's own alias `name`: the first level, above the commands.
    fn lookup(&self, name: &str) -> Option<ResolvedAlias>;

    /// A kit's alias `name`, below the commands, so a kit cannot shadow
    /// one. None by default.
    fn kit_alias(&self, _name: &str) -> Option<ResolvedAlias> {
        None
    }

    /// `name` as a field (its own command with it) or a state (`switch`
    /// its field to it), below every alias and command. None by default.
    fn word(&self, _name: &str) -> Option<ResolvedAlias> {
        None
    }

    /// What `name` runs below the commands: the first of the levels above
    /// that has it, the person's alias, a kit's, then a field's or a
    /// state's word. For a caller that has ruled out a command already.
    fn any_level(&self, name: &str) -> Option<ResolvedAlias> {
        self.lookup(name)
            .or_else(|| self.kit_alias(name))
            .or_else(|| self.word(name))
    }

    /// The keys `field`'s spec declares (da-9s98k), with `state`'s own
    /// after them (da-cej7q), which an alias's log line on that field takes
    /// as its slots. None by default.
    fn spec_keys(&self, _field: &str, _state: Option<&str>) -> Vec<crate::spec_keys::DeclaredKey> {
        Vec::new()
    }

    /// Where `field`'s spec sends the words no slot takes (da-eqb30).
    /// None by default.
    fn spec_remainder(&self, _field: &str) -> crate::spec_keys::SpecRemainder {
        crate::spec_keys::SpecRemainder::default()
    }

    /// Whether `field`'s spec has an `id_template`. False by default.
    fn spec_has_id_template(&self, _field: &str) -> bool {
        false
    }

    /// The entries whose hid starts with `prefix`, each its hid and field:
    /// the live ones, or the deleted where none is live (da-lr0nh). The
    /// first word's last level, so empty where a kit command has the word.
    /// Empty by default.
    fn hids_starting(&self, _prefix: &str) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Whether a field's name starts with `start`, which is then no hid's
    /// start (da-lr0nh), so a list naming it says so (da-1h170). False by
    /// default.
    fn starts_a_field(&self, _start: &str) -> bool {
        false
    }
}

/// Always returns `None` — used by callers that want to skip alias
/// resolution entirely (e.g. when the DB is not yet open).
pub struct NoResolver;
impl Resolver for NoResolver {
    fn lookup(&self, _name: &str) -> Option<ResolvedAlias> {
        None
    }
}

/// Trivial in-memory resolver. Useful in tests and in the web frontend.
pub struct MapResolver<'a>(pub &'a std::collections::HashMap<String, ResolvedAlias>);
impl<'a> Resolver for MapResolver<'a> {
    fn lookup(&self, name: &str) -> Option<ResolvedAlias> {
        self.0.get(name).cloned()
    }
}

/// Known subcommand names we stop expanding at, so a built-in always wins
/// over an alias or a kit command of its name (da-00llj). Kept in one place
/// so both datum-parse and datum-commands agree; every name and short name
/// in the help table is here (`known_subcommands_cover_the_help_table`).
pub const KNOWN_SUBCOMMANDS: &[&str] = &[
    "moment",
    "occur",
    "start",
    "on",
    "stop",
    "end",
    "off",
    "change",
    "switch",
    "record",
    "add",
    "card",
    "remark",
    "note",
    "allday",
    "tail",
    "head",
    "now",
    "setup",
    "spec",
    "alias",
    "get",
    "delete",
    "del",
    "undo",
    "redo",
    "revert",
    "help",
    "history",
    "why",
    "track",
    "ignore",
    "attend",
    "finish",
    "grep",
    "check",
    "count",
    "ids",
    "fields",
    "states",
    "update",
    "comment",
    "merge",
    "rekey",
    "edit",
    "retime",
    "rt",
    "rename",
    "script",
    "readline",
    "import",
    "export",
    "dayview",
    "nowview",
    "view",
    "sql",
    "stats",
    "flag",
    "meta",
    "kit",
    "db",
    "backup",
    "config",
    "sync",
    "conflicts",
    "debug",
    "reparse",
    "follow-zone",
    "completions",
    "install",
    "uninstall",
    "upgrade",
];

/// The words a person types for seven commands, each the command it names
/// (da-zz6en, da-gpz6m): the glossary's `moment`, `on`, `off`, `change`,
/// `record` and `remark` (da-cswh8 the first), and datum.day's `card`. A
/// side's lead word is read as that command as aliases expand, so everything
/// after reads `occur`, `start`, `stop`, `switch`, `add` or `note`, the
/// names stored; only a help page keeps the word it was asked by.
const COMMAND_SYNONYMS: &[(&str, &str)] = &[
    ("moment", "occur"),
    ("on", "start"),
    ("off", "stop"),
    ("change", "switch"),
    ("record", "add"),
    ("card", "add"),
    ("remark", "note"),
];

/// The command `word` names: itself, or the one a synonym stands for.
pub(super) fn command_named(word: &str) -> &str {
    COMMAND_SYNONYMS
        .iter()
        .find(|(s, _)| *s == word)
        .map_or(word, |(_, c)| c)
}

/// Verbs that, when supplied as the state argument to `switch`, promote
/// the entire entry to that verb instead of being recorded as a literal
/// state string. `switch <field> end|stop|start` is rewritten to
/// `end|stop|start <field>` so the user's intent ("end the switch
/// block") routes through the correct verb body. `off` is `end` (vividn's
/// B9, da-9e02u) and `on` is `start` (N14, da-j1qfc): a literal «off» is
/// `'"off"'` or `str://off`, «on» `'"on"'` or `str://on`.
pub const SWITCH_PROMOTE_VERBS: &[&str] = &["end", "stop", "start", "off", "on"];

/// A single alias-expansion event. Rendered onto the entry's
/// `alias_chain` column at write time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasStep {
    pub name: String,
    pub expansion: String,
}

/// Apply the full pre-pass pipeline:
/// 1. Alias expansion (DB-backed via [`Resolver`]).
/// 2. Trailing regions: split at `,` and consume `,,` (spec v2.1, see
///    `regions::apply_regions`).
/// 3. Stacked short-flag expansion: `-yy` → `-y -y`.
/// 4. Switch promote: `switch <field> end|stop|start` → `end|stop|start <field>`.
///
/// Returns the expanded argv plus the list of alias steps that were
/// applied (for provenance stamping onto the entry). Returns
/// [`ParseError::InvalidArg`](crate::ParseError::InvalidArg) if a positional placeholder (`$N`) in an
/// alias expansion references a slot with no argv value.
pub fn expand_argv(
    argv: Vec<String>,
    resolver: &dyn Resolver,
) -> crate::Result<(Vec<String>, Vec<AliasStep>)> {
    let (argv, chain) = try_expand_alias(argv, resolver)?;
    // Spec v2: consume `,,` trailing regions on the flat path too (this
    // wrapper survives for the kit-command recovery path) so no boundary
    // token ever reaches a parser.
    // Multi flows re-flatten with their commas preserved.
    let mut iter = argv.into_iter();
    let bin = iter.next().unwrap_or_default();
    let rest: Vec<String> = iter.collect();
    let sides = split_argv_at_commas(rest)?;
    let sides = super::regions::apply_regions(sides)?;
    let (sides, _) = super::array::expand_field_arrays(sides, resolver)?;
    // A switch chain is one command here too.
    let sides = maybe_collapse_switch_chain(sides);
    let mut argv = vec![bin];
    for (i, side) in sides.into_iter().enumerate() {
        if i > 0 {
            argv.push(MULTI_COMMA.to_string());
        }
        argv.extend(side);
    }
    let argv = expand_stacked_flags(argv);
    let argv = apply_switch_promote_override(argv);
    Ok((argv, chain))
}

/// Rewrite `datum switch <field> <verb> [args...]` → `datum <verb> <field>
/// [args...]` where `<verb>` ∈ [`SWITCH_PROMOTE_VERBS`] (currently
/// `end`/`stop`/`start`, `off` as `end` and `on` as `start`) and `<field>` is not itself a known subcommand.
/// Without this rewrite, the switch parser would seal `end`/`stop`/`start`
/// as a literal state string rather than routing through the verb body.
///
/// The field and the state are the first two positionals, wherever a flag
/// sits: an alias's region puts the typed flags ahead of the typed state
/// (`proj off -t -6`, `proj` = `switch project`, reaches here as `switch
/// project -t -6 off`), and they stored the text «off» (da-47ge3). A `k=v`
/// is data, as the regions read it. `-I` asks for the words as a string
/// state, so it promotes nothing, and nor does a word after `--`.
pub fn apply_switch_promote_override(mut argv: Vec<String>) -> Vec<String> {
    if argv.get(1).map(String::as_str) != Some("switch") {
        return argv;
    }
    if argv.iter().any(|t| t == "-I" || t == "--string-state") {
        return argv;
    }
    let mut positionals = Vec::new();
    let mut i = 2;
    while i < argv.len() && positionals.len() < 2 {
        let tok = &argv[i];
        if tok == "--" {
            break; // the words after it are as typed (da-gqy3b)
        } else if super::regions::is_flag(tok) {
            i += usize::from(super::regions::is_value_flag(tok));
        } else if crate::input::split_key_value(tok).is_none() {
            positionals.push(i);
        }
        i += 1;
    }
    let [field, state] = positionals[..] else {
        return argv;
    };
    if KNOWN_SUBCOMMANDS.contains(&argv[field].as_str()) {
        return argv;
    }
    if !SWITCH_PROMOTE_VERBS.contains(&argv[state].as_str()) {
        return argv;
    }
    // da-b4k5: `switch <field> end <D> , <Y>` (post-collapse) is a
    // BlockSwitch chain — the `end` here is the *state value* (mapping
    // to `false` via the chain handler), not a verb-routing intent.
    // Promoting it to `end <field>` would break the chain detection and
    // produce two independent invocations that merge into a malformed
    // parallel-state Block. Skip the rewrite when the chain marker
    // (standalone `,` token) is present in this side's argv.
    if argv.iter().skip(2).any(|t| t == MULTI_COMMA) {
        return argv;
    }
    let verb = argv.remove(state);
    argv[1] = match verb.as_str() {
        "off" => "end".to_string(),
        "on" => "start".to_string(),
        _ => verb,
    };
    argv
}

/// Resolve `argv[1]` as an alias from the resolver, recording each
/// expansion step. Stops on a known subcommand or missing alias.
/// Returns [`ParseError::InvalidArg`](crate::ParseError::InvalidArg) if a positional placeholder
/// references an argv slot that does not exist, or
/// [`ParseError::AliasCycle`](crate::ParseError::AliasCycle) if expansion revisits a previously
/// expanded name (e.g. `set a 'b'; set b 'a'; datum a`).
pub fn try_expand_alias(
    argv: Vec<String>,
    resolver: &dyn Resolver,
) -> crate::Result<(Vec<String>, Vec<AliasStep>)> {
    let (mut argv, chain) = expand_alias(argv, resolver, false)?;
    unescape_commands(&mut argv[1..]);
    Ok((argv, chain))
}

/// [`try_expand_alias`], the command word left as typed when `as_typed`
/// (`moment`, not `occur`): what `datum why` shows (da-16cfw).
pub(super) fn expand_alias(
    mut argv: Vec<String>,
    resolver: &dyn Resolver,
    as_typed: bool,
) -> crate::Result<(Vec<String>, Vec<AliasStep>)> {
    let mut chain: Vec<AliasStep> = Vec::new();
    let mut visited: Vec<String> = Vec::new();
    for _ in 0..MAX_ALIAS_HOPS {
        // The alias name sits past any open-group parens an earlier
        // resolve emitted (spec v2.1: every resolve wraps its body in
        // `( … )`, so a side's head looks like `( ( name …`).
        let lead = argv
            .iter()
            .skip(1)
            .take_while(|t| *t == super::regions::GROUP_OPEN)
            .count();
        let name_idx = 1 + lead;
        let Some(typed) = argv.get(name_idx) else {
            return Ok((argv, chain));
        };
        // The first word by level (da-zhlz0): the person's own alias, a
        // command, a kit's alias, a field or a state. `\word` skips both
        // alias levels, as `\ls` does in a shell.
        let (word, escaped) = match unescaped(typed) {
            Some(word) => (word.to_string(), true),
            None => (typed.clone(), false),
        };
        let user = (!escaped).then(|| resolver.lookup(&word)).flatten();
        if user.is_none() && KNOWN_SUBCOMMANDS.contains(&word.as_str()) {
            let help = argv.iter().any(|t| t == "--help" || t == "-h");
            let command = match help || as_typed {
                true => word.clone(),
                false => command_named(&word).to_string(),
            };
            // The escape stays until every pass has read the line
            // ([`unescape_commands`]): a later pass would read the bare
            // word as the alias again. So does a synonym's: `moment`
            // written as `occur` must not become an alias `occur`.
            argv[name_idx] = match escaped || command != word {
                true => format!("\\{command}"),
                false => command,
            };
            return Ok((argv, chain));
        }
        // Each with whether it is an alias, and whether the person's own.
        let alias = user
            .map(|a| (a, true, true))
            .or_else(|| {
                (!escaped)
                    .then(|| resolver.kit_alias(&word))
                    .flatten()
                    .map(|a| (a, true, false))
            })
            .or_else(|| resolver.word(&word).map(|a| (a, false, false)));
        // A step is recorded by the word as it stood, so a replay of it
        // (`why`, `reparse`) reads `\coffee` past the alias `coffee`.
        let name = typed.clone();
        if visited.iter().any(|v| v == &name) {
            let mut path = visited;
            path.push(name);
            return Err(crate::error::ParseError::AliasCycle(path));
        }
        match alias {
            Some((alias, is_alias, own)) => {
                let trailing = &argv[name_idx + 1..];
                let max_n = max_placeholder(&alias.tokens);
                if max_n > trailing.len() {
                    return Err(crate::error::ParseError::InvalidArg(format!(
                        "alias '{name}': $${max_n} but only {} positional arg(s) provided",
                        trailing.len()
                    )));
                }
                let consumed: Vec<String> = trailing[..max_n].to_vec();
                let remaining: Vec<String> = trailing[max_n..].to_vec();
                let mut substituted: Vec<String> = alias
                    .tokens
                    .iter()
                    .map(|t| substitute_placeholders(t, &consumed))
                    .collect();
                if is_alias {
                    escape_own_name(&mut substituted, &word);
                }
                let split = remaining
                    .iter()
                    .position(|t| {
                        t == MULTI_COMMA
                            || t == super::regions::BOUNDARY
                            || t == super::regions::GROUP_CLOSE
                            || t == super::regions::GROUP_OPEN
                    })
                    .unwrap_or(remaining.len());
                let (own_trailing, rest) = remaining.split_at(split);
                let injected = add_spec_keys(&mut substituted, own_trailing, resolver)?;
                let expansion = if max_n == 0 && !injected {
                    alias.expands_to.clone()
                } else {
                    shell_join(&substituted)
                };
                chain.push(AliasStep {
                    name: name.clone(),
                    expansion,
                });
                visited.push(name);
                // A command a field's or a state's word, or a kit's alias,
                // names is that command: no alias of the person's takes it
                // (vividn, 2026-12-03: «the default verb should always
                // expand correctly»). The person's own alias may name one.
                if !own {
                    if let Some(head) = substituted
                        .first_mut()
                        .filter(|h| KNOWN_SUBCOMMANDS.contains(&h.as_str()))
                    {
                        *head = format!("\\{head}");
                    }
                }

                // Spec v2.1 (docs/trailing-and-slots.md, rules 1–2):
                // every resolve wraps its expansion in an explicit
                // group — `( body ,, own-trailing )` — so a region's
                // scope is lexical, not positional. The alias's own
                // trailing is the run of plain tokens up to the first
                // STRUCTURAL one: `,` (new side), `,,` (new region),
                // `)` (an enclosing group closes), or `(` (a typed
                // group opens — new grouped sides, never trailing
                // args; Copilot review on PR #49). The rest rides
                // outside the close-paren with its own structure
                // intact. Nested resolves produce nested groups
                // (`ax y` → `( ( occur a -k keyX -k keyY ,, x ) ,, y )`).
                // Body-internal `--` tokens survive untouched: unix
                // end-of-flags (rule 4), scoped by the downstream
                // parser; escaped parens (`\(`/`\)`) are plain tokens
                // here and unescape later in parse_structure.
                let mut result = Vec::with_capacity(argv.len() + substituted.len() + lead + 4);
                result.push(argv[0].clone());
                result.extend(argv[1..name_idx].iter().cloned()); // re-emit lead parens
                result.push(super::regions::GROUP_OPEN.to_string());
                result.extend(substituted);
                result.push(super::regions::BOUNDARY.to_string());
                result.extend(own_trailing.iter().cloned());
                result.push(super::regions::GROUP_CLOSE.to_string());
                result.extend(rest.iter().cloned());
                argv = result;
            }
            // da-sg3b: an unresolved name is NOT an occurrence. Hand argv
            // back untouched and let the dispatch table's `other =>` arm
            // (`parse/mod.rs`) reject it.
            //
            // A bare unrecognised token used to become an occurrence on a
            // brand-new field of that name. Per its author, that was
            // deliberate very early on; he repudiated it on 2026-08-10,
            // because it makes every typo a silent new field — `datum
            // cofee` looked exactly like a successful log. This path
            // already refuses it; the comment and the
            // `bare_unknown_token_errors` test exist so it stays refused.
            // Do not restore — synthesising `occur <name>` in this arm is
            // precisely the shape that was rejected.
            //
            // Declared fields still work bare, and should: a field is the
            // word level (`Resolver::word`), its own command with it. Only
            // *undeclared* names error.
            //
            // The last level (da-lr0nh): the start of an entry's hid, or a
            // `,` list of them, is `get` on those entries, or the command
            // the next word names (`d4g,t22,abc del`).
            None => {
                let Some(hids) = entries_starting(&word, resolver)? else {
                    return Ok((argv, chain));
                };
                let next = argv.get(name_idx + 1).map(|t| unescaped(t).unwrap_or(t));
                let (command, rest) = match next {
                    Some(c) if KNOWN_SUBCOMMANDS.contains(&c) => (c.to_string(), name_idx + 2),
                    _ => ("get".to_string(), name_idx + 1),
                };
                let rest = argv.split_off(rest);
                argv.truncate(name_idx);
                argv.extend([format!("\\{command}"), hids]);
                argv.extend(rest);
            }
        }
    }
    Ok((argv, chain))
}

/// The whole hids `word` names, `,`-joined, when it is the start of an
/// entry's hid, three characters or more, or a `,` list of such (da-lr0nh).
/// `None` where it is no such word or names no entry; a start of several
/// entries' hids, or a list with one that names none, is refused.
fn entries_starting(word: &str, resolver: &dyn Resolver) -> crate::Result<Option<String>> {
    let starts: Vec<&str> = word.split(',').collect();
    let hid_start = |s: &&str| {
        (3..=crate::entry_id::HID_LEN).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
    };
    if !starts.iter().all(hid_start) {
        return Ok(None);
    }
    let found: Vec<_> = starts.iter().map(|s| resolver.hids_starting(s)).collect();
    if found.iter().all(Vec::is_empty) {
        return Ok(None);
    }
    let mut hids = Vec::new();
    for (start, entries) in starts.iter().zip(found) {
        match entries.as_slice() {
            [] if resolver.starts_a_field(start) => {
                return Err(crate::error::ParseError::InvalidArg(format!(
                    "'{start}' starts a field's name, so no hid starts with it"
                )))
            }
            [] => {
                return Err(crate::error::ParseError::InvalidArg(format!(
                    "no entry's hid starts with '{start}'"
                )))
            }
            [(hid, _)] => hids.push(hid.clone()),
            many => {
                let named: Vec<_> = many.iter().map(|(h, f)| format!("{h} ({f})")).collect();
                return Err(crate::error::ParseError::InvalidArg(format!(
                    "'{start}' starts {} entries' hids: {}; give more of the one you mean",
                    many.len(),
                    named.join(", ")
                )));
            }
        }
    }
    Ok(Some(hids.join(",")))
}

/// `word` with its escape taken off: `\moment` is `moment`, read past every
/// alias of that name (da-zhlz0). `None` for a word with no escape, and for
/// `\(` and `\)`, which are not this escape: they are literal parens
/// (`regions.rs`), left as they are for the parser to unescape.
pub fn unescaped(word: &str) -> Option<&str> {
    word.strip_prefix('\\')
        .filter(|w| !w.is_empty() && !matches!(*w, "(" | ")") && !w.starts_with('\\'))
}

/// Inside an alias's own expansion its name skips the alias levels, as a
/// shell's does (da-zhlz0): each command word of `body` that is `name` is
/// read as `\name`, so `coffee` → `coffee , caffeine 100` logs the field
/// `coffee` and does not expand itself again.
fn escape_own_name(body: &mut [String], name: &str) {
    let mut head = true;
    for token in body.iter_mut() {
        if head && token == name {
            *token = format!("\\{name}");
        }
        head = token == MULTI_COMMA || (head && token == super::regions::GROUP_OPEN);
    }
}

/// Take the escape off each command word of `tokens`, once every pass has
/// read the line by level (da-zhlz0): a command's, and one no level has,
/// so the parser's refusal names the word as typed (`a`, for an alias `a`
/// → `a` with no field `a`), not the escape the alias pass gave it.
pub(super) fn unescape_commands(tokens: &mut [String]) {
    let mut head = true;
    for token in tokens.iter_mut() {
        if head {
            if let Some(word) = unescaped(token) {
                *token = word.to_string();
            }
        }
        head = token == MULTI_COMMA || (head && token == super::regions::GROUP_OPEN);
    }
}

/// da-9s98k: give each side of an alias body that is a log line —
/// `verb field …` — its field's keys, at the end of that side, so the
/// region walk binds the call site's positionals to them after the alias's
/// own, as the log path binds a typed line's. Across sides they unify by
/// name like any `-k` slot (docs/trailing-and-slots.md rule 6). A grouped
/// body, or a side that does not parse as a log line, gets none here; the
/// log path still adds the keys then, though the call site's positionals
/// do not bind to them. True when anything was added.
fn add_spec_keys(
    body: &mut Vec<String>,
    trailing: &[String],
    resolver: &dyn Resolver,
) -> Result<bool, crate::error::ParseError> {
    spec_keys_on_sides(body, trailing, resolver, false)
}

/// An alias body with its fields' keys written out, as a line typing them
/// would spell them: what `--help` says it expands to (da-6l1hf). It reads
/// the spec of each field the body logs to and no other.
pub fn spelled_with_spec_keys(body: &[String], resolver: &dyn Resolver) -> Vec<String> {
    let mut spelled = body.to_vec();
    // A body naming a bad `--show` is left as stored: help refuses nothing.
    let _ = spec_keys_on_sides(&mut spelled, &[], resolver, true);
    spelled
}

/// `spell`: say an add's keys too, which the log path takes after its id
/// rather than the alias walk binding them.
fn spec_keys_on_sides(
    body: &mut Vec<String>,
    trailing: &[String],
    resolver: &dyn Resolver,
    spell: bool,
) -> Result<bool, crate::error::ParseError> {
    use crate::spec_keys::{spec_key_words, takes_spec_keys, typed_state};
    let grouped = |t: &String| {
        t == super::regions::BOUNDARY
            || t == super::regions::GROUP_CLOSE
            || t == super::regions::GROUP_OPEN
    };
    if body.iter().any(grouped) {
        return Ok(false);
    }
    let mut out: Vec<String> = Vec::with_capacity(body.len());
    let mut added = false;
    for (i, side) in body.split(|t| t == MULTI_COMMA).enumerate() {
        if i > 0 {
            out.push(MULTI_COMMA.to_string());
        }
        out.extend(side.iter().cloned());
        let Some(verb) = side
            .first()
            .map(|v| command_named(v))
            .filter(|v| matches!(*v, "occur" | "start" | "switch" | "add"))
        else {
            continue;
        };
        let tail: Vec<&str> = side[1..]
            .iter()
            .chain(trailing)
            .map(String::as_str)
            .collect();
        // `--show` is every command's, read before the line's own flags
        // (`parse_tail`), so this parse must not see it either, and a bad
        // one is refused as that sweep would (da-qpzr0).
        let (_, tail) = crate::input::take_show(&tail)?;
        let Ok(line) = crate::parse::log::parse_log_args(&tail) else {
            continue;
        };
        if takes_spec_keys(verb, &line) {
            let state = (verb == "switch").then(|| typed_state(&line)).flatten();
            let declared = resolver.spec_keys(&line.field_or_verb, state.as_deref());
            let remainder = resolver.spec_remainder(&line.field_or_verb);
            // An add whose first bare word is its id (da-znksm) leaves its
            // keys to the log path, which takes the id ahead of them.
            if !spell
                && verb == "add"
                && line.takes_positional_id()
                && !declared.iter().any(|k| k.id)
                && remainder == crate::spec_keys::SpecRemainder::default()
                && !resolver.spec_has_id_template(&line.field_or_verb)
            {
                continue;
            }
            let words = spec_key_words(&line, &declared, &remainder);
            let words = words.into_argv();
            added |= !words.is_empty();
            out.extend(words);
        }
    }
    *body = out;
    Ok(added)
}

/// Highest `$N` (or `${N}`) placeholder index referenced across the
/// given tokens. Returns 0 when no placeholder is present.
pub(super) fn max_placeholder(tokens: &[String]) -> usize {
    let mut max_n = 0usize;
    for t in tokens {
        scan_placeholders(t, |n| {
            if n > max_n {
                max_n = n;
            }
        });
    }
    max_n
}

/// Substitute `$N` / `${N}` references in `s` using `args` (1-indexed).
/// Indices outside `1..=args.len()` are left as literal text. Callers
/// must validate via [`max_placeholder`] before calling if they want to
/// reject out-of-range references.
fn substitute_placeholders(s: &str, args: &[String]) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.char_indices().peekable();
    while let Some((_, c)) = chars.next() {
        if c != '$' {
            out.push(c);
            continue;
        }
        let Some(&(_, next)) = chars.peek() else {
            out.push('$');
            continue;
        };
        if next == '{' {
            chars.next();
            let mut digits = String::new();
            let mut closed = false;
            while let Some(&(_, c2)) = chars.peek() {
                if c2 == '}' {
                    chars.next();
                    closed = true;
                    break;
                }
                if !c2.is_ascii_digit() {
                    break;
                }
                digits.push(c2);
                chars.next();
            }
            if closed && !digits.is_empty() {
                if let Ok(n) = digits.parse::<usize>() {
                    if (1..=args.len()).contains(&n) {
                        out.push_str(&args[n - 1]);
                        continue;
                    }
                }
            }
            out.push('$');
            out.push('{');
            out.push_str(&digits);
            if closed {
                out.push('}');
            }
        } else if next.is_ascii_digit() {
            let mut digits = String::new();
            while let Some(&(_, c2)) = chars.peek() {
                if !c2.is_ascii_digit() {
                    break;
                }
                digits.push(c2);
                chars.next();
            }
            if let Ok(n) = digits.parse::<usize>() {
                if (1..=args.len()).contains(&n) {
                    out.push_str(&args[n - 1]);
                    continue;
                }
            }
            out.push('$');
            out.push_str(&digits);
        } else {
            out.push('$');
        }
    }
    out
}

/// Scan `s` for `$N` / `${N}` placeholders, invoking `f` with each
/// numeric index found. `$0` and malformed `${...}` runs are ignored.
fn scan_placeholders(s: &str, mut f: impl FnMut(usize)) {
    let mut chars = s.char_indices().peekable();
    while let Some((_, c)) = chars.next() {
        if c != '$' {
            continue;
        }
        let Some(&(_, next)) = chars.peek() else {
            continue;
        };
        if next == '{' {
            chars.next();
            let mut digits = String::new();
            let mut closed = false;
            while let Some(&(_, c2)) = chars.peek() {
                if c2 == '}' {
                    chars.next();
                    closed = true;
                    break;
                }
                if !c2.is_ascii_digit() {
                    break;
                }
                digits.push(c2);
                chars.next();
            }
            if closed {
                if let Ok(n) = digits.parse::<usize>() {
                    if n >= 1 {
                        f(n);
                    }
                }
            }
        } else if next.is_ascii_digit() {
            let mut digits = String::new();
            while let Some(&(_, c2)) = chars.peek() {
                if !c2.is_ascii_digit() {
                    break;
                }
                digits.push(c2);
                chars.next();
            }
            if let Ok(n) = digits.parse::<usize>() {
                if n >= 1 {
                    f(n);
                }
            }
        }
    }
}

/// Expand stacked short flags. Same-letter runs (`-yy`, `-qqq`),
/// switch-prefix-plus-terminal forms (`-yyt`, `-qqqd`, `-yt`, `-SR`, `-CR`)
/// and all-switch runs (`-SC`, `-Cl`) all split into their constituent
/// single-letter flags. The terminal char can be any short flag — the
/// parser validates it downstream.
///
/// The prefix predicate spans every value-less short flag across the
/// concern modules (the count-stackable `y`/`q`, plus the boolean
/// switches `S`/`C`/`l`/`m`/`F`/`A`/`D`/`T`, and `r`, retime's `--relative`
/// and tail's `--reverse`, so `-rtttt` is `-r -t -4`, da-1f9d5). Mixing is fine: `-yS`,
/// `-Sy`, `-CR` all expand. Value-taking shorts (`c`/`k`/`K`/`R`/`o`/
/// `d`/`t`/`z`) can only appear as the terminal char, and take the rest
/// of the token as their value: `-yt20` is `-y -t 20`.
///
/// Also handles datum's `-t<t|q>+` recent-past shorthand: a leading
/// `-t` followed by `t` (1 min) and/or `q` (5 min) characters sums the
/// trailing contributions into a minutes-ago offset and rewrites to
/// `-t -<minutes>`. Examples: `-tt` → `-t -1`, `-tqtt` → `-t -7`.
pub fn expand_stacked_flags(argv: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(argv.len() + 4);
    for arg in argv {
        let arg = spell_color(arg);
        if let Some(expanded) = expand_stacked(&arg) {
            out.extend(expanded);
        } else {
            out.push(arg);
        }
    }
    out
}

/// `--colour` is `--color` (da-fdu1l): a long flag whose name says
/// `colour` — `--colour`, `--colour=red`, `--state-colour` — is read in the
/// one spelling help shows, so no parser, message or help page knows the
/// other. Its value is left as typed.
pub fn spell_color(arg: String) -> String {
    let name = &arg[..arg.find('=').unwrap_or(arg.len())];
    if !arg.starts_with("--") || !name.contains("colour") || name.contains(char::is_whitespace) {
        return arg;
    }
    format!("{}{}", name.replace("colour", "color"), &arg[name.len()..])
}

fn expand_stacked(s: &str) -> Option<Vec<String>> {
    // A word with whitespace in it was quoted, so it is a value — `alias
    // set yc "-y occur coffee"` — and never a bundle of flags (da-m99fr).
    if !s.starts_with('-') || s.starts_with("--") || s.len() < 3 || s.contains(char::is_whitespace)
    {
        return None;
    }
    let inner = &s[1..];
    let chars: Vec<char> = inner.chars().collect();

    // `-t<t|q>+` recent-past shorthand: leading `-t` is the flag, each
    // trailing `t` adds 1 min and each `q` adds 5 min. Sum of contributions
    // becomes a negative minutes-offset value attached to `-t`.
    if chars[0] == 't' && chars[1..].iter().all(|c| matches!(c, 't' | 'q')) {
        let minutes: u32 = chars[1..]
            .iter()
            .map(|c| if *c == 'q' { 5 } else { 1 })
            .sum();
        return Some(vec!["-t".to_string(), format!("-{minutes}")]);
    }

    // Switch shorts: every value-less flag across the concern modules.
    // Value-taking shorts (c/k/K/R/o/d/t/z) are intentionally excluded —
    // they can only appear as the terminal char in a bundle.
    let is_switch =
        |c: char| matches!(c, 'y' | 'q' | 'r' | 'S' | 'C' | 'm' | 'F' | 'A' | 'D' | 'T');
    let prefix_len = chars.iter().take_while(|c| is_switch(**c)).count();

    // All-switch run (e.g. `-yy`, `-qqq`, `-SC`, `-CT`).
    if prefix_len == chars.len() {
        return Some(chars.iter().map(|c| format!("-{c}")).collect());
    }

    // Switch prefix followed by exactly one terminal char (e.g. `-yyt` →
    // `-y -y -t`, `-qqqd` → `-q -q -q -d`, `-SR` → `-S -R`).
    if prefix_len >= 1 && prefix_len == chars.len() - 1 {
        return Some(chars.iter().map(|c| format!("-{c}")).collect());
    }

    // Switch prefix then a letter and more: the letter is the terminal flag
    // and takes the rest of the token as its value, as getopt does
    // (da-dzxqb): `-yt20` → `-y -t20`, which the parser reads as `-t 20`. The tail is expanded
    // again, so `-ytt` is `-y -t -1`; a letter that is no flag is refused
    // downstream, by name.
    if prefix_len >= 1 && chars[prefix_len].is_ascii_alphabetic() {
        let mut out: Vec<String> = chars[..prefix_len]
            .iter()
            .map(|c| format!("-{c}"))
            .collect();
        let tail = format!("-{}", chars[prefix_len..].iter().collect::<String>());
        out.extend(expand_stacked(&tail).unwrap_or_else(|| vec![tail]));
        return Some(out);
    }

    // Switch prefix + a remainder that does not start with a letter
    // (e.g. `-qq10`, `-yy2024`): expand the real
    // switches and hand the remainder back as a standalone positional, so it
    // fails the keyless-arg check downstream instead of being silently
    // swallowed as an attached value on the last switch.
    if prefix_len >= 1 {
        let mut out: Vec<String> = chars[..prefix_len]
            .iter()
            .map(|c| format!("-{c}"))
            .collect();
        out.push(chars[prefix_len..].iter().collect());
        return Some(out);
    }

    None
}

/// Inverse of [`shell_split`]: join tokens into a single shell-style
/// string that round-trips back through `shell_split`. Tokens that
/// contain whitespace, quotes, or backslashes are wrapped in double
/// quotes with `\` and `"` escaped; the rest are emitted bare. Used by
/// the alias-flag pre-pass when persisting a canonical command form.
pub fn shell_join(tokens: &[String]) -> String {
    tokens
        .iter()
        .map(|t| shell_quote_token(t))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `s` as one shell word: bare when it is plainly one, else single-quoted.
pub fn sh_quote(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-.+@:/".contains(c))
    {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', r"'\''"))
}

fn shell_quote_token(s: &str) -> String {
    if s.is_empty() {
        return "\"\"".to_string();
    }
    let needs_quoting = s.chars().any(|c| {
        is_datum_space(c)
            || matches!(
                c,
                '\'' | '"'
                    | '\\'
                    | '$'
                    | '`'
                    | '*'
                    | '?'
                    | '#'
                    | '|'
                    | '&'
                    | ';'
                    | '<'
                    | '>'
                    | '('
                    | ')'
            )
    });
    if !needs_quoting {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// datum's whitespace class: the codepoints that separate one argv token
/// from the next.
///
/// Stated here rather than inherited from the host language, because that
/// is what went wrong. [`shell_split`] and its browser twin
/// `web/src/lib/shellSplit.ts` are supposed to tokenize a line the same
/// way, and they disagreed at exactly two codepoints: Rust's
/// `char::is_whitespace` (Unicode `White_Space`) counts U+0085 NEL, which
/// JavaScript's `\s` does not, and JavaScript's `\s` counts U+FEFF, which
/// `White_Space` does not (da-rx63). Neither errored — the same pasted
/// line simply became different argv on the two clients.
///
/// The set is Unicode `White_Space` plus U+FEFF, the byte-order mark, which
/// rides in on text pasted from a file or a web page and is never part of a
/// token. U+200B zero-width space is deliberately absent: it is whitespace
/// to neither language, and it stays inside its token.
///
/// `tests/fixtures/shell-split.json` pins the cases, including the two that
/// diverged, and both this crate's test and the web suite read it.
pub(crate) fn is_datum_space(c: char) -> bool {
    matches!(c,
        '\u{0009}'..='\u{000D}'   // tab, LF, VT, FF, CR
        | '\u{0020}'              // space
        | '\u{0085}'              // next line
        | '\u{00A0}'              // no-break space
        | '\u{1680}'              // ogham space mark
        | '\u{2000}'..='\u{200A}' // en quad .. hair space
        | '\u{2028}'              // line separator
        | '\u{2029}'              // paragraph separator
        | '\u{202F}'              // narrow no-break space
        | '\u{205F}'              // medium mathematical space
        | '\u{3000}'              // ideographic space
        | '\u{FEFF}'              // byte-order mark
    )
}

/// Canonical shell-style splitter for the `datum-parse` crate. Single
/// and double quotes, backslash escapes; no env-var expansion. Not
/// POSIX-complete — enough for alias expansion (reading an alias's
/// `expands_to` column), the in-process test harness, and the WASM
/// frontend. Re-exported at the crate root as `datum_parse::shell_split`
/// and used by [`parse_argv_string`](crate::parse::parse_argv_string).
pub fn shell_split(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    let mut in_single = false;
    let mut in_double = false;
    let mut has_tok = false;
    while let Some(c) = chars.next() {
        if in_single {
            if c == '\'' {
                in_single = false;
            } else {
                cur.push(c);
            }
        } else if in_double {
            if c == '"' {
                in_double = false;
            } else if c == '\\' {
                if let Some(nc) = chars.next() {
                    cur.push(nc);
                }
            } else {
                cur.push(c);
            }
        } else {
            match c {
                '\'' => {
                    in_single = true;
                    has_tok = true;
                }
                '"' => {
                    in_double = true;
                    has_tok = true;
                }
                '\\' => {
                    if let Some(nc) = chars.next() {
                        cur.push(nc);
                        has_tok = true;
                    }
                }
                c if is_datum_space(c) => {
                    if has_tok {
                        out.push(std::mem::take(&mut cur));
                        has_tok = false;
                    }
                }
                _ => {
                    cur.push(c);
                    has_tok = true;
                }
            }
        }
    }
    if has_tok {
        out.push(cur);
    }
    out
}

/// The standalone-comma token that triggers a multi-entry split.
/// Whitespace-bounded `,` arrives from [`shell_split`] as its own argv
/// entry. Non-bounded commas — `vertical,sit`,
/// `vertical ,sit`, `key=a,b` — stay glued to their neighbouring chars
/// and do not trigger.
pub const MULTI_COMMA: &str = ",";

/// Split an argv (or any token slice) at standalone-comma tokens into N
/// sides. Implements the parser side of Rules 6, 7, 14 from `da-gh0`:
///
/// * **Rule 6** — only a token equal to [`MULTI_COMMA`] triggers a
///   split. Commas glued to surrounding chars stay inside their token.
/// * **Rule 7** — repeated invocation flattens multi-of-multi (callers
///   that re-expand alias bodies just call this again on the spliced
///   result; the splitter has no notion of nesting).
/// * **Rule 14** — the splitter is a top-level parser feature, not
///   alias-specific. Callers wire it in at every argv-rewrite seam.
///
/// Returns the per-side token vectors in order. Returns
/// [`ParseError::InvalidArg`](crate::ParseError::InvalidArg) when any side is empty (leading, trailing,
/// or middle `,` with no tokens on one side), matching the
/// `empty_*_side_errors` cases in section M of the bead's test corpus.
///
/// **Single-side passthrough:** when argv contains no standalone-comma
/// token the result is `Ok(vec![argv])` — the original argv wrapped in a
/// one-element outer vec. Callers can branch on `sides.len() == 1` to
/// take the existing single-entry code path.
pub fn split_argv_at_commas(argv: Vec<String>) -> crate::Result<Vec<Vec<String>>> {
    let has_comma = argv.iter().any(|t| t == MULTI_COMMA);
    if !has_comma {
        return Ok(vec![argv]);
    }
    let mut sides: Vec<Vec<String>> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    for tok in argv {
        if tok == MULTI_COMMA {
            if cur.is_empty() {
                return Err(crate::error::ParseError::InvalidArg(
                    "empty side in multi-entry invocation (standalone `,` with no tokens on \
                     one side)"
                        .into(),
                ));
            }
            sides.push(std::mem::take(&mut cur));
        } else {
            cur.push(tok);
        }
    }
    if cur.is_empty() {
        return Err(crate::error::ParseError::InvalidArg(
            "empty trailing side in multi-entry invocation (argv ends with standalone `,`)".into(),
        ));
    }
    sides.push(cur);
    Ok(sides)
}

/// da-a2o8: detect whether one of `sides` carries a dur signal for the
/// BlockSwitch/PointSwitch sugar. Returns the rearranged sides when the
/// chain should collapse to a single invocation; returns the original
/// sides untouched otherwise.
///
/// Triggers when:
/// * there are exactly two sides (one bare-comma chain — multi-step
///   `a, b, c` chains are out of scope per the bead),
/// * side 0 is a `switch` invocation (verb at index 0; field at index
///   1 — explicit-field form), and side 1 a `switch` of the same field
///   (da-cze5g: a bare `, sit` is a side of its own),
/// * exactly one side carries a duration signal: a `-m` / `--moment`
///   flag, a `dur=<value>` key, or a second bare positional (the
///   trailing-duration form `switch f vertical 5`).
///
/// When the dur side is the right one, the sides are swapped so the dur
/// side becomes side 0 — `extract_switch_then_chain` downstream rewrites
/// the tail-of-rest as `following_state=...`, which assumes the chain's
/// "then" is in trailing position. Returning the rearranged sides
/// flattens them into a single side `[verb, field, …dur_side…, ",", …other…]`
/// so `parse_invocation` doesn't dispatch them as independent invocations.
///
/// Without a dur signal the existing multi-entry semantics are preserved
/// (`switch f vertical , switch f sit` stays as two atomic writes, which
/// merge into a parallel state, matching da-gh0).
pub fn maybe_collapse_switch_chain(sides: Vec<Vec<String>>) -> Vec<Vec<String>> {
    if sides.len() != 2 {
        return sides;
    }
    // Side 0 must start with `switch`. Aliases were resolved upstream so
    // a bare-string compare is sufficient: the command is a side's first word.
    if sides[0].first().map(|s| s.as_str()) != Some("switch") {
        return sides;
    }
    // Need at least `[verb, field]`. Without an explicit field there is
    // no unambiguous way to know which trailing positional is state vs
    // duration, so the sugar requires the explicit form.
    if sides[0].len() < 2 {
        return sides;
    }
    let field = sides[0][1].clone();
    let left_state_part: &[String] = &sides[0][2..];

    // Side 1 is a command like any side (vividn, 2026-10-12, da-cze5g: «the
    // bare , should separate sides which take different commands»), so
    // it chains only as `switch <same field> state…`, an alias for one
    // included (`run -m , stretch`); its prefix is stripped. A bare
    // `, sit` is a side named `sit`, refused downstream unless an alias
    // made it a command. A different field (da-w8ig) or verb is two
    // invocations.
    let right_state_part: &[String] = match sides[1].as_slice() {
        [verb, f, rest @ ..] if verb == "switch" && *f == field => rest,
        _ => return sides,
    };

    let left_has = side_has_dur_signal(left_state_part);
    let right_has = side_has_dur_signal(right_state_part);
    // `==` covers (false, false) — keep existing concurrent / multi-entry
    // behaviour — and (true, true) which the bead reserves for a
    // follow-up (concurrent dur arrays).
    if left_has == right_has {
        return sides;
    }
    let prefix: Vec<String> = sides[0][..2].to_vec();
    let left_state_vec: Vec<String> = left_state_part.to_vec();
    let right_state_vec: Vec<String> = right_state_part.to_vec();
    let mut merged = prefix;
    let (first, second) = if left_has {
        (left_state_vec, right_state_vec)
    } else {
        (right_state_vec, left_state_vec)
    };
    let second = drop_shared(&first, second);
    merged.extend(first);
    merged.push(MULTI_COMMA.to_string());
    merged.extend(second);
    vec![merged]
}

/// `second` without the flags (with their values) and `key=value`s that
/// `first` already carries. A call site's trailing reaches every side an
/// alias body's `,` made, so `rans 10 -t 10:40` (`rans` = `switch body run
/// -m -k distanceKm , stretch`) hands `-t 10:40` to the `stretch` side
/// too; the chain is one entry, which takes them once (da-cze5g).
fn drop_shared(first: &[String], second: Vec<String>) -> Vec<String> {
    let mut out = Vec::with_capacity(second.len());
    let mut i = 0;
    while i < second.len() {
        let tok = &second[i];
        let n = if super::regions::is_value_flag(tok) && i + 1 < second.len() {
            2
        } else {
            1
        };
        let unit = &second[i..i + n];
        let shared = (super::regions::is_flag(tok) || crate::input::split_key_value(tok).is_some())
            && first.windows(n).any(|w| w == unit);
        if !shared {
            out.extend_from_slice(unit);
        }
        i += n;
    }
    out
}

/// True when `tokens` (one side's argv) carries a duration signal —
/// either an explicit `-m`/`--moment` flag, a `dur=<value>` key, or two
/// or more bare positionals (the trailing-duration form). A value flag's
/// value is no positional: `run -t 10:40` is one (da-cze5g).
///
/// `-m` and `--moment` survive in raw argv here because flag parsing
/// happens downstream in `parse_log_args` / `DurationArgs::extract` — at
/// this layer every flag is just a token.
fn side_has_dur_signal(tokens: &[String]) -> bool {
    if tokens.iter().any(|t| t == "-m" || t == "--moment") {
        return true;
    }
    if tokens
        .iter()
        .any(|t| t.strip_prefix("dur=").is_some_and(|v| !v.is_empty()))
    {
        return true;
    }
    let mut bare = 0;
    let mut tokens = tokens.iter();
    while let Some(t) = tokens.next() {
        if super::regions::is_value_flag(t) {
            tokens.next();
        } else if !t.starts_with('-') && crate::input::split_key_value(t).is_none() {
            bare += 1;
        }
    }
    bare >= 2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    /// A name missing here is one an alias or a kit command can take from
    /// the built-in: `stats` was, and a kit's `stats` logged (da-00llj).
    #[test]
    fn known_subcommands_cover_the_help_table() {
        for cmd in crate::help::commands::COMMANDS {
            for name in std::iter::once(&cmd.name).chain(cmd.aliases) {
                assert!(KNOWN_SUBCOMMANDS.contains(name), "{name}");
            }
        }
    }

    /// The first word's levels as maps (da-zhlz0): the person's aliases,
    /// a kit's, and the fields' and states' words.
    #[derive(Default)]
    struct Levels {
        user: std::collections::HashMap<String, ResolvedAlias>,
        kit: std::collections::HashMap<String, ResolvedAlias>,
        word: std::collections::HashMap<String, ResolvedAlias>,
    }

    impl Levels {
        fn with(mut self, level: &str, name: &str, expands_to: &str) -> Self {
            let map = match level {
                "user" => &mut self.user,
                "kit" => &mut self.kit,
                _ => &mut self.word,
            };
            map.insert(name.to_string(), alias(expands_to));
            self
        }

        /// Where `line`'s first word lands: its argv once expanded, the
        /// structure tokens taken out.
        fn reads(&self, line: &[&str]) -> Vec<String> {
            let (argv, _) = try_expand_alias(v(line), self).unwrap();
            argv.into_iter()
                .skip(1)
                .filter(|t| !matches!(t.as_str(), "(" | ")" | ",,"))
                .collect()
        }
    }

    impl Resolver for Levels {
        fn lookup(&self, name: &str) -> Option<ResolvedAlias> {
            self.user.get(name).cloned()
        }
        fn kit_alias(&self, name: &str) -> Option<ResolvedAlias> {
            self.kit.get(name).cloned()
        }
        fn word(&self, name: &str) -> Option<ResolvedAlias> {
            self.word.get(name).cloned()
        }
    }

    /// Each level wins over every level below it: the person's alias, a
    /// command, a kit's alias, a field or a state (da-zhlz0).
    #[test]
    fn each_level_wins_over_the_ones_below_it() {
        let all = Levels::default()
            .with("user", "w", "occur mine")
            .with("kit", "w", "occur kits")
            .with("word", "w", "occur w");
        assert_eq!(all.reads(&["datum", "w"]), v(&["occur", "mine"]));
        let below = Levels::default()
            .with("kit", "w", "occur kits")
            .with("word", "w", "occur w");
        assert_eq!(below.reads(&["datum", "w"]), v(&["occur", "kits"]));
        let word = Levels::default().with("word", "w", "occur w");
        assert_eq!(word.reads(&["datum", "w"]), v(&["occur", "w"]));
        // A user's alias over a command, a command over a kit's alias and
        // a field's word.
        let commands = Levels::default()
            .with("user", "stats", "occur mine")
            .with("kit", "del", "occur kits")
            .with("word", "tail", "occur tail");
        assert_eq!(commands.reads(&["datum", "stats"]), v(&["occur", "mine"]));
        assert_eq!(commands.reads(&["datum", "del", "x"]), v(&["del", "x"]));
        assert_eq!(commands.reads(&["datum", "tail"]), v(&["tail"]));
    }

    /// `\word` reads past every alias of its name, as `\ls` does in a
    /// shell: to the command, else to the field or state (da-zhlz0).
    #[test]
    fn a_backslash_reaches_past_the_aliases() {
        let levels = Levels::default()
            .with("user", "moment", "occur mine")
            .with("user", "w", "occur mine")
            .with("kit", "w", "occur kits")
            .with("word", "w", "occur w");
        assert_eq!(
            levels.reads(&["datum", "\\moment", "x"]),
            v(&["occur", "x"])
        );
        assert_eq!(levels.reads(&["datum", "\\w"]), v(&["occur", "w"]));
        // Help keeps the word asked by, without its escape.
        let (argv, _) = try_expand_alias(v(&["datum", "\\moment", "--help"]), &levels).unwrap();
        assert_eq!(argv, v(&["datum", "moment", "--help"]));
        // An escaped paren is a plain token, no escape of a word.
        assert_eq!(unescaped("\\("), None);
        assert_eq!(unescaped("\\"), None);
    }

    /// Inside an alias's own expansion its name skips the alias levels
    /// (da-zhlz0): `coffee` → `coffee , caffeine 100` logs the field
    /// `coffee` and then caffeine, and says each step it took.
    #[test]
    fn an_alias_s_own_name_inside_it_is_the_field() {
        let levels = Levels::default()
            .with("user", "coffee", "coffee , caffeine 100")
            .with("word", "coffee", "occur coffee")
            .with("word", "caffeine", "switch caffeine");
        let sides = super::super::expand_into_sides(v(&["datum", "coffee"]), &levels).unwrap();
        assert_eq!(
            sides.sides,
            [v(&["occur", "coffee"]), v(&["switch", "caffeine", "100"])]
        );
        let names: Vec<&str> = sides.chain.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["coffee", "\\coffee", "caffeine"]);
        // A user's alias of a command's name reaches the command inside it.
        let tail = Levels::default().with("user", "tail", "tail -n 3");
        assert_eq!(tail.reads(&["datum", "tail"]), v(&["tail", "-n", "3"]));
    }

    /// An alias of one of a command's names takes that word alone
    /// (vividn's review of #2308), for every pair of names: with an alias
    /// `occur`, `moment coffee` still logs, though it is written `occur`;
    /// with an alias `moment`, `occur coffee` does.
    #[test]
    fn an_alias_of_one_synonym_leaves_the_other_the_command() {
        for (synonym, command) in COMMAND_SYNONYMS {
            for (aliased, other) in [(command, synonym), (synonym, command)] {
                let levels = Levels::default().with("user", aliased, "occur mine");
                let sides = |line: &[&str]| {
                    super::super::expand_into_sides(v(line), &levels)
                        .unwrap()
                        .sides
                };
                assert_eq!(
                    sides(&["datum", other, "f"]),
                    [v(&[command, "f"])],
                    "an alias `{aliased}`, `{other} f`"
                );
                assert_eq!(
                    sides(&["datum", aliased]),
                    [v(&["occur", "mine"])],
                    "an alias `{aliased}`"
                );
            }
        }
    }

    /// A command a field's word or a kit's alias names is that command,
    /// whatever alias of the person's has its name (vividn, 2026-12-03).
    #[test]
    fn a_command_another_level_names_is_no_alias_of_the_persons() {
        let levels = Levels::default()
            .with("user", "occur", "tail mine")
            .with("kit", "k", "occur kit")
            .with("word", "w", "occur w");
        assert_eq!(levels.reads(&["datum", "w"]), v(&["occur", "w"]));
        assert_eq!(levels.reads(&["datum", "k"]), v(&["occur", "kit"]));
        assert_eq!(levels.reads(&["datum", "occur"]), v(&["tail", "mine"]));
    }

    #[test]
    fn a_line_with_no_command_word_comes_back_as_it_was() {
        // The branch a missing word takes reads `on` as `start` only where
        // there is a word (da-zz6en).
        let map = std::collections::HashMap::new();
        for line in [&["datum"][..], &["datum", "("]] {
            let (argv, chain) = try_expand_alias(v(line), &MapResolver(&map)).unwrap();
            assert_eq!(argv, v(line));
            assert!(chain.is_empty());
        }
    }

    // ─── da-a2o8 switch-chain collapse ───────────────────────────────────

    #[test]
    fn switch_chain_left_dur_collapses() {
        // `switch body vertical 5 , switch body sit` → side 0 has the trailing-duration
        // positional, so the chain collapses to a single side ready for
        // `extract_switch_then_chain` downstream.
        let sides = vec![
            v(&["switch", "body", "vertical", "5"]),
            v(&["switch", "body", "sit"]),
        ];
        let out = maybe_collapse_switch_chain(sides);
        assert_eq!(
            out,
            vec![v(&["switch", "body", "vertical", "5", ",", "sit"])]
        );
    }

    #[test]
    fn switch_chain_right_dur_swaps_to_left() {
        // `switch body vertical , switch body sit 5` — right side carries the
        // duration. Collapse + swap so the dur side is left-anchored.
        let sides = vec![
            v(&["switch", "body", "vertical"]),
            v(&["switch", "body", "sit", "5"]),
        ];
        let out = maybe_collapse_switch_chain(sides);
        assert_eq!(
            out,
            vec![v(&["switch", "body", "sit", "5", ",", "vertical"])]
        );
    }

    #[test]
    fn switch_chain_left_moment_flag_collapses() {
        let sides = vec![
            v(&["switch", "body", "vertical", "-m"]),
            v(&["switch", "body", "sit"]),
        ];
        let out = maybe_collapse_switch_chain(sides);
        assert_eq!(
            out,
            vec![v(&["switch", "body", "vertical", "-m", ",", "sit"])]
        );
    }

    #[test]
    fn switch_chain_right_moment_flag_swaps() {
        let sides = vec![
            v(&["switch", "body", "vertical"]),
            v(&["switch", "body", "sit", "-m"]),
        ];
        let out = maybe_collapse_switch_chain(sides);
        assert_eq!(
            out,
            vec![v(&["switch", "body", "sit", "-m", ",", "vertical"])]
        );
    }

    #[test]
    fn switch_chain_dur_key_collapses() {
        let sides = vec![
            v(&["switch", "body", "vertical", "dur=PT5M"]),
            v(&["switch", "body", "sit"]),
        ];
        let out = maybe_collapse_switch_chain(sides);
        assert_eq!(
            out,
            vec![v(&["switch", "body", "vertical", "dur=PT5M", ",", "sit"])]
        );
    }

    #[test]
    fn no_dur_signal_preserves_multi_entry() {
        // `switch body vertical , switch body sit` — neither side has dur/-m/dur=.
        // Existing concurrent / multi-entry behaviour wins: the splitter's
        // output passes through untouched.
        let sides = vec![
            v(&["switch", "body", "vertical"]),
            v(&["switch", "body", "sit"]),
        ];
        let out = maybe_collapse_switch_chain(sides.clone());
        assert_eq!(out, sides);
    }

    #[test]
    fn numeric_state_pair_is_not_a_dur_signal() {
        // `switch counter 5 , switch counter 6` — one bare positional per side after
        // verb+field. No trailing-duration form, no -m, no dur=. Must
        // stay as a multi-entry concurrent invocation.
        let sides = vec![
            v(&["switch", "counter", "5"]),
            v(&["switch", "counter", "6"]),
        ];
        let out = maybe_collapse_switch_chain(sides.clone());
        assert_eq!(out, sides);
    }

    #[test]
    fn both_sides_carry_dur_signal_defers_to_followup() {
        // Multi-side concurrent dur arrays are out of MVP scope (vividn:
        // "Multiple sides with dur → collapse into one BlockSwitch
        // array state … all durs must match"). For now, keep the sides
        // untouched so the existing multi-entry path handles them
        // — a follow-up bead can wire in the array form.
        let sides = vec![
            v(&["switch", "body", "vertical", "5"]),
            v(&["switch", "body", "sit", "5"]),
        ];
        let out = maybe_collapse_switch_chain(sides.clone());
        assert_eq!(out, sides);
    }

    #[test]
    fn bare_continuation_is_a_side_not_a_chain() {
        // da-cze5g (vividn, 2026-10-12): a bare `,` separates sides, each a
        // command. `switch body run -m , stretch` with no `stretch` alias
        // stays two sides, and the second is refused as no command.
        let sides = vec![v(&["switch", "body", "run", "-m"]), v(&["stretch"])];
        let out = maybe_collapse_switch_chain(sides.clone());
        assert_eq!(out, sides);
    }

    #[test]
    fn time_flag_value_is_no_dur_signal() {
        // da-cze5g: `-t 10:40` is one flag, not a second positional, so
        // only the `-m` side carries a duration and the chain collapses
        // once, the copy of `-t 10:40` the other side got dropped.
        let sides = vec![
            v(&["switch", "body", "run", "-m", "-t", "10:40", "note=x"]),
            v(&["switch", "body", "stretch", "-t", "10:40", "note=x"]),
        ];
        let out = maybe_collapse_switch_chain(sides);
        assert_eq!(
            out,
            vec![v(&[
                "switch", "body", "run", "-m", "-t", "10:40", "note=x", ",", "stretch"
            ])]
        );
    }

    #[test]
    fn side_1_different_field_is_untouched() {
        // `switch env outside , switch body vertical` — two complete
        // switch invocations on DIFFERENT fields. The disambiguator
        // only collapses when both sides target the same field;
        // mismatched fields stay as multi-entry (preserves the
        // alias-body `oov = switch env outside , switch body vertical`
        // shape).
        let sides = vec![
            v(&["switch", "environment", "outside"]),
            v(&["switch", "body", "vertical"]),
        ];
        let out = maybe_collapse_switch_chain(sides.clone());
        assert_eq!(out, sides);
    }

    /// da-w8ig regression: `switch body sit 5 , switch body vertical`
    /// — user typed the canonical chain form (repeated `switch FIELD`
    /// prefix on side 1), same field on both sides, dur positional `5`
    /// on the left. The disambiguator must strip side 1's `switch
    /// body` prefix when the field matches, then see only the trailing
    /// `vertical` state — which has no dur signal — so the left's
    /// `["sit", "5"]` is the unique dur side and collapse fires.
    #[test]
    fn side_1_same_field_switch_prefix_is_stripped_and_collapses() {
        let sides = vec![
            v(&["switch", "body", "sit", "5"]),
            v(&["switch", "body", "vertical"]),
        ];
        let out = maybe_collapse_switch_chain(sides);
        assert_eq!(
            out,
            vec![v(&["switch", "body", "sit", "5", ",", "vertical"])]
        );
    }

    /// Right-dur variant of the same field-prefix-stripping path:
    /// `switch body vertical , switch body sit 5` — left has no signal,
    /// right has the dur positional. Strip side 1's prefix, detect dur
    /// on the right, swap so dur side leads.
    #[test]
    fn side_1_same_field_switch_prefix_right_dur_swaps() {
        let sides = vec![
            v(&["switch", "body", "vertical"]),
            v(&["switch", "body", "sit", "5"]),
        ];
        let out = maybe_collapse_switch_chain(sides);
        assert_eq!(
            out,
            vec![v(&["switch", "body", "sit", "5", ",", "vertical"])]
        );
    }

    #[test]
    fn non_switch_verb_is_untouched() {
        // The sugar is switch-only. `occur` (or any other verb) with a
        // bare-comma chain passes through.
        let sides = vec![v(&["occur", "field", "vertical", "5"]), v(&["sit"])];
        let out = maybe_collapse_switch_chain(sides.clone());
        assert_eq!(out, sides);
    }

    #[test]
    fn three_sides_are_out_of_scope() {
        // Multi-step chains (`a, b, c`) are deferred. Even with dur
        // signals present, the 3-side shape must pass through so the
        // existing multi-entry semantics apply (or fail loudly).
        let sides = vec![
            v(&["switch", "body", "vertical", "5"]),
            v(&["sit"]),
            v(&["sofa"]),
        ];
        let out = maybe_collapse_switch_chain(sides.clone());
        assert_eq!(out, sides);
    }

    // ─── da-gh0 comma trigger (Rules 6, 7, 14; Section A; Section M-empty) ──

    #[test]
    fn comma_whitespace_bounded_triggers_multi() {
        // After shell_split, "vertical , sit" → ["vertical", ",", "sit"].
        let sides = split_argv_at_commas(v(&["vertical", ",", "sit"])).unwrap();
        assert_eq!(sides, vec![v(&["vertical"]), v(&["sit"])]);
    }

    #[test]
    fn comma_no_whitespace_does_not_trigger() {
        // "vertical,sit" → single token; no split.
        let sides = split_argv_at_commas(v(&["vertical,sit"])).unwrap();
        assert_eq!(sides, vec![v(&["vertical,sit"])]);
    }

    #[test]
    fn comma_one_sided_whitespace_does_not_trigger() {
        // "vertical ,sit" → ["vertical", ",sit"]; "vertical, sit" → ["vertical,", "sit"].
        // Neither token equals "," so no split.
        let sides = split_argv_at_commas(v(&["vertical", ",sit"])).unwrap();
        assert_eq!(sides, vec![v(&["vertical", ",sit"])]);
        let sides = split_argv_at_commas(v(&["vertical,", "sit"])).unwrap();
        assert_eq!(sides, vec![v(&["vertical,", "sit"])]);
    }

    #[test]
    fn comma_three_sides_parses_as_three() {
        let sides = split_argv_at_commas(v(&["vertical", ",", "sit", ",", "supine"])).unwrap();
        assert_eq!(sides, vec![v(&["vertical"]), v(&["sit"]), v(&["supine"])]);
    }

    #[test]
    fn comma_top_level_cli_no_alias_required() {
        // Rule 14: direct invocation `dm vertical , sit` splits without any
        // alias defined — the splitter is alias-agnostic.
        let sides = split_argv_at_commas(v(&["vertical", ",", "sit"])).unwrap();
        assert_eq!(sides.len(), 2);
    }

    #[test]
    fn comma_inside_value_does_not_trigger_multi() {
        // `key=a,b` is a single shell token; embedded comma is not standalone.
        let sides = split_argv_at_commas(v(&["occur", "field", "key=a,b"])).unwrap();
        assert_eq!(sides, vec![v(&["occur", "field", "key=a,b"])]);
    }

    #[test]
    fn comma_no_commas_passes_through_as_single_side() {
        let sides = split_argv_at_commas(v(&["occur", "coffee"])).unwrap();
        assert_eq!(sides, vec![v(&["occur", "coffee"])]);
    }

    #[test]
    fn empty_leading_side_errors() {
        // `, sit` → ["", ",", "sit"] is impossible from shell_split; the
        // realistic form is argv = [",", "sit"] (leading standalone comma).
        let err = split_argv_at_commas(v(&[",", "sit"])).unwrap_err();
        assert!(format!("{err:?}").contains("empty side"));
    }

    #[test]
    fn empty_trailing_side_errors() {
        let err = split_argv_at_commas(v(&["sit", ","])).unwrap_err();
        assert!(format!("{err:?}").contains("empty trailing side"));
    }

    #[test]
    fn empty_middle_side_errors() {
        let err = split_argv_at_commas(v(&["a", ",", ",", "b"])).unwrap_err();
        assert!(format!("{err:?}").contains("empty side"));
    }

    #[test]
    fn multi_of_multi_flattens_when_callers_reapply() {
        // Rule 7 / Section K: callers that re-splice alias bodies just
        // re-invoke the splitter on the new argv. The splitter itself
        // has no nesting — flattening falls out of running it twice.
        // Simulate: alias `y = x , c` where `x = a , b` expands to
        // argv = ["a", ",", "b", ",", "c"] after substitution.
        let sides = split_argv_at_commas(v(&["a", ",", "b", ",", "c"])).unwrap();
        assert_eq!(sides, vec![v(&["a"]), v(&["b"]), v(&["c"])]);
    }

    // ─── existing alias pre-pass tests ──────────────────────────────────────

    #[test]
    fn no_alias_with_known_subcommand() {
        let (argv, chain) = expand_argv(v(&["datum", "occur", "coffee"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "coffee"]));
        assert!(chain.is_empty());
    }

    /// Commands are verb-first (da-z5vek): a word that names no command and
    /// no alias stays where it was typed, for the parser to refuse.
    #[test]
    fn a_field_before_a_command_is_left_as_typed() {
        for words in [
            &["datum", "mood", "switch", "happy"][..],
            &["datum", "work", "end"],
            &["datum", "mood", "tail"],
        ] {
            let (argv, _) = expand_argv(v(words), &NoResolver).unwrap();
            assert_eq!(argv, v(words));
            let err = crate::parse_argv(&argv).unwrap_err().to_string();
            assert!(
                err.contains(&format!("unknown subcommand: '{}'", words[1])),
                "{err}"
            );
        }
    }

    #[test]
    fn switch_promote_end() {
        let (argv, _) =
            expand_argv(v(&["datum", "switch", "project", "end"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "end", "project"]));
    }

    #[test]
    fn switch_promote_stop() {
        let (argv, _) =
            expand_argv(v(&["datum", "switch", "project", "stop"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "stop", "project"]));
    }

    #[test]
    fn switch_promote_start() {
        let (argv, _) =
            expand_argv(v(&["datum", "switch", "project", "start"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "start", "project"]));
    }

    /// vividn's B9 (da-9e02u): `off` is `end`; a quoted `"off"` or
    /// `str://off` is the literal state.
    #[test]
    fn switch_promote_off_is_end() {
        let (argv, _) = expand_argv(v(&["datum", "switch", "light", "off"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "end", "light"]));
        for literal in [r#""off""#, "str://off"] {
            let words = ["datum", "switch", "light", literal];
            let (argv, _) = expand_argv(v(&words), &NoResolver).unwrap();
            assert_eq!(argv, v(&words));
        }
    }

    /// N14 (da-j1qfc): `on` is `start`, through an alias's expansion too;
    /// a quoted `"on"` or `str://on` is the literal state.
    #[test]
    fn switch_promote_on_is_start() {
        let (argv, _) = expand_argv(v(&["datum", "switch", "light", "on"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "start", "light"]));
        for literal in [r#""on""#, "str://on"] {
            let words = ["datum", "switch", "light", literal];
            let (argv, _) = expand_argv(v(&words), &NoResolver).unwrap();
            assert_eq!(argv, v(&words));
        }
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("lit".to_string(), alias("switch $1 on"));
        let (argv, _) = expand_argv(v(&["datum", "lit", "light"]), &MapResolver(&aliases)).unwrap();
        assert_eq!(argv, v(&["datum", "start", "light"]));
    }

    /// da-47ge3: the state is the second positional wherever a flag sits,
    /// as an alias's region puts a typed flag ahead of the typed state;
    /// `-I` keeps the word.
    #[test]
    fn switch_promote_finds_the_state_past_flags() {
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("proj".to_string(), alias("switch project"));
        let resolver = MapResolver(&aliases);
        for (words, want) in [
            (
                &["datum", "proj", "off", "-t", "-6"][..],
                &["datum", "end", "project", "-t", "-6"][..],
            ),
            (
                &["datum", "proj", "on", "--dry-run"],
                &["datum", "start", "project", "--dry-run"],
            ),
            (
                &["datum", "switch", "project", "-t", "-6", "k=v", "off"],
                &["datum", "end", "project", "-t", "-6", "k=v"],
            ),
            (
                &["datum", "switch", "project", "-yt", "3", "on"],
                &["datum", "start", "project", "-y", "-t", "3"],
            ),
            (
                &["datum", "proj", "-I", "off"],
                &["datum", "switch", "project", "-I", "off"],
            ),
            (
                &["datum", "switch", "project", "-t", "on"],
                &["datum", "switch", "project", "-t", "on"],
            ),
        ] {
            let (argv, _) = expand_argv(v(words), &resolver).unwrap();
            assert_eq!(argv, v(want), "{words:?}");
        }
    }

    #[test]
    fn switch_promote_preserves_trailing_args() {
        let (argv, _) = expand_argv(
            v(&["datum", "switch", "project", "end", "-k", "score=10"]),
            &NoResolver,
        )
        .unwrap();
        assert_eq!(argv, v(&["datum", "end", "project", "-k", "score=10"]));
    }

    #[test]
    fn switch_promote_skips_non_reserved_state() {
        // `switch project happy` — `happy` is not reserved, so no rewrite.
        let (argv, _) =
            expand_argv(v(&["datum", "switch", "project", "happy"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "switch", "project", "happy"]));
    }

    #[test]
    fn stacked_flags_expand() {
        let (argv, _) = expand_argv(v(&["datum", "occur", "coffee", "-yy"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "coffee", "-y", "-y"]));
    }

    #[test]
    fn stacked_with_terminal_flag() {
        // `-yyt 3` should mean `-y -y -t 3` (two days back at 3am).
        let (argv, _) =
            expand_argv(v(&["datum", "occur", "coffee", "-yyt", "3"]), &NoResolver).unwrap();
        assert_eq!(
            argv,
            v(&["datum", "occur", "coffee", "-y", "-y", "-t", "3"])
        );

        // Single stackable + terminal also works: `-yt 3` = `-y -t 3`.
        let (argv, _) = expand_argv(v(&["datum", "occur", "x", "-yt", "3"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "x", "-y", "-t", "3"]));

        // Long stacked + terminal: `-qqqd -1` = `-q -q -q -d -1`.
        let (argv, _) =
            expand_argv(v(&["datum", "occur", "x", "-qqqd", "-1"]), &NoResolver).unwrap();
        assert_eq!(
            argv,
            v(&["datum", "occur", "x", "-q", "-q", "-q", "-d", "-1"])
        );

        // Long flags untouched.
        let (argv, _) = expand_argv(v(&["datum", "occur", "x", "--help"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "x", "--help"]));

        // Non-stackable cluster left alone (parser handles): `-tD` starts
        // with a value-taking short, so it stays put and the parser reads
        // it as `-t` with attached value `D`.
        let (argv, _) = expand_argv(v(&["datum", "occur", "x", "-tD"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "x", "-tD"]));
    }

    #[test]
    fn switch_bundle_with_multichar_remainder_splits_off_positional() {
        // `-qq10` is NOT `-q`: `qq` are two real quick flags and the trailing
        // `10` is a standalone positional (rejected downstream by the keyless-arg
        // check), not an attached value silently swallowed by `-q`.
        let (argv, _) = expand_argv(v(&["datum", "occur", "x", "-qq10"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "x", "-q", "-q", "10"]));

        // Same shape with `-y`: `-yy2024` → `-y -y 2024`.
        let (argv, _) = expand_argv(v(&["datum", "occur", "x", "-yy2024"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "x", "-y", "-y", "2024"]));
    }

    #[test]
    fn value_terminal_takes_the_rest_of_the_cluster() {
        // da-dzxqb: as getopt, the first value-taking letter takes the rest
        // of the token: `-yt20` is `-y -t20`, which the parser reads as
        // `-t 20`.
        for (cluster, want) in [
            ("-yt20", &["-y", "-t20"][..]),
            ("-yt20:30", &["-y", "-t20:30"]),
            ("-yyt9am", &["-y", "-y", "-t9am"]),
            ("-ytt", &["-y", "-t", "-1"]),
            ("-yx20", &["-y", "-x20"]),
        ] {
            let (argv, _) = expand_argv(v(&["datum", "occur", "x", cluster]), &NoResolver).unwrap();
            assert_eq!(argv[3..], v(want)[..], "{cluster}");
        }
    }

    #[test]
    fn switch_bundle_with_value_terminal_expands() {
        // da-gq3x: `-SR key rest...` should split so `-R` consumes `key`
        // and the remaining positionals fall through to the parser. The
        // pre-pass only does the split; the data_args layer routes the
        // remainder.
        let (argv, _) = expand_argv(
            v(&["datum", "occur", "x", "-SR", "notes", "rest", "args"]),
            &NoResolver,
        )
        .unwrap();
        assert_eq!(
            argv,
            v(&["datum", "occur", "x", "-S", "-R", "notes", "rest", "args"])
        );

        // `-CR field rest...` — `-C` is a switch, `-R` is the terminal.
        let (argv, _) = expand_argv(
            v(&["datum", "occur", "x", "-CR", "notes", "rest"]),
            &NoResolver,
        )
        .unwrap();
        assert_eq!(
            argv,
            v(&["datum", "occur", "x", "-C", "-R", "notes", "rest"])
        );
    }

    #[test]
    fn all_switch_bundle_expands() {
        // `-SC` → `-S -C`, `-ST` → `-S -T`, `-yS` → `-y -S`. Mixing the
        // existing count-stackable shorts with new boolean switches works.
        let (argv, _) = expand_argv(v(&["datum", "occur", "x", "-SC"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "x", "-S", "-C"]));

        let (argv, _) = expand_argv(v(&["datum", "occur", "x", "-ST"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "x", "-S", "-T"]));

        let (argv, _) = expand_argv(v(&["datum", "occur", "x", "-yS"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "x", "-y", "-S"]));
    }

    #[test]
    fn t_flag_recent_past_shorthand() {
        // `-tt` = 1 min ago → `-t -1`.
        let (argv, _) = expand_argv(v(&["datum", "occur", "x", "-tt"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "x", "-t", "-1"]));

        // `-ttt` = 2 min ago → `-t -2`.
        let (argv, _) = expand_argv(v(&["datum", "occur", "x", "-ttt"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "x", "-t", "-2"]));

        // `-tttt` = 3 min ago → `-t -3`.
        let (argv, _) = expand_argv(v(&["datum", "occur", "x", "-tttt"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "x", "-t", "-3"]));

        // `-tqtt` = q+t+t = 7 min ago → `-t -7`.
        let (argv, _) = expand_argv(v(&["datum", "occur", "x", "-tqtt"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "x", "-t", "-7"]));

        // Trailing args follow the rewritten pair untouched.
        let (argv, _) =
            expand_argv(v(&["datum", "occur", "x", "-tqtt", "-k", "n"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "x", "-t", "-7", "-k", "n"]));

        // Bare `-t` is untouched (still consumes its positional value).
        let (argv, _) = expand_argv(v(&["datum", "occur", "x", "-t", "3"]), &NoResolver).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "x", "-t", "3"]));

        // `-qqqt` keeps the existing stackable+terminal split — leading `q`s
        // make this a `-q*` cluster, not the `-t<t|q>+` form.
        let (argv, _) =
            expand_argv(v(&["datum", "occur", "x", "-qqqt", "3"]), &NoResolver).unwrap();
        assert_eq!(
            argv,
            v(&["datum", "occur", "x", "-q", "-q", "-q", "-t", "3"])
        );
    }

    #[test]
    fn map_resolver_expansion() {
        // `add` sinks the trailing positional (occur has no value slot
        // — a bare positional there is excess, same as the direct form).
        let mut aliases = std::collections::HashMap::new();
        aliases.insert(
            "c".to_string(),
            ResolvedAlias {
                expands_to: "add coffee".to_string(),
                tokens: v(&["add", "coffee"]),
            },
        );
        let (argv, chain) = expand_argv(v(&["datum", "c", "2"]), &MapResolver(&aliases)).unwrap();
        assert_eq!(argv, v(&["datum", "add", "coffee", "2"]));
        assert_eq!(chain.len(), 1);
        assert_eq!(chain[0].name, "c");
        assert_eq!(chain[0].expansion, "add coffee");
    }

    #[test]
    fn bare_occur_alias_trailing_positional_is_excess() {
        // vividn, 2026-06-04: there is no occur value slot — `c 2` with
        // c = "occur coffee" errors at the region walk with the same
        // ExtraData the direct `occur coffee 2` raises downstream.
        let mut aliases = std::collections::HashMap::new();
        aliases.insert(
            "c".to_string(),
            ResolvedAlias {
                expands_to: "occur coffee".to_string(),
                tokens: v(&["occur", "coffee"]),
            },
        );
        let err = expand_argv(v(&["datum", "c", "2"]), &MapResolver(&aliases)).unwrap_err();
        assert!(
            matches!(err, crate::error::ParseError::ExtraData(ref t) if t == &vec!["2".to_string()]),
            "exact excess payload must match the direct form: {err:?}"
        );
    }

    #[test]
    fn trailing_typed_group_rides_outside_the_wrapper() {
        // Copilot review on PR #49: a typed `(` in the call-site
        // trailing starts new grouped sides — never trailing args — so
        // the own-trailing capture stops there and the typed group's
        // structure survives outside the emitted wrapper.
        let mut aliases = std::collections::HashMap::new();
        aliases.insert(
            "c".to_string(),
            ResolvedAlias {
                expands_to: "occur coffee".to_string(),
                tokens: v(&["occur", "coffee"]),
            },
        );
        let (argv, _) = try_expand_alias(
            v(&["datum", "c", "(", "occur", "b", ",,", "t=1", ")"]),
            &MapResolver(&aliases),
        )
        .unwrap();
        assert_eq!(
            argv,
            v(&[
                "datum", "(", "occur", "coffee", ",,", ")", // wrapper, empty own-trailing
                "(", "occur", "b", ",,", "t=1", ")" // typed group, intact
            ])
        );
    }

    fn alias(expands_to: &str) -> ResolvedAlias {
        ResolvedAlias {
            expands_to: expands_to.to_string(),
            tokens: shell_split(expands_to),
        }
    }

    /// A field's own word is its alias and the words after it are the
    /// alias's (da-z5vek): `mood switch sad` is `switch mood switch sad`,
    /// as `m switch sad` is with `m` → `switch mood`, never `switch mood sad`.
    #[test]
    fn a_command_after_an_alias_is_the_alias_words() {
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("m".to_string(), alias("switch mood"));
        aliases.insert("mood".to_string(), alias("switch mood"));
        for (call, want) in [
            (&["m", "tail"][..], &["switch", "mood", "tail"][..]),
            (&["mood", "tail"], &["switch", "mood", "tail"]),
            (
                &["mood", "switch", "sad"],
                &["switch", "mood", "switch", "sad"],
            ),
        ] {
            let argv = [&["datum"], call].concat();
            let (out, _) = expand_argv(v(&argv), &MapResolver(&aliases)).unwrap();
            assert_eq!(out, v(&[&["datum"], want].concat()), "{call:?}");
        }
    }

    #[test]
    fn placeholder_basic_dollar_one() {
        // `chore` → `alias set $1 "occur -k next_date done=true $1"`
        // `datum chore laundry` → `datum alias set laundry "occur -k next_date done=true laundry"`
        let mut aliases = std::collections::HashMap::new();
        aliases.insert(
            "chore".to_string(),
            alias("alias set $1 \"occur -k next_date done=true $1\""),
        );
        let (argv, chain) =
            expand_argv(v(&["datum", "chore", "laundry"]), &MapResolver(&aliases)).unwrap();
        assert_eq!(
            argv,
            v(&[
                "datum",
                "alias",
                "set",
                "laundry",
                "occur -k next_date done=true laundry",
            ])
        );
        assert_eq!(chain.len(), 1);
        assert_eq!(chain[0].name, "chore");
        // Substituted form, not the original. Tokens with whitespace get re-quoted.
        assert!(
            chain[0].expansion.contains("laundry"),
            "expansion records substituted form: {}",
            chain[0].expansion
        );
        assert!(!chain[0].expansion.contains("$1"));
    }

    #[test]
    fn placeholder_multiple_positionals() {
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("pair".to_string(), alias("note word src=$1 tgt=$2"));
        let (argv, _) = expand_argv(
            v(&["datum", "pair", "pt", "en", "extra"]),
            &MapResolver(&aliases),
        )
        .unwrap();
        // $1=pt, $2=en consumed; "extra" passes through as trailing arg.
        assert_eq!(
            argv,
            v(&["datum", "note", "word", "src=pt", "tgt=en", "extra"])
        );
    }

    #[test]
    fn placeholder_repeated_reference_consumes_once() {
        // $1 appears twice but only consumes one positional arg; the
        // leftover Y sinks into add's remainder (occur would reject it
        // as excess — no value slot).
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("dup".to_string(), alias("add $1 also=$1"));
        let (argv, _) =
            expand_argv(v(&["datum", "dup", "X", "Y"]), &MapResolver(&aliases)).unwrap();
        assert_eq!(argv, v(&["datum", "add", "X", "also=X", "Y"]));
    }

    #[test]
    fn placeholder_braced_form() {
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("br".to_string(), alias("occur ${1}_thing"));
        let (argv, _) = expand_argv(v(&["datum", "br", "foo"]), &MapResolver(&aliases)).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "foo_thing"]));
    }

    #[test]
    fn placeholder_missing_arg_errors() {
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("chore".to_string(), alias("alias set $1 \"x $1\""));
        let err = expand_argv(v(&["datum", "chore"]), &MapResolver(&aliases)).unwrap_err();
        let msg = format!("{err}");
        assert!(
            msg.contains("chore"),
            "msg should mention alias name: {msg}"
        );
        assert!(msg.contains("$1"), "msg should mention placeholder: {msg}");
    }

    #[test]
    fn placeholder_no_substitution_preserves_raw_expansion() {
        // No placeholders → chain expansion is the raw expands_to string,
        // matching pre-feature behavior.
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("vbp".to_string(), alias("note word srcLang=pt pos=verb"));
        let (_, chain) =
            expand_argv(v(&["datum", "vbp", "correr"]), &MapResolver(&aliases)).unwrap();
        assert_eq!(chain[0].expansion, "note word srcLang=pt pos=verb");
    }

    #[test]
    fn placeholder_two_digit_index() {
        // ${10} should resolve to the 10th positional. Greedy digit match.
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("ten".to_string(), alias("occur ${10}"));
        let args: Vec<&str> = vec![
            "datum", "ten", "1", "2", "3", "4", "5", "6", "7", "8", "9", "X",
        ];
        let (argv, _) = expand_argv(v(&args), &MapResolver(&aliases)).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "X"]));
    }

    #[test]
    fn placeholder_dollar_zero_left_literal() {
        // $0 has no positional meaning — left as literal text.
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("z".to_string(), alias("occur $0"));
        let (argv, _) = expand_argv(v(&["datum", "z"]), &MapResolver(&aliases)).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "$0"]));
    }

    #[test]
    fn cycle_two_alias() {
        // a → b, b → a — must error, not stack-overflow or silently
        // truncate at MAX_ALIAS_HOPS.
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("a".to_string(), alias("b"));
        aliases.insert("b".to_string(), alias("a"));
        let err = expand_argv(v(&["datum", "a"]), &MapResolver(&aliases)).unwrap_err();
        match err {
            crate::error::ParseError::AliasCycle(path) => {
                assert_eq!(path, v(&["a", "b", "a"]));
            }
            other => panic!("expected AliasCycle, got {other:?}"),
        }
    }

    #[test]
    fn cycle_self_reference() {
        // a → a: its own name inside it skips the alias (da-zhlz0), and
        // with no field `a` the word is left for the parser to refuse.
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("a".to_string(), alias("a"));
        let (argv, _) = expand_argv(v(&["datum", "a"]), &MapResolver(&aliases)).unwrap();
        assert!(!argv.iter().any(|t| t.starts_with('\\')), "{argv:?}");
        let err = crate::parse_argv(&argv).unwrap_err();
        assert!(err.to_string().contains("'a'"), "{err}");
    }

    #[test]
    fn cycle_three_alias() {
        // a → b → c → a.
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("a".to_string(), alias("b"));
        aliases.insert("b".to_string(), alias("c"));
        aliases.insert("c".to_string(), alias("a"));
        let err = expand_argv(v(&["datum", "a"]), &MapResolver(&aliases)).unwrap_err();
        match err {
            crate::error::ParseError::AliasCycle(path) => {
                assert_eq!(path, v(&["a", "b", "c", "a"]));
            }
            other => panic!("expected AliasCycle, got {other:?}"),
        }
    }

    #[test]
    fn cycle_mid_chain() {
        // a → b → c → b — cycle that doesn't revisit the start.
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("a".to_string(), alias("b"));
        aliases.insert("b".to_string(), alias("c"));
        aliases.insert("c".to_string(), alias("b"));
        let err = expand_argv(v(&["datum", "a"]), &MapResolver(&aliases)).unwrap_err();
        match err {
            crate::error::ParseError::AliasCycle(path) => {
                assert_eq!(path, v(&["a", "b", "c", "b"]));
            }
            other => panic!("expected AliasCycle, got {other:?}"),
        }
    }

    #[test]
    fn cycle_error_message_renders_arrow_path() {
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("a".to_string(), alias("b"));
        aliases.insert("b".to_string(), alias("a"));
        let err = expand_argv(v(&["datum", "a"]), &MapResolver(&aliases)).unwrap_err();
        let msg = format!("{err}");
        assert!(
            msg.contains("Alias cycle"),
            "msg should label the failure: {msg}"
        );
        assert!(
            msg.contains("a → b → a"),
            "msg should render the path: {msg}"
        );
    }

    #[test]
    fn no_cycle_when_chain_terminates_at_subcommand() {
        // a → b → occur ... — legitimate two-step expansion, no cycle.
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("a".to_string(), alias("b"));
        aliases.insert("b".to_string(), alias("occur coffee"));
        let (argv, chain) = expand_argv(v(&["datum", "a"]), &MapResolver(&aliases)).unwrap();
        assert_eq!(argv, v(&["datum", "occur", "coffee"]));
        assert_eq!(chain.len(), 2);
        assert_eq!(chain[0].name, "a");
        assert_eq!(chain[1].name, "b");
    }

    #[test]
    fn cycle_through_placeholder_substitution() {
        // a → "b $1", b → "a $1" — placeholders consume positional args
        // but argv[1] still cycles between a and b.
        let mut aliases = std::collections::HashMap::new();
        aliases.insert("a".to_string(), alias("b $1"));
        aliases.insert("b".to_string(), alias("a $1"));
        let err = expand_argv(v(&["datum", "a", "x"]), &MapResolver(&aliases)).unwrap_err();
        assert!(matches!(err, crate::error::ParseError::AliasCycle(_)));
    }
}
