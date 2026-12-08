//! `datum sync relay [<URL> | --unset]` (da-yts41): the iroh relay this copy
//! connects through, n0's while none is set. This copy's alone, in `_meta`,
//! never synced: which relay a device reaches is that device's business.
//! `DATUM_SYNC_RELAY` still wins over it, for the tests' local relay.

use rusqlite::{params, OptionalExtension};

use crate::db::Db;
use crate::error::Result;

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

    /// Set this copy's relay, or with `None` go back to n0's. The caller
    /// takes only a URL the endpoint binds (`sync relay` parses it as the
    /// endpoint does, da-3id8q): core has no URL parser of its own.
    pub fn sync_set_relay(&self, url: Option<&str>) -> Result<()> {
        match url {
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
