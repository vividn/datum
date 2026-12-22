use thiserror::Error;

use crate::ids::{Hid, Slug};

/// One hit in an ambiguous prefix match — both the slug and hid are surfaced
/// so callers can show users a disambiguating list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefixCandidate {
    pub slug: Slug,
    pub hid: Hid,
}

#[derive(Error, Debug)]
pub enum DatumError {
    /// Not the error's `source()`: its Display already holds rusqlite's
    /// message, and a `{e:#}` walking the chain said it again (da-ls30k).
    #[error("Database error: {0}")]
    Db(rusqlite::Error),

    /// Not the error's `source()`: its Display already holds serde_json's
    /// message, and a `{e:#}` walking the chain said it again (da-te3f2).
    #[error("Serialization error: {0}")]
    Json(serde_json::Error),

    /// Not the error's `source()`, as `Json` (da-te3f2).
    #[error("{0}")]
    Io(std::io::Error),

    #[error("Invalid time: {0}")]
    InvalidTime(String),

    #[error("Invalid field spec: {0}")]
    InvalidFieldSpec(String),

    #[error("Duplicate entry: {0}")]
    Duplicate(String),

    #[error("Entry not found: {0}")]
    NotFound(String),

    #[error("Entry not found: {pattern} (live {field} entries with the state {state}: {count})")]
    NoEntryInState {
        pattern: String,
        field: String,
        state: String,
        count: usize,
    },

    #[error("Entry is tombstoned: {0}")]
    Tombstoned(String),

    #[error("Missing required field: {0}")]
    MissingRequired(String),

    #[error(
        "'{prefix}' is ambiguous and may refer to:{}",
        format_candidates(candidates)
    )]
    AmbiguousPrefix {
        prefix: String,
        candidates: Vec<PrefixCandidate>,
    },

    #[error("Incompatible database schema: {0}")]
    IncompatibleSchema(String),

    /// A migration's `down` step refused to silently destroy data. Surfaced
    /// when rolling a database back across a step that the forward
    /// migration documented as data-destructive (e.g. v2→v3 entries
    /// rewrite). Callers must back up first or accept the loss explicitly.
    #[error("Migration is not reversible: {0}")]
    NotReversible(String),

    /// `_LAST_WITH_PROTECTION` resolved against a stale pointer. The
    /// caller can re-issue with `_LAST` to bypass the time guard, or
    /// touch a document first to refresh the pointer.
    #[error(
        "Last docs were last touched more than {minutes} minutes ago. \
         Use '_LAST' to bypass the protection window, or touch a document first."
    )]
    LastDocsTooOld { minutes: i64 },

    /// `_LAST` / `_LAST_WITH_PROTECTION` was used but no command has
    /// stamped the pointer yet.
    #[error("No previous documents to refer to — touch a document first")]
    NoLastDocsRef,

    /// `_LAST` names entries, none of them live: the last write was undone
    /// or deleted since (da_c4qp7gec). A bare command defaults to `_LAST`,
    /// so the message says what it is and the way out.
    #[error(
        "nothing to act on: the last write (_LAST) was undone or deleted; \
         name an entry: _ (the newest), a hid, or field:time"
    )]
    LastDocsGone,

    /// A replace pinned to the live set its counts were taken from
    /// (`Db::replace_entries`' `if_unchanged`) found a different one.
    #[error("the database changed since its fingerprint was taken")]
    Changed,

    /// A sync handshake's refusal, of a kind a redeemer acts on (da-b6xh6).
    #[error("{1}")]
    Refused(Refusal, String),

    /// A row a sync's fold gives that this copy's write check refuses
    /// (da-xjfol): its op is refused alone, and the receive goes on.
    #[error("{0}")]
    RowRefused(String),

    /// A record the sync chain's fold rejects, on this copy's own write
    /// (`Db::sync_chain_write`, da_fiqu2r53): a refusal, not a failure.
    #[error("the sync chain refuses it: {0}")]
    ChainRefused(String),

    #[error("{0}")]
    Other(String),
}

/// Why a sync handshake refused, as `sync handshake` names it (da-b6xh6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Refusal {
    UnknownInvite,
    InviteUsed,
    InviteExpired,
    /// This copy's sync is paused.
    Paused,
    /// The dialer is no member of the chain as this copy holds it.
    NotMember,
}

fn format_candidates(candidates: &[PrefixCandidate]) -> String {
    let mut s = String::new();
    for c in candidates {
        s.push_str("\n  ");
        s.push_str(&c.hid);
        s.push('\t');
        s.push_str(&c.slug);
    }
    s
}

pub type Result<T> = std::result::Result<T, DatumError>;

impl From<rusqlite::Error> for DatumError {
    fn from(e: rusqlite::Error) -> Self {
        DatumError::Db(e)
    }
}

impl From<datum_parse::ParseError> for DatumError {
    fn from(e: datum_parse::ParseError) -> Self {
        match e {
            datum_parse::ParseError::InvalidTime(s) => DatumError::InvalidTime(s),
            datum_parse::ParseError::InvalidArg(s) => DatumError::Other(s),
            datum_parse::ParseError::MissingRequiredKey(path) => {
                DatumError::Other(datum_parse::ParseError::MissingRequiredKey(path).to_string())
            }
            e @ (datum_parse::ParseError::WrongType { .. }
            | datum_parse::ParseError::RepeatedTime(_)) => DatumError::Other(e.to_string()),
            datum_parse::ParseError::ExtraData(rem) => {
                DatumError::Other(format!("Extra data with no matching key: {rem:?}"))
            }
            datum_parse::ParseError::AliasCycle(path) => {
                DatumError::Other(format!("Alias cycle: {}", path.join(" → ")))
            }
            datum_parse::ParseError::HelpRequested(Some(cmd)) => {
                DatumError::Other(format!("help requested for '{cmd}'"))
            }
            datum_parse::ParseError::HelpRequested(None) => {
                DatumError::Other("help requested".to_string())
            }
            datum_parse::ParseError::VersionRequested => {
                DatumError::Other("version requested".to_string())
            }
            datum_parse::ParseError::ManRequested(Some(cmd)) => {
                DatumError::Other(format!("man requested for '{cmd}'"))
            }
            datum_parse::ParseError::ManRequested(None) => {
                DatumError::Other("man requested".to_string())
            }
            e @ datum_parse::ParseError::GrammarRequested(_) => DatumError::Other(e.to_string()),
        }
    }
}

impl From<serde_json::Error> for DatumError {
    fn from(e: serde_json::Error) -> Self {
        DatumError::Json(e)
    }
}

impl From<std::io::Error> for DatumError {
    fn from(e: std::io::Error) -> Self {
        DatumError::Io(e)
    }
}

#[cfg(test)]
mod tests {
    use super::DatumError;

    /// A held write lock is named once however far its chain is walked, as
    /// `{e:#}` walks it: `Db`'s Display already holds rusqlite's message
    /// (da-ls30k). `busy` still reads the code under it.
    #[test]
    fn a_database_error_says_its_message_once_down_its_chain() {
        let e = DatumError::from(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
            Some("database is locked".into()),
        ));
        let mut said = e.to_string();
        let mut cause = std::error::Error::source(&e);
        while let Some(c) = cause {
            said += &format!(": {c}");
            cause = c.source();
        }
        assert_eq!(said, "Database error: database is locked");
        assert!(crate::db::busy(&e));
    }

    #[test]
    fn parse_missing_required_field_preserves_hint_in_conversion() {
        let err = DatumError::from(datum_parse::ParseError::MissingRequiredKey("field".into()));

        assert_eq!(
            err.to_string(),
            "Missing required key: field — bare `<FIELD>` positional required first; `KEY=VALUE` tokens bind to data keys, not the field slot. Try: `datum <command> <field> KEY=VALUE`."
        );
    }

    /// What `{e:#}` says: the error, then each cause down its chain.
    fn down_its_chain(e: &DatumError) -> String {
        let mut said = e.to_string();
        let mut cause = std::error::Error::source(e);
        while let Some(c) = cause {
            said += &format!(": {c}");
            cause = c.source();
        }
        said
    }

    /// `Json`'s and `Io`'s Displays already hold their cause (da-te3f2).
    #[test]
    fn a_json_error_says_its_message_once_down_its_chain() {
        let e = DatumError::from(serde_json::from_str::<serde_json::Value>("{").unwrap_err());
        assert_eq!(
            down_its_chain(&e),
            "Serialization error: EOF while parsing an object at line 1 column 1"
        );
    }

    #[test]
    fn an_io_error_says_its_message_once_down_its_chain() {
        let e = DatumError::from(std::io::Error::other("no room left"));
        assert_eq!(down_its_chain(&e), "no room left");
    }
}
