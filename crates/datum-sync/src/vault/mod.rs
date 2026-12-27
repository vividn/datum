//! The sync vault's store (docs/sync-vault.md §3.6, da-qrtmm): where a chain's
//! encrypted bundles are kept while no copy is online to hold them. It holds
//! named blobs and nothing more. The format, the keys, which names a copy has
//! read and compaction are its caller's, the same over every store: Dropbox's
//! app folder ([`DropboxStore`]), OneDrive's ([`OneDriveStore`]), an
//! S3-compatible bucket ([`S3Store`]), a relay, or
//! [`LocalStore`], a directory,
//! which the rest of the vault is built and tested against.
//!
//! Named [`VaultStore`] so the wire crate's `Store`, a session's view of a
//! copy, keeps meaning that alone.

mod bundle;
pub mod channel;
mod cipher;
#[cfg(test)]
mod contract;
#[cfg(feature = "net")]
pub mod dropbox;
mod local;
#[cfg(feature = "net")]
pub mod onedrive;
#[cfg(feature = "net")]
pub mod s3;
pub mod s3_grant;

#[cfg(feature = "net")]
pub use dropbox::DropboxStore;
pub use local::LocalStore;
#[cfg(feature = "net")]
pub use onedrive::OneDriveStore;
#[cfg(feature = "net")]
pub use s3::S3Store;

use std::fmt;

/// A store of named blobs. A name is a `/`-separated path relative to the
/// store's root (`<chain>/keys/<digest>.json`), each part neither empty nor
/// starting with `.`. A blob is never changed once put: a writer makes a name
/// no other writer makes (a ULID), so the design needs no compare-and-swap: `put_new`'s
/// refusal of a held name is a put-if-absent, which a store may lean on.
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
    /// The names under `folder` that were deleted, those of the last whole
    /// listing or asked now; `None` where the store shows none
    /// (docs/sync-vault.md §2.3).
    fn deleted(&self, _folder: &str) -> Result<Option<Vec<String>>, VaultError> {
        Ok(None)
    }
    /// The grant's refresh token, where a refresh replaced the one it was
    /// made with (OneDrive's): kept in its place, or the grant ends unused.
    fn renewed(&self) -> Option<String> {
        None
    }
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
                "the vault's grant has ended, as it does when its person disconnects the vault: ask them to connect it \
                 once more on one full device (`datum sync vault connect`, or Sync on datum.day), and to keep that \
                 device, or its datum.day tab, open while this copy syncs once; it takes the new grant by itself"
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

#[cfg(feature = "net")]
/// A new file only this user reads (on unix), never one there already nor
/// through a link planted at its name (`create_new`, O_EXCL): where a
/// store's curl reads an upload's bytes, its stdin carrying the config.
fn private_file(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    open.open(path)
}

#[cfg(feature = "net")]
/// A value in a curl config, quoted: a newline in it could start another
/// directive, so it is escaped as curl reads it, as are `\\` and `"`.
fn quote(value: &str) -> String {
    let mut q = String::from("\"");
    for c in value.chars() {
        match c {
            '\\' => q.push_str("\\\\"),
            '"' => q.push_str("\\\""),
            '\n' => q.push_str("\\n"),
            '\r' => q.push_str("\\r"),
            '\t' => q.push_str("\\t"),
            c => q.push(c),
        }
    }
    q.push('"');
    q
}

#[cfg(feature = "net")]
/// Whether a call answered `status` goes again after its `tries`th try, and
/// when: a provider busy (429) or failing (5xx) is asked three times more,
/// after the wait it asks for (`after`, in seconds) or 1, 2, 4 s, at most 30.
/// A write tried again after it landed meets its own name: `put_new`'s
/// `Exists`, which a push takes as done.
fn again(status: u16, tries: u32, after: Option<u64>) -> Option<std::time::Duration> {
    (tries <= 3 && (status == 429 || (500..600).contains(&status)))
        .then(|| std::time::Duration::from_secs(after.unwrap_or(1 << (tries - 1)).min(30)))
}
