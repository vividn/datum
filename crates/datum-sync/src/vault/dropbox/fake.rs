//! A Dropbox on localhost, for the store's tests: the calls the store makes,
//! answered as Dropbox answered them in the spike (docs/sync-vault.md §3.2),
//! its errors' shapes included. One app folder, its blobs in memory.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::{challenge, Grant, Hosts, SCOPES};

pub struct Fake {
    url: String,
    state: Arc<Mutex<State>>,
}

#[derive(Default)]
struct State {
    files: BTreeMap<String, (Vec<u8>, u64)>,
    /// Every name ever deleted.
    deleted: BTreeSet<String>,
    revs: u64,
    minted: u64,
    /// Refresh token → alive.
    grants: HashMap<String, bool>,
    /// Refresh token → the scopes its Allow asked for.
    scopes: HashMap<String, String>,
    /// Access token → (its refresh token, expired).
    access: HashMap<String, (String, bool)>,
    /// Code → its challenge and the scopes asked.
    codes: HashMap<String, (String, String)>,
    refreshes: u64,
    saw_bearer: bool,
    /// Calls left to answer 429.
    busy: u32,
    /// The `Retry-After` of the 429 the next call gets, its body naming none.
    busy_header: Option<u64>,
}

const APP: &str = "fake-app";

impl Fake {
    pub fn start() -> Fake {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(State::default()));
        let serving = state.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = serve(stream, &serving);
            }
        });
        Fake { url, state }
    }

    pub fn hosts(&self) -> Hosts {
        Hosts {
            api: self.url.clone(),
            content: self.url.clone(),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// A new grant, as a person's Allow and the code's exchange make one.
    pub fn grant(&self) -> Grant {
        let mut s = self.state();
        let token = s.mint("refresh");
        s.grants.insert(token.clone(), true);
        Grant {
            client_id: APP.into(),
            refresh_token: token,
            account_id: "dbid:fake-account".into(),
            scope: SCOPES.into(),
        }
    }

    /// The person clicks Allow for `challenge`: the code Dropbox shows.
    pub fn allow(&self, challenge: &str) -> String {
        self.allow_for(challenge, SCOPES)
    }

    /// [`Fake::allow`] on a link asking for `scopes`.
    pub fn allow_for(&self, challenge: &str, scopes: &str) -> String {
        let mut s = self.state();
        let code = s.mint("code");
        s.codes
            .insert(code.clone(), (challenge.into(), scopes.into()));
        code
    }

    /// How many grants are alive.
    pub fn alive(&self) -> usize {
        self.state().grants.values().filter(|a| **a).count()
    }

    /// How many grants were ever made.
    pub fn allows(&self) -> usize {
        self.state().grants.len()
    }

    /// Every access token held expires.
    pub fn expire_access(&self) {
        for (_, expired) in self.state().access.values_mut() {
            *expired = true;
        }
    }

    /// The person disconnects the app in Dropbox: every grant ends.
    pub fn disconnect(&self) {
        let mut s = self.state();
        s.grants.values_mut().for_each(|alive| *alive = false);
    }

    /// The person deletes for good, on the website, what was deleted.
    pub fn forget_deleted(&self) {
        self.state().deleted.clear();
    }

    /// The next `n` calls on a token answer 429, asking no wait.
    pub fn busy(&self, n: u32) {
        self.state().busy = n;
    }

    /// The next call answers 429, asking to wait `secs` in its header alone.
    pub fn busy_by_header(&self, secs: u64) {
        self.state().busy_header = Some(secs);
    }

    pub fn refreshes(&self) -> u64 {
        self.state().refreshes
    }

    pub fn saw_bearer(&self) -> bool {
        self.state().saw_bearer
    }
}

impl State {
    fn mint(&mut self, what: &str) -> String {
        self.minted += 1;
        format!("{what}-{}", self.minted)
    }

    fn is_folder(&self, path: &str) -> bool {
        let under = format!("{path}/");
        self.files.keys().any(|k| k.starts_with(&under))
    }
}

struct Request {
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn read(stream: &TcpStream) -> std::io::Result<Request> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let path = line.split(' ').nth(1).unwrap_or_default().to_owned();
    let mut headers = HashMap::new();
    loop {
        line.clear();
        reader.read_line(&mut line)?;
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }
    let len = headers
        .get("content-length")
        .and_then(|l| l.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; len];
    reader.read_exact(&mut body)?;
    Ok(Request {
        path,
        headers,
        body,
    })
}

fn serve(mut stream: TcpStream, state: &Mutex<State>) -> std::io::Result<()> {
    let req = read(&stream)?;
    let mut s = state.lock().unwrap();
    let (wait, (status, body)) = match s.busy_header.take() {
        Some(secs) => (
            format!("Retry-After: {secs}\r\n"),
            js(429, json!({"error_summary": "too_many_requests/"})),
        ),
        None => (String::new(), answer(&req, &mut s)),
    };
    drop(s);
    write!(
        stream,
        "HTTP/1.1 {status} X\r\n{wait}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(&body)
}

fn js(status: u16, v: Value) -> (u16, Vec<u8>) {
    (status, v.to_string().into_bytes())
}

/// A 409 as Dropbox writes one: its summary, and the error's tag.
fn refused(summary: &str) -> (u16, Vec<u8>) {
    let tag = summary.split('/').next().unwrap_or_default();
    js(
        409,
        json!({"error_summary": format!("{summary}/.."), "error": {".tag": tag}}),
    )
}

fn unauthorized(tag: &str) -> (u16, Vec<u8>) {
    js(
        401,
        json!({"error_summary": format!("{tag}/.."), "error": {".tag": tag}}),
    )
}

fn form(body: &[u8]) -> HashMap<String, String> {
    let decode = |s: &str| {
        let s = s.replace('+', " ");
        let b = s.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < b.len() {
            match (b[i], s.get(i + 1..i + 3)) {
                (b'%', Some(hex)) => {
                    out.push(u8::from_str_radix(hex, 16).unwrap_or(b'?'));
                    i += 3;
                }
                (c, _) => {
                    out.push(c);
                    i += 1;
                }
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    };
    String::from_utf8_lossy(body)
        .split('&')
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (decode(k), decode(v)))
        .collect()
}

fn answer(req: &Request, s: &mut State) -> (u16, Vec<u8>) {
    if req.path == "/oauth2/token" {
        return token(&form(&req.body), s);
    }
    if s.busy > 0 {
        s.busy -= 1;
        let slow = json!({"error_summary": "too_many_requests/", "error": {"retry_after": 0}});
        return js(429, slow);
    }
    // Every other call is on an access token.
    let Some(token) = req
        .headers
        .get("authorization")
        .and_then(|a| a.strip_prefix("Bearer "))
    else {
        return (
            400,
            b"Error in call to API function: missing Authorization".to_vec(),
        );
    };
    s.saw_bearer = true;
    let Some((refresh, expired)) = s.access.get(token).cloned() else {
        return unauthorized("invalid_access_token");
    };
    if !s.grants.get(&refresh).copied().unwrap_or(false) {
        return unauthorized("invalid_access_token");
    }
    if expired {
        return unauthorized("expired_access_token");
    }
    let writes = s
        .scopes
        .get(&refresh)
        .is_none_or(|sc| sc.contains("files.content.write"));
    if !writes && ["/2/files/upload", "/2/files/delete_v2"].contains(&req.path.as_str()) {
        return unauthorized("missing_scope");
    }
    let arg: Value = match req.headers.get("dropbox-api-arg") {
        Some(a) => serde_json::from_str(a).unwrap_or(Value::Null),
        None => serde_json::from_slice(&req.body).unwrap_or(Value::Null),
    };
    let path = arg["path"]
        .as_str()
        .unwrap_or_default()
        .trim_start_matches('/')
        .to_owned();
    match req.path.as_str() {
        "/2/auth/token/revoke" => {
            s.grants.insert(refresh, false);
            js(200, Value::Null)
        }
        "/2/files/list_folder" => {
            let limit = arg["limit"].as_u64().unwrap_or(2000) as usize;
            list(s, None, limit, arg["include_deleted"] == true)
        }
        "/2/files/list_folder/continue" => {
            let cursor = arg["cursor"].as_str().unwrap_or_default();
            let parts: Vec<&str> = cursor.splitn(4, ':').collect();
            let ["after", limit, deleted, after] = parts[..] else {
                return refused("reset");
            };
            let limit = limit.parse().unwrap_or(2000);
            list(s, Some(after.to_owned()), limit, deleted == "true")
        }
        "/2/files/download" => match s.files.get(&path) {
            Some((bytes, _)) => (200, bytes.clone()),
            None if s.is_folder(&path) => refused("path/not_file"),
            None => refused("path/not_found"),
        },
        "/2/files/upload" => {
            assert_eq!(
                (arg["mode"].as_str(), arg["autorename"].as_bool()),
                (Some("add"), Some(false))
            );
            if let Some((held, _)) = s.files.get(&path) {
                // With `add` alone the same bytes again are no conflict.
                if *held == req.body && arg["strict_conflict"] != true {
                    return js(200, json!({"path_display": format!("/{path}")}));
                }
                return refused("path/conflict/file");
            }
            if s.is_folder(&path) {
                return refused("path/conflict/folder");
            }
            let mut parent = path.as_str();
            while let Some((up, _)) = parent.rsplit_once('/') {
                if s.files.contains_key(up) {
                    return refused("path/conflict/file");
                }
                parent = up;
            }
            s.revs += 1;
            let rev = s.revs;
            s.files.insert(path.clone(), (req.body.clone(), rev));
            js(
                200,
                json!({"path_display": format!("/{path}"), "rev": format!("{rev:x}")}),
            )
        }
        "/2/files/get_metadata" => match s.files.get(&path) {
            Some((_, rev)) => js(200, json!({".tag": "file", "rev": format!("{rev:x}")})),
            None if s.is_folder(&path) => js(200, json!({".tag": "folder"})),
            None => refused("path/not_found"),
        },
        "/2/files/delete_v2" => match s.files.get(&path) {
            Some((_, rev)) if arg["parent_rev"] == format!("{rev:x}") => {
                s.files.remove(&path);
                s.deleted.insert(path);
                js(200, json!({"metadata": {".tag": "file"}}))
            }
            Some(_) => refused("path_lookup/restricted_content"),
            // A folder would go whole: the store never asks.
            None if s.is_folder(&path) => panic!("delete_v2 of the folder {path}"),
            None => refused("path_lookup/not_found"),
        },
        other => (404, format!("no {other}").into_bytes()),
    }
}

/// `/oauth2/token`: a code exchanged by its verifier, or a refresh.
fn token(q: &HashMap<String, String>, s: &mut State) -> (u16, Vec<u8>) {
    let get = |k: &str| q.get(k).map(String::as_str).unwrap_or_default();
    if get("client_id") != APP {
        return js(400, json!({"error": "invalid_client"}));
    }
    let refresh = match get("grant_type") {
        "authorization_code" => {
            let Some((want, scopes)) = s.codes.remove(get("code")) else {
                return js(
                    400,
                    json!({"error": "invalid_grant", "error_description": "code doesn't exist or has expired"}),
                );
            };
            if challenge(get("code_verifier")) != want {
                return js(
                    400,
                    json!({"error": "invalid_grant", "error_description": "invalid code verifier"}),
                );
            }
            let refresh = s.mint("refresh");
            s.grants.insert(refresh.clone(), true);
            s.scopes.insert(refresh.clone(), scopes);
            Some(refresh)
        }
        "refresh_token" => {
            if !s.grants.get(get("refresh_token")).copied().unwrap_or(false) {
                return js(
                    400,
                    json!({"error": "invalid_grant", "error_description": "refresh token is invalid or revoked"}),
                );
            }
            s.refreshes += 1;
            None
        }
        _ => return js(400, json!({"error": "unsupported_grant_type"})),
    };
    let of = refresh
        .clone()
        .unwrap_or_else(|| get("refresh_token").into());
    let access = s.mint("access");
    s.access.insert(access.clone(), (of.clone(), false));
    let mut out = json!({
        "access_token": access, "token_type": "bearer", "expires_in": 14400,
        "scope": s.scopes.get(&of).map_or(SCOPES, String::as_str), "uid": "1", "account_id": "dbid:fake-account",
    });
    if let Some(r) = refresh {
        out["refresh_token"] = r.into();
    }
    js(200, out)
}

/// A recursive listing of the folder, its folders among its files as
/// Dropbox lists them, `limit` entries a page after the entry `after`.
fn list(s: &State, after: Option<String>, limit: usize, deleted: bool) -> (u16, Vec<u8>) {
    let mut entries: BTreeSet<(String, &str)> = BTreeSet::new();
    for name in s.files.keys() {
        entries.insert((name.clone(), "file"));
        let mut up = name.as_str();
        while let Some((parent, _)) = up.rsplit_once('/') {
            entries.insert((parent.to_owned(), "folder"));
            up = parent;
        }
    }
    // As Dropbox, asked for `include_deleted`: a name gone, not one put again.
    for name in s
        .deleted
        .iter()
        .filter(|n| deleted && !s.files.contains_key(*n))
    {
        entries.insert((name.clone(), "deleted"));
    }
    let mut rest = entries
        .into_iter()
        .filter(|(n, _)| after.as_ref().is_none_or(|a| n > a));
    let page: Vec<(String, &str)> = rest.by_ref().take(limit.max(1)).collect();
    let has_more = rest.next().is_some();
    let last = page
        .last()
        .map(|(n, _)| n.clone())
        .or(after)
        .unwrap_or_default();
    js(
        200,
        json!({
            "entries": page
                .iter()
                .map(|(n, tag)| json!({".tag": tag, "path_display": format!("/{n}")}))
                .collect::<Vec<_>>(),
            "cursor": format!("after:{limit}:{deleted}:{last}"),
            "has_more": has_more,
        }),
    )
}
