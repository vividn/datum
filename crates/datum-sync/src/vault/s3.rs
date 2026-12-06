//! An S3-compatible bucket as a [`VaultStore`] (docs/sync-vault.md §3.7,
//! da-yvq9g): Amazon S3, Cloudflare R2, or any server speaking S3's API,
//! reached by an access key the person made at the provider.
//!
//! Requests are signed with AWS Signature Version 4, written here over
//! datum-core's HMAC-SHA-256, and sent by `curl`, as `datum upgrade` and
//! the account record are, with the request in a config on curl's stdin, so
//! no signature is ever in an argv another user can read. A bucket is
//! addressed by path, `<endpoint>/<bucket>/<key>`, R2's documented form.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use datum_core::db::account::hmac_sha256;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{check_name, private_file, quote, VaultError, VaultStore};

#[cfg(test)]
mod fake;

/// What a device keeps to reach its bucket: `{"store": "s3", …}`.
#[derive(Clone, PartialEq)]
pub struct Grant {
    /// `https://<account>.r2.cloudflarestorage.com`, `https://s3.<region>.amazonaws.com`.
    pub endpoint: String,
    /// `auto` for R2, otherwise the AWS region (`eu-central-1`).
    pub region: String,
    pub bucket: String,
    /// Where under the bucket the vault is: empty, or ending in `/`.
    pub prefix: String,
    pub access_key_id: String,
    pub secret_access_key: String,
}

impl std::fmt::Debug for Grant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Grant")
            .field("endpoint", &self.endpoint)
            .field("region", &self.region)
            .field("bucket", &self.bucket)
            .field("prefix", &self.prefix)
            .field("access_key_id", &self.access_key_id)
            .finish_non_exhaustive()
    }
}

impl Grant {
    /// The grant, its endpoint and prefix checked and put in the one form
    /// kept: an endpoint with no trailing `/`, a prefix empty or ending in one.
    pub fn new(
        endpoint: &str,
        region: &str,
        bucket: &str,
        prefix: &str,
        access_key_id: &str,
        secret_access_key: &str,
    ) -> Result<Grant, String> {
        let endpoint = endpoint.trim_end_matches('/');
        let (rest, plain) = match endpoint.strip_prefix("https://") {
            Some(rest) => (rest, false),
            None => endpoint
                .strip_prefix("http://")
                .map(|rest| (rest, true))
                .ok_or_else(|| format!("the endpoint is no https URL: {endpoint}"))?,
        };
        let odd = |c: char| c.is_whitespace() || c.is_control() || "/?#@\"\\".contains(c);
        if rest.is_empty() || rest.contains(odd) {
            return Err(format!(
                "the endpoint is a scheme and a host alone: {endpoint}"
            ));
        }
        // Plain http carries every request in the clear, a signed DELETE
        // replayable within its signing window: only to this machine.
        let host = match rest.split_once(']') {
            Some((v6, _)) => &rest[..=v6.len()],
            None => rest.split(':').next().unwrap_or(rest),
        };
        if plain && !matches!(host, "localhost" | "127.0.0.1" | "[::1]") {
            return Err(format!(
                "the endpoint must be https (plain http only to localhost): {endpoint}"
            ));
        }
        let bucket_ok = !bucket.is_empty()
            && bucket
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b));
        if !bucket_ok {
            return Err(format!("no bucket name: {bucket:?}"));
        }
        let prefix = prefix.trim_matches('/');
        if !prefix.is_empty() {
            check_name(prefix).map_err(|e| format!("the prefix: {e}"))?;
        }
        let none = |what: &str, v: &str| match v.is_empty() || v.contains(char::is_control) {
            true => Err(format!("no {what}")),
            false => Ok(v.to_owned()),
        };
        Ok(Grant {
            endpoint: endpoint.to_owned(),
            region: none("region", region)?,
            bucket: bucket.to_owned(),
            prefix: match prefix.is_empty() {
                true => String::new(),
                false => format!("{prefix}/"),
            },
            access_key_id: none("access key id", access_key_id)?,
            secret_access_key: none("secret access key", secret_access_key)?,
        })
    }

    /// As it is kept.
    pub fn to_json(&self) -> Value {
        json!({
            "store": "s3",
            "endpoint": self.endpoint,
            "region": self.region,
            "bucket": self.bucket,
            "prefix": self.prefix,
            "access_key_id": self.access_key_id,
            "secret_access_key": self.secret_access_key,
        })
    }

    /// The grant kept as [`Grant::to_json`] wrote it.
    pub fn from_json(v: &Value) -> Result<Grant, String> {
        let s = |k: &str| {
            v[k].as_str()
                .ok_or_else(|| format!("the kept S3 store has no {k}"))
        };
        Grant::new(
            s("endpoint")?,
            s("region")?,
            s("bucket")?,
            s("prefix")?,
            s("access_key_id")?,
            s("secret_access_key")?,
        )
    }

    /// The host as signed and sent: the endpoint's, its port included.
    fn host(&self) -> &str {
        self.endpoint.split_once("://").map_or("", |(_, h)| h)
    }
}

/// An S3 bucket, or a prefix of one, as a vault. A handle is one grant:
/// [`VaultStore::revoke`] ends this handle alone, and the key goes on
/// working at the provider until the person rotates it there (§3.7).
#[derive(Debug)]
pub struct S3Store {
    grant: Grant,
    page: usize,
    revoked: AtomicBool,
    blind: bool,
}

/// Names in one page of a listing, S3's own most.
const PAGE: usize = 1000;

impl S3Store {
    pub fn new(grant: Grant) -> S3Store {
        S3Store {
            grant,
            page: PAGE,
            revoked: AtomicBool::new(false),
            blind: false,
        }
    }

    /// The same bucket through a key that may write and nothing more (a
    /// backup's, da-9g5w9: `s3:PutObject`, perhaps `s3:DeleteObject`): a put
    /// is its conditional PUT alone and a delete its DELETE, neither looking
    /// first, so a name held under a longer one is not refused and a delete
    /// of a name not held succeeds.
    pub fn blind(mut self) -> Self {
        self.blind = true;
        self
    }

    /// The same vault, listing at most `page` names a page.
    pub fn paged(mut self, page: usize) -> Self {
        self.page = page.clamp(1, PAGE);
        self
    }

    fn live(&self) -> Result<(), VaultError> {
        match self.revoked.load(Ordering::SeqCst) {
            true => Err(VaultError::Revoked),
            false => Ok(()),
        }
    }

    /// `name`'s object key, encoded as its path is.
    fn path(&self, name: &str) -> Result<String, VaultError> {
        self.live()?;
        check_name(name)?;
        let key = format!("{}{name}", self.grant.prefix);
        Ok(format!("/{}/{}", self.grant.bucket, encode(&key, false)))
    }

    /// A page of ListObjectsV2 under `prefix`: the keys, prefix and all, and
    /// the continuation token where S3 says there is more.
    fn list_keys(
        &self,
        prefix: &str,
        max: usize,
        token: Option<&str>,
    ) -> Result<(Vec<String>, Option<String>), VaultError> {
        let mut query = vec![
            ("list-type", "2".to_owned()),
            ("max-keys", max.to_string()),
            ("prefix", prefix.to_owned()),
        ];
        if let Some(t) = token {
            query.push(("continuation-token", t.to_owned()));
        }
        let path = format!("/{}", self.grant.bucket);
        let (code, body) = self.call("GET", &path, &query, &[], None)?;
        if code != 200 {
            return Err(failed(code, &body, &path));
        }
        let xml = String::from_utf8_lossy(&body);
        let keys = tags(&xml, "Key");
        let truncated = tags(&xml, "IsTruncated").first().map(String::as_str) == Some("true");
        let next = tags(&xml, "NextContinuationToken").into_iter().next();
        Ok((keys, next.filter(|_| truncated)))
    }

    /// Sends one signed request: the HTTP status and the body.
    fn call(
        &self,
        method: &str,
        path: &str,
        query: &[(&str, String)],
        extra: &[(&str, &str)],
        body: Option<&[u8]>,
    ) -> Result<(u16, Vec<u8>), VaultError> {
        let now = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
        let payload = hex(&Sha256::digest(body.unwrap_or_default()));
        let mut headers = vec![
            ("host".to_owned(), self.grant.host().to_owned()),
            ("x-amz-content-sha256".to_owned(), payload.clone()),
            ("x-amz-date".to_owned(), now.clone()),
        ];
        headers.extend(extra.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        let query = canonical_query(query);
        let auth = authorization(
            &self.grant,
            method,
            path,
            &query,
            &mut headers,
            &payload,
            &now,
        );
        let url = match query.is_empty() {
            true => format!("{}{path}", self.grant.endpoint),
            false => format!("{}{path}?{query}", self.grant.endpoint),
        };
        headers.push(("authorization".to_owned(), auth));
        curl(method, &url, &headers, body)
    }
}

impl VaultStore for S3Store {
    fn list(&self, cursor: Option<&str>) -> Result<(Vec<String>, Option<String>), VaultError> {
        self.live()?;
        let (keys, next) = self.list_keys(&self.grant.prefix, self.page, cursor)?;
        let names = keys
            .into_iter()
            .filter_map(|k| k.strip_prefix(&self.grant.prefix).map(str::to_owned))
            // Another program's object in the bucket that is no vault name.
            .filter(|n| check_name(n).is_ok())
            .collect();
        Ok((names, next))
    }

    fn get(&self, name: &str) -> Result<Vec<u8>, VaultError> {
        let path = self.path(name)?;
        match self.call("GET", &path, &[], &[], None)? {
            (200, body) => Ok(body),
            (404, _) => Err(VaultError::NotFound(name.to_owned())),
            (code, body) => Err(failed(code, &body, name)),
        }
    }

    fn put_new(&self, name: &str, bytes: &[u8]) -> Result<(), VaultError> {
        let path = self.path(name)?;
        // A backup's key may hold no ListBucket or GetObject (see `blind`):
        // its names never nest, so the conditional PUT alone is the check.
        if self.blind {
            return self.put_if_none(&path, name, bytes);
        }
        // S3 has no folders: a name a longer one runs under is held, as a
        // directory's is in a directory (one listing).
        let under = format!("{}{name}/", self.grant.prefix);
        if !self.list_keys(&under, 1, None)?.0.is_empty() {
            return Err(VaultError::Exists(name.to_owned()));
        }
        // And a blob's name holds none under it, as a file holds no files:
        // `c/x` held, `c/x/y` is refused. A HEAD per name above this one.
        for (at, _) in name.match_indices('/') {
            match self.call("HEAD", &self.path(&name[..at])?, &[], &[], None)? {
                (404, _) => {}
                (200, _) => return Err(VaultError::Exists(name.to_owned())),
                (code, body) => return Err(failed(code, &body, name)),
            }
        }
        self.put_if_none(&path, name, bytes)
    }

    fn delete(&self, name: &str) -> Result<(), VaultError> {
        let path = self.path(name)?;
        // DeleteObject answers 204 whether or not the key was there.
        if !self.blind {
            match self.call("HEAD", &path, &[], &[], None)? {
                (200, _) => {}
                (404, _) => return Err(VaultError::NotFound(name.to_owned())),
                (code, body) => return Err(failed(code, &body, name)),
            }
        }
        match self.call("DELETE", &path, &[], &[], None)? {
            (200 | 204, _) => Ok(()),
            (code, body) => Err(failed(code, &body, name)),
        }
    }

    /// Ends this handle. Nothing at the provider changes: the key works
    /// until it is rotated there, which the caller says.
    fn revoke(&self) -> Result<(), VaultError> {
        self.live()?;
        self.revoked.store(true, Ordering::SeqCst);
        Ok(())
    }
}

impl S3Store {
    /// The PUT of `bytes` at `path` unless a key is there (`If-None-Match`).
    fn put_if_none(&self, path: &str, name: &str, bytes: &[u8]) -> Result<(), VaultError> {
        // 409 is S3's word for a conditional write racing another: try again,
        // and the race's winner is then a 412.
        for _ in 0..3 {
            let put = self.call("PUT", path, &[], &[("if-none-match", "*")], Some(bytes))?;
            match put {
                (200, _) => return Ok(()),
                (412, _) => return Err(VaultError::Exists(name.to_owned())),
                (409, _) => continue,
                (code, body) => return Err(failed(code, &body, name)),
            }
        }
        Err(io(format!("{name}: the bucket answered 409 three times")))
    }
}

fn io(msg: String) -> VaultError {
    VaultError::Io(std::io::Error::other(msg))
}

/// A refusal in words: S3's `<Code>` and `<Message>`. A key the provider no
/// longer knows (rotated, deleted), S3's `InvalidAccessKeyId`, ends the
/// grant; any other refusal, a proxy's 401 included, is said as it came.
fn failed(code: u16, body: &[u8], what: &str) -> VaultError {
    let xml = String::from_utf8_lossy(body);
    let word = tags(&xml, "Code").into_iter().next().unwrap_or_default();
    if word == "InvalidAccessKeyId" {
        return VaultError::Revoked;
    }
    let message = tags(&xml, "Message").into_iter().next().unwrap_or_default();
    io(
        format!("{what}: the bucket answered {code} {word}: {message}")
            .trim_end_matches([' ', ':'])
            .to_owned(),
    )
}

/// Every `<tag>…</tag>`'s text in `xml`, its entities read.
fn tags(xml: &str, tag: &str) -> Vec<String> {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut found = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        rest = &rest[i + open.len()..];
        let Some(j) = rest.find(&close) else { break };
        found.push(unescape(&rest[..j]));
        rest = &rest[j + close.len()..];
    }
    found
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(j) = rest.find(';') else { break };
        let entity = &rest[1..j];
        let ch = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .map(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| entity.strip_prefix('#').map(|d| d.parse().ok()))
                .flatten()
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[j + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// SigV4's URI encoding: every byte but `A-Za-z0-9-._~` as `%XX`, and `/`
/// kept in a path (`slash` false) or encoded in a query (`slash` true).
fn encode(s: &str, slash: bool) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char)
            }
            b'/' if !slash => out.push('/'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The query as signed and sent: each name and value encoded, sorted.
fn canonical_query(query: &[(&str, String)]) -> String {
    let mut pairs: Vec<String> = query
        .iter()
        .map(|(k, v)| format!("{}={}", encode(k, true), encode(v, true)))
        .collect();
    pairs.sort();
    pairs.join("&")
}

/// SigV4's `Authorization` header for one request to S3 (AWS's «Signature
/// Calculations for the Authorization Header»): `headers` lowercased, every
/// one of them signed, sorted in place; `query` already canonical; `now` is
/// `x-amz-date`'s value.
fn authorization(
    grant: &Grant,
    method: &str,
    path: &str,
    query: &str,
    headers: &mut [(String, String)],
    payload: &str,
    now: &str,
) -> String {
    headers.sort();
    let canonical_headers: String = headers
        .iter()
        .map(|(k, v)| format!("{k}:{}\n", v.trim()))
        .collect();
    let signed = headers
        .iter()
        .map(|(k, _)| k.as_str())
        .collect::<Vec<_>>()
        .join(";");
    let request = format!("{method}\n{path}\n{query}\n{canonical_headers}\n{signed}\n{payload}");
    let day = &now[..8];
    let scope = format!("{day}/{}/s3/aws4_request", grant.region);
    let to_sign = format!(
        "AWS4-HMAC-SHA256\n{now}\n{scope}\n{}",
        hex(&Sha256::digest(request.as_bytes()))
    );
    let key = [grant.region.as_str(), "s3", "aws4_request"].iter().fold(
        hmac_sha256(
            format!("AWS4{}", grant.secret_access_key).as_bytes(),
            day.as_bytes(),
        ),
        |k, part| hmac_sha256(&k, part.as_bytes()),
    );
    format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed}, Signature={}",
        grant.access_key_id,
        hex(&hmac_sha256(&key, to_sign.as_bytes()))
    )
}

/// Tells this process's uploads being written apart.
static SENDING: AtomicU64 = AtomicU64::new(0);

/// A new file in the temp directory ([`private_file`]): where a name is
/// there already, a link planted at it included, the next is tried.
fn aside_file() -> std::io::Result<(std::path::PathBuf, std::fs::File)> {
    loop {
        let path = std::env::temp_dir().join(format!(
            "datum-vault-{}-{}",
            std::process::id(),
            SENDING.fetch_add(1, Ordering::Relaxed)
        ));
        match private_file(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            opened => return Ok((path, opened?)),
        }
    }
}

/// `curl` with the whole request in a config on its stdin: the status and
/// the body. An upload's bytes go aside to a file made new (never one there
/// already, nor through a link), readable by this user alone on unix, since
/// stdin carries the config.
fn curl(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&[u8]>,
) -> Result<(u16, Vec<u8>), VaultError> {
    let mut config = format!(
        "silent\nshow-error\nconnect-timeout = 10\nmax-time = 300\noutput = \"-\"\n\
         write-out = \"%{{http_code}}\"\nurl = {}\nheader = \"Expect:\"\n",
        quote(url)
    );
    match method {
        "HEAD" => config.push_str("head\n"),
        "GET" => {}
        m => config.push_str(&format!("request = \"{m}\"\n")),
    }
    for (k, v) in headers {
        config.push_str(&format!("header = {}\n", quote(&format!("{k}: {v}"))));
    }
    let aside = match body {
        Some(bytes) => {
            let (path, mut file) = aside_file()?;
            file.write_all(bytes)?;
            config.push_str(&format!(
                "data-binary = {}\n",
                quote(&format!("@{}", path.to_string_lossy()))
            ));
            Some(path)
        }
        None => None,
    };
    let sent = (|| {
        let mut child = Command::new("curl")
            .args(["-K", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        child
            .stdin
            .take()
            .expect("piped")
            .write_all(config.as_bytes())?;
        child.wait_with_output()
    })();
    if let Some(path) = aside {
        let _ = std::fs::remove_file(path);
    }
    let got = sent.map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => {
            io("the S3 store needs curl, which is not installed".into())
        }
        _ => io(format!("running curl: {e}")),
    })?;
    let out = got.stdout;
    let code = (out.len() >= 3)
        .then(|| {
            std::str::from_utf8(&out[out.len() - 3..])
                .ok()?
                .parse()
                .ok()
        })
        .flatten();
    match code {
        Some(code) if got.status.success() && code != 0 => {
            Ok((code, out[..out.len() - 3].to_vec()))
        }
        _ => Err(io(format!(
            "{}: {}",
            url.split('?').next().unwrap_or(url),
            String::from_utf8_lossy(&got.stderr).trim()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::super::contract::{self, all, Fixture};
    use super::*;

    /// AWS's published example request signatures for S3 («Examples:
    /// Signature Calculations», the Authorization header): a GET of an
    /// object with a range, and a listing.
    #[test]
    fn signs_as_aws_examples_do() {
        let grant = Grant {
            endpoint: "https://examplebucket.s3.amazonaws.com".into(),
            region: "us-east-1".into(),
            bucket: "examplebucket".into(),
            prefix: String::new(),
            access_key_id: "AKIAIOSFODNN7EXAMPLE".into(),
            secret_access_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".into(),
        };
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let now = "20130524T000000Z";
        let headers = |extra: &[(&str, &str)]| {
            let mut h = vec![
                (
                    "host".to_owned(),
                    "examplebucket.s3.amazonaws.com".to_owned(),
                ),
                ("x-amz-content-sha256".to_owned(), empty.to_owned()),
                ("x-amz-date".to_owned(), now.to_owned()),
            ];
            h.extend(extra.iter().map(|(k, v)| (k.to_string(), v.to_string())));
            h
        };
        let get = authorization(
            &grant,
            "GET",
            "/test.txt",
            "",
            &mut headers(&[("range", "bytes=0-9")]),
            empty,
            now,
        );
        assert_eq!(
            get,
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, \
             SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, \
             Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
        let query = canonical_query(&[("prefix", "J".into()), ("max-keys", "2".into())]);
        assert_eq!(query, "max-keys=2&prefix=J");
        let list = authorization(&grant, "GET", "/", &query, &mut headers(&[]), empty, now);
        assert!(
            list.ends_with(
                "Signature=34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7"
            ),
            "{list}"
        );
    }

    struct Bucket(fake::Server);

    impl Fixture for Bucket {
        type Store = S3Store;
        fn handle(&self, page: usize) -> S3Store {
            S3Store::new(self.0.grant("vault/")).paged(page)
        }
    }

    #[test]
    fn an_s3_store_keeps_the_contract() {
        contract::run(|| Bucket(fake::Server::start()));
    }

    #[test]
    fn a_blind_handle_puts_once_and_deletes_without_looking() {
        let server = fake::Server::start();
        let store = S3Store::new(server.grant("b/")).blind();
        store.put_new("db/x.jsonl.gz", b"one").unwrap();
        assert!(matches!(
            store.put_new("db/x.jsonl.gz", b"two"),
            Err(VaultError::Exists(_))
        ));
        assert_eq!(server.keys(), ["b/db/x.jsonl.gz"]);
        store.delete("db/x.jsonl.gz").unwrap();
        // No HEAD first: a name not held is deleted as S3 deletes it.
        store.delete("db/x.jsonl.gz").unwrap();
        assert!(server.keys().is_empty());
    }

    #[test]
    fn a_prefix_is_the_vault_and_the_rest_of_the_bucket_is_not() {
        let server = fake::Server::start();
        let other = S3Store::new(server.grant("other/"));
        other.put_new("c/x", b"theirs").unwrap();
        server.hold_raw("vault/.hidden", b"x");
        server.hold_raw("vault/dir/", b"");
        let store = S3Store::new(server.grant("vault"));
        store.put_new("c/x", b"ours").unwrap();
        assert_eq!(all(&store), ["c/x"]);
        assert_eq!(store.get("c/x").unwrap(), b"ours");
        assert_eq!(other.get("c/x").unwrap(), b"theirs");
        assert_eq!(
            server.keys(),
            ["other/c/x", "vault/.hidden", "vault/c/x", "vault/dir/"]
        );
    }

    #[test]
    fn a_name_is_sent_encoded_and_signed_as_sent() {
        // The fake checks every signature against the path it was sent.
        let server = fake::Server::start();
        let store = S3Store::new(server.grant("v ü/"));
        for name in ["a b/ü+%=&?.dmb", "c/~x_y-z.dmb"] {
            store.put_new(name, name.as_bytes()).unwrap();
            assert_eq!(store.get(name).unwrap(), name.as_bytes());
        }
        assert_eq!(all(&store), ["a b/ü+%=&?.dmb", "c/~x_y-z.dmb"]);
        assert_eq!(server.keys(), ["v ü/a b/ü+%=&?.dmb", "v ü/c/~x_y-z.dmb"]);
    }

    #[test]
    fn a_key_rotated_at_the_provider_ends_the_grant_and_a_bad_one_is_said() {
        let server = fake::Server::start();
        let store = S3Store::new(server.grant(""));
        store.put_new("c/x", b"x").unwrap();
        let mut wrong = server.grant("");
        wrong.secret_access_key = "not it".into();
        let err = S3Store::new(wrong).get("c/x").unwrap_err();
        assert!(
            err.to_string().contains("403 SignatureDoesNotMatch"),
            "{err}"
        );
        server.rotate();
        assert!(matches!(store.get("c/x"), Err(VaultError::Revoked)));
        assert!(matches!(store.list(None), Err(VaultError::Revoked)));
    }

    #[cfg(unix)]
    #[test]
    fn an_upload_never_writes_through_a_link_planted_at_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target");
        std::fs::write(&target, b"keep").unwrap();
        let next = SENDING.load(Ordering::Relaxed);
        let planted =
            std::env::temp_dir().join(format!("datum-vault-{}-{next}", std::process::id()));
        std::os::unix::fs::symlink(&target, &planted).unwrap();
        let (path, mut file) = aside_file().unwrap();
        file.write_all(b"bundle").unwrap();
        let _ = std::fs::remove_file(&planted);
        let _ = std::fs::remove_file(&path);
        assert_ne!(path, planted);
        assert_eq!(std::fs::read(&target).unwrap(), b"keep");
    }

    #[test]
    fn a_grant_is_kept_as_json_and_checked() {
        let g = Grant::new(
            "https://acc.r2.cloudflarestorage.com/",
            "auto",
            "datum",
            "/vault/",
            "id",
            "secret",
        )
        .unwrap();
        assert_eq!(g.endpoint, "https://acc.r2.cloudflarestorage.com");
        assert_eq!(g.prefix, "vault/");
        assert_eq!(Grant::from_json(&g.to_json()).unwrap(), g);
        assert!(!format!("{g:?}").contains("secret"));
        for local in [
            "http://localhost:9000",
            "http://127.0.0.1:9000",
            "http://[::1]:9000",
            "http://[::1]",
            "http://localhost",
        ] {
            assert!(
                Grant::new(local, "auto", "b", "", "id", "s").is_ok(),
                "{local}"
            );
        }
        for (endpoint, bucket, prefix) in [
            ("acc.r2.cloudflarestorage.com", "b", ""),
            ("https://host/path", "b", ""),
            ("https://host", "", ""),
            ("https://host", "a/b", ""),
            ("https://host", "b", "a/../b"),
            ("http://acc.r2.cloudflarestorage.com", "b", ""),
            ("http://10.0.0.1:9000", "b", ""),
            ("http://[::2]:9000", "b", ""),
            ("http://localhost.evil.example", "b", ""),
            ("https://host\nurl = \"https://elsewhere\"", "b", ""),
            ("https://host\r", "b", ""),
            ("https://ho st", "b", ""),
        ] {
            assert!(
                Grant::new(endpoint, "auto", bucket, prefix, "id", "s").is_err(),
                "{endpoint} {bucket} {prefix}"
            );
        }
    }
}
