//! `datum backup connect dropbox | s3` and `--to dropbox:` / `--to s3:`
//! (da-9g5w9): backups into a store of their own, apart from the sync vault.
//! vividn, 2026-12-05: «a user should be able to easily grab and use a backup
//! even if everything has collapsed around them». So a backup there is what
//! it is in a directory, a gzipped JSONL of the live entries that any tool
//! reads and `datum db restore` reads back, never encrypted. And it never
//! goes in the vault's own folder, which every agent's grant reaches: on
//! Dropbox it is a second app, «datum backup», whose grant only the person's
//! own devices hold; on S3 or R2 a bucket, or a prefix with a key of its own.
//!
//! The rotation is the directory's (`backup_rotation.rs`), run in a staging
//! directory of this device's, `<data dir>/backup-stores/<store>/`: its
//! `store.json` holds the grant (0600) and marks the directory a store's, its
//! indexes say what the rotation holds, and a slot's file stays there only
//! until it is in the store. Each step puts the slot it wrote, then deletes
//! the slot it replaced, by the name the index kept: the step reads nothing
//! from the store, so its grant need not read (Dropbox: no
//! `files.content.read`; S3: `PutObject`, and `DeleteObject` to rotate).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
#[cfg(feature = "net")]
use datum_parse::time::{system_timestamp, TimestampExt};
use serde_json::Value;

/// What the person reads wherever a backup to a store is turned on (the bead's
/// words, da-9g5w9).
pub const PROVIDER_READS: &str = "This backup is readable by you and by your storage provider \
     (Dropbox, or whoever holds the bucket). It isn't encrypted, so you can always open it.";

/// What a stolen grant can still do, and its undo (docs/sync-vault.md §7),
/// said as it is connected.
#[cfg(feature = "net")]
const STOLEN_DROPBOX: &str = "A stolen copy of this grant cannot read a backup, but can delete or \
     overwrite one: Dropbox keeps deleted files and earlier versions for 30 days (Basic, Plus, \
     Family; longer on other plans), restored from its website. «datum backup» must be an App \
     folder app, never Full Dropbox\n";
#[cfg(feature = "net")]
const STOLEN_S3: &str = "A stolen copy of this key can delete or overwrite what the bucket holds. \
     On AWS, turn the bucket's versioning on and keep s3:DeleteObjectVersion and \
     s3:PutLifecycleConfiguration out of the key: an earlier version then stays, restored from the \
     console, and a lifecycle rule expiring noncurrent versions frees old slots. R2 has no \
     versioning: a bucket lock rule keeps each backup for its days\n";

/// The file in a staging directory that holds its store's grant.
const STORE_FILE: &str = "store.json";
/// The names the store still holds that the rotation replaced: a delete that
/// failed, tried again at the next step.
#[cfg(feature = "net")]
const DELETING_FILE: &str = "deleting.json";
/// The Dropbox app key of «datum backup» where `--app-key` names none: the
/// app's own configuration, as the vault's is (docs/sync-vault.md §3.1).
#[cfg(feature = "net")]
const APP_KEY: &str = "DATUM_DROPBOX_BACKUP_APP_KEY";

/// `dropbox:` or `s3:`, the store it spells.
fn spelled(to: &str) -> Option<&'static str> {
    match to {
        "dropbox:" => Some("dropbox"),
        "s3:" => Some("s3"),
        _ => None,
    }
}

/// The staging directory of `store` on this device.
fn staging(store: &str) -> Result<PathBuf> {
    Ok(crate::config::data_dir_path()
        .context("no data directory")?
        .join("backup-stores")
        .join(store))
}

/// `--to`'s DIR: `dropbox:` and `s3:` are their store's staging directory,
/// once it is connected; any other is the directory it names.
pub fn resolve(to: &str) -> Result<String> {
    let Some(store) = spelled(to) else {
        return Ok(to.to_owned());
    };
    let dir = staging(store)?;
    anyhow::ensure!(
        dir.join(STORE_FILE).is_file(),
        "`{to}` is a backup store, and none is connected on this device: `datum backup connect {store}` connects one"
    );
    Ok(dir.display().to_string())
}

/// `--dry-run`'s DIR: [`resolve`]'s, a store's staging directory whether or
/// not it is connected yet, so a timer is planned before any Allow; and
/// what to say of one not connected.
pub fn planned(to: &str) -> Result<(String, Option<String>)> {
    match spelled(to) {
        None => Ok((to.to_owned(), None)),
        Some(store) => {
            let dir = staging(store)?;
            let not_yet = (!is_store(&dir)).then(|| {
                format!("`{to}` is not connected on this device yet: `datum backup connect {store}` first\n")
            });
            Ok((dir.display().to_string(), not_yet))
        }
    }
}

/// Is `dir` a store's staging directory, whose steps go on to the store?
pub fn is_store(dir: &Path) -> bool {
    dir.join(STORE_FILE).is_file()
}

fn read_kept(dir: &Path) -> Result<Value> {
    let path = dir.join(STORE_FILE);
    let bytes = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("reading {}", path.display()))
}

/// Writes `v` as `dir`'s `store.json`, only this user reading it.
#[cfg(feature = "net")]
fn write_kept(dir: &Path, v: &Value) -> Result<()> {
    let tmp = dir.join(format!("{STORE_FILE}.tmp"));
    let _ = std::fs::remove_file(&tmp);
    let mut out = super::backup_restore::create_private_file(&tmp)?;
    std::io::Write::write_all(&mut out, v.to_string().as_bytes())?;
    out.sync_all()?;
    if let Err(e) = std::fs::rename(&tmp, dir.join(STORE_FILE)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

/// The store a grant reaches, said: never its secret.
pub fn said(kept: &Value) -> String {
    let s = |k: &str| kept[k].as_str().unwrap_or_default();
    let mut words = match s("store") {
        "dropbox" => format!(
            "Dropbox's «datum backup» app folder, account {}, scopes {}",
            s("account_id"),
            s("scope")
        ),
        "s3" => format!(
            "S3 bucket {} at {}{}, key {}",
            s("bucket"),
            s("endpoint"),
            match s("prefix") {
                "" => String::new(),
                p => format!(", under {p}"),
            },
            s("access_key_id")
        ),
        other => other.to_owned(),
    };
    if kept["deletes"] == false {
        words.push_str(", which cannot delete: old slots stay until a lifecycle rule removes them");
    }
    if let Some(at) = kept["disconnected"].as_str() {
        words.push_str(&format!(
            ", disconnected {}",
            datum_core::time::on_readers_clock(at, "%Y-%m-%d %H:%M")
        ));
    }
    words
}

/// What names a store apart from another of its kind: a new grant to the
/// same one goes on with its rotation.
#[cfg(feature = "net")]
fn identity(kept: &Value) -> Value {
    match kept["store"].as_str() {
        Some("s3") => serde_json::json!([kept["endpoint"], kept["bucket"], kept["prefix"]]),
        // Another app's folder is another store, on one account too.
        Some("dropbox") => serde_json::json!([kept["account_id"], kept["client_id"]]),
        // The tests' local store, a directory.
        _ => serde_json::json!([kept["store"], kept["dir"]]),
    }
}

/// `datum backup status`'s lines for the stores connected on this device.
pub fn status_lines() -> Vec<String> {
    ["dropbox", "s3"]
        .iter()
        .filter_map(|store| {
            let dir = staging(store).ok()?;
            let kept = read_kept(&dir).ok()?;
            Some(format!("backup store `{store}:`: {}", said(&kept)))
        })
        .collect()
}

/// What a step into a store's staging directory sent on: the names it put,
/// those it deleted, and its lines.
#[derive(Debug)]
pub struct Carried {
    pub uploaded: Vec<String>,
    pub deleted: Vec<String>,
    pub text: String,
}

/// A build with no network reaches no store.
#[cfg(not(feature = "net"))]
pub fn carry(_: &Path, _: &[String]) -> Result<Carried> {
    anyhow::bail!("a backup store is reached over the network, which this build has not")
}

/// After a step into `dir`, a store's staging directory: every slot file
/// there is put in the store and then removed here, and each name the
/// rotation `replaced` (with any a step before failed to delete) deleted in
/// the store. A put that fails leaves its file to be put by the next step,
/// and fails the step.
#[cfg(feature = "net")]
pub fn carry(dir: &Path, replaced: &[String]) -> Result<Carried> {
    let kept = read_kept(dir)?;
    anyhow::ensure!(
        kept["disconnected"].is_null(),
        "the backup store {} is disconnected: `datum backup connect {}` connects it again, \
         and the backups taken meanwhile wait in {} until then",
        kept["store"].as_str().unwrap_or("?"),
        kept["store"].as_str().unwrap_or("?"),
        dir.display()
    );
    let store = open(&kept)?;
    carry_into(dir, replaced, &*store, kept["deletes"] != false)
}

#[cfg(feature = "net")]
fn open(kept: &Value) -> Result<Box<dyn datum_sync::vault::VaultStore>> {
    use datum_sync::vault::{dropbox, s3, DropboxStore, S3Store};
    Ok(match kept["store"].as_str() {
        Some("dropbox") => {
            let grant = dropbox::Grant::from_json(kept).context("store.json holds no grant")?;
            Box::new(DropboxStore::new(grant, dropbox::Hosts::from_env()?))
        }
        Some("s3") => {
            let grant = s3::Grant::from_json(kept).map_err(anyhow::Error::msg)?;
            Box::new(S3Store::new(grant).blind())
        }
        #[cfg(test)]
        Some("local") => Box::new(datum_sync::vault::LocalStore::new(
            kept["dir"].as_str().unwrap_or_default(),
        )?),
        other => anyhow::bail!("no backup store this datum reaches: {other:?}"),
    })
}

#[cfg(feature = "net")]
fn carry_into(
    dir: &Path,
    replaced: &[String],
    store: &dyn datum_sync::vault::VaultStore,
    deletes: bool,
) -> Result<Carried> {
    use datum_sync::vault::VaultError;
    let mut out = Carried {
        uploaded: Vec::new(),
        deleted: Vec::new(),
        text: String::new(),
    };
    let mut put_failed = None;
    for name in pending(dir)? {
        let file = dir.join(&name);
        let bytes = std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
        match store.put_new(&name, &bytes) {
            // Put by a step killed before it removed its file here.
            Ok(()) | Err(VaultError::Exists(_)) => {
                std::fs::remove_file(&file)?;
                out.text += &format!("  ↑ {name}\n");
                out.uploaded.push(name);
            }
            Err(e) => {
                put_failed = Some(anyhow::Error::from(e).context(format!(
                    "{name} is not in the store yet: it stays in {} for the next run",
                    dir.display()
                )));
                break;
            }
        }
    }
    let path = dir.join(DELETING_FILE);
    let mut deleting: Vec<String> = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    deleting.extend(replaced.iter().cloned());
    deleting.sort();
    deleting.dedup();
    // Nothing is deleted while the new slot is not in the store.
    if deletes && put_failed.is_none() {
        let mut left = Vec::new();
        for name in deleting.drain(..) {
            match store.delete(&name) {
                Ok(()) | Err(VaultError::NotFound(_)) => {
                    out.text += &format!("  ✗ {name}\n");
                    out.deleted.push(name);
                }
                Err(e) => {
                    out.text +=
                        &format!("  ⚠ {name} could not be deleted ({e}): tried again next run\n");
                    left.push(name);
                }
            }
        }
        deleting = left;
    } else if !deletes {
        deleting.clear();
    }
    match deleting.is_empty() {
        true => {
            let _ = std::fs::remove_file(&path);
        }
        false => std::fs::write(&path, serde_json::to_vec(&deleting)?)?,
    }
    match put_failed {
        Some(e) => Err(e),
        None => Ok(out),
    }
}

/// The slot files in `dir` the store has not got yet, by their names there:
/// a rotation begun at `dir`'s top, and each database's subdirectory.
#[cfg(feature = "net")]
fn pending(dir: &Path) -> Result<Vec<String>> {
    let slots = |d: &Path| -> Result<Vec<String>> {
        let mut found = Vec::new();
        for f in std::fs::read_dir(d).with_context(|| format!("reading {}", d.display()))? {
            let name = f?.file_name().to_string_lossy().into_owned();
            if name.ends_with(".jsonl.gz") {
                found.push(name);
            }
        }
        Ok(found)
    };
    let mut all = slots(dir)?;
    for sub in std::fs::read_dir(dir)? {
        let sub = sub?.path();
        if sub.is_dir() {
            let at = sub.file_name().unwrap_or_default().to_string_lossy();
            all.extend(slots(&sub)?.into_iter().map(|f| format!("{at}/{f}")));
        }
    }
    all.sort();
    Ok(all)
}

/// `datum backup connect`: a grant, checked by a put and a delete, kept in
/// the store's staging directory on this device alone.
#[cfg(feature = "net")]
pub fn connect(how: crate::args::VaultConnect) -> Result<()> {
    use crate::args::VaultConnect;
    use datum_sync::vault::{dropbox, s3, DropboxStore, S3Store};
    let (kind, kept, store): (_, _, Box<dyn datum_sync::vault::VaultStore>) = match how {
        VaultConnect::Dropbox { app_key } => {
            use std::io::{BufRead, IsTerminal};
            let Some(client_id) = app_key
                .or_else(|| std::env::var(APP_KEY).ok())
                .map(|k| k.trim().to_owned())
                .filter(|k| !k.is_empty())
            else {
                anyhow::bail!("no Dropbox app key for «datum backup»: --app-key <KEY>, or {APP_KEY} (the key on the app's page at dropbox.com/developers/apps; never the sync vault's app)");
            };
            let pkce = dropbox::Pkce::new();
            let link = dropbox::authorize_url_for(
                &client_id,
                &pkce.challenge,
                None,
                dropbox::BACKUP_SCOPES,
            );
            println!("Open this link, sign in to the Dropbox that keeps your backups, and click Allow:\n\n  {link}\n");
            if std::io::stdin().is_terminal() {
                super::sync::open_browser(&link);
            }
            eprint!("Then paste the code Dropbox shows: ");
            let mut code = String::new();
            std::io::stdin().lock().read_line(&mut code)?;
            anyhow::ensure!(!code.trim().is_empty(), "no code: nothing connected");
            let hosts = dropbox::Hosts::from_env()?;
            let grant = dropbox::exchange(&hosts, &client_id, &code, &pkce.verifier, None)?;
            let kept = grant.to_json();
            (
                "dropbox",
                kept,
                Box::new(DropboxStore::new(grant, hosts)) as Box<_>,
            )
        }
        VaultConnect::S3 {
            endpoint,
            bucket,
            region,
            prefix,
            access_key_id,
        } => {
            let id = access_key_id
                .or_else(|| std::env::var("AWS_ACCESS_KEY_ID").ok())
                .context("backup connect s3 needs --access-key-id (or AWS_ACCESS_KEY_ID)")?;
            let region = region.unwrap_or_else(|| super::sync_vault::s3::region_of(&endpoint));
            let secret = super::sync_vault::s3::secret()?;
            let grant = s3::Grant::new(
                &endpoint,
                &region,
                &bucket,
                prefix.as_deref().unwrap_or(""),
                &id,
                &secret,
            )
            .map_err(anyhow::Error::msg)?;
            (
                "s3",
                grant.to_json(),
                Box::new(S3Store::new(grant).blind()) as Box<_>,
            )
        }
        VaultConnect::OneDrive { .. } => anyhow::bail!("backup connect takes dropbox or s3"),
    };
    let dir = staging(kind)?;
    let (before, text) = keep(&dir, kept, &*store)?;
    print!("{text}");
    if let (Some(old), "dropbox") = (before, kind) {
        end_replaced(&old, &read_kept(&dir)?);
    }
    Ok(())
}

/// Checks `store` takes a put (and says whether it takes a delete), then
/// keeps `kept` in `dir`. A store another than the one kept before starts
/// its rotations again, from slot 0. The grant it replaces, and what to say.
#[cfg(feature = "net")]
fn keep(
    dir: &Path,
    mut kept: Value,
    store: &dyn datum_sync::vault::VaultStore,
) -> Result<(Option<Value>, String)> {
    let probe = format!(
        "datum-backup-connected-{}.txt",
        system_timestamp().strftime("%Y%m%dT%H%M%S%.3fZ")
    );
    store
        .put_new(
            &probe,
            b"datum backup checked it can write here; this file can go.\n",
        )
        .context("the store refused a backup's write, so its grant is not kept")?;
    let deletes = store.delete(&probe).is_ok();
    kept["deletes"] = deletes.into();
    kept["connected"] = system_timestamp().to_rfc3339().into();
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let before = read_kept(dir).ok();
    let mut text = String::new();
    if before
        .as_ref()
        .is_some_and(|b| identity(b) != identity(&kept))
    {
        super::backup_rotation::forget_backups(dir)?;
        for name in pending(dir)? {
            let _ = std::fs::remove_file(dir.join(name));
        }
        let _ = std::fs::remove_file(dir.join(DELETING_FILE));
        text += "another store than the one before: each rotation starts again there, at slot 0. \
                 The backups still waiting here to go to the old store are removed, and exist \
                 nowhere else; the next run takes a fresh one\n";
    }
    write_kept(dir, &kept)?;
    let word = kept["store"].as_str().unwrap_or_default().to_owned();
    text += &format!(
        "connected: {}. Its grant is kept on this device alone\n{PROVIDER_READS}\n",
        said(&kept)
    );
    if !deletes {
        text += &format!(
            "The grant could not delete the check file {probe}, so the rotation will not delete \
             old slots: a lifecycle rule on the bucket (or a tidy by hand) removes them\n"
        );
    }
    text += match word.as_str() {
        "dropbox" => STOLEN_DROPBOX,
        "s3" => STOLEN_S3,
        _ => "",
    };
    text += &format!(
        "`datum backup --to {word}: --auto` backs up into it on a timer, `datum backup --to {word}:` once it is\n"
    );
    Ok((before, text))
}

/// The Dropbox grant `old` that `now` replaces, ended at Dropbox.
#[cfg(feature = "net")]
fn end_replaced(old: &Value, now: &Value) {
    use datum_sync::vault::{dropbox, DropboxStore, VaultStore};
    let Some(old) = dropbox::Grant::from_json(old) else {
        return;
    };
    if now["refresh_token"].as_str() == Some(old.refresh_token.as_str()) {
        return;
    }
    let ended = dropbox::Hosts::from_env()
        .map_err(anyhow::Error::from)
        .and_then(|h| Ok(DropboxStore::new(old, h).revoke()?));
    match ended {
        Ok(()) => println!("the grant it replaces is ended at Dropbox"),
        Err(e) => eprintln!(
            "⚠ the grant it replaces could not be ended ({e}): Disconnect «datum backup» in Dropbox's Connected apps ends every one"
        ),
    }
}

/// `datum backup disconnect`: the grant ended (Dropbox) or said to be
/// rotated (S3), then forgotten here; what the store is stays named, so a
/// step says it is disconnected and a connect again goes on with the rotation.
#[cfg(feature = "net")]
pub fn disconnect(kind: &str) -> Result<()> {
    use datum_sync::vault::{dropbox, DropboxStore, VaultError, VaultStore};
    let dir = staging(kind)?;
    let Ok(kept) = read_kept(&dir) else {
        println!("no backup store connected for {kind}");
        return Ok(());
    };
    if kept["disconnected"].is_null() {
        if let Some(grant) = dropbox::Grant::from_json(&kept) {
            match DropboxStore::new(grant, dropbox::Hosts::from_env()?).revoke() {
                Ok(()) | Err(VaultError::Revoked) => {}
                Err(e) => {
                    return Err(anyhow::Error::from(e)
                        .context("Dropbox was not told, so the grant is kept: try again"))
                }
            }
        }
    }
    let mut left = left_by_disconnect(&kept);
    left["disconnected"] = system_timestamp().to_rfc3339().into();
    write_kept(&dir, &left)?;
    match kind {
        "s3" => println!(
            "disconnected: the key {} is forgotten here. It goes on working at the provider until it is rotated there: delete it. The backups stay in the bucket",
            kept["access_key_id"].as_str().unwrap_or_default()
        ),
        _ => println!("disconnected: the grant is ended at Dropbox and forgotten here. The backups stay in the app folder"),
    }
    println!("A timer backing up into it fails until it is connected again: `datum backup --no-auto --to {kind}:` removes it");
    Ok(())
}

/// What a disconnect keeps of `kept`: what names the store, never its secret.
#[cfg(feature = "net")]
fn left_by_disconnect(kept: &Value) -> Value {
    let keys: &[&str] = match kept["store"].as_str() {
        Some("s3") => &[
            "store",
            "endpoint",
            "region",
            "bucket",
            "prefix",
            "access_key_id",
            "deletes",
        ],
        _ => &["store", "client_id", "account_id", "scope", "deletes"],
    };
    let mut left = serde_json::json!({});
    for k in keys {
        left[*k] = kept[*k].clone();
    }
    left
}

#[cfg(all(test, feature = "net"))]
mod tests {
    use super::*;
    use datum_sync::vault::{LocalStore, VaultError, VaultStore};

    fn local(store: &Path) -> Value {
        serde_json::json!({"store": "local", "dir": store})
    }

    #[test]
    fn a_connect_writes_once_keeps_the_grant_privately_and_says_who_reads() {
        let (staging, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let dir = staging.path().join("dropbox");
        let reached = LocalStore::new(store.path()).unwrap();
        let (before, text) = keep(&dir, local(store.path()), &reached).unwrap();
        assert!(before.is_none());
        assert!(text.contains(PROVIDER_READS), "{text}");
        assert!(text.contains("--to local: --auto"), "{text}");
        assert!(is_store(&dir));
        let kept = read_kept(&dir).unwrap();
        assert_eq!(kept["deletes"], true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join(STORE_FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        // The check's file is gone again.
        assert_eq!(reached.list(None).unwrap().0, Vec::<String>::new());

        // Each store's connect says what a stolen grant can still do.
        for (word, said) in [("dropbox", STOLEN_DROPBOX), ("s3", STOLEN_S3)] {
            let at = staging.path().join(format!("as-{word}"));
            let kept = serde_json::json!({"store": word, "account_id": "a", "bucket": "b"});
            let (_, text) = keep(&at, kept, &reached).unwrap();
            assert!(
                text.contains(said) && text.contains("delete or overwrite"),
                "{text}"
            );
        }
        assert!(STOLEN_DROPBOX.contains("App folder"));

        // A store that refuses a write is not kept.
        let refused = LocalStore::new(store.path()).unwrap();
        refused.revoke().unwrap();
        let other = tempfile::tempdir().unwrap();
        assert!(keep(&other.path().join("s3"), local(store.path()), &refused).is_err());
        assert!(!is_store(&other.path().join("s3")));
    }

    /// A store that takes a put and refuses every delete (an S3 key with
    /// `PutObject` alone).
    struct PutOnly(LocalStore);

    impl VaultStore for PutOnly {
        fn list(&self, c: Option<&str>) -> Result<(Vec<String>, Option<String>), VaultError> {
            self.0.list(c)
        }
        fn get(&self, name: &str) -> Result<Vec<u8>, VaultError> {
            self.0.get(name)
        }
        fn put_new(&self, name: &str, bytes: &[u8]) -> Result<(), VaultError> {
            self.0.put_new(name, bytes)
        }
        fn delete(&self, _: &str) -> Result<(), VaultError> {
            Err(VaultError::Io(std::io::Error::other("403 AccessDenied")))
        }
        fn revoke(&self) -> Result<(), VaultError> {
            self.0.revoke()
        }
    }

    #[test]
    fn a_grant_that_cannot_delete_is_said_and_its_rotation_deletes_nothing() {
        let (staging, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let reached = PutOnly(LocalStore::new(store.path()).unwrap());
        let (_, text) = keep(staging.path(), local(store.path()), &reached).unwrap();
        assert!(text.contains("will not delete old slots"), "{text}");
        assert_eq!(read_kept(staging.path()).unwrap()["deletes"], false);
        std::fs::create_dir(staging.path().join("main")).unwrap();
        std::fs::write(staging.path().join("main/b.jsonl.gz"), b"b").unwrap();
        let done =
            carry_into(staging.path(), &["main/a.jsonl.gz".into()], &reached, false).unwrap();
        assert_eq!(done.uploaded, ["main/b.jsonl.gz"]);
        assert!(done.deleted.is_empty());
        assert!(!staging.path().join(DELETING_FILE).exists());
    }

    #[test]
    fn a_put_that_fails_keeps_its_file_and_the_next_step_puts_it() {
        let (staging, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::create_dir(staging.path().join("main")).unwrap();
        let slot = staging.path().join("main/main.slot1.x.jsonl.gz");
        std::fs::write(&slot, b"gz").unwrap();
        let down = LocalStore::new(store.path()).unwrap();
        down.revoke().unwrap();
        let replaced = ["main/main.slot1.old.jsonl.gz".to_string()];
        let err = carry_into(staging.path(), &replaced, &down, true).unwrap_err();
        assert!(format!("{err:#}").contains("stays in"), "{err:#}");
        assert!(slot.exists(), "kept here for the next run");
        // Nothing was deleted while the new slot is not there: held for later.
        let held: Vec<String> =
            serde_json::from_slice(&std::fs::read(staging.path().join(DELETING_FILE)).unwrap())
                .unwrap();
        assert_eq!(held, replaced);

        let up = LocalStore::new(store.path()).unwrap();
        up.put_new("main/main.slot1.old.jsonl.gz", b"old").unwrap();
        let done = carry_into(staging.path(), &[], &up, true).unwrap();
        assert_eq!(done.uploaded, ["main/main.slot1.x.jsonl.gz"]);
        assert_eq!(done.deleted, replaced);
        assert!(!slot.exists());
        assert_eq!(up.get("main/main.slot1.x.jsonl.gz").unwrap(), b"gz");
        assert!(matches!(up.get(&replaced[0]), Err(VaultError::NotFound(_))));
        assert!(!staging.path().join(DELETING_FILE).exists());
    }

    #[test]
    fn a_connect_to_another_store_says_the_waiting_backups_go() {
        let (staging, one, two) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        keep(
            staging.path(),
            local(one.path()),
            &LocalStore::new(one.path()).unwrap(),
        )
        .unwrap();
        std::fs::create_dir(staging.path().join("main")).unwrap();
        let waiting = staging.path().join("main/main.slot1.x.jsonl.gz");
        std::fs::write(&waiting, b"gz").unwrap();
        // The same store again keeps it.
        let (_, text) = keep(
            staging.path(),
            local(one.path()),
            &LocalStore::new(one.path()).unwrap(),
        )
        .unwrap();
        assert!(waiting.exists() && !text.contains("nowhere else"), "{text}");
        let (_, text) = keep(
            staging.path(),
            local(two.path()),
            &LocalStore::new(two.path()).unwrap(),
        )
        .unwrap();
        assert!(!waiting.exists());
        assert!(text.contains("exist nowhere else"), "{text}");
    }

    #[test]
    fn another_dropbox_app_is_another_store_and_a_reconnect_is_the_same() {
        let grant = serde_json::json!({"store": "dropbox", "client_id": "app1",
            "refresh_token": "secret", "account_id": "dbid:1", "scope": "s"});
        let other_app = serde_json::json!({"store": "dropbox", "client_id": "app2",
            "refresh_token": "secret", "account_id": "dbid:1", "scope": "s"});
        assert_ne!(identity(&grant), identity(&other_app));
        // What a disconnect leaves names the same store: a reconnect goes on.
        let left = left_by_disconnect(&grant);
        assert_eq!(identity(&left), identity(&grant));
        assert!(!left.to_string().contains("secret"));
    }

    #[test]
    fn a_disconnected_store_refuses_a_step_and_a_store_not_connected_is_named() {
        let staging = tempfile::tempdir().unwrap();
        let kept = serde_json::json!({"store": "dropbox", "account_id": "a", "disconnected": "2026-12-06T10:00:00Z"});
        write_kept(staging.path(), &kept).unwrap();
        let err = carry(staging.path(), &[]).unwrap_err().to_string();
        assert!(
            err.contains("disconnected") && err.contains("backup connect dropbox"),
            "{err}"
        );
        assert!(said(&kept).contains("disconnected"));
        assert_eq!(resolve("/some/dir").unwrap(), "/some/dir");
    }
}
