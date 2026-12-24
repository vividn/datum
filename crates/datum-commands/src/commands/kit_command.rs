//! Level 2 kit command renderer (slice 6 / da-d4t.6), and a Level 3
//! command's lines, filled ([`script_lines`], da-et0lm).
//!
//! Dispatches an unknown verb that resolves to a Level-2 kit command
//! (the entry `command:<name>`, da-fwwtn): runs the named view, projects/labels/sorts/colorises
//! the rows, and prints. Level 1 (alias-style) commands never reach this
//! module — they're handled by the alias-expansion pre-pass.
//!
//! Output goes through the same `render_pretty` style as `datum view`,
//! plus optional ANSI colour applied per row when `color_rules` matches,
//! or is the shown rows as JSON under `--json` (or `--show json`): each an
//! object keyed by the shown columns, plus `row_cells`, the row's cells as
//! the table prints them, `row_color`, the matched rule's colour as hex
//! (da-gh37k), `row_background` where the rule paints the background, with
//! `row_color` the foreground legible on it unless the rule names one, and
//! `row_bold` where it sets bold (da-9ce48) — what a datum.day kit widget draws.
//!
//! The words after the name fill the command's declared `args` the way an
//! alias's slots are filled (da-7ramf) — positionals in order, `.` skips
//! one, `key=value` by name — and reach the view as SQLite named
//! parameters; a declared switch `--name` binds `:name` to 1, and 0 when
//! absent. `--sort [-]<column>` sorts by a shown column instead of the
//! kit's `sort`.
//! The renderer is read-only: it can only execute the named view via
//! `Db::execute_read_only`, which flips `PRAGMA query_only = 1`.

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use datum_core::db::{Db, InstalledKitCommand, ViewResult};
use datum_core::kit_color_rule::{self, ColorRule, RowLookup};
use datum_core::visible::visible;
use datum_parse::input::{handle_data_args, DataArgs, Show};
use datum_parse::spec_keys::parse_key_decl;
use datum_parse::time::chrono_compat::timestamp;
use datum_parse::time::{format_human_duration, DatumTime, DurationPrecision};
use serde_json::{Map, Value as JsonValue};
use std::collections::HashMap;
use std::io::Write;
use std::time::Duration;

use crate::render::colors::RESET;
use crate::render::dates;
use crate::render::term_layout::{grid, Give};

/// Run a Level 2 command by name. `extra_args` carries the tokens after
/// the command name on the original argv: its arguments, `--sort`,
/// `--show`, and `--watch` / `-w`, gated by `flags = ["watch"]`.
pub fn run(name: &str, extra_args: &[String], db: &Db) -> Result<()> {
    let (cmd, call) = prepare(name, extra_args, db)?;
    if call.watch {
        let mut shown = None;
        return crate::commands::watch::watch_loop(db, Some(time_tick()), |db| {
            // A watch must be the most resilient surface, not the least
            // (da-sd25): show errors in place (transient SQLITE_BUSY, a
            // momentarily-broken view, even a deleted view the user may
            // recreate) and retry on the next wake rather than dying.
            let frame = render_once(&cmd, &call, db)
                .unwrap_or_else(|e| format!("watch '{}': {e:#}\n", cmd.name));
            // Only what differs from the screen, so an idle tick cannot flicker.
            if shown.as_ref() != Some(&frame) {
                print!("{}{frame}", crate::commands::watch::clear_on_terminal());
                let _ = std::io::stdout().flush();
                shown = Some(frame);
            }
            Ok(())
        });
    }
    print!("{}", render_once(&cmd, &call, db)?);
    Ok(())
}

/// How often a watch runs its view with no write: what a view reads of the
/// clock (a day turning, a time falling due) shows within this. A kit's view
/// is SQL, so nothing says when its answer next changes.
fn time_tick() -> Duration {
    #[cfg(feature = "test-util")]
    if let Some(ms) = std::env::var("DATUM_TEST_WATCH_TICK_MS")
        .ok()
        .and_then(|ms| ms.parse().ok())
    {
        return Duration::from_millis(ms);
    }
    Duration::from_secs(60)
}

/// What `datum <name> <extra_args…>` prints, bar `--watch`'s repeats.
pub fn output(name: &str, extra_args: &[String], db: &Db) -> Result<String> {
    let (cmd, call) = prepare(name, extra_args, db)?;
    render_once(&cmd, &call, db)
}

/// One call's words, read.
#[derive(Default)]
struct Call {
    watch: bool,
    /// `--sort`: a shown column, `-` first to reverse it.
    sort: Option<String>,
    json: bool,
    /// The arguments, bound as `:key` in the view.
    params: Map<String, JsonValue>,
}

impl Call {
    fn parse(cmd: &InstalledKitCommand, words: &[String]) -> Result<Call> {
        // `DATUM_SHOW` is read as a `--show` here too; a typed one wins.
        let mut call = Call {
            json: crate::config::env_show()? == Some(Show::Json),
            ..Call::default()
        };
        let mut data = Vec::new();
        let mut on = Vec::new();
        let mut words = words.iter();
        while let Some(w) = words.next() {
            let (flag, inline) = match w.split_once('=') {
                Some((f, v)) if f.starts_with("--") => (f, Some(v.to_string())),
                _ => (w.as_str(), None),
            };
            match flag {
                "--watch" | "-w" => call.watch = true,
                "--json" if inline.is_none() => call.json = true,
                "--sort" | "--show" => {
                    let v = inline
                        .or_else(|| words.next().cloned())
                        .ok_or_else(|| anyhow::anyhow!("{flag} needs a value"))?;
                    if flag == "--sort" {
                        call.sort = Some(v);
                    } else {
                        call.json = v.parse::<Show>().map_err(anyhow::Error::msg)? == Show::Json;
                    }
                }
                _ if inline.is_none()
                    && cmd
                        .switches
                        .iter()
                        .any(|s| flag.strip_prefix("--") == Some(s)) =>
                {
                    on.push(&flag[2..]);
                }
                // A dash word that is no number is a flag this command lacks.
                _ if w.starts_with('-') && w.parse::<f64>().is_err() => {
                    anyhow::bail!("kit command '{}': unknown flag {w}", cmd.name)
                }
                _ => data.push(w.clone()),
            }
        }
        call.params = fill_args(cmd, data)?;
        for s in &cmd.switches {
            call.params
                .insert(s.clone(), i64::from(on.contains(&s.as_str())).into());
        }
        Ok(call)
    }
}

/// The words of a call filling `cmd`'s `args`, as an alias's slots are.
fn fill_args(cmd: &InstalledKitCommand, data: Vec<String>) -> Result<Map<String, JsonValue>> {
    let args = DataArgs {
        data,
        keys: cmd.args.clone(),
        ..Default::default()
    };
    let params = handle_data_args(&args).with_context(|| format!("kit command '{}'", cmd.name))?;
    let names: Vec<&str> = cmd.args.iter().map(|a| parse_key_decl(a).0).collect();
    if let Some(k) = params.keys().find(|k| !names.contains(&k.as_str())) {
        anyhow::bail!(
            "kit command '{}' takes no argument '{k}' (it takes: {})",
            cmd.name,
            names.join(", ")
        );
    }
    Ok(params)
}

/// A Level 3 command's lines (da-et0lm): each line of its `script` but a
/// blank or a `#` one, with its number and its text, split into words as a
/// typed line is, and each `{arg}` in a word filled from `extra_args`, so a
/// value is one word whatever it holds. A word that was only an optional
/// argument left out goes. A missing argument refuses before any line runs.
pub fn script_lines(
    cmd: &InstalledKitCommand,
    extra_args: &[String],
) -> Result<Vec<(usize, String, Vec<String>)>> {
    if let Some(w) = extra_args
        .iter()
        .find(|w| w.starts_with('-') && w.parse::<f64>().is_err())
    {
        anyhow::bail!("kit command '{}': unknown flag {w}", cmd.name)
    }
    let params = fill_args(cmd, extra_args.to_vec())?;
    let fills: HashMap<&str, String> = cmd
        .args
        .iter()
        .map(|a| {
            let name = parse_key_decl(a).0;
            let value = match params.get(name) {
                Some(JsonValue::String(s)) => s.clone(),
                Some(v) => v.to_string(),
                None => String::new(),
            };
            (name, value)
        })
        .collect();
    let script = cmd.script_text.as_deref().unwrap_or_default();
    Ok(script
        .lines()
        .enumerate()
        .map(|(n, line)| (n + 1, line.trim()))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
        .map(|(n, line)| {
            let words = datum_parse::shell_split(line)
                .into_iter()
                .filter_map(|w| {
                    let filled = fill(&w, &fills);
                    (!filled.is_empty() || w.is_empty()).then_some(filled)
                })
                .collect();
            (n, line.to_string(), words)
        })
        .collect())
}

/// `word` with each `{name}` of `fills` replaced by its value, in one pass,
/// so a value is never read again for a placeholder of its own.
fn fill(word: &str, fills: &HashMap<&str, String>) -> String {
    let (mut out, mut rest) = (String::new(), word);
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after
            .find('}')
            .and_then(|end| Some((end, fills.get(&after[..end])?)))
        {
            Some((end, value)) => {
                out.push_str(value);
                rest = &after[end + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out + rest
}

fn prepare(name: &str, extra_args: &[String], db: &Db) -> Result<(InstalledKitCommand, Call)> {
    let cmd = db
        .get_kit_command(name)
        .with_context(|| format!("look up kit command '{name}'"))?
        .ok_or_else(|| anyhow::anyhow!("no kit command named '{name}'"))?;

    if cmd.script_text.is_some() {
        anyhow::bail!(
            "internal: kit command '{}' is Level 3 (script); its lines run as typed ones",
            cmd.name
        );
    }
    if cmd.expands_to.is_some() {
        // Level 1 should have been handled by the alias-style pre-pass;
        // arriving here means the dispatcher logic is wrong. Surface it
        // rather than silently doing nothing.
        anyhow::bail!(
            "internal: kit command '{}' is Level 1 (expands_to); should be handled by pre-pass",
            cmd.name
        );
    }

    if cmd.view_name.is_none() {
        anyhow::bail!("kit command '{}' has neither expands_to nor view", cmd.name);
    }
    let call = Call::parse(&cmd, extra_args)?;
    if call.watch && !cmd.flags.iter().any(|f| f == "watch") {
        anyhow::bail!(
            "kit command '{}': --watch is not enabled (declare flags = [\"watch\"])",
            cmd.name
        );
    }
    Ok((cmd, call))
}

fn render_once(cmd: &InstalledKitCommand, call: &Call, db: &Db) -> Result<String> {
    let view_name = cmd.view_name.as_deref().unwrap_or_default();
    let view_row = db
        .get_view(view_name)
        .with_context(|| format!("look up view '{view_name}'"))?
        .ok_or_else(|| {
            anyhow::anyhow!(
                "kit command '{}' references missing view '{view_name}'",
                cmd.name
            )
        })?;
    let result = db
        .run_view(&view_row, &call.params)
        .with_context(|| format!("execute view '{view_name}'"))?;
    // da-cjh89: the canonical gate (NO_COLOR → FORCE_COLOR → TTY), so the
    // page's FORCE_COLOR=1 colours a rule's row and NO_COLOR shuts it off.
    render(cmd, call, result, crate::render::colors::color_enabled())
}

/// Sort and colour read the FULL view row; `columns` decides only what is
/// shown (da-ggzv1). A sort column or rule identifier the view lacks is
/// refused, naming it, rather than silently ignored. The caller's `--sort`
/// is one of the SHOWN columns, and overrides the kit's.
fn render(
    cmd: &InstalledKitCommand,
    call: &Call,
    mut view: ViewResult,
    color: bool,
) -> Result<String> {
    let rules = parse_rules(&cmd.color_rules)?;
    for id in rules.iter().flat_map(|r| r.when.idents()) {
        col_index(&cmd.name, &view.columns, id, "a color rule")?;
    }
    let sort = match call.sort.as_deref() {
        Some(s) => {
            let (col, desc) = s.strip_prefix('-').map_or((s, false), |c| (c, true));
            let shown = if cmd.columns.is_empty() {
                &view.columns
            } else {
                &cmd.columns
            };
            if !shown.iter().any(|c| c == col) {
                anyhow::bail!(
                    "kit command '{}': --sort takes a shown column ({}), not '{col}'",
                    cmd.name,
                    shown.join(", ")
                );
            }
            Some((col, desc))
        }
        None => cmd.sort_col.as_deref().map(|c| (c, false)),
    };
    if let Some((col, desc)) = sort {
        let idx = col_index(&cmd.name, &view.columns, col, "sort")?;
        view.rows.sort_by(|a, b| {
            let o = compare_cells(&a[idx], &b[idx]);
            if desc {
                o.reverse()
            } else {
                o
            }
        });
    }
    let now = DatumTime::now().utc();
    let painted: Vec<Option<Paint>> = view
        .rows
        .iter()
        .map(|row| row_paint(&rules, &view.columns, row, now))
        .collect();
    let projected = project(&cmd.name, &view, &cmd.columns)?;
    let formatted = format_cells(&projected, &cmd.formats, now);
    // JSON is the shown rows, unformatted, keyed by column — `[]` for none:
    // `empty` is words for a person. Beside them each row's cells as the
    // table prints them and the colour it paints the row, so a surface that
    // is not a terminal draws the table's row without formatting it again.
    if call.json {
        if let Some(c) = ["row_cells", "row_color", "row_background", "row_bold"]
            .iter()
            .find(|k| projected.columns.iter().any(|c| c == *k))
        {
            anyhow::bail!(
                "kit command '{}': a shown column is named '{c}', which --json reserves; rename it in the view or the command's columns",
                cmd.name
            );
        }
        let rows: Vec<Map<String, JsonValue>> = projected
            .rows
            .into_iter()
            .zip(formatted)
            .zip(&painted)
            .map(|((row, cells), paint)| {
                let mut obj: Map<String, JsonValue> =
                    projected.columns.iter().cloned().zip(row).collect();
                obj.insert("row_cells".into(), cells.into());
                if let Some(paint) = paint {
                    if let Some(hex) = paint.color {
                        obj.insert("row_color".into(), hex.into());
                    }
                    if let Some(hex) = paint.background {
                        obj.insert("row_background".into(), hex.into());
                    }
                    if paint.bold {
                        obj.insert("row_bold".into(), true.into());
                    }
                }
                obj
            })
            .collect();
        return Ok(format!("{}\n", serde_json::to_string(&rows)?));
    }
    let colors: Vec<Option<&str>> = painted
        .iter()
        .map(|p| p.as_ref().filter(|_| color).map(|p| p.ansi.as_str()))
        .collect();
    // A view with no rows prints the command's `empty` text, if it has
    // one, instead of an empty table (da-x3369) — after every column the
    // command names has been checked, so a typo still shows.
    if let (true, Some(text)) = (projected.rows.is_empty(), &cmd.empty) {
        return Ok(format!("{text}\n"));
    }
    let headers = header_labels(&projected.columns, &cmd.labels);
    // Fit to the width (da-ky7m6): a formatted column is a date or a span,
    // whole, as numbers, dates, times and ids are.
    let give: Vec<Give> = (projected.columns.iter().enumerate())
        .map(|(i, c)| match cmd.formats.contains_key(c) {
            true => Give::Whole,
            false => Give::of_column(c, formatted.iter().map(|row| &row[i])),
        })
        .collect();
    Ok(render_pretty(&headers, &give, &formatted, &colors))
}

/// Where `name` sits in the view's row, or an error naming the command,
/// the column and what named it.
fn col_index(cmd: &str, columns: &[String], name: &str, by: &str) -> Result<usize> {
    columns.iter().position(|c| c == name).ok_or_else(|| {
        anyhow::anyhow!("kit command '{cmd}': its view has no column '{name}' (named by {by})")
    })
}

fn parse_rules(entries: &[datum_core::kit::ColorRuleEntry]) -> Result<Vec<ColorRule>> {
    let mut out = Vec::with_capacity(entries.len());
    for e in entries {
        e.check().map_err(anyhow::Error::msg)?;
        out.push(ColorRule {
            when: kit_color_rule::parse_expr(&e.when)?,
            color: e.color.clone(),
            background: e.background.clone(),
            bold: e.bold,
        });
    }
    Ok(out)
}

/// Project the view's columns down to `cols` (or pass through when empty).
/// Missing columns are an error — silently dropping them would mask typos.
fn project(cmd: &str, view: &ViewResult, cols: &[String]) -> Result<ViewResult> {
    if cols.is_empty() {
        return Ok(view.clone());
    }
    let indices = cols
        .iter()
        .map(|c| col_index(cmd, &view.columns, c, "columns"))
        .collect::<Result<Vec<_>>>()?;
    let columns = cols.to_vec();
    let rows = view
        .rows
        .iter()
        .map(|row| indices.iter().map(|i| row[*i].clone()).collect())
        .collect();
    Ok(ViewResult { columns, rows })
}

fn compare_cells(a: &JsonValue, b: &JsonValue) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a, b) {
        (JsonValue::Null, JsonValue::Null) => Ordering::Equal,
        (JsonValue::Null, _) => Ordering::Greater,
        (_, JsonValue::Null) => Ordering::Less,
        (JsonValue::Number(x), JsonValue::Number(y)) => {
            let xf = x.as_f64().unwrap_or(0.0);
            let yf = y.as_f64().unwrap_or(0.0);
            xf.partial_cmp(&yf).unwrap_or(Ordering::Equal)
        }
        (JsonValue::String(x), JsonValue::String(y)) => x.cmp(y),
        _ => a.to_string().cmp(&b.to_string()),
    }
}

fn header_labels(
    columns: &[String],
    labels: &std::collections::BTreeMap<String, String>,
) -> Vec<String> {
    columns
        .iter()
        .map(|c| labels.get(c).cloned().unwrap_or_else(|| c.clone()))
        .collect()
}

/// Apply per-column format hints. Returns a parallel matrix of strings.
fn format_cells(
    view: &ViewResult,
    formats: &std::collections::BTreeMap<String, String>,
    now: DateTime<Utc>,
) -> Vec<Vec<String>> {
    let today = dates::today();
    view.rows
        .iter()
        .map(|row| {
            view.columns
                .iter()
                .enumerate()
                .map(|(i, col)| {
                    let raw = &row[i];
                    // A date is its short date, and `--iso-times` prints a
                    // smart date in full (da-9rda8).
                    match formats.get(col).map(|s| s.as_str()) {
                        Some("smart_date") if dates::iso_times() => iso_smart_date(raw, today),
                        Some("smart_date") => format_smart_date(raw, now, today),
                        Some("duration") => format_duration(raw),
                        Some(other) => format!("?{other}({})", json_to_plain(raw)),
                        None => dates::date_cell(json_to_plain(raw), today),
                    }
                })
                .collect()
        })
        .collect()
}

fn json_to_plain(v: &JsonValue) -> String {
    match v {
        JsonValue::Null => String::new(),
        JsonValue::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Under a minute either way is «just now», as `format_ago` reads it: a
/// row logged a moment ago is a fraction of a second behind `now`, and
/// `num_seconds` truncating that to 0 read it as «in 0s» (da-0xnka).
/// A smart date under `--iso-times`: an instant to the second in its own
/// offset, a date as it is (da-9rda8).
fn iso_smart_date(v: &JsonValue, today: jiff::civil::Date) -> String {
    match v.as_str().map(chrono::DateTime::parse_from_rfc3339) {
        Some(Ok(dt)) => dt.to_rfc3339_opts(chrono::SecondsFormat::Secs, false),
        _ => dates::date_cell(json_to_plain(v), today),
    }
}

/// A date with no time is its short date (`Nov 6`, da-9rda8).
fn format_smart_date(v: &JsonValue, now: DateTime<Utc>, today: jiff::civil::Date) -> String {
    let Some(s) = v.as_str() else {
        return json_to_plain(v);
    };
    let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) else {
        return dates::date_cell(s.to_string(), today);
    };
    let secs = dt
        .with_timezone(&Utc)
        .signed_duration_since(now)
        .num_seconds();
    let abs = secs.abs();
    if abs < 60 {
        return "just now".to_string();
    }
    let prefix = if secs < 0 { "" } else { "in " };
    let suffix = if secs < 0 { " ago" } else { "" };
    let body = if abs < 3600 {
        format!("{}m", abs / 60)
    } else if abs < 86_400 {
        format!("{}h", abs / 3600)
    } else {
        format!("{}d", abs / 86_400)
    };
    format!("{prefix}{body}{suffix}")
}

fn format_duration(v: &JsonValue) -> String {
    let secs_opt: Option<i64> = match v {
        JsonValue::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        JsonValue::String(s) => s.parse::<i64>().ok(),
        _ => None,
    };
    let Some(secs) = secs_opt else {
        return json_to_plain(v);
    };
    format_human_duration(secs, DurationPrecision::Seconds)
}

/// Resolve a colour name or hex into the closest ANSI foreground code, and
/// the representative hex of that ANSI colour — `Outcome::hex`'s, so `--json`
/// carries the colour the terminal paints (da-gh37k). The colour rules
/// round-trip the literal string in TOML so the kit author's intent
/// survives export.
fn ansi_for(color: &str) -> (&'static str, &'static str) {
    match color.to_ascii_lowercase().as_str() {
        "red" => ("31", "#e01b24"),
        "green" => ("32", "#26a269"),
        "yellow" => ("33", "#e5a50a"),
        "blue" => ("34", "#3584e4"),
        "magenta" | "purple" => ("35", "#c061cb"),
        "cyan" => ("36", "#2aa1b3"),
        "gray" | "grey" => ("90", "#888888"),
        "white" => ("97", WHITE),
        _ => ("37", "#d0d0d0"),
    }
}

const BLACK: &str = "#000000";
const WHITE: &str = "#ffffff";

/// What a rule paints a row: the escape, and the same as hex for `--json`.
struct Paint {
    ansi: String,
    color: Option<&'static str>,
    background: Option<&'static str>,
    bold: bool,
}

/// A rule's `background`: its ANSI code and `ansi_for` hex, and the
/// foreground legible on it, which a rule's own `color` overrides.
fn background_for(color: &str) -> (&'static str, &'static str, (&'static str, &'static str)) {
    let light = ("30", BLACK);
    let dark = ("97", WHITE);
    match color.to_ascii_lowercase().as_str() {
        "red" => ("41", "#e01b24", dark),
        "green" => ("42", "#26a269", light),
        "yellow" => ("43", "#e5a50a", light),
        "blue" => ("44", "#3584e4", dark),
        "magenta" | "purple" => ("45", "#c061cb", dark),
        "cyan" => ("46", "#2aa1b3", light),
        "gray" | "grey" => ("100", "#888888", dark),
        _ => ("47", "#d0d0d0", light),
    }
}

fn render_pretty(
    headers: &[String],
    give: &[Give],
    cells: &[Vec<String>],
    colors: &[Option<&str>],
) -> String {
    if headers.is_empty() {
        return "(no columns)\n".to_string();
    }
    let heads: Vec<&str> = headers.iter().map(String::as_str).collect();
    let lines = grid(&heads, give, &[], cells, true);
    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        match i.checked_sub(2).and_then(|r| colors[r]) {
            Some(c) => out += &format!("{c}{}{RESET}\n", visible(line)),
            None => out += &format!("{}\n", visible(line)),
        }
    }
    out += &format!(
        "({} row{})\n",
        cells.len(),
        if cells.len() == 1 { "" } else { "s" }
    );
    out
}

fn row_paint(
    rules: &[ColorRule],
    columns: &[String],
    raw: &[JsonValue],
    now: chrono::DateTime<Utc>,
) -> Option<Paint> {
    let mut map: HashMap<&str, &JsonValue> = HashMap::new();
    for (i, c) in columns.iter().enumerate() {
        map.insert(c.as_str(), &raw[i]);
    }
    let lookup: &dyn RowLookup = &map;
    let rule = kit_color_rule::pick_rule(rules, lookup, timestamp(now))?;
    let bg = rule.background.as_deref().map(background_for);
    let fg = rule
        .color
        .as_deref()
        .map(ansi_for)
        .or(bg.map(|(_, _, legible)| legible));
    let codes: Vec<&str> = [fg.map(|f| f.0), bg.map(|b| b.0), rule.bold.then_some("1")]
        .into_iter()
        .flatten()
        .collect();
    Some(Paint {
        ansi: format!("\x1b[{}m", codes.join(";")),
        color: fg.map(|f| f.1),
        background: bg.map(|b| b.1),
        bold: rule.bold,
    })
}

#[cfg(test)]
mod tests {
    /// A value is filled once: one holding another arg's `{name}`, or braces
    /// that name nothing, is kept as given (da-et0lm).
    #[test]
    fn a_script_word_is_filled_in_one_pass() {
        let fills = HashMap::from([("a", "{b}".to_string()), ("b", "X".to_string())]);
        assert_eq!(fill("{a}-{b}", &fills), "{b}-X");
        assert_eq!(fill(r#"{"k":1} {a"#, &fills), r#"{"k":1} {a"#);
        assert_eq!(fill("{{b}}", &fills), "{X}");
    }

    use super::*;
    use serde_json::json;

    fn mk_view() -> ViewResult {
        ViewResult {
            columns: vec!["field".into(), "n".into(), "extra".into()],
            rows: vec![
                vec![json!("coffee"), json!(7), json!("a")],
                vec![json!("mood"), json!(3), json!("b")],
            ],
        }
    }

    fn mk_cmd(columns: &[&str], sort: Option<&str>, rules: &[(&str, &str)]) -> InstalledKitCommand {
        InstalledKitCommand {
            name: "k".into(),
            kit_id: None,
            expands_to: None,
            view_name: Some("v".into()),
            help: None,
            columns: columns.iter().map(|c| c.to_string()).collect(),
            labels: Default::default(),
            formats: Default::default(),
            sort_col: sort.map(str::to_string),
            flags: vec![],
            color_rules: rules
                .iter()
                .map(|(when, color)| datum_core::kit::ColorRuleEntry {
                    when: when.to_string(),
                    color: Some(color.to_string()),
                    background: None,
                    bold: false,
                })
                .collect(),
            empty: None,
            args: vec![],
            switches: vec![],
            script_text: None,
        }
    }

    #[test]
    fn project_passes_through_when_empty() {
        let v = mk_view();
        let p = project("k", &v, &[]).unwrap();
        assert_eq!(p.columns, v.columns);
        assert_eq!(p.rows, v.rows);
    }

    #[test]
    fn project_subset_in_order() {
        let v = mk_view();
        let p = project("k", &v, &["n".into(), "field".into()]).unwrap();
        assert_eq!(p.columns, vec!["n".to_string(), "field".to_string()]);
        assert_eq!(p.rows[0], vec![json!(7), json!("coffee")]);
    }

    #[test]
    fn project_missing_column_errors() {
        let v = mk_view();
        let err = project("k", &v, &["bogus".into()]).unwrap_err();
        assert_eq!(
            err.to_string(),
            "kit command 'k': its view has no column 'bogus' (named by columns)"
        );
    }

    #[test]
    fn sort_by_column_orders_rows() {
        let out = render(
            &mk_cmd(&[], Some("n"), &[]),
            &Call::default(),
            mk_view(),
            false,
        )
        .unwrap();
        assert!(
            out.find("mood").unwrap() < out.find("coffee").unwrap(),
            "{out}"
        );
    }

    #[test]
    fn sort_on_hidden_column_orders_rows() {
        let out = render(
            &mk_cmd(&["field"], Some("n"), &[]),
            &Call::default(),
            mk_view(),
            false,
        )
        .unwrap();
        assert!(!out.contains('7'), "n stays hidden: {out}");
        assert!(
            out.find("mood").unwrap() < out.find("coffee").unwrap(),
            "{out}"
        );
    }

    #[test]
    fn rule_on_hidden_column_paints_its_row() {
        let cmd = mk_cmd(&["field"], None, &[("extra = 'b'", "red")]);
        let out = render(&cmd, &Call::default(), mk_view(), true).unwrap();
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines[2], "coffee", "{out}");
        assert_eq!(lines[3], "\x1b[31mmood  \x1b[0m", "{out}");
    }

    /// The whole row, padding too, with a foreground legible on it.
    #[test]
    fn a_background_rule_paints_the_whole_row() {
        let mut cmd = mk_cmd(&["field"], None, &[("extra = 'b'", "red")]);
        cmd.color_rules[0].background = cmd.color_rules[0].color.take();
        let out = render(&cmd, &Call::default(), mk_view(), true).unwrap();
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines[3], "\x1b[97;41mmood  \x1b[0m", "{out}");
        cmd.color_rules[0].bold = true;
        cmd.color_rules[0].background = None;
        let out = render(&cmd, &Call::default(), mk_view(), true).unwrap();
        assert_eq!(out.lines().nth(3), Some("\x1b[1mmood  \x1b[0m"), "{out}");
        cmd.color_rules[0].bold = false;
        let err = render(&cmd, &Call::default(), mk_view(), true).unwrap_err();
        assert_eq!(
            err.to_string(),
            "color rule `when = \"extra = 'b'\"` takes `color`, `background` or `bold = true`"
        );
    }

    /// A text color, a background and bold together, in the escape and in
    /// `--json` alike (da-9ce48).
    #[test]
    fn a_rule_takes_a_color_a_background_and_bold_together() {
        let mut cmd = mk_cmd(&["field"], None, &[("extra = 'b'", "white")]);
        cmd.color_rules[0].background = Some("red".into());
        cmd.color_rules[0].bold = true;
        let out = render(&cmd, &Call::default(), mk_view(), true).unwrap();
        assert_eq!(
            out.lines().nth(3),
            Some("\x1b[97;41;1mmood  \x1b[0m"),
            "{out}"
        );
        let json = Call {
            json: true,
            ..Call::default()
        };
        let rows: JsonValue =
            serde_json::from_str(&render(&cmd, &json, mk_view(), false).unwrap()).unwrap();
        assert_eq!(rows[0].get("row_color"), None, "coffee is unpainted");
        assert_eq!(
            [
                &rows[1]["row_color"],
                &rows[1]["row_background"],
                &rows[1]["row_bold"]
            ],
            [&json!("#ffffff"), &json!("#e01b24"), &json!(true)]
        );
        cmd.color_rules[0].color = Some("yellow".into());
        let out = render(&cmd, &Call::default(), mk_view(), true).unwrap();
        assert_eq!(
            out.lines().nth(3),
            Some("\x1b[33;41;1mmood  \x1b[0m"),
            "{out}"
        );
    }

    #[test]
    fn a_name_the_view_lacks_is_refused() {
        let cmd = mk_cmd(&["field"], None, &[("n > 1 && bogus = 1", "red")]);
        let err = render(&cmd, &Call::default(), mk_view(), false).unwrap_err();
        assert_eq!(
            err.to_string(),
            "kit command 'k': its view has no column 'bogus' (named by a color rule)"
        );
        let err = render(
            &mk_cmd(&["field"], Some("nope"), &[]),
            &Call::default(),
            mk_view(),
            false,
        )
        .unwrap_err();
        assert_eq!(
            err.to_string(),
            "kit command 'k': its view has no column 'nope' (named by sort)"
        );
    }

    /// da-x3369: `empty` stands in for the table only when no row comes back.
    #[test]
    fn empty_text_replaces_an_empty_table_only() {
        let none = ViewResult {
            columns: mk_view().columns,
            rows: vec![],
        };
        let mut cmd = mk_cmd(&["field"], None, &[]);
        let bare = render(&cmd, &Call::default(), none.clone(), false).unwrap();
        assert_eq!(bare, "field\n-----\n(0 rows)\n");
        cmd.empty = Some("COMPLETED!".into());
        assert_eq!(
            render(&cmd, &Call::default(), none.clone(), false).unwrap(),
            "COMPLETED!\n"
        );
        let full = render(&cmd, &Call::default(), mk_view(), false).unwrap();
        assert!(
            full.contains("coffee") && !full.contains("COMPLETED"),
            "{full}"
        );
        // A column the view lacks is still refused when it is empty.
        cmd.columns = vec!["bogus".into()];
        assert!(render(&cmd, &Call::default(), none, false).is_err());
    }

    #[test]
    fn header_labels_substitutes() {
        let cols = vec!["next_due_raw".to_string(), "iti".to_string()];
        let mut labels = std::collections::BTreeMap::new();
        labels.insert("next_due_raw".into(), "due".into());
        labels.insert("iti".into(), "freq".into());
        let h = header_labels(&cols, &labels);
        assert_eq!(h, vec!["due".to_string(), "freq".to_string()]);
    }

    /// da-0xnka: a row logged at now reads «just now», never «in 0s»,
    /// under the same frozen clock the rows were stamped by.
    #[test]
    fn smart_date_reads_the_present_as_just_now() {
        let _g = datum_core::test_util::set_time("2026-09-28T23:30:00Z");
        let mut cmd = mk_cmd(&["t"], None, &[]);
        cmd.formats.insert("t".into(), "smart_date".into());
        let view = ViewResult {
            columns: vec!["t".into()],
            rows: [
                "2026-09-28T23:29:59.600Z",
                "2026-09-28T23:30:00Z",
                "2026-09-28T23:30:59Z",
                "2026-09-28T22:30:00Z",
                "2026-09-30T23:30:00Z",
            ]
            .map(|t| vec![json!(t)])
            .into(),
        };
        let out = render(&cmd, &Call::default(), view, false).unwrap();
        let cells: Vec<&str> = out.lines().skip(2).take(5).map(str::trim_end).collect();
        assert_eq!(
            cells,
            ["just now", "just now", "just now", "1h ago", "in 2d"],
            "{out}"
        );
    }

    #[test]
    fn format_duration_renders_hms() {
        assert_eq!(format_duration(&json!(3725)), "1h2m");
        assert_eq!(format_duration(&json!(125)), "2m5s");
        assert_eq!(format_duration(&json!(45)), "45s");
    }
}
