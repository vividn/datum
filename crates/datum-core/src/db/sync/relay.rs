//! `datum sync relay [<URL> | --unset]` (da-yts41): the iroh relay this copy
//! connects through, n0's while none is set. This copy's alone, in `_meta`,
//! never synced: which relay a device reaches is that device's business.
//! `DATUM_SYNC_RELAY` still wins over it, for the tests' local relay.

use rusqlite::{params, OptionalExtension};

use crate::db::Db;
use crate::error::{DatumError, Result};

impl Db {
    /// The relay set for this copy, if one is.
    pub fn sync_relay(&self) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT value FROM _meta WHERE key = 'sync_relay'",
                [],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Set this copy's relay, or with `None` go back to n0's. Only an
    /// http(s) URL naming a host is taken: the endpoint parses it again as
    /// it binds.
    pub fn sync_set_relay(&self, url: Option<&str>) -> Result<()> {
        let host = |u: &str| {
            let rest = u
                .strip_prefix("https://")
                .or_else(|| u.strip_prefix("http://"));
            rest.is_some_and(|r| {
                !r.split('/').next().unwrap_or("").is_empty() && !r.contains(char::is_whitespace)
            })
        };
        match url {
            Some(u) if !host(u) => Err(DatumError::Other(format!(
                "a relay is an http(s) URL naming its host, got '{u}'"
            ))),
            Some(u) => {
                self.conn.execute(
                    "INSERT OR REPLACE INTO _meta (key, value) VALUES ('sync_relay', ?1)",
                    params![u],
                )?;
                Ok(())
            }
            None => {
                self.conn
                    .execute("DELETE FROM _meta WHERE key = 'sync_relay'", [])?;
                Ok(())
            }
        }
    }
}
