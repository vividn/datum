//! Every option a command takes, for a reader that lists them all (the web's
//! command palette, da_4il7f19w).
//!
//! A command's [`FlagSpec`] table is the whole of its options where it has
//! one; about half the commands say theirs in the page's own text and usage
//! lines instead. Both are read here, so neither is written a second time.

use super::spec::FlagSpec;

/// One option: its spellings, the value it takes and what it does.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OptionRow {
    pub short: Option<char>,
    /// Empty for a short-only flag.
    pub long: String,
    /// The value's placeholder (`FIELD`), or `None` for a switch.
    pub value: Option<String>,
    /// The value only ever comes attached (`-w=2`).
    pub value_optional: bool,
    /// Empty where the page only names it.
    pub help: String,
}

impl OptionRow {
    fn is(&self, other: &OptionRow) -> bool {
        (!self.long.is_empty() && self.long == other.long)
            || (self.short.is_some() && self.short == other.short)
    }
}

/// The options of a command or subcommand: its flag table's, then the rows
/// of `text` (its page), then those only `usage` names. The first to name an
/// option says it, and a later one fills in what it left out. `beside` is the
/// text around it (a subcommand's parent's page), asked only for a help line
/// `text` has none of.
pub fn options(table: &[FlagSpec], text: &str, usage: &[&str], beside: &str) -> Vec<OptionRow> {
    let mut out: Vec<OptionRow> = table
        .iter()
        .map(|f| OptionRow {
            short: f.short,
            long: f.long.to_string(),
            value: f.takes_value.then(|| f.value_hint.unwrap_or("VAL").into()),
            value_optional: f.value_optional,
            help: f.summary.to_string(),
        })
        .collect();
    let named = usage_flags(usage).map(|word| {
        let mut row = spelled(word).unwrap_or_default();
        row.value = usage_value(usage, word).map(bare);
        // `[--yes | -y]` and `[-v | --verbose]` are one flag.
        if let Some(short) = row.short {
            row.long = usage_flags(usage)
                .filter_map(|w| w.strip_prefix("--"))
                .find(|long| {
                    let either = [
                        format!("--{long} | -{short}"),
                        format!("-{short} | --{long}"),
                    ];
                    usage.iter().any(|l| either.iter().any(|e| l.contains(e)))
                })
                .unwrap_or_default()
                .to_string();
        }
        row
    });
    for row in rows(text).into_iter().chain(named) {
        match out.iter_mut().find(|o| o.is(&row)) {
            Some(o) if table.is_empty() => {
                o.short = o.short.or(row.short);
                if o.long.is_empty() {
                    o.long = row.long;
                }
                o.value = o.value.take().or(row.value);
            }
            Some(_) => {}
            None => out.push(row),
        }
    }
    for o in out.iter_mut().filter(|o| o.help.is_empty()) {
        let row = |o: &OptionRow| rows(beside).into_iter().find(|r| r.is(o)).map(|r| r.help);
        o.help = mentioned(text, o)
            .or_else(|| row(o))
            .or_else(|| mentioned(beside, o))
            .unwrap_or_default();
    }
    out
}

/// The option rows of a page: an indented line opening with a flag, a gap,
/// and what it does, which goes on in the lines indented past the flag. Prose
/// that wraps at a flag has no gap, and is no row.
fn rows(text: &str) -> Vec<OptionRow> {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate().filter(|(_, l)| indent(l) > 0) {
        let (mut found, first) = row_flags(line.trim_start());
        let gap = first.starts_with("  ") || first.is_empty();
        // `-o, --output-file <PATH> .svg`: the flags fill the column.
        let full = first.starts_with(' ') && (found.len() > 1 || line.contains('>'));
        if found.is_empty() || (!gap && !full) {
            continue;
        }
        let rest = lines[i + 1..]
            .iter()
            .take_while(|l| indent(l) > indent(line) && !l.trim_start().starts_with('-'));
        let help = std::iter::once(&first)
            .chain(rest)
            .map(|l| l.trim().trim_start_matches("→ "))
            .collect::<Vec<_>>()
            .join(" ");
        found
            .iter_mut()
            .for_each(|f| f.help = first_sentence(help.trim()));
        out.append(&mut found);
    }
    out
}

/// The flags a line opens with, and what follows them. `-f, --field <F>`,
/// `-r/--relative` and `--days <N>, -n` are one flag; `-t T, -q, -y` are three.
fn row_flags(line: &str) -> (Vec<OptionRow>, &str) {
    let mut found: Vec<OptionRow> = Vec::new();
    let mut rest = line;
    loop {
        let end = rest.find([' ', ',', '/']).unwrap_or(rest.len());
        let Some(mut flag) = spelled(&rest[..end]) else {
            return (Vec::new(), rest);
        };
        rest = &rest[end..];
        if let Some(value) = rest.strip_prefix(' ') {
            let end = match value.strip_prefix('<') {
                Some(v) => v.find('>').map_or(0, |i| i + 2),
                None => value.find([' ', ',']).unwrap_or(value.len()),
            };
            let word = &value[..end];
            if word.starts_with('<')
                || !word.is_empty() && word.chars().all(|c| c.is_ascii_uppercase())
            {
                flag.value = Some(bare(word));
                rest = &value[end..];
            }
        }
        match found.last_mut() {
            Some(f) if f.long.is_empty() && f.value.is_none() && flag.short.is_none() => {
                f.long = flag.long;
                f.value = flag.value;
            }
            Some(f) if f.short.is_none() && flag.long.is_empty() => f.short = flag.short,
            _ => found.push(flag),
        }
        match rest.strip_prefix(", ").or(rest.strip_prefix('/')) {
            Some(next) if next.starts_with('-') => rest = next,
            _ => return (found, rest),
        }
    }
}

/// `--long` or `-s` as an option with nothing else said.
fn spelled(word: &str) -> Option<OptionRow> {
    let name = word.trim_start_matches('-');
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
    if !name.starts_with(|c: char| c.is_ascii_alphabetic()) || !name.chars().all(plain) {
        return None;
    }
    let mut row = OptionRow::default();
    match word.len() - name.len() {
        1 if name.len() == 1 => row.short = name.chars().next(),
        2 => row.long = name.to_string(),
        _ => return None,
    }
    Some(row)
}

/// A placeholder without its brackets: `<F,...>` and `NAME=VALUE]...` too.
fn bare(value: &str) -> String {
    let v = value.trim_start_matches(['<', '[', '(']);
    v[..v.find(['>', ']', ')']).unwrap_or(v.len())].to_string()
}

/// The first sentence, less its stop.
fn first_sentence(s: &str) -> String {
    let end = s.find(". ").unwrap_or(s.len());
    s[..end].trim_end_matches('.').to_string()
}

/// The sentence of `text`'s prose that names `o`, for an option with no row.
fn mentioned(text: &str, o: &OptionRow) -> Option<String> {
    let word = match (o.long.as_str(), o.short) {
        ("", Some(s)) => format!("-{s}"),
        (long, _) => format!("--{long}"),
    };
    let names = |s: &str| {
        s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .any(|w| w == word)
    };
    text.split("\n\n")
        .filter(|p| !p.starts_with("USAGE:") && !p.starts_with("EXAMPLES:"))
        .find_map(|p| {
            let prose = p.split_whitespace().collect::<Vec<_>>().join(" ");
            prose
                .split_inclusive(". ")
                .find(|s| names(s))
                .map(|s| first_sentence(s.trim()))
        })
}

/// The value a usage line gives `flag`, for a flag only the usage lines
/// name (`--to DIR`, `[--admin-key <FILE>]`); none where its group closes
/// on it (`--merge]`) or the next word is another flag or alternative.
pub fn usage_value<'a>(usage: &[&'a str], flag: &str) -> Option<&'a str> {
    let flag = flag.split('=').next().filter(|f| f.starts_with('-'))?;
    usage.iter().find_map(|line| {
        let toks: Vec<&str> = line.split_whitespace().collect();
        toks.windows(2)
            .find(|w| w[0].trim_start_matches(['[', '(']) == flag && !w[0].ends_with([']', ')']))
            .map(|w| w[1])
            .filter(|v| !v.starts_with(['-', '|', '[', '(']))
    })
}

/// The flags usage lines name: `--leave`, `-y` in `[--yes | -y]`. An indented
/// line is a word on the one above it.
pub fn usage_flags<'a>(usage: &'a [&'a str]) -> impl Iterator<Item = &'a str> {
    usage
        .iter()
        .filter(|l| !l.starts_with(' '))
        .flat_map(|l| l.split([' ', '|', '[', ']', '(', ')']))
        .filter(|w| w.starts_with("-") && spells_flag(w))
}

fn spells_flag(word: &str) -> bool {
    let name = word.trim_start_matches('-');
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(rows: &[OptionRow]) -> Vec<String> {
        rows.iter()
            .map(|o| {
                let short = o.short.map(|s| format!("-{s} ")).unwrap_or_default();
                let value = o.value.as_deref().unwrap_or("_");
                format!("{short}--{} {value}: {}", o.long, o.help)
            })
            .collect()
    }

    #[test]
    fn a_page_s_rows_are_read_however_they_are_spelled() {
        let page = "OPTIONS:\n  -f, --field <F,...>  Only these\n                       fields. More.\n  \
                    -r/--relative  → a shift\n  --days <N>, -n  Days\n  -A           All\n      \
                    --bare   No band\n\nProse that wraps at a flag, as\n  --for me does, is no row.\n";
        assert_eq!(
            said(&options(&[], page, &[], "")),
            [
                "-f --field F,...: Only these fields",
                "-r --relative _: a shift",
                "-n --days N: Days",
                "-A -- _: All",
                "--bare _: No band",
            ]
        );
    }

    #[test]
    fn a_flag_only_the_usage_names_is_there_with_the_sentence_that_says_it() {
        let usage = ["datum x [--to DIR] [--yes | -y] [-v | --verbose] [--set K=V]..."];
        assert_eq!(
            said(&options(
                &[],
                "It asks. Unless --yes is given.",
                &usage,
                "  --to DIR  Where\n"
            )),
            [
                "--to DIR: Where",
                "-y --yes _: Unless --yes is given",
                "-v --verbose _: ",
                "--set K=V: ",
            ]
        );
    }
}
