//! `integrity_warnings` reads and resolution paths. Detection lives in
//! `crate::integrity`; this module is the `Db`-facing API that wraps those
//! free functions for callers that already hold a [`Db`] handle.

use crate::error::{DatumError, Result};
use crate::time::now_timestamp;
use jiff::Timestamp;

use super::Db;

impl Db {
    /// List rows from `integrity_warnings`.
    pub fn list_integrity_warnings(
        &self,
        filter: &crate::integrity::ListFilter,
    ) -> Result<Vec<crate::integrity::IntegrityWarning>> {
        crate::integrity::list(&self.conn, filter)
    }

    /// Fetch one integrity-warning row by its short hid or full id.
    pub fn get_integrity_warning(
        &self,
        token: &str,
    ) -> Result<Option<crate::integrity::IntegrityWarning>> {
        crate::integrity::get_by_hid_or_id(&self.conn, token)
    }

    /// Resolve an integrity warning: mark the row and apply the side effect
    /// implied by `resolution`.
    ///
    /// Side-effect matrix:
    /// - `CloseOlder` / `AutoCloseOlder`: end the older ongoing entry at
    ///   `local_entry.at` (no-op if no `remote_entry`).
    /// - `KeepBoth`: no entry mutation.
    pub fn resolve_integrity_warning(
        &self,
        token: &str,
        resolution: crate::integrity::Resolution,
    ) -> Result<crate::integrity::IntegrityWarning> {
        // Read before the lock, and resolved on the database it was read
        // from (da-8i7f0).
        let warning = self.compute_then_write_with(
            |_| self.pending_warning(token),
            |tx, warning| {
                match resolution {
                    crate::integrity::Resolution::CloseOlder
                    | crate::integrity::Resolution::AutoCloseOlder => {
                        if let Some(older) = warning.remote_entry.as_ref() {
                            crate::integrity::close_older_at(
                                self,
                                older,
                                warning.local_entry.at.as_ref(),
                            )?;
                        }
                    }
                    crate::integrity::Resolution::KeepBoth => {}
                }
                crate::integrity::mark_resolved(tx, &warning.id, resolution, now_timestamp())?;
                Ok(warning)
            },
        )?;
        Ok(self
            .get_integrity_warning(&warning.id)?
            .expect("just-resolved warning vanished"))
    }

    /// The warning `token` names, while it is pending.
    fn pending_warning(&self, token: &str) -> Result<crate::integrity::IntegrityWarning> {
        let warning = self
            .get_integrity_warning(token)?
            .ok_or_else(|| DatumError::NotFound(format!("integrity warning {token}")))?;
        if warning.resolution.is_some() {
            return Err(DatumError::Other(format!(
                "integrity warning {} already resolved ({})",
                warning.hid,
                warning.resolution.clone().unwrap_or_default()
            )));
        }
        Ok(warning)
    }

    /// Count of pending integrity warnings (`resolution IS NULL`). The
    /// `now` view uses this to print a top-line warning.
    pub fn pending_integrity_count(&self) -> Result<u32> {
        // da-sidz: keep this count consistent with `integrity::list` — a
        // warning whose trigger entry has been soft-deleted is moot, so it
        // must not inflate the `now`-view pending count either.
        let n: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM integrity_warnings
                 WHERE resolution IS NULL
                   AND NOT EXISTS (SELECT 1 FROM entries d
                                    WHERE d.slug = entry_slug AND d.deleted_at IS NOT NULL)",
                [],
                |row| row.get(0),
            )
            .map_err(DatumError::Db)?;
        Ok(n as u32)
    }

    /// Run the auto-resolver. `min_age_secs` is the delay before a pending
    /// warning becomes eligible.
    pub fn auto_resolve_integrity(
        &self,
        now: Timestamp,
        min_age_secs: i64,
    ) -> Result<Vec<crate::integrity::IntegrityWarning>> {
        // The eligible warnings are found before the lock (da-8i7f0).
        self.compute_then_write_with(
            |view| crate::integrity::auto_resolvable(view.conn(), now, min_age_secs),
            |tx, pending| crate::integrity::auto_resolve(self, tx, now, pending),
        )
    }

    /// Count of live ongoing entries on `field`. The `now` view uses this
    /// to prepend an overlap warning when the count is >1.
    pub fn open_count_for_field(&self, field: &str) -> Result<u32> {
        crate::integrity::open_entries_for_field(&self.conn, field)
    }
}
