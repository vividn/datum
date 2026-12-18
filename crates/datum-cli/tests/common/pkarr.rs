//! A pkarr relay on a loopback port for a native `datum` (da-j4e60), as
//! `web/tests/support/pkarr.mjs` serves one: a PUT kept under the name its
//! path ends in, a GET answering it or 404. It verifies nothing: a test opens
//! what it holds with the account's keys.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct Relay {
    /// What `DATUM_SYNC_PKARR` names.
    pub url: String,
    held: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    /// Each request, `GET <name>` or `PUT <name>`, in order.
    pub asked: Arc<Mutex<Vec<String>>>,
    /// Names whose GET answers 503, as a relay down for them.
    failing: Arc<Mutex<Vec<String>>>,
}

impl Relay {
    pub fn start() -> Relay {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let relay = Relay {
            url: format!("http://{}/pkarr", l.local_addr().unwrap()),
            ..Default::default()
        };
        let r = relay.clone();
        std::thread::spawn(move || l.incoming().flatten().for_each(|s| r.answer(s)));
        relay
    }

    fn answer(&self, s: TcpStream) {
        let mut read = BufReader::new(&s);
        let mut line = String::new();
        read.read_line(&mut line).unwrap();
        let mut words = line.split_whitespace();
        let (method, path) = (
            words.next().unwrap_or_default(),
            words.next().unwrap_or_default(),
        );
        let mut len = 0;
        loop {
            let mut h = String::new();
            read.read_line(&mut h).unwrap();
            if h.trim().is_empty() {
                break;
            }
            if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                len = v.trim().parse().unwrap();
            }
        }
        let mut body = vec![0; len];
        read.read_exact(&mut body).unwrap();
        let name = path.rsplit('/').next().unwrap_or_default().to_string();
        self.asked.lock().unwrap().push(format!("{method} {name}"));
        let (status, out) = match method {
            "PUT" => {
                self.put(&name, body);
                ("200 OK", Vec::new())
            }
            _ if self.failing.lock().unwrap().contains(&name) => {
                ("503 Service Unavailable", Vec::new())
            }
            _ => match self.held(&name) {
                Some(b) => ("200 OK", b),
                None => ("404 Not Found", Vec::new()),
            },
        };
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            out.len()
        );
        let _ = (&s).write_all(&[head.as_bytes(), &out].concat());
    }

    pub fn put(&self, name: &str, body: Vec<u8>) {
        self.held.lock().unwrap().insert(name.into(), body);
    }

    /// Whether a GET of `name` fails (503) from now on.
    pub fn fail(&self, name: &str, failing: bool) {
        let mut f = self.failing.lock().unwrap();
        f.retain(|n| n != name);
        if failing {
            f.push(name.into());
        }
    }

    pub fn held(&self, name: &str) -> Option<Vec<u8>> {
        self.held.lock().unwrap().get(name).cloned()
    }

    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

/// The seq (signed time, µs) of a relay's body: after its 64-byte signature.
pub fn seq(body: &[u8]) -> u64 {
    u64::from_be_bytes(body[64..72].try_into().unwrap())
}
