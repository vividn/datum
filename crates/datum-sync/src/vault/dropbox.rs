//! Dropbox's app folder as a [`VaultStore`] (docs/sync-vault.md §3.1–§3.2,
//! da-ogywr): a grant is a refresh token a person's Allow made for a public
//! client, by PKCE with no secret, and each call runs on a short-lived access
//! token it refreshes, kept in memory alone.
//!
//! Dropbox is reached by `curl`, as `datum upgrade` and the account record
//! are, with the whole request in a config on curl's stdin, so no token is
//! ever in an argv another user can read.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use data_encoding::BASE64URL_NOPAD;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{check_name, private_file, quote, VaultError, VaultStore};

#[cfg(any(test, feature = "test-util"))]
pub mod fake;

/// The scopes every grant asks for, by name: asked with none, Dropbox adds
/// `account_info.read` (§3.1).
pub const SCOPES: &str = "files.metadata.read files.content.read files.content.write";

/// The scopes a backup's grant asks for, of its own Dropbox app (da-9g5w9):
/// no `files.content.read`, so the token writes backups and never reads one
/// back. `files.metadata.read` stays: [`DropboxStore::delete`] reads a file's
/// revision before it deletes, and Dropbox's console makes the write scopes
/// depend on it.
pub const BACKUP_SCOPES: &str = "files.metadata.read files.content.write";

/// The scopes a reading agent's grant asks for (docs/sync-vault.md §3.3):
/// it lists and downloads, and puts nothing.
pub const READ_SCOPES: &str = "files.metadata.read files.content.read";

/// Dropbox's Allow screen.
pub const AUTHORIZE: &str = "https://www.dropbox.com/oauth2/authorize";

/// Where Dropbox's calls go: its API (and `/oauth2/token`), and its content
/// API, which uploads and downloads.
#[derive(Clone, Debug, PartialEq)]
pub struct Hosts {
    pub api: String,
    pub content: String,
}

impl Hosts {
    /// Dropbox's own, or `DATUM_DROPBOX_API` and `DATUM_DROPBOX_CONTENT` (the
    /// tests'): each https, or plain http to this machine alone, since a
    /// grant's token rides every call.
    pub fn from_env() -> Result<Hosts, VaultError> {
        let var = |name: &str, or: &str| {
            let url = std::env::var(name).unwrap_or_else(|_| or.into());
            match safe(&url) {
                true => Ok(url),
                false => Err(io(format!(
                    "{name} must be https (plain http to localhost alone): {url}"
                ))),
            }
        };
        Ok(Hosts {
            api: var("DATUM_DROPBOX_API", "https://api.dropboxapi.com")?,
            content: var("DATUM_DROPBOX_CONTENT", "https://content.dropboxapi.com")?,
        })
    }
}

/// An https URL, or http to this machine, its authority a plain
/// `host[:port]`: a userinfo (`http://localhost:1@elsewhere`) or anything
/// else there could name another host to curl than the one read here.
pub(super) fn safe(url: &str) -> bool {
    let (https, rest) = match (url.strip_prefix("https://"), url.strip_prefix("http://")) {
        (Some(rest), _) => (true, rest),
        (None, Some(rest)) => (false, rest),
        (None, None) => return false,
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let (host, port) = match authority.strip_prefix('[') {
        Some(v6) => match v6.split_once(']') {
            Some((host, after)) if host.chars().all(|c| c.is_ascii_hexdigit() || c == ':') => {
                (host, after)
            }
            _ => return false,
        },
        None => {
            let at = authority.find(':').unwrap_or(authority.len());
            let host = &authority[..at];
            let plain = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
            if !host.chars().all(plain) {
                return false;
            }
            (host, &authority[at..])
        }
    };
    let port_ok = port.is_empty()
        || port
            .strip_prefix(':')
            .is_some_and(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    !host.is_empty() && port_ok && (https || matches!(host, "localhost" | "127.0.0.1" | "::1"))
}

/// One grant: a refresh token for the app `client_id` (its app key) in the
/// account `account_id`, as wide as `scope`.
#[derive(Clone, PartialEq)]
pub struct Grant {
    pub client_id: String,
    pub refresh_token: String,
    pub account_id: String,
    pub scope: String,
}

impl std::fmt::Debug for Grant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Grant")
            .field("client_id", &self.client_id)
            .field("account_id", &self.account_id)
            .field("scope", &self.scope)
            .finish_non_exhaustive()
    }
}

impl Grant {
    /// As it is kept: `{"store": "dropbox", …}`.
    pub fn to_json(&self) -> Value {
        json!({
            "store": "dropbox",
            "client_id": self.client_id,
            "refresh_token": self.refresh_token,
            "account_id": self.account_id,
            "scope": self.scope,
        })
    }

    /// What [`Grant::to_json`] wrote; None for anything else.
    pub fn from_json(v: &Value) -> Option<Grant> {
        let s = |k: &str| v[k].as_str().filter(|s| !s.is_empty()).map(String::from);
        (v["store"] == "dropbox").then_some(())?;
        Some(Grant {
            client_id: s("client_id")?,
            refresh_token: s("refresh_token")?,
            account_id: v["account_id"].as_str().unwrap_or_default().into(),
            scope: v["scope"].as_str().unwrap_or_default().into(),
        })
    }
}

/// PKCE's pair: the verifier kept until the code comes back, and its S256
/// challenge, which the Allow screen is sent.
pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
}

impl Pkce {
    pub fn new() -> Pkce {
        let mut bytes = [0u8; 48];
        rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut bytes);
        let verifier = BASE64URL_NOPAD.encode(&bytes);
        Pkce {
            challenge: challenge(&verifier),
            verifier,
        }
    }
}

impl Default for Pkce {
    fn default() -> Self {
        Pkce::new()
    }
}

/// S256: the verifier's SHA-256, base64url with no padding.
pub fn challenge(verifier: &str) -> String {
    BASE64URL_NOPAD.encode(&Sha256::digest(verifier.as_bytes()))
}

/// The Allow screen's link for an offline grant of [`SCOPES`]: with no
/// `redirect`, Dropbox shows the code for the person to paste.
pub fn authorize_url(client_id: &str, challenge: &str, redirect: Option<&str>) -> String {
    authorize_url_for(client_id, challenge, redirect, SCOPES)
}

/// [`authorize_url`], asking for `scopes` (a backup's, [`BACKUP_SCOPES`]).
pub fn authorize_url_for(
    client_id: &str,
    challenge: &str,
    redirect: Option<&str>,
    scopes: &str,
) -> String {
    let mut q = vec![
        ("client_id", client_id),
        ("response_type", "code"),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("token_access_type", "offline"),
        ("scope", scopes),
    ];
    if let Some(r) = redirect {
        q.push(("redirect_uri", r));
    }
    format!("{AUTHORIZE}?{}", form(&q))
}

/// The code the Allow screen gave, exchanged for a grant.
pub fn exchange(
    hosts: &Hosts,
    client_id: &str,
    code: &str,
    verifier: &str,
    redirect: Option<&str>,
) -> Result<Grant, VaultError> {
    let mut q = vec![
        ("grant_type", "authorization_code"),
        ("code", code.trim()),
        ("code_verifier", verifier),
        ("client_id", client_id),
    ];
    if let Some(r) = redirect {
        q.push(("redirect_uri", r));
    }
    let (status, _, body) = curl(&Req::form(format!("{}/oauth2/token", hosts.api), form(&q)))?;
    let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    if status != 200 {
        let why = v["error_description"]
            .as_str()
            .or(v["error"].as_str())
            .map(String::from)
            .unwrap_or_else(|| text(&body));
        return Err(io(format!(
            "Dropbox refused the code ({status}: {why}): connect again for a fresh one"
        )));
    }
    let Some(refresh) = v["refresh_token"].as_str() else {
        return Err(io(
            "Dropbox gave no refresh token: the grant was not asked for offline".into(),
        ));
    };
    Ok(Grant {
        client_id: client_id.into(),
        refresh_token: refresh.into(),
        account_id: v["account_id"].as_str().unwrap_or_default().into(),
        scope: v["scope"].as_str().unwrap_or(SCOPES).into(),
    })
}

/// Dropbox's app folder, through one [`Grant`]. A listing walks the whole
/// folder (`recursive`), in Dropbox's order, its cursor Dropbox's.
pub struct DropboxStore {
    grant: Grant,
    hosts: Hosts,
    page: usize,
    access: Mutex<Option<String>>,
    /// The names the last listing said were deleted.
    deleted: Mutex<Vec<String>>,
    revoked: AtomicBool,
}

impl std::fmt::Debug for DropboxStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DropboxStore")
            .field("grant", &self.grant)
            .field("hosts", &self.hosts)
            .finish_non_exhaustive()
    }
}

/// Names Dropbox lists a page, about (its `limit`, 1 to 2,000).
const PAGE: usize = 2000;

impl DropboxStore {
    pub fn new(grant: Grant, hosts: Hosts) -> Self {
        DropboxStore {
            grant,
            hosts,
            page: PAGE,
            access: Mutex::new(None),
            deleted: Mutex::default(),
            revoked: AtomicBool::new(false),
        }
    }

    /// The same store, asking for about `page` names a page.
    pub fn paged(mut self, page: usize) -> Self {
        self.page = page.clamp(1, PAGE);
        self
    }

    pub fn grant(&self) -> &Grant {
        &self.grant
    }

    fn live(&self) -> Result<(), VaultError> {
        match self.revoked.load(Ordering::SeqCst) {
            true => Err(VaultError::Revoked),
            false => Ok(()),
        }
    }

    /// An access token: the one held, or with `fresh` (or none held) a new
    /// one from the refresh token. A grant ended (revoked, or the app
    /// disconnected in Dropbox) is [`VaultError::Revoked`].
    fn access(&self, fresh: bool) -> Result<String, VaultError> {
        let mut held = self.access.lock().unwrap_or_else(|e| e.into_inner());
        if let (false, Some(token)) = (fresh, held.as_ref()) {
            return Ok(token.clone());
        }
        let q = [
            ("grant_type", "refresh_token"),
            ("refresh_token", self.grant.refresh_token.as_str()),
            ("client_id", self.grant.client_id.as_str()),
        ];
        let url = format!("{}/oauth2/token", self.hosts.api);
        let (status, _, body) = curl(&Req::form(url, form(&q)))?;
        let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        match (status, v["access_token"].as_str()) {
            (200, Some(token)) => {
                *held = Some(token.into());
                Ok(token.into())
            }
            (400, _) if v["error"] == "invalid_grant" => Err(VaultError::Revoked),
            _ => Err(failed(status, &body, "")),
        }
    }

    /// A call on an access token, once more on a fresh one if Dropbox says
    /// the token has expired or ended, and again while Dropbox is busy or
    /// failing ([`super::again`]): Dropbox's body, or why not, `name` the
    /// blob it was about.
    fn call<'b>(&self, name: &str, req: impl Fn(&str) -> Req<'b>) -> Result<Vec<u8>, VaultError> {
        self.live()?;
        let (mut fresh, mut tries) = (false, 0);
        loop {
            let token = self.access(fresh)?;
            let (status, header, body) = curl(&req(&token))?;
            let tag = tag(&body);
            tries += 1;
            let after = serde_json::from_slice::<Value>(&body).ok();
            // The body's wait first, else the header's.
            let after = after
                .and_then(|v| v["error"]["retry_after"].as_u64())
                .or(header);
            if let Some(wait) = super::again(status, tries, after) {
                std::thread::sleep(wait);
                continue;
            }
            match status {
                200 => return Ok(body),
                401 if !fresh
                    && matches!(
                        tag.as_str(),
                        "expired_access_token" | "invalid_access_token"
                    ) =>
                {
                    (fresh, tries) = (true, 0)
                }
                _ => return Err(failed(status, &body, name)),
            }
        }
    }

    fn rpc(&self, name: &str, path: &str, arg: Value) -> Result<Value, VaultError> {
        let url = format!("{}/2/{path}", self.hosts.api);
        let body = self.call(name, |token| {
            Req::post(url.clone(), Some(token), None, Body::Json(arg.clone()))
        })?;
        serde_json::from_slice(&body).map_err(|_| io(format!("Dropbox's {path} answered no JSON")))
    }

    fn content(&self, name: &str, path: &str, body: Body<'_>) -> Result<Vec<u8>, VaultError> {
        let url = format!("{}/2/{path}", self.hosts.content);
        let arg = json!({"path": format!("/{name}")});
        self.call(name, |token| {
            Req::post(url.clone(), Some(token), Some(&arg), body.clone())
        })
    }
}

impl VaultStore for DropboxStore {
    fn list(&self, cursor: Option<&str>) -> Result<(Vec<String>, Option<String>), VaultError> {
        let mut cursor = cursor.map(String::from);
        if cursor.is_none() {
            self.deleted.lock().unwrap().clear();
        }
        loop {
            let page = match &cursor {
                None => self.rpc(
                    "",
                    "files/list_folder",
                    json!({"path": "", "recursive": true, "limit": self.page, "include_deleted": true}),
                )?,
                Some(c) => self.rpc("", "files/list_folder/continue", json!({"cursor": c}))?,
            };
            // A folder, or a name the vault would not make, is no blob of it.
            let tagged = |tag: &'static str| {
                (page["entries"].as_array().into_iter().flatten())
                    .filter(move |e| e[".tag"] == tag)
                    .filter_map(|e| e["path_display"].as_str()?.strip_prefix('/'))
                    .filter(|n| check_name(n).is_ok())
                    .map(String::from)
            };
            self.deleted.lock().unwrap().extend(tagged("deleted"));
            let names: Vec<String> = tagged("file").collect();
            let next = match page["has_more"] == true {
                true => page["cursor"].as_str().map(String::from),
                false => None,
            };
            // A page with no blob on it is passed over, so a cursor handed
            // out always has names behind it.
            if names.is_empty() && next.is_some() {
                cursor = next;
                continue;
            }
            return Ok((names, next));
        }
    }

    fn deleted(&self, _: &str) -> Result<Option<Vec<String>>, VaultError> {
        Ok(Some(self.deleted.lock().unwrap().clone()))
    }

    fn get(&self, name: &str) -> Result<Vec<u8>, VaultError> {
        check_name(name)?;
        self.content(name, "files/download", Body::None)
    }

    fn put_new(&self, name: &str, bytes: &[u8]) -> Result<(), VaultError> {
        check_name(name)?;
        // `strict_conflict`: with `add` alone, the same bytes put again under
        // a name held succeed, and a name is put once.
        let url = format!("{}/2/files/upload", self.hosts.content);
        let arg = json!({
            "path": format!("/{name}"), "mode": "add",
            "autorename": false, "mute": true, "strict_conflict": true,
        });
        self.call(name, |token| {
            Req::post(url.clone(), Some(token), Some(&arg), Body::Bytes(bytes))
        })?;
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), VaultError> {
        check_name(name)?;
        // `delete_v2` takes a folder whole: a blob is deleted only as the file
        // and the version this copy looked at.
        let path = format!("/{name}");
        let held = self.rpc(name, "files/get_metadata", json!({"path": path}))?;
        let (true, Some(rev)) = (held[".tag"] == "file", held["rev"].as_str()) else {
            return Err(VaultError::NotFound(name.into()));
        };
        let arg = json!({"path": path, "parent_rev": rev});
        self.rpc(name, "files/delete_v2", arg)?;
        Ok(())
    }

    fn revoke(&self) -> Result<(), VaultError> {
        self.live()?;
        let url = format!("{}/2/auth/token/revoke", self.hosts.api);
        let ended = self.call("", |token| {
            Req::post(url.clone(), Some(token), None, Body::None)
        });
        match ended {
            // Already ended, by another copy or a disconnect: done (§3.5).
            Ok(_) | Err(VaultError::Revoked) => {
                self.revoked.store(true, Ordering::SeqCst);
                *self.access.lock().unwrap_or_else(|e| e.into_inner()) = None;
                Ok(())
            }
            Err(e) => Err(e),
        }
    }
}

/// What a request carries.
#[derive(Clone)]
pub(super) enum Body<'a> {
    None,
    Json(Value),
    Form(String),
    Bytes(&'a [u8]),
}

/// One request to a store reached by curl (Dropbox's, OneDrive's): its
/// method, its access token, its other headers.
pub(super) struct Req<'a> {
    pub url: String,
    pub method: &'static str,
    pub bearer: Option<String>,
    pub headers: Vec<String>,
    pub body: Body<'a>,
}

impl Req<'_> {
    pub(super) fn form(url: String, form: String) -> Req<'static> {
        Req::post(url, None, None, Body::Form(form))
    }

    /// A POST, as every Dropbox call is, with its `Dropbox-API-Arg`.
    fn post<'b>(url: String, bearer: Option<&str>, arg: Option<&Value>, body: Body<'b>) -> Req<'b> {
        Req {
            url,
            method: "POST",
            bearer: bearer.map(String::from),
            headers: arg
                .map(|a| format!("Dropbox-API-Arg: {}", ascii_json(a)))
                .into_iter()
                .collect(),
            body,
        }
    }
}

/// Tells this process's uploads apart.
static UPLOADS: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
thread_local! {
    /// Where this thread's uploads went aside: a test checks its own alone,
    /// since the tests beside it upload at once.
    static SENT_ASIDE: std::cell::RefCell<Vec<std::path::PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The request, by `curl`: its status, its `Retry-After` where that is in
/// seconds, and its body. Only what curl itself fails at (no network, no
/// curl) is an error here.
pub(super) fn curl(req: &Req<'_>) -> Result<(u16, Option<u64>, Vec<u8>), VaultError> {
    let mut config = String::new();
    let mut line = |key: &str, value: &str| config.push_str(&format!("{key} = {}\n", quote(value)));
    line("url", &req.url);
    line("request", req.method);
    line("max-time", "300");
    // A curl before 7.84 knows no `%header` and prints it as it is: no wait read.
    line("write-out", "\\n%header{retry-after}\\n%{http_code}");
    line("header", "Expect:");
    if let Some(token) = &req.bearer {
        line("header", &format!("Authorization: Bearer {token}"));
    }
    for h in &req.headers {
        line("header", h);
    }
    // An upload's bytes go aside to a file: stdin carries the config.
    let mut aside = None;
    match &req.body {
        Body::None => {}
        Body::Json(v) => {
            line("header", "Content-Type: application/json");
            line("data-binary", &v.to_string());
        }
        Body::Form(f) => {
            line("header", "Content-Type: application/x-www-form-urlencoded");
            line("data-binary", f);
        }
        Body::Bytes(bytes) => {
            let path = std::env::temp_dir().join(format!(
                "datum-vault-{}-{}",
                std::process::id(),
                UPLOADS.fetch_add(1, Ordering::Relaxed)
            ));
            #[cfg(test)]
            SENT_ASIDE.with(|s| s.borrow_mut().push(path.clone()));
            let mut file = private_file(&path)?;
            let held = Aside(path);
            file.write_all(bytes)?;
            drop(file);
            line("header", "Content-Type: application/octet-stream");
            line("data-binary", &format!("@{}", held.0.display()));
            aside = Some(held);
        }
    }
    config.push_str("silent\nshow-error\n");
    let ran = (|| {
        let mut child = Command::new("curl")
            .args(["-K", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| io(format!("running curl to reach {}: {e}", host(&req.url))))?;
        child
            .stdin
            .take()
            .expect("piped")
            .write_all(config.as_bytes())?;
        Ok::<_, VaultError>(child.wait_with_output()?)
    })();
    drop(aside);
    let got = ran?;
    // From the end: the body has newlines of its own.
    let mut parts = got.stdout.rsplitn(3, |b| *b == b'\n');
    let mut number = || std::str::from_utf8(parts.next()?).ok()?.trim().parse().ok();
    let (status, after) = (number(), number());
    match (status, parts.next()) {
        (Some(status), Some(body)) if got.status.success() && status > 0 => {
            Ok((status as u16, after, body.to_vec()))
        }
        _ => Err(io(format!(
            "could not reach {}: {}",
            host(&req.url),
            String::from_utf8_lossy(&got.stderr).trim()
        ))),
    }
}

/// A URL's host alone: a download's link carries its own key in its query.
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#']).next().unwrap_or_default()
}

/// An upload's bytes set aside, removed when it goes, however the call ends.
struct Aside(std::path::PathBuf);

impl Drop for Aside {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// JSON with every character past ASCII escaped, as an HTTP header takes it.
fn ascii_json(v: &Value) -> String {
    let mut out = String::new();
    for c in v.to_string().chars() {
        match c.is_ascii() {
            true => out.push(c),
            false => {
                let mut units = [0u16; 2];
                for u in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{u:04x}"));
                }
            }
        }
    }
    out
}

/// `application/x-www-form-urlencoded`, which a query string is too.
pub(super) fn form(pairs: &[(&str, &str)]) -> String {
    let enc = |s: &str| {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect::<String>()
    };
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
        .collect::<Vec<_>>()
        .join("&")
}

pub(super) fn io(words: String) -> VaultError {
    VaultError::Io(std::io::Error::other(words))
}

pub(super) fn text(body: &[u8]) -> String {
    String::from_utf8_lossy(body)
        .trim()
        .chars()
        .take(300)
        .collect()
}

/// The `.tag` of a Dropbox error body's `error`, or nothing.
fn tag(body: &[u8]) -> String {
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    v["error"][".tag"].as_str().unwrap_or_default().into()
}

/// Dropbox's refusal, in words; `name` the blob the call was about.
fn failed(status: u16, body: &[u8], name: &str) -> VaultError {
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let summary = v["error_summary"].as_str().unwrap_or_default();
    let says = |what: &str| summary.split('/').any(|part| part == what);
    match status {
        401 => match tag(body).as_str() {
            "invalid_access_token" | "expired_access_token" => VaultError::Revoked,
            "missing_scope" => io(format!(
                "this Dropbox grant may not do that (it lacks {}): connect the vault again",
                v["error"]["required_scope"].as_str().unwrap_or("a scope")
            )),
            _ => io(format!(
                "Dropbox refused the grant ({summary}): connect the vault again"
            )),
        },
        409 if says("not_found") || says("not_file") => VaultError::NotFound(name.into()),
        409 if says("conflict") => VaultError::Exists(name.into()),
        409 if says("insufficient_space") => {
            io("the Dropbox is full: free some space in it, and the vault goes on".into())
        }
        409 if says("too_many_write_operations") => {
            io("Dropbox is busy with other writes to the folder: try again in a moment".into())
        }
        409 if says("malformed_path") || says("disallowed_name") => {
            VaultError::BadName(name.into(), "Dropbox refuses it as a path")
        }
        409 if says("reset") => {
            io("Dropbox's listing cursor has expired: list again from the start".into())
        }
        429 => io(format!(
            "Dropbox asks to wait{}: too many requests",
            v["error"]["retry_after"]
                .as_u64()
                .map(|s| format!(" {s}s"))
                .unwrap_or_default()
        )),
        500..=599 => io(format!("Dropbox is failing ({status}): try again later")),
        _ => io(format!(
            "Dropbox answered {status}: {}",
            match summary.is_empty() {
                true => text(body),
                false => summary.into(),
            }
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::super::contract::{self, all, Fixture};
    use super::fake::Fake;
    use super::*;

    impl Fixture for Fake {
        type Store = DropboxStore;
        fn handle(&self, page: usize) -> DropboxStore {
            DropboxStore::new(self.grant(), self.hosts()).paged(page)
        }
    }

    #[test]
    fn a_dropbox_store_keeps_the_contract() {
        contract::run(Fake::start);
    }

    #[test]
    fn an_expired_access_token_is_refreshed_and_the_call_goes_on() {
        let fake = Fake::start();
        let store = fake.handle(1000);
        store.put_new("c/x", b"x").unwrap();
        let refreshes = fake.refreshes();
        fake.expire_access();
        assert_eq!(store.get("c/x").unwrap(), b"x");
        assert_eq!(fake.refreshes(), refreshes + 1);
        // The fresh token is held: the next call refreshes nothing.
        assert_eq!(all(&store), ["c/x"]);
        assert_eq!(fake.refreshes(), refreshes + 1);
    }

    #[test]
    fn a_busy_dropbox_is_asked_again_three_times() {
        let fake = Fake::start();
        let store = fake.handle(1000);
        store.put_new("c/x", b"x").unwrap();
        fake.busy(3);
        assert_eq!(store.get("c/x").unwrap(), b"x");
        fake.busy(4);
        let e = store.get("c/x").unwrap_err().to_string();
        assert!(e.contains("too many requests"), "{e}");
    }

    #[test]
    fn a_busy_dropbox_whose_body_names_no_wait_is_asked_again_after_its_headers() {
        let fake = Fake::start();
        let store = fake.handle(1000);
        store.put_new("c/x", b"x\n").unwrap();
        fake.busy_by_header(3);
        let asked = std::time::Instant::now();
        assert_eq!(store.get("c/x").unwrap(), b"x\n");
        // Its own count would wait 1 s.
        assert!(asked.elapsed().as_secs() >= 3, "{:?}", asked.elapsed());
    }

    #[test]
    fn a_grant_ended_in_dropbox_reads_as_revoked_and_says_connect_again() {
        let fake = Fake::start();
        let store = fake.handle(1000);
        store.put_new("c/x", b"x").unwrap();
        // The person disconnects the app: every grant and token ends.
        fake.disconnect();
        let got = store.get("c/x");
        assert!(matches!(got, Err(VaultError::Revoked)), "{got:?}");
        let words = got.unwrap_err().to_string();
        assert!(words.contains("the vault's grant has ended"), "{words}");
        // A revoke of a grant already ended counts as done (§3.5).
        store.revoke().unwrap();
        assert!(matches!(store.list(None), Err(VaultError::Revoked)));
    }

    #[test]
    fn the_token_rides_a_header_and_no_upload_is_left_aside() {
        let fake = Fake::start();
        let store = fake.handle(1000);
        store.put_new("c/x", b"secret bytes").unwrap();
        assert!(fake.saw_bearer());
        let sent = SENT_ASIDE.with(|s| s.take());
        assert!(!sent.is_empty(), "the put went aside to a file");
        let left: Vec<_> = sent.iter().filter(|p| p.exists()).collect();
        assert!(
            left.is_empty(),
            "an upload's bytes are removed once sent: {left:?}"
        );
    }

    #[test]
    fn a_code_is_exchanged_for_an_offline_grant_by_its_verifier() {
        let fake = Fake::start();
        let pkce = Pkce::new();
        assert!((43..=128).contains(&pkce.verifier.len()));
        let code = fake.allow(&pkce.challenge);
        // Another verifier is refused, and the code with it.
        let wrong = exchange(
            &fake.hosts(),
            "fake-app",
            &code,
            &Pkce::new().verifier,
            None,
        );
        assert!(wrong.unwrap_err().to_string().contains("connect again"));
        let code = fake.allow(&pkce.challenge);
        let grant = exchange(&fake.hosts(), "fake-app", &code, &pkce.verifier, None).unwrap();
        assert_eq!(grant.account_id, "dbid:fake-account");
        assert_eq!(grant.scope, SCOPES);
        let store = DropboxStore::new(grant.clone(), fake.hosts());
        store.put_new("a", b"a").unwrap();
        assert_eq!(Grant::from_json(&grant.to_json()), Some(grant.clone()));
        assert!(!format!("{grant:?}").contains(&grant.refresh_token));
        assert!(!format!("{store:?}").contains(&grant.refresh_token));
        // A code is used once.
        assert!(exchange(&fake.hosts(), "fake-app", &code, &pkce.verifier, None).is_err());
    }

    #[test]
    fn the_allow_link_asks_for_an_offline_grant_of_the_three_scopes() {
        let url = authorize_url("k3y", "ch_a-l", None);
        assert_eq!(
            url,
            "https://www.dropbox.com/oauth2/authorize?client_id=k3y&response_type=code\
             &code_challenge=ch_a-l&code_challenge_method=S256&token_access_type=offline\
             &scope=files.metadata.read%20files.content.read%20files.content.write"
        );
        // A backup's grant never asks to read a file's contents.
        assert!(authorize_url_for("k", "c", None, BACKUP_SCOPES)
            .ends_with("&scope=files.metadata.read%20files.content.write"));
        assert!(
            authorize_url("k", "c", Some("https://datum.day/sync/dropbox"))
                .ends_with("&redirect_uri=https%3A%2F%2Fdatum.day%2Fsync%2Fdropbox")
        );
        // RFC 7636's own example.
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn a_host_is_https_or_this_machine() {
        assert!(safe("https://api.dropboxapi.com"));
        assert!(
            safe("http://127.0.0.1:4000") && safe("http://localhost/x") && safe("http://[::1]:9")
        );
        assert!(
            !safe("http://example.com") && !safe("http://127.0.0.1.evil.com") && !safe("ftp://x")
        );
        // A userinfo, or anything but host[:port], may name another host to
        // curl (canary-deepseek-v4-pro and vremya, #2373).
        for elsewhere in [
            "http://127.0.0.1:4000@evil.com",
            "http://localhost@evil.com",
            "http://[::1]@evil.com/x",
            "http://localhost:1@evil.example/",
            "http://[::1]:9@evil.example",
            "https://user@api.dropboxapi.com",
            "http://localhost:x",
            "http://",
        ] {
            assert!(!safe(elsewhere), "{elsewhere}");
        }
    }

    #[test]
    fn dropbox_errors_are_said_in_words() {
        let words =
            |status, body: Value| failed(status, body.to_string().as_bytes(), "n").to_string();
        assert!(
            words(409, json!({"error_summary": "path/insufficient_space/.."})).contains("full")
        );
        let slow = json!({"error_summary": "too_many_requests/", "error": {"retry_after": 3}});
        assert!(words(429, slow).contains("wait 3s"));
        let scope = json!({"error_summary": "missing_scope/",
            "error": {".tag": "missing_scope", "required_scope": "files.content.write"}});
        assert!(words(401, scope).contains("lacks files.content.write"));
        assert!(words(409, json!({"error_summary": "reset/.."})).contains("list again"));
        assert!(words(503, Value::Null).contains("try again later"));
        assert!(matches!(
            failed(409, br#"{"error_summary": "path/conflict/file/.."}"#, "n"),
            VaultError::Exists(_)
        ));
    }

    #[test]
    fn a_header_and_a_config_value_carry_any_name() {
        let name = "c/\u{e9} \"q\"/\u{1f600}.dmb";
        // Each character past ASCII as JSON escapes it, a pair for one past U+FFFF.
        let want = format!(
            r#"{{"path":"/c/{b}u00e9 \"q\"/{b}ud83d{b}ude00.dmb"}}"#,
            b = '\\'
        );
        assert_eq!(ascii_json(&json!({"path": format!("/{name}")})), want);
        assert_eq!(quote(r#"a"b\c"#), r#""a\"b\\c""#);
        let fake = Fake::start();
        let store = fake.handle(1000);
        store.put_new(name, b"x").unwrap();
        assert_eq!(all(&store), [name]);
        assert_eq!(store.get(name).unwrap(), b"x");
    }
}
