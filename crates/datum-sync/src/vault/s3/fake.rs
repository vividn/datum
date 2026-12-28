//! A bucket in a thread, for the S3 store's tests: one HTTP/1.1 request a
//! connection, the five calls' S3 operations as S3 answers them, and every
//! request's SigV4 signature checked against the bytes it arrived as.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};

use super::{authorization, hex, Grant};

const BUCKET: &str = "bucket";
const KEY_ID: &str = "AKIDFAKE";
/// Another person's key, which lists and reads alone; and two that also put,
/// or also delete.
const READ_KEY_ID: &str = "AKIDREAD";
const PUT_KEY_ID: &str = "AKIDPUT";
const DELETE_KEY_ID: &str = "AKIDDELETE";
const SECRET: &str = "fake/secret+key";

#[derive(Default)]
struct State {
    objects: BTreeMap<String, Vec<u8>>,
    /// The bucket's versioning on: every key ever deleted.
    versions: Option<BTreeSet<String>>,
    rotated: bool,
    read_ended: bool,
    /// The prefix the writing keys' policy allows their writes under.
    scope: String,
}

pub struct Server {
    endpoint: String,
    state: Arc<Mutex<State>>,
}

impl Server {
    pub fn start() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(State::default()));
        let held = state.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = serve(stream, &held);
            }
        });
        Server { endpoint, state }
    }

    /// The bucket's versioning, on from now.
    pub fn versioned(&self) {
        self.state.lock().unwrap().versions = Some(BTreeSet::new());
    }

    /// A grant on the bucket under `prefix`.
    pub fn grant(&self, prefix: &str) -> Grant {
        Grant::new(&self.endpoint, "auto", BUCKET, prefix, KEY_ID, SECRET).unwrap()
    }

    /// The id and secret of a key that only reads.
    pub fn read_key(&self) -> [&'static str; 2] {
        [READ_KEY_ID, SECRET]
    }

    /// The ids of keys that read and put, and read and delete, under its secret.
    pub fn writing_keys(&self) -> [&'static str; 2] {
        [PUT_KEY_ID, DELETE_KEY_ID]
    }

    /// Their policy, from now: they write under `prefix`, and only read elsewhere.
    pub fn writing_under(&self, prefix: &str) {
        self.state.lock().unwrap().scope = prefix.to_owned();
    }

    /// That key alone is deleted at the provider.
    pub fn end_read_key(&self) {
        self.state.lock().unwrap().read_ended = true;
    }

    /// The key is rotated at the provider: it is known no more.
    pub fn rotate(&self) {
        self.state.lock().unwrap().rotated = true;
    }

    /// An object put by something other than the store.
    pub fn hold_raw(&self, key: &str, bytes: &[u8]) {
        let mut state = self.state.lock().unwrap();
        state.objects.insert(key.to_owned(), bytes.to_vec());
    }

    /// Every key the bucket holds.
    pub fn keys(&self) -> Vec<String> {
        self.state.lock().unwrap().objects.keys().cloned().collect()
    }
}

struct Request {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

fn serve(stream: TcpStream, state: &Mutex<State>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let (path, query) = (path.to_owned(), query.to_owned());
    let mut headers = Vec::new();
    loop {
        line.clear();
        reader.read_line(&mut line)?;
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_owned()));
        }
    }
    let length = header(&headers, "content-length").map_or(0, |v| v.parse().unwrap_or(0));
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let req = Request {
        method,
        path,
        query,
        headers,
        body,
    };
    let (code, body) = answer(&req, &mut state.lock().unwrap());
    let mut out = stream;
    let reason = if code < 300 { "OK" } else { "No" };
    write!(
        out,
        "HTTP/1.1 {code} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        match req.method.as_str() {
            "HEAD" => 0,
            _ => body.len(),
        }
    )?;
    if req.method != "HEAD" {
        out.write_all(&body)?;
    }
    out.flush()
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

fn error(code: u16, word: &str) -> (u16, Vec<u8>) {
    let xml = format!("<?xml version=\"1.0\"?><Error><Code>{word}</Code><Message>the fake says {word}</Message></Error>");
    (code, xml.into_bytes())
}

/// The request's signature, as S3 checks it: the key known, the payload's
/// hash its body's, and the signature computed over what arrived.
fn signed(req: &Request, state: &State) -> Result<(), (u16, Vec<u8>)> {
    let auth = header(&req.headers, "authorization").ok_or_else(|| error(403, "AccessDenied"))?;
    let field = |name: &str| {
        auth.split([' ', ','])
            .find_map(|p| p.strip_prefix(name))
            .unwrap_or_default()
    };
    let credential: Vec<&str> = field("Credential=").split('/').collect();
    let known = match credential[0] {
        KEY_ID => !state.rotated,
        READ_KEY_ID => !state.read_ended,
        PUT_KEY_ID | DELETE_KEY_ID => true,
        _ => false,
    };
    if !known {
        return Err(error(403, "InvalidAccessKeyId"));
    }
    let scoped = req.path.starts_with(&format!("/{BUCKET}/{}", state.scope));
    match (req.method.as_str(), credential[0]) {
        ("GET" | "HEAD", _) | (_, KEY_ID) => {}
        ("PUT", PUT_KEY_ID) | ("DELETE", DELETE_KEY_ID) if scoped => {}
        _ => return Err(error(403, "AccessDenied")),
    }
    let payload = header(&req.headers, "x-amz-content-sha256").unwrap_or_default();
    if payload != hex(&Sha256::digest(&req.body)) {
        return Err(error(400, "XAmzContentSHA256Mismatch"));
    }
    let mut headers: Vec<(String, String)> = field("SignedHeaders=")
        .split(';')
        .map(|k| {
            (
                k.to_owned(),
                header(&req.headers, k).unwrap_or_default().to_owned(),
            )
        })
        .collect();
    let mut query: Vec<&str> = req.query.split('&').filter(|p| !p.is_empty()).collect();
    query.sort();
    let grant = Grant {
        endpoint: String::new(),
        region: credential.get(2).unwrap_or(&"").to_string(),
        bucket: BUCKET.into(),
        prefix: String::new(),
        access_key_id: credential[0].into(),
        secret_access_key: SECRET.into(),
    };
    let now = header(&req.headers, "x-amz-date").unwrap_or_default();
    let ours = authorization(
        &grant,
        &req.method,
        &req.path,
        &query.join("&"),
        &mut headers,
        payload,
        now,
    );
    match ours == auth {
        true => Ok(()),
        false => Err(error(403, "SignatureDoesNotMatch")),
    }
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                let h = std::str::from_utf8(&b[i + 1..i + 3]).unwrap();
                out.push(u8::from_str_radix(h, 16).unwrap());
                i += 3;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap()
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn answer(req: &Request, state: &mut State) -> (u16, Vec<u8>) {
    if let Err(refused) = signed(req, state) {
        return refused;
    }
    let path = decode(&req.path);
    let Some(rest) = path.strip_prefix(&format!("/{BUCKET}")) else {
        return error(404, "NoSuchBucket");
    };
    let Some(key) = rest.strip_prefix('/') else {
        return list(req, state);
    };
    match req.method.as_str() {
        "GET" | "HEAD" => match state.objects.get(key) {
            Some(bytes) => (200, bytes.clone()),
            None => error(404, "NoSuchKey"),
        },
        "PUT" => {
            let guarded = header(&req.headers, "if-none-match") == Some("*");
            if guarded && state.objects.contains_key(key) {
                return error(412, "PreconditionFailed");
            }
            state.objects.insert(key.to_owned(), req.body.clone());
            (200, Vec::new())
        }
        "DELETE" => {
            state.objects.remove(key);
            if let Some(v) = &mut state.versions {
                v.insert(key.to_owned());
            }
            (204, Vec::new())
        }
        _ => error(405, "MethodNotAllowed"),
    }
}

/// ListObjectsV2; its continuation token the last key given, hex.
fn list(req: &Request, state: &State) -> (u16, Vec<u8>) {
    let params: BTreeMap<String, String> = req
        .query
        .split('&')
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (decode(k), decode(v)))
        .collect();
    // ListObjectVersions, one page; a bucket without it as R2 answers.
    if params.contains_key("versions") {
        let Some(deleted) = &state.versions else {
            return error(501, "NotImplemented");
        };
        let of = |k: &&String| k.starts_with(&params["prefix"]) && !state.objects.contains_key(*k);
        let markers = deleted.iter().filter(of).map(|k| {
            format!(
                "<DeleteMarker><Key>{}</Key><IsLatest>true</IsLatest></DeleteMarker>",
                escape(k)
            )
        });
        let xml = markers.collect::<String>();
        return (
            200,
            format!("<ListVersionsResult>{xml}</ListVersionsResult>").into_bytes(),
        );
    }
    if params.get("list-type").map(String::as_str) != Some("2") {
        return error(400, "InvalidArgument");
    }
    let prefix = params.get("prefix").cloned().unwrap_or_default();
    let max: usize = params.get("max-keys").map_or(1000, |m| m.parse().unwrap());
    let after = params.get("continuation-token").map(|t| {
        let bytes: Vec<u8> = (0..t.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap())
            .collect();
        String::from_utf8(bytes).unwrap()
    });
    let mut keys = state
        .objects
        .keys()
        .filter(|k| k.starts_with(&prefix))
        .filter(|k| after.as_ref().is_none_or(|a| k.as_str() > a.as_str()));
    let page: Vec<&String> = keys.by_ref().take(max).collect();
    let more = keys.next().is_some();
    let mut xml = String::from("<?xml version=\"1.0\"?><ListBucketResult>");
    for k in &page {
        xml.push_str(&format!("<Contents><Key>{}</Key></Contents>", escape(k)));
    }
    xml.push_str(&format!("<IsTruncated>{more}</IsTruncated>"));
    if more {
        let token = hex(page.last().unwrap().as_bytes());
        xml.push_str(&format!(
            "<NextContinuationToken>{token}</NextContinuationToken>"
        ));
    }
    xml.push_str("</ListBucketResult>");
    (200, xml.into_bytes())
}
