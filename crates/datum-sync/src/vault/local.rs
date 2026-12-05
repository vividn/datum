//! A [`VaultStore`] that is a directory of files, one per name: what the
//! vault's tests run on, and a vault on a disk two copies share.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use super::{check_name, VaultError, VaultStore};

/// A directory as a vault. A name is a file's path under the root; a blob is
/// written aside under `.tmp/` and then linked into place, which fails where
/// the name is held, so `put_new` never overwrites and no reader sees half a
/// blob. A listing is the names in sorted order, its cursor the last name of
/// the page before. A handle is one grant: [`VaultStore::revoke`] ends this
/// handle and leaves the directory, and any other handle on it, as they were.
/// Each page walks and sorts the whole tree: a store for tests and a small
/// shared disk, not a large vault.
#[derive(Debug)]
pub struct LocalStore {
    root: PathBuf,
    page: usize,
    revoked: AtomicBool,
}

/// Names in one page of a listing, unless [`LocalStore::paged`] says another.
const PAGE: usize = 1000;

/// Tells this process's blobs being written apart.
static WRITING: AtomicU64 = AtomicU64::new(0);

impl LocalStore {
    /// The vault in `root`, made if it is not there.
    pub fn new(root: impl Into<PathBuf>) -> std::io::Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root)?;
        Ok(LocalStore {
            root,
            page: PAGE,
            revoked: AtomicBool::new(false),
        })
    }

    /// The same vault, listing at most `page` names a page.
    pub fn paged(mut self, page: usize) -> Self {
        self.page = page.max(1);
        self
    }

    /// Where `name` is kept, once the grant and the name are checked.
    fn path(&self, name: &str) -> Result<PathBuf, VaultError> {
        self.live()?;
        check_name(name)?;
        Ok(self.root.join(name))
    }

    fn live(&self) -> Result<(), VaultError> {
        match self.revoked.load(Ordering::SeqCst) {
            true => Err(VaultError::Revoked),
            false => Ok(()),
        }
    }
}

/// Every file under `dir`, as names relative to the root (`prefix` is
/// `dir`'s), skipping a link, which `put_new` never makes, and anything
/// whose name starts with `.`.
fn walk(dir: &Path, prefix: &str, names: &mut Vec<String>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let Some(part) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if part.starts_with('.') {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            continue;
        }
        let name = format!("{prefix}{part}");
        if kind.is_dir() {
            walk(&entry.path(), &format!("{name}/"), names)?;
        } else {
            names.push(name);
        }
    }
    Ok(())
}

/// `get` and `delete` read a missing file, or a directory, as no blob.
fn missing(e: std::io::Error, name: &str, path: &Path) -> VaultError {
    if e.kind() == ErrorKind::NotFound || path.is_dir() {
        VaultError::NotFound(name.to_owned())
    } else {
        VaultError::Io(e)
    }
}

impl VaultStore for LocalStore {
    fn list(&self, cursor: Option<&str>) -> Result<(Vec<String>, Option<String>), VaultError> {
        self.live()?;
        let mut names = Vec::new();
        walk(&self.root, "", &mut names)?;
        names.sort();
        let mut rest = names
            .into_iter()
            .filter(|n| cursor.is_none_or(|c| n.as_str() > c));
        let page: Vec<String> = rest.by_ref().take(self.page).collect();
        let next = match rest.next() {
            Some(_) => page.last().cloned(),
            None => None,
        };
        Ok((page, next))
    }

    fn get(&self, name: &str) -> Result<Vec<u8>, VaultError> {
        let path = self.path(name)?;
        fs::read(&path).map_err(|e| missing(e, name, &path))
    }

    fn put_new(&self, name: &str, bytes: &[u8]) -> Result<(), VaultError> {
        let path = self.path(name)?;
        let aside = self.root.join(".tmp");
        fs::create_dir_all(&aside)?;
        let tmp = aside.join(format!(
            "{}-{}",
            std::process::id(),
            WRITING.fetch_add(1, Ordering::Relaxed)
        ));
        let linked = (|| {
            // A file left aside by a crash under a reused pid is overwritten,
            // and its `AlreadyExists` never read as the name being held.
            let mut file = fs::File::create(&tmp)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?;
            }
            fs::hard_link(&tmp, &path)
        })();
        let _ = fs::remove_file(&tmp);
        linked.map_err(|e| match e.kind() {
            ErrorKind::AlreadyExists => VaultError::Exists(name.to_owned()),
            _ => VaultError::Io(e),
        })
    }

    fn delete(&self, name: &str) -> Result<(), VaultError> {
        let path = self.path(name)?;
        fs::remove_file(&path).map_err(|e| missing(e, name, &path))
    }

    fn revoke(&self) -> Result<(), VaultError> {
        self.live()?;
        self.revoked.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, LocalStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalStore::new(dir.path().join("vault")).unwrap();
        (dir, store)
    }

    /// Every name, page by page from the first.
    fn all(store: &LocalStore) -> Vec<String> {
        let (mut names, mut cursor) = store.list(None).unwrap();
        while let Some(c) = cursor {
            let (more, next) = store.list(Some(&c)).unwrap();
            assert!(!more.is_empty(), "a cursor points at a page with names");
            names.extend(more);
            cursor = next;
        }
        names
    }

    #[test]
    fn a_blob_put_is_got_listed_and_deleted() {
        let (_dir, store) = store();
        assert_eq!(store.list(None).unwrap(), (vec![], None));
        store.put_new("c/keys/k.json", b"{}").unwrap();
        store.put_new("c/a/e/01.dmb", b"\x00bytes").unwrap();
        assert_eq!(store.get("c/a/e/01.dmb").unwrap(), b"\x00bytes");
        assert_eq!(store.get("c/keys/k.json").unwrap(), b"{}");
        assert_eq!(all(&store), ["c/a/e/01.dmb", "c/keys/k.json"]);

        store.delete("c/a/e/01.dmb").unwrap();
        assert!(matches!(
            store.get("c/a/e/01.dmb"),
            Err(VaultError::NotFound(_))
        ));
        assert!(matches!(
            store.delete("c/a/e/01.dmb"),
            Err(VaultError::NotFound(_))
        ));
        assert_eq!(all(&store), ["c/keys/k.json"]);
    }

    #[test]
    fn put_new_refuses_a_name_held_and_keeps_the_first() {
        let (_dir, store) = store();
        store.put_new("c/x.dmb", b"first").unwrap();
        let again = store.put_new("c/x.dmb", b"second");
        assert!(matches!(again, Err(VaultError::Exists(n)) if n == "c/x.dmb"));
        assert_eq!(store.get("c/x.dmb").unwrap(), b"first");
        // A directory's name is held too, and holds no blob.
        assert!(matches!(
            store.put_new("c", b"x"),
            Err(VaultError::Exists(_))
        ));
        assert!(matches!(store.get("c"), Err(VaultError::NotFound(_))));
        assert!(matches!(store.delete("c"), Err(VaultError::NotFound(_))));
        // Nothing is left aside, and nothing aside is listed.
        assert_eq!(all(&store), ["c/x.dmb"]);
        let aside = fs::read_dir(store.root.join(".tmp")).unwrap().count();
        assert_eq!(aside, 0);
    }

    #[test]
    fn a_listing_resumes_from_its_cursor() {
        let (_dir, store) = store();
        let store = store.paged(2);
        for n in ["e", "a", "d", "b/1", "c"] {
            store.put_new(n, n.as_bytes()).unwrap();
        }
        let (first, cursor) = store.list(None).unwrap();
        assert_eq!(first, ["a", "b/1"]);
        let cursor = cursor.unwrap();
        // A name put after the first page and sorting past it is reached.
        store.put_new("f", b"f").unwrap();
        let (second, cursor) = store.list(Some(&cursor)).unwrap();
        assert_eq!(second, ["c", "d"]);
        let (third, cursor) = store.list(cursor.as_deref()).unwrap();
        assert_eq!(
            (third, cursor),
            (vec!["e".to_owned(), "f".to_owned()], None)
        );
        // A page exactly the last names says it is the last.
        store.delete("f").unwrap();
        assert_eq!(
            store.list(Some("c")).unwrap(),
            (vec!["d".to_owned(), "e".to_owned()], None)
        );
    }

    #[test]
    fn revoke_fails_every_later_call_and_only_on_its_handle() {
        let (dir, store) = store();
        store.put_new("c/x", b"x").unwrap();
        store.revoke().unwrap();
        assert!(matches!(store.list(None), Err(VaultError::Revoked)));
        assert!(matches!(store.get("c/x"), Err(VaultError::Revoked)));
        assert!(matches!(
            store.put_new("c/y", b"y"),
            Err(VaultError::Revoked)
        ));
        assert!(matches!(store.delete("c/x"), Err(VaultError::Revoked)));
        assert!(matches!(store.revoke(), Err(VaultError::Revoked)));
        // Another grant on the same directory goes on, with the blob kept.
        let other = LocalStore::new(dir.path().join("vault")).unwrap();
        assert_eq!(other.get("c/x").unwrap(), b"x");
        assert_eq!(all(&other), ["c/x"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_no_name() {
        let (dir, store) = store();
        store.put_new("c/x", b"x").unwrap();
        let elsewhere = dir.path().join("elsewhere");
        fs::create_dir(&elsewhere).unwrap();
        fs::write(elsewhere.join("y"), b"y").unwrap();
        std::os::unix::fs::symlink(&elsewhere, store.root.join("c/dir")).unwrap();
        std::os::unix::fs::symlink(elsewhere.join("y"), store.root.join("c/file")).unwrap();
        assert_eq!(all(&store), ["c/x"]);
    }

    #[test]
    fn a_name_that_is_no_path_is_refused() {
        let (_dir, store) = store();
        for bad in [
            "", "/a", "a/", "a//b", "../a", "a/../b", ".tmp/x", "a/.b", "a\\b", "a\0",
        ] {
            let put = store.put_new(bad, b"x");
            assert!(
                matches!(put, Err(VaultError::BadName(..))),
                "{bad:?}: {put:?}"
            );
            assert!(
                matches!(store.get(bad), Err(VaultError::BadName(..))),
                "{bad:?}"
            );
            assert!(
                matches!(store.delete(bad), Err(VaultError::BadName(..))),
                "{bad:?}"
            );
        }
        assert_eq!(all(&store), Vec::<String>::new());
    }
}
