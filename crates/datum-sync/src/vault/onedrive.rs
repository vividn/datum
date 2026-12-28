//! OneDrive's app folder as a [`VaultStore`] (da_zvr22xzz), through Microsoft
//! Graph: `Files.ReadWrite.AppFolder` reaches `special/approot` and nothing
//! else of the drive, and `offline_access` gives a refresh token.
//!
//! A grant is made by the device code flow, a native public client with no
//! secret: Microsoft's refresh token lasts 90 days for such a client, and each
//! refresh hands a new one, whose 90 days start again
//! (learn.microsoft.com/entra/identity-platform/refresh-tokens). So a grant in
//! use lives on with no sign-in: [`VaultStore::renewed`] gives the newest to
//! keep. A single-page app's lasts 24 hours, which is why datum.day has none
//! yet. Graph has no call that ends one grant alone, so [`OneDriveStore::revoke`]
//! ends this handle and the person removes the app at Microsoft.
//!
//! Reached by `curl`, as Dropbox is ([`super::dropbox::curl`]): no token in an argv.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde_json::Value;

use super::dropbox::{curl, form, io, safe, text, Body, Req};
use super::{check_name, VaultError, VaultStore};

#[cfg(test)]
mod fake;

/// The scopes every grant asks for.
pub const SCOPES: &str = "Files.ReadWrite.AppFolder offline_access";

/// Where the calls go: Microsoft's sign-in (its tenant, `common` for work and
/// personal accounts alike) and Graph.
#[derive(Clone, Debug, PartialEq)]
pub struct Hosts {
    pub login: String,
    pub graph: String,
}

impl Hosts {
    /// Microsoft's own, or `DATUM_ONEDRIVE_LOGIN` and `DATUM_ONEDRIVE_GRAPH`
    /// (the tests'): https, or plain http to this machine alone.
    pub fn from_env() -> Result<Hosts, VaultError> {
        let var = |name: &str, or: &str| {
            let url = std::env::var(name).unwrap_or_else(|_| or.into());
            match safe(&url) {
                true => Ok(url.trim_end_matches('/').to_owned()),
                false => Err(io(format!(
                    "{name} must be https (plain http to localhost alone): {url}"
                ))),
            }
        };
        Ok(Hosts {
            login: var(
                "DATUM_ONEDRIVE_LOGIN",
                "https://login.microsoftonline.com/common",
            )?,
            graph: var("DATUM_ONEDRIVE_GRAPH", "https://graph.microsoft.com/v1.0")?,
        })
    }
}

/// One grant: a refresh token for the app `client_id` on the drive `account_id`.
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
            .finish_non_exhaustive()
    }
}

impl Grant {
    /// As it is kept: `{"store": "onedrive", …}`.
    pub fn to_json(&self) -> Value {
        serde_json::json!({
            "store": "onedrive",
            "client_id": self.client_id,
            "refresh_token": self.refresh_token,
            "account_id": self.account_id,
            "scope": self.scope,
        })
    }

    /// What [`Grant::to_json`] wrote; None for anything else.
    pub fn from_json(v: &Value) -> Option<Grant> {
        let s = |k: &str| v[k].as_str().filter(|s| !s.is_empty()).map(String::from);
        (v["store"] == "onedrive").then_some(())?;
        Some(Grant {
            client_id: s("client_id")?,
            refresh_token: s("refresh_token")?,
            account_id: s("account_id").unwrap_or_default(),
            scope: s("scope").unwrap_or_else(|| SCOPES.into()),
        })
    }
}

/// A device code's sign-in, under way: Microsoft's own words for the person
/// (`message`: the page and the code), and what the wait polls with.
pub struct Device {
    pub message: String,
    code: String,
    interval: u64,
    /// When the code expires.
    until: std::time::Instant,
}

/// Asks Microsoft for a device code.
pub fn device_start(hosts: &Hosts, client_id: &str) -> Result<Device, VaultError> {
    let q = [("client_id", client_id), ("scope", SCOPES)];
    let url = format!("{}/oauth2/v2.0/devicecode", hosts.login);
    let (status, _, body) = curl(&Req::form(url, form(&q)))?;
    let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    match (status, v["device_code"].as_str()) {
        (200, Some(code)) => Ok(Device {
            message: v["message"].as_str().unwrap_or_default().into(),
            code: code.into(),
            interval: v["interval"].as_u64().unwrap_or(5),
            until: std::time::Instant::now()
                + std::time::Duration::from_secs(v["expires_in"].as_u64().unwrap_or(900)),
        }),
        _ => Err(io(format!(
            "Microsoft gave no device code ({status}: {})",
            said(&v, &body)
        ))),
    }
}

/// Waits for the person to sign in with the device code, and makes the grant:
/// its drive read once, which makes the app folder there.
pub fn device_wait(hosts: &Hosts, client_id: &str, device: &Device) -> Result<Grant, VaultError> {
    let mut wait = device.interval;
    let q = [
        ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ("client_id", client_id),
        ("device_code", device.code.as_str()),
    ];
    let url = format!("{}/oauth2/v2.0/token", hosts.login);
    let token = loop {
        std::thread::sleep(std::time::Duration::from_secs(wait));
        // The code's own expiry, should the server never say so.
        if std::time::Instant::now() > device.until {
            return Err(io("the sign-in's code expired: connect again".into()));
        }
        let (status, _, body) = curl(&Req::form(url.clone(), form(&q)))?;
        let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        match v["error"].as_str() {
            _ if status == 200 => break v,
            Some("authorization_pending") => {}
            Some("slow_down") => wait += 5,
            _ => {
                return Err(io(format!(
                    "Microsoft refused the sign-in ({status}: {}): connect again",
                    said(&v, &body)
                )))
            }
        }
    };
    let (Some(access), Some(refresh)) = (
        token["access_token"].as_str(),
        token["refresh_token"].as_str(),
    ) else {
        return Err(io(
            "Microsoft gave no refresh token: the grant was not asked for offline_access".into(),
        ));
    };
    let mut grant = Grant {
        client_id: client_id.into(),
        refresh_token: refresh.into(),
        account_id: String::new(),
        scope: token["scope"].as_str().unwrap_or(SCOPES).into(),
    };
    let store = OneDriveStore::new(grant.clone(), hosts.clone());
    *store.held() = (refresh.into(), Some(access.into()));
    let root = store.meta("", "")?;
    grant.account_id = root["parentReference"]["driveId"]
        .as_str()
        .unwrap_or_default()
        .into();
    // The approot read may have refreshed: keep the newest.
    grant.refresh_token = store.held().0.clone();
    Ok(grant)
}

/// OneDrive's app folder, through one [`Grant`]. A listing walks the folder's
/// tree a folder at a time, its cursor the walk: the folder it is in, Graph's
/// link to that folder's next page, and the folders still to read.
pub struct OneDriveStore {
    grant: Grant,
    hosts: Hosts,
    page: usize,
    /// The newest refresh token, and the access token held, if any.
    tokens: Mutex<(String, Option<String>)>,
    revoked: AtomicBool,
}

impl std::fmt::Debug for OneDriveStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OneDriveStore")
            .field("grant", &self.grant)
            .field("hosts", &self.hosts)
            .finish_non_exhaustive()
    }
}

/// Names Graph lists a page, at most (its `$top`).
const PAGE: usize = 1000;

/// A Graph call's answer: its status and body.
type Answer = (u16, Vec<u8>);

impl OneDriveStore {
    pub fn new(grant: Grant, hosts: Hosts) -> Self {
        OneDriveStore {
            tokens: Mutex::new((grant.refresh_token.clone(), None)),
            grant,
            hosts,
            page: PAGE,
            revoked: AtomicBool::new(false),
        }
    }

    /// The same store, listing at most `page` names a request.
    pub fn paged(mut self, page: usize) -> Self {
        self.page = page.clamp(1, PAGE);
        self
    }

    fn held(&self) -> std::sync::MutexGuard<'_, (String, Option<String>)> {
        self.tokens.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// An access token: the one held, or with `fresh` (or none held) a new one
    /// from the refresh token, whose successor is held in its place. A grant
    /// ended (expired unused 90 days, its consent removed) is
    /// [`VaultError::Revoked`].
    fn access(&self, fresh: bool) -> Result<String, VaultError> {
        let mut held = self.held();
        if let (false, Some(token)) = (fresh, &held.1) {
            return Ok(token.clone());
        }
        let q = [
            ("grant_type", "refresh_token"),
            ("refresh_token", held.0.as_str()),
            ("client_id", self.grant.client_id.as_str()),
            ("scope", SCOPES),
        ];
        let url = format!("{}/oauth2/v2.0/token", self.hosts.login);
        let (status, _, body) = curl(&Req::form(url, form(&q)))?;
        let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        match (status, v["access_token"].as_str()) {
            (200, Some(token)) => {
                if let Some(next) = v["refresh_token"].as_str() {
                    held.0 = next.into();
                }
                held.1 = Some(token.into());
                Ok(token.into())
            }
            (400, _) if v["error"] == "invalid_grant" => Err(VaultError::Revoked),
            _ => Err(io(format!(
                "Microsoft refused the grant's refresh ({status}: {})",
                said(&v, &body)
            ))),
        }
    }

    /// A call: on an access token where `authed`, once more on a fresh one
    /// after a 401, and again while Graph is busy or failing ([`super::again`]).
    fn call<'b>(
        &self,
        authed: bool,
        req: impl Fn(Option<String>) -> Req<'b>,
    ) -> Result<Answer, VaultError> {
        self.live()?;
        let (mut fresh, mut tries) = (false, 0);
        loop {
            let token = authed.then(|| self.access(fresh)).transpose()?;
            let (status, after, body) = curl(&req(token))?;
            tries += 1;
            if let Some(wait) = super::again(status, tries, after) {
                std::thread::sleep(wait);
                continue;
            }
            match status {
                401 if authed && !fresh => (fresh, tries) = (true, 0),
                401 if authed => return Err(VaultError::Revoked),
                _ => return Ok((status, body)),
            }
        }
    }

    fn live(&self) -> Result<(), VaultError> {
        match self.revoked.load(Ordering::SeqCst) {
            true => Err(VaultError::Revoked),
            false => Ok(()),
        }
    }

    /// The app folder's item at `path` (`""` the folder itself), `then` after it
    /// (`:/children`, `:/content`).
    fn url(&self, path: &str, then: &str) -> String {
        match path {
            "" => format!("{}/me/drive/special/approot{then}", self.hosts.graph),
            p => {
                format!(
                    "{}/me/drive/special/approot:/{}{}",
                    self.hosts.graph,
                    encode(p),
                    match then {
                        "" => "",
                        _ => ":",
                    }
                ) + then
            }
        }
    }

    fn get_req<'b>(url: String, token: Option<String>) -> Req<'b> {
        Req {
            url,
            method: "GET",
            bearer: token,
            headers: vec![],
            body: Body::None,
        }
    }

    /// The item at `path`, as Graph describes it; `name` the blob it is about.
    fn meta(&self, path: &str, name: &str) -> Result<Value, VaultError> {
        let url = self.url(path, "");
        let (status, body) = self.call(true, |t| Self::get_req(url.clone(), t))?;
        json(ok(status, &body, name)?)
    }
}

impl VaultStore for OneDriveStore {
    fn list(&self, cursor: Option<&str>) -> Result<(Vec<String>, Option<String>), VaultError> {
        let mut walk: Value = match cursor {
            None => serde_json::json!({"at": null, "next": null, "todo": [""]}),
            Some(c) => serde_json::from_str(c)
                .map_err(|_| io("a OneDrive listing's cursor that does not read".into()))?,
        };
        let mut names = Vec::new();
        loop {
            let url = match walk["next"].as_str() {
                // Graph's link, which carries the token: to Graph alone.
                Some(next) if next.starts_with(&format!("{}/", self.hosts.graph)) => {
                    next.to_owned()
                }
                Some(next) => return Err(io(format!("Graph's next page is elsewhere: {next}"))),
                None => match walk["todo"].as_array_mut().filter(|t| !t.is_empty()) {
                    None => return Ok((names, None)),
                    Some(todo) => {
                        walk["at"] = todo.remove(0);
                        let top = format!("/children?$top={}&$select=name,file,folder", self.page);
                        self.url(walk["at"].as_str().unwrap_or_default(), &top)
                    }
                },
            };
            let (status, body) = self.call(true, |t| Self::get_req(url.clone(), t))?;
            let page = json(ok(status, &body, "")?)?;
            let at = walk["at"].as_str().unwrap_or_default().to_owned();
            for item in page["value"].as_array().into_iter().flatten() {
                let Some(n) = item["name"].as_str() else {
                    continue;
                };
                let path = match at.as_str() {
                    "" => n.to_owned(),
                    at => format!("{at}/{n}"),
                };
                // A name the vault would not make is no blob of it.
                if check_name(&path).is_err() {
                    continue;
                }
                match item["folder"].is_object() {
                    true => walk["todo"]
                        .as_array_mut()
                        .into_iter()
                        .for_each(|t| t.push(path.clone().into())),
                    false if item["file"].is_object() => names.push(path),
                    false => {}
                }
            }
            walk["next"] = page["@odata.nextLink"].clone();
            let more =
                walk["next"].is_string() || walk["todo"].as_array().is_some_and(|t| !t.is_empty());
            // A cursor handed out always has names behind it.
            match (names.is_empty(), more) {
                (_, false) => return Ok((names, None)),
                (false, true) => return Ok((names, Some(walk.to_string()))),
                (true, true) => {}
            }
        }
    }

    fn get(&self, name: &str) -> Result<Vec<u8>, VaultError> {
        check_name(name)?;
        let item = self.meta(name, name)?;
        // A folder is no blob; a file's link is its own key, sent no token.
        let Some(link) = item["@microsoft.graph.downloadUrl"]
            .as_str()
            .filter(|_| item["file"].is_object())
        else {
            return Err(VaultError::NotFound(name.into()));
        };
        if !safe(link) {
            return Err(io(format!("OneDrive's link to {name} is not https")));
        }
        let (status, body) = self.call(false, |_| Self::get_req(link.into(), None))?;
        ok(status, &body, name).map(<[u8]>::to_vec)
    }

    fn put_new(&self, name: &str, bytes: &[u8]) -> Result<(), VaultError> {
        check_name(name)?;
        let url = self.url(name, "/content?@microsoft.graph.conflictBehavior=fail");
        let (status, body) = self.call(true, |t| Req {
            url: url.clone(),
            method: "PUT",
            bearer: t,
            headers: vec![],
            body: Body::Bytes(bytes),
        })?;
        match status {
            // A name held, a folder's, or one under a file's.
            409 => Err(VaultError::Exists(name.into())),
            _ => ok(status, &body, name).map(drop),
        }
    }

    fn delete(&self, name: &str) -> Result<(), VaultError> {
        check_name(name)?;
        // A folder would go whole: a blob is deleted only as the file, and
        // the version, this copy looked at.
        let item = self.meta(name, name)?;
        let (true, Some(id), Some(tag)) = (
            item["file"].is_object(),
            item["id"].as_str(),
            item["eTag"].as_str(),
        ) else {
            return Err(VaultError::NotFound(name.into()));
        };
        let url = format!("{}/me/drive/items/{}", self.hosts.graph, encode(id));
        let (status, body) = self.call(true, |t| Req {
            url: url.clone(),
            method: "DELETE",
            bearer: t,
            headers: vec![format!("If-Match: {tag}")],
            body: Body::None,
        })?;
        ok(status, &body, name).map(drop)
    }

    /// Ends this handle: Graph ends no one grant alone (its
    /// `revokeSignInSessions` ends every app's), so the person removes the
    /// app's consent at Microsoft to end it there.
    fn revoke(&self) -> Result<(), VaultError> {
        self.live()?;
        self.revoked.store(true, Ordering::SeqCst);
        *self.held() = (String::new(), None);
        Ok(())
    }

    fn renewed(&self) -> Option<String> {
        let held = self.held();
        (!held.0.is_empty() && held.0 != self.grant.refresh_token).then(|| held.0.clone())
    }
}

/// Each part of a path percent-encoded, its `/`s kept.
fn encode(path: &str) -> String {
    path.split('/')
        .map(|p| form(&[("", p)])[1..].to_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn json(body: &[u8]) -> Result<Value, VaultError> {
    serde_json::from_slice(body).map_err(|_| io("Graph answered no JSON".into()))
}

/// Graph's error, in words.
fn said(v: &Value, body: &[u8]) -> String {
    (v["error_description"].as_str())
        .or(v["error"]["message"].as_str())
        .or(v["error"].as_str())
        .map(String::from)
        .unwrap_or_else(|| text(body))
}

/// A 2xx answer's body, or Graph's refusal; `name` the blob it was about.
fn ok<'b>(status: u16, body: &'b [u8], name: &str) -> Result<&'b [u8], VaultError> {
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    match status {
        200..=299 => Ok(body),
        404 => Err(VaultError::NotFound(name.into())),
        403 => Err(io(format!(
            "OneDrive refused this grant ({}): connect the vault again",
            said(&v, body)
        ))),
        507 => Err(io(
            "the OneDrive is full: free some space in it, and the vault goes on".into(),
        )),
        429 => Err(io("OneDrive asks to wait: too many requests".into())),
        500..=599 => Err(io(format!(
            "OneDrive is failing ({status}): try again later"
        ))),
        _ => Err(io(format!(
            "OneDrive answered {status}: {}",
            said(&v, body)
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::super::contract::{self, all, Fixture};
    use super::fake::Fake;
    use super::*;

    impl Fake {
        fn hosts(&self) -> Hosts {
            Hosts {
                login: self.login(),
                graph: self.graph(),
            }
        }

        fn grant(&self) -> Grant {
            Grant {
                client_id: fake::APP.into(),
                refresh_token: self.mint_grant(),
                account_id: fake::DRIVE.into(),
                scope: SCOPES.into(),
            }
        }
    }

    impl Fixture for Fake {
        type Store = OneDriveStore;
        fn handle(&self, page: usize) -> OneDriveStore {
            OneDriveStore::new(self.grant(), self.hosts()).paged(page)
        }
    }

    #[test]
    fn a_onedrive_store_keeps_the_contract() {
        contract::run(Fake::start);
    }

    /// The requirement: a grant in use refreshes with no person's step,
    /// past the 90 days its first refresh token lives, the newest kept.
    #[test]
    fn a_grant_in_use_refreshes_past_ninety_days_with_no_sign_in() {
        let fake = Fake::start();
        let mut grant = fake.grant();
        let store = OneDriveStore::new(grant.clone(), fake.hosts());
        store.put_new("c/x", b"x").unwrap();
        for _ in 0..4 {
            // The access token expires, and the call goes on.
            fake.days_pass(80);
            let store = OneDriveStore::new(grant.clone(), fake.hosts());
            assert_eq!(store.get("c/x").unwrap(), b"x");
            grant.refresh_token = store.renewed().expect("a refresh hands a new token");
        }
        // Unused past 90 days, the grant has ended: connect again.
        fake.days_pass(91);
        let store = OneDriveStore::new(grant, fake.hosts());
        assert!(matches!(store.get("c/x"), Err(VaultError::Revoked)));
    }

    #[test]
    fn an_expired_access_token_is_refreshed_once_and_held() {
        let fake = Fake::start();
        let store = fake.handle(1000);
        store.put_new("c/x", b"x").unwrap();
        let refreshes = fake.refreshes();
        fake.days_pass(0);
        assert_eq!(store.get("c/x").unwrap(), b"x");
        assert_eq!(all(&store), ["c/x"]);
        assert_eq!(fake.refreshes(), refreshes + 1);
    }

    #[test]
    fn a_busy_onedrive_is_asked_again_after_the_wait_its_header_says() {
        let fake = Fake::start();
        let store = fake.handle(1000);
        store.put_new("c/x", b"x\n\n7\n").unwrap();
        fake.busy(3);
        let asked = std::time::Instant::now();
        assert_eq!(store.get("c/x").unwrap(), b"x\n\n7\n");
        // Its own count would wait 1 s.
        assert!(asked.elapsed().as_secs() >= 3, "{:?}", asked.elapsed());
    }

    #[test]
    fn consent_removed_reads_as_revoked_and_says_connect_again() {
        let fake = Fake::start();
        let store = fake.handle(1000);
        store.put_new("c/x", b"x").unwrap();
        fake.disconnect();
        let got = store.get("c/x");
        assert!(matches!(got, Err(VaultError::Revoked)), "{got:?}");
        assert!(got
            .unwrap_err()
            .to_string()
            .contains("the vault's grant has ended"));
    }

    #[test]
    fn a_device_code_sign_in_makes_a_grant_on_the_drive() {
        let fake = Fake::start();
        let device = device_start(&fake.hosts(), fake::APP).unwrap();
        assert!(device.message.contains("devicelogin"), "{}", device.message);
        let grant = device_wait(&fake.hosts(), fake::APP, &device).unwrap();
        assert_eq!(grant.account_id, fake::DRIVE);
        assert_eq!(Grant::from_json(&grant.to_json()), Some(grant.clone()));
        assert!(!format!("{grant:?}").contains(&grant.refresh_token));
        let store = OneDriveStore::new(grant, fake.hosts());
        store.put_new("a", b"a").unwrap();
        assert!(!format!("{store:?}").contains("refresh-"));
        assert!(fake.downloads_carried_no_token());
        assert_eq!(store.get("a").unwrap(), b"a");
        assert!(fake.downloads_carried_no_token());
        // An app the tenant does not know is refused.
        assert!(device_start(&fake.hosts(), "another").is_err());
    }

    #[test]
    fn a_path_is_encoded_a_part_at_a_time() {
        assert_eq!(encode("c/a b/é#?.dmb"), "c/a%20b/%C3%A9%23%3F.dmb");
        let fake = Fake::start();
        let store = fake.handle(1000);
        let name = "c/\u{e9} \"q\"/x.dmb";
        store.put_new(name, b"x").unwrap();
        assert_eq!(all(&store), [name]);
        assert_eq!(store.get(name).unwrap(), b"x");
    }
}
