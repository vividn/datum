//! `datum sync vault` (da-ogywr): the vault's store kept on this copy, its
//! secret never shown, and `connect dropbox`'s paste flow against a Dropbox
//! on localhost that answers its three calls.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Output, Stdio};
use std::sync::{Arc, Mutex};

fn datum(dir: &Path, args: &[&str], stdin: &str, env: &[(&str, &str)]) -> Output {
    let mut child = crate::common::datum()
        .env("DATUM_DB", dir.join("v.db"))
        .env("DATUM_HOME", dir.join("home"))
        .env("DATUM_CONFIG_HOME", dir.join("config"))
        .env("NO_COLOR", "1")
        .env_remove("DATUM_DROPBOX_APP_KEY")
        .envs(env.iter().copied())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn out(o: &Output) -> String {
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn a_grant_kept_is_shown_without_its_secret_and_forgotten() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    assert!(out(&datum(d, &["sync", "vault"], "", &[])).starts_with("no vault connected"));
    assert_eq!(
        out(&datum(d, &["sync", "vault", "--json"], "", &[])).trim(),
        r#"{"store":null}"#
    );
    let grant = r#"{"store":"dropbox","client_id":"k","refresh_token":"SECRET","account_id":"dbid:a","scope":"s"}"#;
    assert!(!out(&datum(d, &["sync", "vault", "keep"], grant, &[])).contains("SECRET"));
    let said = out(&datum(d, &["sync", "vault"], "", &[]));
    assert!(
        said.contains("Dropbox") && !said.contains("dbid:"),
        "{said}"
    );
    assert!(!said.contains("SECRET"));
    assert!(!out(&datum(d, &["sync", "vault", "--json"], "", &[])).contains("SECRET"));
    // datum.day's disconnect is handed the grant to revoke as it is forgotten.
    let forgot = out(&datum(d, &["sync", "vault", "forget"], "", &[]));
    assert!(forgot.contains("SECRET"), "{forgot}");
    assert!(out(&datum(d, &["sync", "vault"], "", &[])).starts_with("no vault connected"));
    // What is no store's grant is refused, and nothing kept.
    assert!(
        !datum(d, &["sync", "vault", "keep"], r#"{"store":"x"}"#, &[])
            .status
            .success()
    );
    assert_eq!(
        out(&datum(d, &["sync", "vault", "forget"], "", &[])).trim(),
        "null"
    );
}

/// A Dropbox answering the token, `list_folder` and revoke calls, noting each.
fn dropbox() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let noted = seen.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let path = line.split(' ').nth(1).unwrap_or_default().to_owned();
            let mut len = 0;
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            let body = String::from_utf8_lossy(&body).into_owned();
            let answer = match path.as_str() {
                "/oauth2/token" if body.contains("grant_type=authorization_code") => {
                    let code = body
                        .split("code=")
                        .nth(1)
                        .unwrap()
                        .split('&')
                        .next()
                        .unwrap();
                    format!(
                        r#"{{"access_token":"a","refresh_token":"r-{code}","account_id":"dbid:t","scope":"s"}}"#
                    )
                }
                "/oauth2/token" => r#"{"access_token":"a"}"#.into(),
                "/2/files/list_folder" => r#"{"entries":[],"cursor":"c","has_more":false}"#.into(),
                _ => "null".into(),
            };
            noted.lock().unwrap().push(format!("{path} {body}"));
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                answer.len()
            )
            .unwrap();
        }
    });
    (url, seen)
}

#[test]
fn connect_takes_the_pasted_code_keeps_the_grant_and_ends_the_one_it_replaces() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    // A build that carries a key (release.yml's) has no refusal to see.
    if option_env!("DATUM_DROPBOX_APP_KEY").is_none_or(|k| k.trim().is_empty()) {
        let no_key = datum(d, &["sync", "vault", "connect", "dropbox"], "c1\n", &[]);
        assert!(!no_key.status.success());
        assert!(String::from_utf8_lossy(&no_key.stderr).contains("DATUM_DROPBOX_APP_KEY"));
    }

    let (url, seen) = dropbox();
    let env = [
        ("DATUM_DROPBOX_API", url.as_str()),
        ("DATUM_DROPBOX_CONTENT", url.as_str()),
        ("DATUM_DROPBOX_APP_KEY", "app"),
    ];
    let first = out(&datum(
        d,
        &["sync", "vault", "connect", "dropbox"],
        "c1\n",
        &env,
    ));
    assert!(first.contains("client_id=app&") && first.contains("token_access_type=offline"));
    assert!(
        first.contains("Vault connected: Dropbox") && !first.contains("dbid:"),
        "{first}"
    );
    let exchanged = seen.lock().unwrap()[0].clone();
    assert!(
        exchanged.contains("code=c1&code_verifier=") && exchanged.contains("client_id=app"),
        "{exchanged}"
    );
    // A second connect keeps the new grant and ends the old one.
    let second = out(&datum(
        d,
        &["sync", "vault", "connect", "dropbox"],
        "c2\n",
        &env,
    ));
    assert!(
        second.contains("the grant it replaces is ended"),
        "{second}"
    );
    let calls = seen.lock().unwrap().clone();
    let revoked = calls
        .iter()
        .position(|c| c.starts_with("/2/auth/token/revoke"));
    let refreshed_old = calls.iter().position(|c| c.contains("refresh_token=r-c1"));
    assert!(refreshed_old.unwrap() < revoked.unwrap(), "{calls:#?}");
    let kept = out(&datum(d, &["sync", "vault", "forget"], "", &[]));
    assert!(kept.contains("r-c2"), "{kept}");
}

/// A names key carried by hand is the folder's, so `keep` refuses one that
/// does not read, saying what is wrong, and keeps the one it reads lowercase:
/// never a key of its own in its place (vremya, #2391).
#[test]
fn keep_refuses_a_names_key_that_does_not_read_and_keeps_one_that_does_lowercase() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let path = d.join("vault");
    let grant = |key: &str| {
        serde_json::json!({"store": "local", "path": path, "names_key": key}).to_string()
    };
    let key = "0123456789abcdef".repeat(4);
    let refused = |key: &str, why: &str| {
        let o = datum(d, &["sync", "vault", "keep"], &grant(key), &[]);
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(!o.status.success() && err.contains(why), "{key}: {err}");
    };
    refused(
        &format!("{}g{}", &key[..20], &key[21..]),
        "«g» at character 21",
    );
    refused(&key[..62], "62 hex characters");
    let none = out(&datum(d, &["sync", "vault", "grant"], "", &[]));
    assert_eq!(none.trim(), "null", "nothing kept");
    out(&datum(
        d,
        &["sync", "vault", "keep"],
        &grant(&key.to_uppercase()),
        &[],
    ));
    let kept: serde_json::Value =
        serde_json::from_str(&out(&datum(d, &["sync", "vault", "grant"], "", &[]))).unwrap();
    assert_eq!(kept["names_key"], key.as_str());
}

/// An S3 grant another copy printed is kept as it is, so two copies can
/// share a bucket's folder until the chain carries grants (vremya, #2391).
#[test]
fn keep_takes_an_s3_grant_as_another_copy_prints_it() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let grant = serde_json::json!({
        "store": "s3", "endpoint": "https://s3.eu-central-1.amazonaws.com", "region": "eu-central-1",
        "bucket": "b", "prefix": "", "access_key_id": "AKIA1", "secret_access_key": "SECRET",
        "names_key": "cd".repeat(32),
    });
    out(&datum(
        d,
        &["sync", "vault", "keep"],
        &grant.to_string(),
        &[],
    ));
    let kept: serde_json::Value =
        serde_json::from_str(&out(&datum(d, &["sync", "vault", "grant"], "", &[]))).unwrap();
    assert_eq!(kept["bucket"], "b");
    assert_eq!(kept["names_key"], "cd".repeat(32));
    let mut short = grant.clone();
    short.as_object_mut().unwrap().remove("secret_access_key");
    let o = datum(d, &["sync", "vault", "keep"], &short.to_string(), &[]);
    assert!(!o.status.success());
}

/// datum.day's connect keeps an S3 grant as typed in the one form `connect
/// s3` keeps, so both pin the same store; and says what it waits on
/// (da_v9x8za8k).
#[test]
fn keep_puts_an_s3_grant_in_connects_form() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let grant = serde_json::json!({
        "store": "s3", "endpoint": "https://s3.example.test/", "region": "auto",
        "bucket": "b", "prefix": "/v/", "access_key_id": "K", "secret_access_key": "SECRET",
    });
    let said: serde_json::Value = serde_json::from_str(&out(&datum(
        d,
        &["sync", "vault", "keep"],
        &grant.to_string(),
        &[],
    )))
    .unwrap();
    assert!(
        said["joined"]
            .as_str()
            .unwrap()
            .contains("waits for a sync chain"),
        "{said}"
    );
    assert!(!said.to_string().contains("SECRET"));
    let kept: serde_json::Value =
        serde_json::from_str(&out(&datum(d, &["sync", "vault", "grant"], "", &[]))).unwrap();
    assert_eq!(
        (kept["endpoint"].as_str(), kept["prefix"].as_str()),
        (Some("https://s3.example.test"), Some("v/"))
    );
    let mut plain = grant.clone();
    plain["endpoint"] = "http://s3.example.test".into();
    assert!(
        !datum(d, &["sync", "vault", "keep"], &plain.to_string(), &[])
            .status
            .success()
    );
}

/// datum.day's exchange failing on the page's side, an ended grant, is said
/// by `sync vault --json` as `sync status` says a native one (da_qq995hf3).
#[test]
fn a_page_side_failure_is_said_until_an_exchange_is_done() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let grant = r#"{"store":"dropbox","client_id":"k","refresh_token":"R","account_id":"dbid:a","scope":"s"}"#;
    out(&datum(d, &["sync", "vault", "keep"], grant, &[]));
    let json = |d| {
        serde_json::from_str::<serde_json::Value>(&out(&datum(
            d,
            &["sync", "vault", "--json"],
            "",
            &[],
        )))
        .unwrap()
    };
    assert!(json(d)["error"].is_null(), "{}", json(d));
    out(&datum(
        d,
        &["sync", "vault", "failed"],
        "Dropbox refused the grant\n",
        &[],
    ));
    assert_eq!(json(d)["error"], "Dropbox refused the grant");
    let status = out(&datum(d, &["sync", "status", "--json"], "", &[]));
    assert!(status.contains("Dropbox refused the grant"), "{status}");
}
