//! `datum view <name>` — execute a named SELECT and render the rows.
//!
//! The view's SQL text comes from its entry `view:<name>` (da-fwwtn),
//! installed via `datum kit install` or, eventually, `datum view set`. Slice 4
//! ships the read path only: the SQL is executed under
//! `PRAGMA query_only = 1` so even a malicious or buggy view can't issue
//! DDL/DML against the entries DB.
//!
//! Output formats:
//!
//! - `pretty`  — aligned columnar text, suitable for a terminal.
//! - `tsv`     — tab-separated, lossless for piping to `awk`/`cut`.
//! - `csv`     — RFC4180-ish; quoted when the cell contains `,` or `"`.
//! - `json`    — `[{column: value, …}, …]`, one record per row.
//! - `auto`    — pretty when stdout is a TTY, otherwise tsv. Default.
//!
//! `--watch` re-renders whenever another connection commits to the
//! database, detected via the SQLite `data_version` poll in
//! [`crate::commands::watch::watch_loop`] (~500ms latency). The ANSI
//! clear before each redraw is gated on stdout being a TTY so piped
//! output (`--format tsv | tee …`) stays free of escape bytes.

use anyhow::{Context, Result};
use datum_core::db::{Db, ViewResult};
use datum_core::visible::visible;
use serde_json::Value as JsonValue;

use crate::args::{ViewArgs, ViewFormat};
use crate::render::term_layout::{grid, Give};
#[cfg(test)]
use crate::render::visible_width;

/// Typed entry point — the dispatcher in `cmd.rs` calls this.
pub fn view(mut args: ViewArgs, db: &Db) -> Result<()> {
    if args.sql.as_deref() == Some("-") {
        let mut sql = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut sql).context("read stdin")?;
        args.sql = Some(sql);
    }
    if args.list {
        let views = db.list_views()?;
        if views.is_empty() {
            println!("No views installed.");
            return Ok(());
        }
        for v in &views {
            match &v.kit_id {
                Some(kit) => println!("{}  (kit: {kit})", v.name),
                None => println!("{}", v.name),
            }
        }
        return Ok(());
    }
    if args.watch {
        // Re-render whenever an external `datum` write bumps the SQLite
        // data_version (≈500ms latency). Views are plain SELECTs with no
        // "now" indicator, so no periodic time-tick is needed.
        crate::commands::watch::watch_loop(db, None, |db| {
            print!("{}", crate::commands::watch::clear_on_terminal());
            render_once(&args, db)
        })
    } else {
        render_once(&args, db)
    }
}

fn render_once(args: &ViewArgs, db: &Db) -> Result<()> {
    let result = match &args.sql {
        Some(sql) => db.execute_read_only(sql)?,
        None => {
            let row = db
                .get_view(&args.name)
                .with_context(|| format!("look up view '{}'", args.name))?
                .ok_or_else(|| anyhow::anyhow!("no view named '{}'", args.name))?;
            db.run_view(&row, &Default::default())
                .with_context(|| format!("execute view '{}'", args.name))?
        }
    };

    let format = resolve_format(args.format);
    match format {
        ViewFormat::Auto => unreachable!("resolve_format never returns Auto"),
        ViewFormat::Pretty => render_pretty(&result),
        ViewFormat::Tsv => render_tsv(&result),
        ViewFormat::Csv => render_csv(&result),
        ViewFormat::Json => render_json(&result)?,
    }
    Ok(())
}

/// Resolve `Auto` against the current stdout. All concrete formats pass
/// through unchanged.
fn resolve_format(f: ViewFormat) -> ViewFormat {
    match f {
        ViewFormat::Auto => {
            if crate::render::term_layout::is_stdout_tty() {
                ViewFormat::Pretty
            } else {
                ViewFormat::Tsv
            }
        }
        other => other,
    }
}

/// Pretty: aligned columnar text. Column width = max(header, max cell).
/// Numeric-looking cells are right-aligned to keep the column readable.
fn render_pretty(r: &ViewResult) {
    if r.columns.is_empty() {
        println!("(no columns)");
        return;
    }
    if r.rows.is_empty() {
        println!("{}", r.columns.join("  "));
        println!("(0 rows)");
        return;
    }

    // One today for the whole table, so a render across midnight does not
    // print one date two ways.
    let today = crate::render::dates::today();
    let cells: Vec<Vec<String>> = r
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|v| crate::render::dates::date_cell(format_cell_plain(v), today))
                .collect()
        })
        .collect();

    let numeric: Vec<bool> = (0..r.columns.len())
        .map(|i| {
            cells
                .iter()
                .all(|row| !row[i].is_empty() && is_numeric_cell(&row[i]))
        })
        .collect();
    // Fit to the width (da-ky7m6): numbers, dates, times and ids whole.
    let give: Vec<Give> = (r.columns.iter().enumerate())
        .map(|(i, c)| Give::of_column(c, cells.iter().map(|row| &row[i])))
        .collect();
    let heads: Vec<&str> = r.columns.iter().map(String::as_str).collect();
    for line in grid(&heads, &give, &numeric, &cells, true) {
        println!("{}", visible(&line));
    }
    println!(
        "({} row{})",
        r.rows.len(),
        if r.rows.len() == 1 { "" } else { "s" }
    );
}

fn render_tsv(r: &ViewResult) {
    println!("{}", r.columns.join("\t"));
    for row in &r.rows {
        let cells: Vec<String> = row.iter().map(format_cell_tsv).collect();
        println!("{}", cells.join("\t"));
    }
}

fn render_csv(r: &ViewResult) {
    println!(
        "{}",
        r.columns
            .iter()
            .map(|c| csv_escape(c))
            .collect::<Vec<_>>()
            .join(",")
    );
    for row in &r.rows {
        let cells: Vec<String> = row
            .iter()
            .map(|v| csv_escape(&format_cell_plain(v)))
            .collect();
        println!("{}", cells.join(","));
    }
}

fn render_json(r: &ViewResult) -> Result<()> {
    let arr: Vec<JsonValue> = r
        .rows
        .iter()
        .map(|row| {
            let mut obj = serde_json::Map::with_capacity(r.columns.len());
            for (i, col) in r.columns.iter().enumerate() {
                obj.insert(col.clone(), row[i].clone());
            }
            JsonValue::Object(obj)
        })
        .collect();
    let s = serde_json::to_string_pretty(&JsonValue::Array(arr))?;
    println!("{s}");
    Ok(())
}

/// Render a JSON cell value in the natural form for tabular output.
/// Strings drop their JSON quotes; everything else round-trips as JSON
/// so the user can still distinguish e.g. `null` from `"null"`.
fn format_cell_plain(v: &JsonValue) -> String {
    match v {
        JsonValue::Null => "".to_string(),
        JsonValue::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Tab/newline scrubbing for TSV cells. Keeps the column count intact
/// and prevents accidental row breaks from embedded literals.
fn format_cell_tsv(v: &JsonValue) -> String {
    let s = format_cell_plain(v);
    s.replace(['\t', '\n', '\r'], " ")
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        let escaped = s.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        s.to_string()
    }
}

fn is_numeric_cell(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    s.parse::<f64>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn mk_result() -> ViewResult {
        ViewResult {
            columns: vec!["field".into(), "n".into()],
            rows: vec![
                vec![json!("coffee"), json!(7)],
                vec![json!("mood"), json!(3)],
            ],
        }
    }

    #[test]
    fn json_format_emits_array_of_objects() {
        let r = mk_result();
        let arr: Vec<JsonValue> = r
            .rows
            .iter()
            .map(|row| {
                let mut obj = serde_json::Map::new();
                for (i, col) in r.columns.iter().enumerate() {
                    obj.insert(col.clone(), row[i].clone());
                }
                JsonValue::Object(obj)
            })
            .collect();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0].get("field"), Some(&json!("coffee")));
        assert_eq!(arr[0].get("n"), Some(&json!(7)));
    }

    /// da-dhtp: pretty-table padding budgets display columns, so an
    /// emoji cell (2 columns, 1 char) gets one fewer pad space than a
    /// same-char-count ASCII cell and the next column stays aligned.
    #[test]
    fn grid_pads_by_display_width() {
        let rows = vec![vec!["ab".into(), "7".into()], vec!["😊".into(), "7".into()]];
        let lines = grid(
            &["f", "n"],
            &[Give::Text, Give::Whole],
            &[false, true],
            &rows,
            false,
        );
        assert_eq!(lines[1], "ab  7");
        assert_eq!(lines[2], "😊  7");
        // Both rows place the numeric column at the same display offset.
        assert_eq!(visible_width(&lines[1]), visible_width(&lines[2]));
    }

    #[test]
    fn csv_escapes_commas_and_quotes() {
        assert_eq!(csv_escape("plain"), "plain");
        assert_eq!(csv_escape("a,b"), "\"a,b\"");
        assert_eq!(csv_escape("a\"b"), "\"a\"\"b\"");
        assert_eq!(csv_escape("line\nbreak"), "\"line\nbreak\"");
    }

    #[test]
    fn format_cell_plain_strips_string_quotes() {
        assert_eq!(format_cell_plain(&json!("coffee")), "coffee");
        assert_eq!(format_cell_plain(&json!(42)), "42");
        assert_eq!(format_cell_plain(&json!(null)), "");
        assert_eq!(format_cell_plain(&json!(true)), "true");
    }

    #[test]
    fn tsv_scrubs_embedded_separators() {
        assert_eq!(format_cell_tsv(&json!("a\tb")), "a b");
        assert_eq!(format_cell_tsv(&json!("a\nb")), "a b");
    }

    /// `--watch` propagates the first render's error (here: missing view)
    /// instead of looping — same semantics as the old poll loop, now via
    /// `watch_loop`.
    #[test]
    fn watch_propagates_missing_view_error() {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("view_watch.db");
        let db = Db::open(path.to_str().unwrap()).unwrap();
        let args = ViewArgs {
            name: "no_such_view".into(),
            format: ViewFormat::Tsv,
            watch: true,
            list: false,
            sql: None,
        };
        assert!(view(args, &db).is_err());
    }

    #[test]
    fn is_numeric_cell_recognizes_floats_and_ints() {
        assert!(is_numeric_cell("42"));
        assert!(is_numeric_cell("3.14"));
        assert!(is_numeric_cell("-1"));
        assert!(!is_numeric_cell("hello"));
        assert!(!is_numeric_cell(""));
    }
}
