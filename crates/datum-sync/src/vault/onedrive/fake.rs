//! Microsoft's sign-in and Graph on localhost, for OneDrive's tests: the calls
//! [`super::OneDriveStore`] and `sync vault connect onedrive` make, answered as
//! learn.microsoft.com documents them. One app folder, in memory. Refresh
//! tokens behave as a public client's do: each refresh hands a new one, and
//! each lives 90 days from its own issue, used or not ([`Fake::days_pass`]).
//!
//! Self-contained (std and serde_json), so datum-cli's tests include it by path.

#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

/// The app registration's client id the fake knows.
pub const APP: &str = "fake-onedrive-app";
/// The drive the app folder is on.
pub const DRIVE: &str = "fake-drive";

/// How long a refresh token lives, in days.
const LIFE: u64 = 90;

pub struct Fake {
    url: String,
    state: Arc<Mutex<State>>,
}

#[derive(Default)]
struct State {
    /// Path → (bytes, id, version).
    files: BTreeMap<String, (Vec<u8>, u64, u64)>,
    minted: u64,
    today: u64,
    /// Refresh token → the day it was issued; gone when consent is removed.
    grants: HashMap<String, u64>,
    /// Access tokens alive.
    access: Vec<String>,
    /// Device code → polls so far.
    devices: HashMap<String, u32>,
    refreshes: u64,
    sign_ins: usize,
    token_on_download: bool,
    /// The `Retry-After` of the 429 the next call gets.
    busy: Option<u64>,
}

impl Fake {
    pub fn start() -> Fake {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(State::default()));
        let (serving, base) = (state.clone(), url.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = serve(stream, &serving, &base);
            }
        });
        Fake { url, state }
    }

    /// `DATUM_ONEDRIVE_LOGIN`'s value.
    pub fn login(&self) -> String {
        format!("{}/login", self.url)
    }

    /// `DATUM_ONEDRIVE_GRAPH`'s value.
    pub fn graph(&self) -> String {
        format!("{}/v1.0", self.url)
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// A refresh token, as a sign-in makes one.
    pub fn mint_grant(&self) -> String {
        self.state().refresh()
    }

    /// `n` days go by: every access token expires (an hour's life), and every
    /// refresh token issued `LIFE` days ago or more with them.
    pub fn days_pass(&self, n: u64) {
        let mut s = self.state();
        s.today += n;
        s.access.clear();
    }

    /// The person removes the app's consent: every grant ends.
    pub fn disconnect(&self) {
        let mut s = self.state();
        s.grants.clear();
        s.access.clear();
    }

    /// The next call answers 429, asking to wait `secs`.
    pub fn busy(&self, secs: u64) {
        self.state().busy = Some(secs);
    }

    pub fn refreshes(&self) -> u64 {
        self.state().refreshes
    }

    /// How many times a person signed in.
    pub fn sign_ins(&self) -> usize {
        self.state().sign_ins
    }

    /// No download link was sent an access token.
    pub fn downloads_carried_no_token(&self) -> bool {
        !self.state().token_on_download
    }

    /// How many blobs the app folder holds.
    pub fn blobs(&self) -> usize {
        self.state().files.len()
    }
}

impl State {
    fn mint(&mut self, what: &str) -> String {
        self.minted += 1;
        format!("{what}-{}", self.minted)
    }

    fn refresh(&mut self) -> String {
        let token = self.mint("refresh");
        self.grants.insert(token.clone(), self.today);
        token
    }

    fn is_folder(&self, path: &str) -> bool {
        path.is_empty()
            || self
                .files
                .keys()
                .any(|k| k.starts_with(&format!("{path}/")))
    }
}

struct Request {
    method: String,
    path: String,
    query: HashMap<String, String>,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3)) {
            (b'%', Some(hex)) => {
                out.push(u8::from_str_radix(hex, 16).unwrap_or(b'?'));
                i += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                i += 1;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn pairs(s: &str) -> HashMap<String, String> {
    s.split('&')
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (decode(k), decode(v)))
        .collect()
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn read(stream: &TcpStream) -> std::io::Result<Request> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut words = line.split(' ');
    let method = words.next().unwrap_or_default().to_owned();
    let target = words.next().unwrap_or_default().to_owned();
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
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
        method,
        path: path.to_owned(),
        query: pairs(query),
        headers,
        body,
    })
}

fn serve(mut stream: TcpStream, state: &Mutex<State>, base: &str) -> std::io::Result<()> {
    let req = read(&stream)?;
    let mut s = state.lock().unwrap();
    let (wait, (status, body)) = match s.busy.take() {
        Some(secs) => (
            format!("Retry-After: {secs}\r\n"),
            graph_error(429, "activityLimitReached"),
        ),
        None => (String::new(), answer(&req, &mut s, base)),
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

/// Graph's error shape.
fn graph_error(status: u16, code: &str) -> (u16, Vec<u8>) {
    js(status, json!({"error": {"code": code, "message": code}}))
}

/// The sign-in's error shape.
fn oauth_error(error: &str) -> (u16, Vec<u8>) {
    js(
        400,
        json!({"error": error, "error_description": format!("AADSTS: {error}")}),
    )
}

const APPROOT: &str = "/v1.0/me/drive/special/approot";

fn answer(req: &Request, s: &mut State, base: &str) -> (u16, Vec<u8>) {
    if let Some(at) = req.path.strip_prefix("/login/oauth2/v2.0/") {
        return login(at, &pairs(&String::from_utf8_lossy(&req.body)), s);
    }
    if let Some(id) = req.path.strip_prefix("/dl/") {
        s.token_on_download |= req.headers.contains_key("authorization");
        let id: u64 = id.parse().unwrap_or(0);
        return match s.files.values().find(|f| f.1 == id) {
            Some((bytes, ..)) => (200, bytes.clone()),
            None => graph_error(404, "itemNotFound"),
        };
    }
    let token = req
        .headers
        .get("authorization")
        .and_then(|a| a.strip_prefix("Bearer "));
    if !token.is_some_and(|t| s.access.iter().any(|a| a == t)) {
        return graph_error(401, "InvalidAuthenticationToken");
    }
    if let Some(id) = req.path.strip_prefix("/v1.0/me/drive/items/") {
        assert_eq!(req.method, "DELETE");
        let id: u64 = decode(id).parse().unwrap_or(0);
        let Some((path, (_, _, version))) = s.files.iter().find(|f| f.1 .1 == id) else {
            return graph_error(404, "itemNotFound");
        };
        if req.headers.get("if-match") != Some(&format!("\"v{version}\"")) {
            return graph_error(412, "resourceModified");
        }
        let path = path.clone();
        s.files.remove(&path);
        return (204, vec![]);
    }
    let Some(rest) = req.path.strip_prefix(APPROOT) else {
        return graph_error(404, "invalidRequest");
    };
    // `approot`, `approot/children`, `approot:/p`, `approot:/p:/children`, `…:/content`.
    let (path, then) = match rest.strip_prefix(":/") {
        None => ("", rest.trim_start_matches('/')),
        Some(p) => match p.split_once(":/") {
            Some((p, then)) => (p, then),
            None => (p, ""),
        },
    };
    let path = decode(path);
    match (req.method.as_str(), then) {
        ("GET", "") if path.is_empty() => js(
            200,
            json!({"id": "approot", "folder": {}, "parentReference": {"driveId": DRIVE}}),
        ),
        ("GET", "") => match s.files.get(&path) {
            Some((_, id, version)) => js(
                200,
                json!({"id": id.to_string(), "eTag": format!("\"v{version}\""), "file": {},
                    "@microsoft.graph.downloadUrl": format!("{base}/dl/{id}")}),
            ),
            None if s.is_folder(&path) => {
                js(200, json!({"id": format!("folder:{path}"), "folder": {}}))
            }
            None => graph_error(404, "itemNotFound"),
        },
        ("GET", "children") => {
            let top: usize = req
                .query
                .get("$top")
                .and_then(|t| t.parse().ok())
                .unwrap_or(200);
            let after = req.query.get("$skiptoken");
            let under = match path.as_str() {
                "" => String::new(),
                p => format!("{p}/"),
            };
            let mut children = BTreeMap::new();
            for k in s.files.keys().filter_map(|k| k.strip_prefix(&under)) {
                match k.split_once('/') {
                    Some((dir, _)) => children.insert(dir.to_owned(), true),
                    None => children.insert(k.to_owned(), false),
                };
            }
            let mut rest = children
                .into_iter()
                .filter(|(n, _)| after.is_none_or(|a| n > a));
            let page: Vec<(String, bool)> = rest.by_ref().take(top.max(1)).collect();
            let mut out = json!({"value": page.iter().map(|(n, folder)| match folder {
                true => json!({"name": n, "folder": {"childCount": 1}}),
                false => json!({"name": n, "file": {}}),
            }).collect::<Vec<_>>()});
            if let (Some(_), Some((last, _))) = (rest.next(), page.last()) {
                out["@odata.nextLink"] =
                    format!("{base}{}?$top={top}&$skiptoken={}", req.path, encode(last)).into();
            }
            js(200, out)
        }
        ("PUT", "content") => {
            assert_eq!(
                req.query
                    .get("@microsoft.graph.conflictBehavior")
                    .map(String::as_str),
                Some("fail")
            );
            let parent_a_file = {
                let mut up = path.as_str();
                let mut found = false;
                while let Some((p, _)) = up.rsplit_once('/') {
                    found |= s.files.contains_key(p);
                    up = p;
                }
                found
            };
            if s.files.contains_key(&path) || s.is_folder(&path) || parent_a_file {
                return graph_error(409, "nameAlreadyExists");
            }
            s.minted += 1;
            let id = s.minted;
            s.files.insert(path, (req.body.clone(), id, 1));
            js(201, json!({"id": id.to_string(), "file": {}}))
        }
        _ => graph_error(400, "invalidRequest"),
    }
}

/// `/oauth2/v2.0/devicecode` and `/token`.
fn login(at: &str, q: &HashMap<String, String>, s: &mut State) -> (u16, Vec<u8>) {
    let get = |k: &str| q.get(k).map(String::as_str).unwrap_or_default();
    if get("client_id") != APP {
        return oauth_error("unauthorized_client");
    }
    if at == "devicecode" {
        assert!(get("scope").contains("Files.ReadWrite.AppFolder"));
        assert!(get("scope").contains("offline_access"));
        let code = s.mint("device");
        s.devices.insert(code.clone(), 0);
        return js(
            200,
            json!({
                "device_code": code, "user_code": "FAKE1234", "interval": 0, "expires_in": 900,
                "verification_uri": "https://microsoft.com/devicelogin",
                "message": "To sign in, use a web browser to open the page https://microsoft.com/devicelogin and enter the code FAKE1234 to authenticate.",
            }),
        );
    }
    let refresh = match get("grant_type") {
        // The person signs in between the first poll and the second.
        "urn:ietf:params:oauth:grant-type:device_code" => {
            match s.devices.get_mut(get("device_code")) {
                None => return oauth_error("expired_token"),
                Some(0) => {
                    *s.devices.get_mut(get("device_code")).unwrap() += 1;
                    return oauth_error("authorization_pending");
                }
                Some(_) => {
                    s.devices.remove(get("device_code"));
                    s.sign_ins += 1;
                    s.refresh()
                }
            }
        }
        "refresh_token" => {
            let alive = s
                .grants
                .get(get("refresh_token"))
                .is_some_and(|day| s.today < day + LIFE);
            if !alive {
                return oauth_error("invalid_grant");
            }
            s.refreshes += 1;
            s.refresh()
        }
        _ => return oauth_error("unsupported_grant_type"),
    };
    let access = s.mint("access");
    s.access.push(access.clone());
    js(
        200,
        json!({
            "token_type": "Bearer", "expires_in": 3600, "scope": "Files.ReadWrite.AppFolder",
            "access_token": access, "refresh_token": refresh,
        }),
    )
}
