use super::core::*;
use crate::cli::*;
use crate::error::{ParseError, Result};
use crate::input::Show;

/// The command's name, said once (da-ez40f): `spec` until da-a4ptr.
pub const SETUP: &str = "setup";

/// `setup [FIELD] [CHANGES]` (da-ez40f). No field is the listing, a field
/// alone its spec, a field with flags a change, and `--delete` the field's
/// spec document gone.
pub(crate) fn parse_spec_cmd(tail: &[&str]) -> Result<SpecCommand> {
    if tail.contains(&"--premade") {
        return match tail {
            ["--premade"] => Ok(SpecCommand::Premade {
                show: Show::Default,
            }),
            _ => Err(ParseError::InvalidArg(format!(
                "--premade takes nothing else: `{SETUP} --premade`, `--json` for the whole file"
            ))),
        };
    }
    let delete = tail.contains(&"--delete");
    let tail: Vec<&str> = tail.iter().copied().filter(|t| *t != "--delete").collect();
    let (mut out, flagged, named) = parse_spec_set(&tail, false)?;
    if named && !out.list_tags.is_empty() {
        return Err(gone_list("tag", "T", "--tags a,b"));
    }
    let field = out.field.clone();
    match (!named, flagged, delete) {
        (false, false, true) => Ok(SpecCommand::Delete {
            field,
            show: Show::Default,
        }),
        (_, _, true) => Err(ParseError::InvalidArg(format!(
            "--delete takes the field alone: `{SETUP} <FIELD> --delete`"
        ))),
        (false, false, false) => Ok(SpecCommand::Show {
            field,
            show: Show::Default,
        }),
        (false, true, false) => {
            // Declaring a field is the one place a name is chosen, so it is
            // the place to refuse a name nothing can log to (da-b049).
            // Logging stays permissive, and so do reading and deleting: a
            // bad name already in a database can still be put right.
            match (
                crate::field_name::check_declared(&field),
                crate::field_name::several_fields(SETUP, &field),
            ) {
                (Err(ParseError::InvalidArg(rule)), Some(say)) => {
                    Err(ParseError::InvalidArg(format!("{rule}. {say}")))
                }
                (checked, _) => checked,
            }?;
            Ok(SpecCommand::Set(Box::new(out)))
        }
        (true, _, false) => {
            let mut tags = std::mem::take(&mut out.list_tags);
            if out != SpecSetArgs::default() {
                return Err(ParseError::MissingRequiredKey("<FIELD>".to_string()));
            }
            if tags.len() > 1 {
                return Err(ParseError::InvalidArg(format!(
                    "`{SETUP}` lists by one --tag"
                )));
            }
            Ok(SpecCommand::List { tag: tags.pop() })
        }
    }
}

/// The `--glyph` flags, renamed `--symbol` (da-yc5vi): refused, naming
/// the new one.
const GLYPH_FLAGS: [&str; 6] = [
    "glyph",
    "state-glyph",
    "glyph-by",
    "glyph-map",
    "glyph-scale",
    "glyph-aspect",
];

fn refuse_glyph_flag(split: &FlagSplit) -> Result<()> {
    match split {
        FlagSplit::Long(n) | FlagSplit::LongAttached(n, _) if GLYPH_FLAGS.contains(n) => Err(
            ParseError::InvalidArg(format!("--{n} is now --{}", n.replace("glyph", "symbol"))),
        ),
        _ => Ok(()),
    }
}

/// The flags of a change and the field they change, whether a flag was
/// given, and whether a field was.
pub(crate) fn parse_spec_set(tail: &[&str], timed: bool) -> Result<(SpecSetArgs, bool, bool)> {
    let mut out = SpecSetArgs::default();
    let mut pos: Vec<&str> = Vec::new();
    // `track` / `ignore`'s time flags (da-l0we0), which are no change to
    // the spec, so not counted as one.
    let times = if timed {
        super::flag::moment_time_flags(|t: &mut crate::input::TimeArgs| t)
    } else {
        Vec::new()
    };
    let mut time_words = 0;
    let mut i = 0;
    while i < tail.len() {
        if let Some(ni) = walk_registry(tail, i, &mut out.time, &times)? {
            time_words += ni - i;
            i = ni;
            continue;
        }
        let tok = tail[i];
        let split = split_flag(tok);
        refuse_glyph_flag(&split)?;
        match split {
            FlagSplit::Positional(s) => {
                pos.push(s);
                i += 1;
            }
            FlagSplit::Long("from-json") => {
                let (v, ni) = take_value(tail, i, None, "--from-json")?;
                out.from_json = Some(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("from-json", v) => {
                out.from_json = Some(v.to_string());
                i += 1;
            }
            // The field's kind: `--kind`, `--as` its short form, and the
            // old `--verb` (da-gpz6m).
            FlagSplit::Long(name @ ("kind" | "as" | "verb")) => {
                let (v, ni) = take_value(tail, i, None, &format!("--{name}"))?;
                out.verb = Some(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("kind" | "as" | "verb", v) => {
                out.verb = Some(v.to_string());
                i += 1;
            }
            // da-c8mh: the flag is `--verb`. The old spelling is an error
            // that names the new one rather than a silent no-op.
            FlagSplit::Long("default-verb") | FlagSplit::LongAttached("default-verb", _) => {
                return Err(renamed_default_verb())
            }
            // da-f9bky: a list takes three operations, and the flag that
            // replaced it names them.
            FlagSplit::Long("state") | FlagSplit::LongAttached("state", _) => {
                return Err(gone_list("state", "S", "--states a,b,c"))
            }
            FlagSplit::Long(f @ ("states" | "tags")) => {
                let (v, ni) = take_value(tail, i, None, &format!("--{f}"))?;
                *if f == "states" {
                    &mut out.states
                } else {
                    &mut out.tags
                } = Some(names(v));
                i = ni;
            }
            FlagSplit::LongAttached(f @ ("states" | "tags"), v) => {
                *if f == "states" {
                    &mut out.states
                } else {
                    &mut out.tags
                } = Some(names(v));
                i += 1;
            }
            FlagSplit::Long(
                f @ ("add-state" | "remove-state" | "archive-state" | "add-tag" | "remove-tag"
                | "remove-key"),
            ) => {
                let (v, ni) = take_value(tail, i, None, &format!("--{f}"))?;
                list_op(&mut out, f, v);
                i = ni;
            }
            FlagSplit::LongAttached(
                f @ ("add-state" | "remove-state" | "archive-state" | "add-tag" | "remove-tag"
                | "remove-key"),
                v,
            ) => {
                list_op(&mut out, f, v);
                i += 1;
            }
            FlagSplit::Long("color") => {
                let (v, ni) = take_value(tail, i, None, "--color")?;
                out.color = Some(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("color", v) => {
                out.color = Some(v.to_string());
                i += 1;
            }
            FlagSplit::Long("state-color") => {
                let (v, ni) = take_value(tail, i, None, "--state-color")?;
                out.state_colors.push(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("state-color", v) => {
                out.state_colors.push(v.to_string());
                i += 1;
            }
            FlagSplit::Long("state-description") => {
                let (v, ni) = take_value(tail, i, None, "--state-description")?;
                out.state_descriptions.push(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("state-description", v) => {
                out.state_descriptions.push(v.to_string());
                i += 1;
            }
            FlagSplit::Long("state-key") => {
                let (v, ni) = take_value(tail, i, None, "--state-key")?;
                out.state_keys.push(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("state-key", v) => {
                out.state_keys.push(v.to_string());
                i += 1;
            }
            FlagSplit::Long("state-lookup-field") => {
                let (v, ni) = take_value(tail, i, None, "--state-lookup-field")?;
                out.state_lookup_field = Some(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("state-lookup-field", v) => {
                out.state_lookup_field = Some(v.to_string());
                i += 1;
            }
            FlagSplit::Long("id-template") => {
                let (v, ni) = take_value(tail, i, None, "--id-template")?;
                out.id_template = Some(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("id-template", v) => {
                out.id_template = Some(v.to_string());
                i += 1;
            }
            FlagSplit::Long("description") => {
                let (v, ni) = take_value(tail, i, None, "--description")?;
                out.description = Some(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("description", v) => {
                out.description = Some(v.to_string());
                i += 1;
            }
            FlagSplit::Long("track") => {
                out.track = true;
                i += 1;
            }
            FlagSplit::Long("ignore") => {
                out.ignore = true;
                i += 1;
            }
            FlagSplit::Long("id-key") | FlagSplit::Short('K') => {
                let (v, ni) = take_value(tail, i, None, "--id-key")?;
                out.id_keys.push(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("id-key", v) | FlagSplit::ShortAttached('K', v) => {
                out.id_keys.push(v.to_string());
                i += 1;
            }
            FlagSplit::Long("data-key") | FlagSplit::Short('k') => {
                let (v, ni) = take_value(tail, i, None, "--data-key")?;
                out.data_keys.push(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("data-key", v) | FlagSplit::ShortAttached('k', v) => {
                out.data_keys.push(v.to_string());
                i += 1;
            }
            FlagSplit::Long("assign") => {
                let (v, ni) = take_value(tail, i, None, "--assign")?;
                out.assign.push(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("assign", v) => {
                out.assign.push(v.to_string());
                i += 1;
            }
            FlagSplit::Long("id-assign") => {
                let (v, ni) = take_value(tail, i, None, "--id-assign")?;
                out.id_assign.push(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("id-assign", v) => {
                out.id_assign.push(v.to_string());
                i += 1;
            }
            FlagSplit::Long("state-assign") => {
                let (v, ni) = take_value(tail, i, None, "--state-assign")?;
                out.state_assign.push(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("state-assign", v) => {
                out.state_assign.push(v.to_string());
                i += 1;
            }
            FlagSplit::Long("take-word") => {
                let (v, ni) = take_value(tail, i, None, "--take-word")?;
                out.take_words.push(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("take-word", v) => {
                out.take_words.push(v.to_string());
                i += 1;
            }
            FlagSplit::Long("leave-word") => {
                let (v, ni) = take_value(tail, i, None, "--leave-word")?;
                out.leave_words.push(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("leave-word", v) => {
                out.leave_words.push(v.to_string());
                i += 1;
            }
            FlagSplit::Long("no-autoalias") => {
                out.no_autoalias = Some(true);
                i += 1;
            }
            FlagSplit::Long("autoalias") => {
                out.no_autoalias = Some(false);
                i += 1;
            }
            FlagSplit::Long("anchorable") => {
                out.anchorable = Some(true);
                i += 1;
            }
            FlagSplit::Long("not-anchorable") => {
                out.anchorable = Some(false);
                i += 1;
            }
            FlagSplit::Long("only-listed-keys") => {
                out.only_listed_keys = Some(true);
                i += 1;
            }
            FlagSplit::Long("any-keys") => {
                out.only_listed_keys = Some(false);
                i += 1;
            }
            FlagSplit::Long("only-listed-states") => {
                out.only_listed_states = Some(true);
                i += 1;
            }
            FlagSplit::Long("any-states") => {
                out.only_listed_states = Some(false);
                i += 1;
            }
            FlagSplit::Long("remainder") | FlagSplit::Short('R') => {
                let (v, ni) = take_value(tail, i, None, "--remainder")?;
                out.remainder = Some(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("remainder", v) | FlagSplit::ShortAttached('R', v) => {
                out.remainder = Some(v.to_string());
                i += 1;
            }
            FlagSplit::Long("string-remainder") | FlagSplit::Short('S') => {
                out.string_remainder = true;
                i += 1;
            }
            FlagSplit::Long("comment-remainder") | FlagSplit::Short('C') => {
                out.comment_remainder = true;
                i += 1;
            }
            FlagSplit::Long("never-false") => {
                out.never_false = Some(true);
                i += 1;
            }
            FlagSplit::Long("allow-false") => {
                out.never_false = Some(false);
                i += 1;
            }
            FlagSplit::Long("hide") => {
                out.hide = Some(true);
                i += 1;
            }
            FlagSplit::Long("draw") => {
                out.hide = Some(false);
                i += 1;
            }
            FlagSplit::Long("auto-setup") => {
                let (v, ni) = take_value(tail, i, None, "--auto-setup")?;
                out.auto_setup = Some(parse_auto_setup(v)?);
                i = ni;
            }
            FlagSplit::LongAttached("auto-setup", v) => {
                out.auto_setup = Some(parse_auto_setup(v)?);
                i += 1;
            }
            FlagSplit::Long("conflict") => {
                let (v, ni) = take_value(tail, i, None, "--conflict")?;
                out.conflict = Some(parse_field_conflict(v)?);
                i = ni;
            }
            FlagSplit::LongAttached("conflict", v) => {
                out.conflict = Some(parse_field_conflict(v)?);
                i += 1;
            }
            FlagSplit::Long("key-conflict") => {
                let (v, ni) = take_value(tail, i, None, "--key-conflict")?;
                out.key_conflicts.push(parse_key_conflict(v)?);
                i = ni;
            }
            FlagSplit::LongAttached("key-conflict", v) => {
                out.key_conflicts.push(parse_key_conflict(v)?);
                i += 1;
            }
            FlagSplit::Long(
                f @ ("y" | "height" | "relative-to" | "anchor-pos" | "anchor-size" | "labels"
                | "key-type" | "key-order"),
            ) => {
                let (v, ni) = take_value(tail, i, None, &format!("--{f}"))?;
                page_flag(&mut out, f, v)?;
                i = ni;
            }
            FlagSplit::LongAttached(
                f @ ("y" | "height" | "relative-to" | "anchor-pos" | "anchor-size" | "labels"
                | "key-type" | "key-order"),
                v,
            ) => {
                page_flag(&mut out, f, v)?;
                i += 1;
            }
            FlagSplit::Long("z-index") => {
                let (v, ni) = take_value(tail, i, None, "--z-index")?;
                out.z_index = Some(parse_position_f64(v, "--z-index")?);
                i = ni;
            }
            FlagSplit::LongAttached("z-index", v) => {
                out.z_index = Some(parse_position_f64(v, "--z-index")?);
                i += 1;
            }
            // The listing's filter: `setup --tag T`.
            FlagSplit::Long("tag") => {
                let (v, ni) = take_value(tail, i, None, "--tag")?;
                out.list_tags.push(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("tag", v) => {
                out.list_tags.push(v.to_string());
                i += 1;
            }
            FlagSplit::Long("symbol") => {
                let (v, ni) = take_value(tail, i, None, "--symbol")?;
                out.symbol = Some(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("symbol", v) => {
                out.symbol = Some(v.to_string());
                i += 1;
            }
            FlagSplit::Long("state-symbol") => {
                let (v, ni) = take_value(tail, i, None, "--state-symbol")?;
                out.state_symbols.push(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("state-symbol", v) => {
                out.state_symbols.push(v.to_string());
                i += 1;
            }
            FlagSplit::Long("symbol-by") => {
                let (v, ni) = take_value(tail, i, None, "--symbol-by")?;
                out.symbol_by = Some(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("symbol-by", v) => {
                out.symbol_by = Some(v.to_string());
                i += 1;
            }
            FlagSplit::Long("symbol-map") => {
                let (v, ni) = take_value(tail, i, None, "--symbol-map")?;
                out.symbol_map.push(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("symbol-map", v) => {
                out.symbol_map.push(v.to_string());
                i += 1;
            }
            FlagSplit::Long("icon") => {
                let (v, ni) = take_value(tail, i, None, "--icon")?;
                out.icon = Some(v.to_string());
                i = ni;
            }
            FlagSplit::LongAttached("icon", v) => {
                out.icon = Some(v.to_string());
                i += 1;
            }
            FlagSplit::Long("symbol-scale") => {
                let (v, ni) = take_value(tail, i, None, "--symbol-scale")?;
                out.symbol_scale = Some(parse_factor(v, "--symbol-scale")?);
                i = ni;
            }
            FlagSplit::LongAttached("symbol-scale", v) => {
                out.symbol_scale = Some(parse_factor(v, "--symbol-scale")?);
                i += 1;
            }
            FlagSplit::Long("symbol-aspect") => {
                let (v, ni) = take_value(tail, i, None, "--symbol-aspect")?;
                out.symbol_aspect = Some(parse_factor(v, "--symbol-aspect")?);
                i = ni;
            }
            FlagSplit::LongAttached("symbol-aspect", v) => {
                out.symbol_aspect = Some(parse_factor(v, "--symbol-aspect")?);
                i += 1;
            }
            // `-weird` is a field name someone typed, not a flag they
            // misspelled: a leading dash is the only reason it reaches
            // here, and the field slot is still empty. Report the
            // field-name rule so the terminal refuses it the same way the
            // (+) form does — otherwise the three bad names of da-b049 go
            // on failing in three different ways. A `--long` token is a
            // real flag typo and keeps its own message.
            f if pos.is_empty() && !tok.starts_with("--") => {
                crate::field_name::check(tok)?;
                return Err(unknown_flag(f));
            }
            f => return Err(unknown_flag(f)),
        }
    }
    // The spec body used to be `--json <JSON>`; da-qt6z made `--json` the
    // global `--show json`, which takes no value — so the old spelling
    // leaves the body standing here as a second positional. Say where it
    // went rather than drop it on the floor.
    if let Some(extra) = pos.get(1) {
        if extra.trim_start().starts_with('{') {
            return Err(ParseError::InvalidArg(format!(
                "{SETUP}: the spec body is `--from-json <JSON>` now — `--json` \
                 is the global `--show json`, so '{extra}' arrived as an argument"
            )));
        }
        return Err(ParseError::InvalidArg(format!(
            "unexpected argument: '{extra}'"
        )));
    }
    super::track_ignore::check_remainder_route(
        out.remainder.is_some(),
        out.string_remainder,
        out.comment_remainder,
    )?;
    out.field = pos.first().map(|f| f.to_string()).unwrap_or_default();
    Ok((out, tail.len() > pos.len() + time_words, !pos.is_empty()))
}

/// `--state` and a field's `--tag`, which replaced the list (da-f9bky).
pub(crate) fn gone_list(flag: &str, name: &str, whole: &str) -> ParseError {
    ParseError::InvalidArg(format!(
        "--{flag} is gone: --add-{flag} {name}, --remove-{flag} {name}, or {whole} for the whole list"
    ))
}

/// `--states a, b,c`'s names (da-f9bky): split on commas, spaces trimmed,
/// so `''` is none. A comma a name holds is written `\,`.
fn names(v: &str) -> Vec<String> {
    v.replace("\\,", "\0")
        .split(',')
        .map(|n| n.trim().replace('\0', ","))
        .filter(|n| !n.is_empty())
        .collect()
}

/// A lane's place, its marks' labels and its keys' types and order: the flags
/// datum.day's field page writes (da_xf1obsvv).
fn page_flag(out: &mut SpecSetArgs, flag: &str, v: &str) -> Result<()> {
    let number = || parse_position_f64(v, &format!("--{flag}"));
    let clearable = || (!v.is_empty()).then(number).transpose();
    match flag {
        "y" => out.y = Some(clearable()?),
        "height" => out.height = Some(clearable()?),
        "relative-to" => out.relative_to = Some(v.to_string()),
        "anchor-pos" => out.anchor_pos = Some(number()?),
        "anchor-size" => out.anchor_size = Some(number()?),
        "labels" => out.labels = Some(names(v)),
        "key-type" => out.key_types.push(v.to_string()),
        // `key-order`, the last its caller matches.
        _ => out.key_order = Some(names(v)),
    }
    Ok(())
}

/// One `--add-…` / `--remove-…`: its names onto the list it adds or removes.
fn list_op(out: &mut SpecSetArgs, flag: &str, v: &str) {
    let list = match flag {
        "add-state" => &mut out.add_states,
        "remove-state" => &mut out.remove_states,
        "archive-state" => &mut out.archive_states,
        "add-tag" => &mut out.add_tags,
        "remove-tag" => &mut out.remove_tags,
        _ => return out.remove_keys.push(v.to_string()),
    };
    list.extend(names(v));
}

/// `--auto-setup`'s value: `true`, `false`, or `''` to clear it.
fn parse_auto_setup(s: &str) -> Result<Option<bool>> {
    match s {
        "" => Ok(None),
        "true" => Ok(Some(true)),
        "false" => Ok(Some(false)),
        _ => Err(ParseError::InvalidArg(format!(
            "--auto-setup expects true, false or '' (clears it), got '{s}'"
        ))),
    }
}

/// `setup --conflict`'s value (da-wudrc): how a log colliding with one of
/// the field's entries resolves, or `''` to clear it (update again).
fn parse_field_conflict(s: &str) -> Result<Option<ConflictStrategyArg>> {
    match s {
        "" => Ok(None),
        _ => parse_conflict_strategy("conflict", &["replace", "update", "merge", "refuse"], s)
            .map(Some),
    }
}

/// `setup --key-conflict KEY=S` (da-c2nwv): one data key's own strategy,
/// `KEY=` clearing it.
fn parse_key_conflict(s: &str) -> Result<(String, Option<ConflictStrategyArg>)> {
    s.split_once('=')
        .filter(|(key, _)| !key.is_empty())
        .and_then(|(key, v)| Some((key.to_string(), parse_field_conflict(v).ok()?)))
        .ok_or_else(|| {
            ParseError::InvalidArg(format!(
                "--key-conflict expects KEY=replace|update|merge|refuse (KEY= clears it), got '{s}'"
            ))
        })
}

/// A size factor (da-c05v1): a number above zero.
fn parse_factor(s: &str, flag: &str) -> Result<f64> {
    match parse_position_f64(s, flag)? {
        n if n > 0.0 && n.is_finite() => Ok(n),
        _ => Err(ParseError::InvalidArg(format!(
            "{flag} expects a number above 0, got '{s}'"
        ))),
    }
}

pub(crate) fn parse_position_f64(s: &str, flag: &str) -> Result<f64> {
    s.parse::<f64>()
        .map_err(|_| ParseError::InvalidArg(format!("{flag} expects a number, got '{s}'")))
}
