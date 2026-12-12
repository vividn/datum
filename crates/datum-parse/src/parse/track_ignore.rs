use super::core::*;
use crate::cli::*;
use crate::error::{ParseError, Result};

/// `track F [CHANGES]` is `setup F [CHANGES] --track`, and `ignore` the same
/// with `--ignore` (da-ijf3p): `setup`'s flags, and none of their own.
pub(crate) fn parse_status(tail: &[&str], track: bool) -> Result<Box<SpecSetArgs>> {
    let (mut out, flagged, named) = super::spec::parse_spec_set(tail, true)?;
    if !named {
        return Err(ParseError::MissingRequiredKey("<FIELD>".to_string()));
    }
    if !out.list_tags.is_empty() {
        return Err(super::spec::gone_list("tag", "T", "--tags a,b"));
    }
    // A change declares the field, as `setup`'s does (da-b049); a bare
    // `track` or `ignore` of a bad name already in the database still puts
    // it right. `a,b` is a list, each name held to the rule alone, and an
    // empty one is none (da-klzka).
    for name in out.field.split(',') {
        if flagged || name.is_empty() {
            crate::field_name::check(name)?;
        }
    }
    out.track |= track;
    out.ignore |= !track;
    Ok(Box::new(out))
}

/// `finish F`: the field, its time flags, and data as a log takes it,
/// `-k` slots and the words after the field (da_8fg82ovh), and `-F` as a
/// log's (da_ozl2v3x6). After `--` every word is data as typed, as on a
/// log, the field too if none came before it (da_b8ct5cp6).
pub(crate) fn parse_finish(tail: &[&str]) -> Result<Box<FinishArgs>> {
    let times = super::flag::moment_time_flags(|t: &mut crate::input::TimeArgs| t);
    let mut out = FinishArgs::default();
    let mut pos: Vec<String> = Vec::new();
    let mut i = 0;
    while i < tail.len() {
        if tail[i] == "--" {
            out.verbatim = tail[i + 1..].iter().map(|s| s.to_string()).collect();
            break;
        }
        if let Some(ni) = walk_registry(tail, i, &mut out.time, &times)? {
            i = ni;
            continue;
        }
        match split_flag(tail[i]) {
            FlagSplit::Positional(s) => {
                pos.push(s.to_string());
                i += 1;
            }
            FlagSplit::Short('k') | FlagSplit::Long("key") => {
                let (v, ni) = take_value(tail, i, None, "-k")?;
                out.keys.push(v.to_string());
                i = ni;
            }
            FlagSplit::ShortAttached('k', v) | FlagSplit::LongAttached("key", v) => {
                out.keys.push(v.to_string());
                i += 1;
            }
            FlagSplit::Short('F') | FlagSplit::Long("field-key") => {
                let (v, ni) = take_value(tail, i, None, "-F")?;
                out.field_keys.push(v.to_string());
                i = ni;
            }
            FlagSplit::ShortAttached('F', v) | FlagSplit::LongAttached("field-key", v) => {
                out.field_keys.push(v.to_string());
                i += 1;
            }
            _ => {
                return Err(ParseError::InvalidArg(format!(
                    "finish takes a field, -F, time flags and data, not '{}': `datum setup` changes its spec",
                    tail[i]
                )))
            }
        }
    }
    if pos.is_empty() && !out.verbatim.is_empty() {
        pos.push(out.verbatim.remove(0));
    }
    let mut pos = pos.into_iter();
    out.field = pos
        .next()
        .ok_or_else(|| ParseError::MissingRequiredKey("<FIELD>".to_string()))?;
    out.data = pos.collect();
    Ok(Box::new(out))
}

/// One route for the leftover words (da-zqnt3): `-S` joins what `-R K`
/// sends, and `-C` is the other route, not a second one.
pub(crate) fn check_remainder_route(remainder: bool, string: bool, comment: bool) -> Result<()> {
    if string && !remainder {
        return Err(ParseError::InvalidArg(
            "-S joins the words -R KEY takes: give -R KEY too (-SR KEY)".into(),
        ));
    }
    if comment && remainder {
        return Err(ParseError::InvalidArg(
            "-C and -R both say where the leftover words go: give one".into(),
        ));
    }
    Ok(())
}
