//! The sync vault's store (docs/sync-vault.md §3.6, da-qrtmm): where a chain's
//! encrypted bundles are kept while no copy is online to hold them. It holds
//! named blobs and nothing more. The format, the keys, which names a copy has
//! read and compaction are its caller's, the same over every store: Dropbox's
//! app folder ([`DropboxStore`]), an S3-compatible bucket, a relay, or [`LocalStore`], a directory,
//! which the rest of the vault is built and tested against.
//!
//! Named [`VaultStore`] so the wire crate's `Store`, a session's view of a
//! copy, keeps meaning that alone.

#[cfg(test)]
mod contract;
pub mod dropbox;
mod local;

pub use dropbox::DropboxStore;
pub use local::LocalStore;

use std::fmt;

/// A store of named blobs. A name is a `/`-separated path relative to the
/// store's root (`<chain>/keys/<digest>.json`), each part neither empty nor
/// starting with `.`. A blob is never changed once put: a writer makes a name
/// no other writer makes (a ULID), so the design needs no conditional write.
/// A handle is one grant: [`VaultStore::revoke`] ends it and no other.
pub trait VaultStore {
    /// One page of the names the store holds, in an order the store keeps,
    /// from `cursor` (`None`: the first page), and the cursor of the next
    /// page, `None` once this page is the last. A cursor is the store's own,
    /// to be handed back as it was given.
    fn list(&self, cursor: Option<&str>) -> Result<(Vec<String>, Option<String>), VaultError>;
    /// The bytes put under `name`; [`VaultError::NotFound`] when there are none.
    fn get(&self, name: &str) -> Result<Vec<u8>, VaultError>;
    /// Keeps `bytes` under `name`, which no blob may hold yet
    /// ([`VaultError::Exists`]): a blob is all there or not there at all.
    fn put_new(&self, name: &str, bytes: &[u8]) -> Result<(), VaultError>;
    /// Removes the blob under `name`; [`VaultError::NotFound`] when there is none.
    fn delete(&self, name: &str) -> Result<(), VaultError>;
    /// Ends this handle's grant: every later call on it, this one again
    /// included, fails with [`VaultError::Revoked`].
    fn revoke(&self) -> Result<(), VaultError>;
}

/// Why a [`VaultStore`] call failed.
#[derive(Debug)]
pub enum VaultError {
    /// `put_new` of a name the store already holds.
    Exists(String),
    /// `get` or `delete` of a name the store does not hold.
    NotFound(String),
    /// The grant has ended.
    Revoked,
    /// A name that is no path the store keeps, and why.
    BadName(String, &'static str),
    /// The store itself failed: a disk, a network.
    Io(std::io::Error),
}

impl fmt::Display for VaultError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VaultError::Exists(name) => write!(f, "the vault already holds {name}"),
            VaultError::NotFound(name) => write!(f, "the vault holds no {name}"),
            VaultError::Revoked => write!(
                f,
                "the vault's grant has ended: connect the vault again (`datum sync vault connect`)"
            ),
            VaultError::BadName(name, why) => write!(f, "no vault name: {name:?}: {why}"),
            VaultError::Io(e) => write!(f, "the vault failed: {e}"),
        }
    }
}

impl std::error::Error for VaultError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            VaultError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for VaultError {
    fn from(e: std::io::Error) -> Self {
        VaultError::Io(e)
    }
}

/// Refuses a name that is no store path (see [`VaultStore`]).
fn check_name(name: &str) -> Result<(), VaultError> {
    let bad = |why| Err(VaultError::BadName(name.to_owned(), why));
    if name.is_empty() {
        return bad("empty");
    }
    if name.contains(['\\', '\0']) {
        return bad("holds a backslash or a NUL");
    }
    for part in name.split('/') {
        if part.is_empty() {
            return bad("an empty part");
        }
        if part.starts_with('.') {
            return bad("a part starting with '.'");
        }
    }
    Ok(())
}
