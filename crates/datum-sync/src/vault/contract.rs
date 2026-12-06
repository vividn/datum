//! What every [`VaultStore`] does, whichever it is: each store's tests run
//! these against a fresh store of their own. A listing's order is the
//! store's, so names are compared sorted.

use super::{VaultError, VaultStore};

/// A fresh, empty store, and handles on it.
pub(crate) trait Fixture {
    type Store: VaultStore;
    /// A handle on the store, on a grant of its own, listing at most `page`
    /// names a page.
    fn handle(&self, page: usize) -> Self::Store;
}

/// Runs every case, each on a store `fresh` makes.
pub(crate) fn run<F: Fixture>(fresh: impl Fn() -> F) {
    a_blob_put_is_got_listed_and_deleted(&fresh());
    put_new_refuses_a_name_held_and_keeps_the_first(&fresh());
    a_listing_resumes_from_its_cursor(&fresh());
    revoke_fails_every_later_call_and_only_on_its_handle(&fresh());
    a_name_that_is_no_path_is_refused(&fresh());
}

/// Every name, page by page from the first, sorted.
pub(crate) fn all(store: &impl VaultStore) -> Vec<String> {
    let (mut names, mut cursor) = store.list(None).unwrap();
    while let Some(c) = cursor {
        let (more, next) = store.list(Some(&c)).unwrap();
        assert!(!more.is_empty(), "a cursor points at a page with names");
        names.extend(more);
        cursor = next;
    }
    names.sort();
    names
}

fn a_blob_put_is_got_listed_and_deleted(f: &impl Fixture) {
    let store = f.handle(1000);
    assert_eq!(store.list(None).unwrap(), (vec![], None));
    store.put_new("c/keys/k.json", b"{}").unwrap();
    store.put_new("c/a/e/01.dmb", b"\x00bytes\xff").unwrap();
    assert_eq!(store.get("c/a/e/01.dmb").unwrap(), b"\x00bytes\xff");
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

fn put_new_refuses_a_name_held_and_keeps_the_first(f: &impl Fixture) {
    let store = f.handle(1000);
    store.put_new("c/x.dmb", b"first").unwrap();
    let again = store.put_new("c/x.dmb", b"second");
    assert!(matches!(again, Err(VaultError::Exists(n)) if n == "c/x.dmb"));
    // The same bytes again are refused too: a name is put once.
    let same = store.put_new("c/x.dmb", b"first");
    assert!(matches!(same, Err(VaultError::Exists(_))), "{same:?}");
    assert_eq!(store.get("c/x.dmb").unwrap(), b"first");
    // A directory's name is held too, and holds no blob.
    assert!(matches!(
        store.put_new("c", b"x"),
        Err(VaultError::Exists(_))
    ));
    assert!(matches!(store.get("c"), Err(VaultError::NotFound(_))));
    assert!(matches!(store.delete("c"), Err(VaultError::NotFound(_))));
    // And a blob's name holds no names under it, as a file holds no files.
    assert!(
        matches!(store.put_new("c/x.dmb/y", b"x"), Err(VaultError::Exists(_))),
        "a name under a blob's"
    );
    assert_eq!(all(&store), ["c/x.dmb"]);
}

fn a_listing_resumes_from_its_cursor(f: &impl Fixture) {
    let store = f.handle(2);
    for n in ["e", "a", "d", "b/1", "c"] {
        store.put_new(n, n.as_bytes()).unwrap();
    }
    // A page holds at most about `page` names (Dropbox's limit is
    // approximate), and one only where it is not the last.
    let (first, cursor) = store.list(None).unwrap();
    assert!(
        !first.is_empty() && cursor.is_some(),
        "{first:?} {cursor:?}"
    );
    let mut seen = first;
    let mut cursor = cursor;
    // A name put after the first page is reached.
    store.put_new("f", b"f").unwrap();
    while let Some(c) = cursor {
        let (more, next) = store.list(Some(&c)).unwrap();
        assert!(!more.is_empty(), "a cursor points at a page with names");
        seen.extend(more);
        cursor = next;
    }
    seen.sort();
    assert_eq!(seen, ["a", "b/1", "c", "d", "e", "f"]);
}

fn revoke_fails_every_later_call_and_only_on_its_handle(f: &impl Fixture) {
    let store = f.handle(1000);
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
    // Another grant on the same store goes on, with the blob kept.
    let other = f.handle(1000);
    assert_eq!(other.get("c/x").unwrap(), b"x");
    assert_eq!(all(&other), ["c/x"]);
}

fn a_name_that_is_no_path_is_refused(f: &impl Fixture) {
    let store = f.handle(1000);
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
