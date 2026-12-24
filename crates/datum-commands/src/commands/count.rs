//! `datum count` — count live entries, optionally grouped or time-bounded.

use anyhow::Result;
use datum_core::db::{Db, GroupColumn, GroupCount};
use datum_core::time::chrono_compat::timestamp;

use crate::args::{CountArgs, ShowFlag};
use crate::commands::time_bounds::parse_since;

/// Structured result of `count` — either a single total or a grouped
/// tally. Exposed so tests can assert on the data without parsing stdout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CountResult {
    Total(usize),
    Grouped(Vec<GroupCount>),
}

pub fn compute_count(args: &CountArgs, db: &Db) -> Result<CountResult> {
    let since_utc = args.since.as_deref().map(parse_since).transpose()?;

    if let Some(raw) = &args.group_by {
        let col: GroupColumn = raw.parse().map_err(|e: String| anyhow::anyhow!(e))?;
        let mut rows = db.count_entries_grouped(&args.fields, col, since_utc.map(timestamp))?;
        if col == GroupColumn::Client {
            let label = crate::commands::sync::client_labeller(db)?;
            rows.iter_mut().for_each(|(k, ..)| *k = label(k));
        }
        return Ok(CountResult::Grouped(rows));
    }

    let n = db.count_entries_filtered(&args.fields, since_utc.map(timestamp))?;
    Ok(CountResult::Total(n))
}

pub fn count(args: CountArgs, db: &Db) -> Result<()> {
    let result = compute_count(&args, db)?;
    if args.show == ShowFlag::None {
        return Ok(());
    }
    match (&result, args.show == ShowFlag::Json) {
        (CountResult::Total(n), false) => println!("{n}"),
        (CountResult::Total(n), true) => {
            println!("{}", serde_json::json!({ "count": n }));
        }
        (CountResult::Grouped(rows), false) => {
            for (k, n, ..) in rows {
                println!("{n}\t{k}");
            }
        }
        (CountResult::Grouped(rows), true) => {
            let arr: Vec<_> = rows
                .iter()
                .map(|(k, n, last, first)| {
                    serde_json::json!({ "key": k, "count": n, "last": last, "first": first })
                })
                .collect();
            println!("{}", serde_json::Value::Array(arr));
        }
    }
    Ok(())
}
