use super::*;
use serde_json::{json, Value};

/// Whether this version reads a frame the previous one wrote, and writes
/// it back with every field that one reads.
type Reads = fn(&Value) -> Result<(), String>;

fn reads<T: Serialize + DeserializeOwned>(old: &Value) -> Result<(), String> {
    let t: T = serde_json::from_value(old.clone()).map_err(|e| format!("unread: {e}"))?;
    let new = serde_json::to_value(t).map_err(|e| e.to_string())?;
    match lacks(&new, old, "", true) {
        None => Ok(()),
        Some(at) => Err(format!(
            "written back without {at} as the previous version has it"
        )),
    }
}

/// Where `new` lacks something of `old`: a key or an element, or with
/// `values` a value it holds.
fn lacks(new: &Value, old: &Value, at: &str, values: bool) -> Option<String> {
    match (new, old) {
        (Value::Object(n), Value::Object(o)) => o.iter().find_map(|(k, v)| {
            let at = format!("{at}/{k}");
            n.get(k)
                .map_or(Some(at.clone()), |n| lacks(n, v, &at, values))
        }),
        (Value::Array(n), Value::Array(o)) if !values || n.len() == o.len() => {
            o.iter().enumerate().find_map(|(i, o)| {
                let at = format!("{at}/{i}");
                n.get(i)
                    .map_or(Some(at.clone()), |n| lacks(n, o, &at, values))
            })
        }
        _ => (values && new != old).then(|| format!("{at} = {old}")),
    }
}

fn kind<T: Serialize + DeserializeOwned>(name: &'static str, t: T) -> (&'static str, Value, Reads) {
    (name, serde_json::to_value(t).unwrap(), reads::<T>)
}

/// One frame of each kind, as this version writes it, every field set.
fn kinds() -> Vec<(&'static str, Value, Reads)> {
    let addr = EndpointAddr::new(SecretKey::from_bytes(&[1; 32]).public())
        .with_relay_url("https://relay.example/".parse().unwrap())
        .with_ip_addr("192.0.2.1:4433".parse().unwrap());
    let version = Version {
        datum: "3.0.0-beta (440b271)".into(),
        schema: 57,
        floor: Some(56),
    };
    let line = r#"{"op":"set","endpoint":"e","seq":1}"#.to_string();
    let vector: Vector = [("e".to_string(), 1)].into();
    let digest: Digest = [("h".to_string(), "ab12".to_string())].into();
    vec![
        kind(
            "hello",
            Hello {
                label: "laptop".into(),
                addr: addr.clone(),
                invite: Some("secret".into()),
                chain: Some("chain".into()),
                holds: 3,
                proves: true,
                typed: true,
                busy: true,
                known: vec![addr.clone()],
                presence: Vec::new(),
                round: ROUND,
                waits: true,
                ends: true,
                sums: true,
                asks: true,
                keeps: true,
                obeys: true,
                wipe: vec![line.clone()],
                crosses: true,
                boot: "5e1f".into(),
                sizes: true,
                leads: true,
                splits: true,
                version: version.clone(),
            },
        ),
        kind(
            "welcome",
            Reply::Welcome {
                label: "phone".into(),
                addr: addr.clone(),
                known: vec![addr.clone()],
                presence: Vec::new(),
                round: ROUND,
                waits: true,
                ends: true,
                sums: true,
                asks: true,
                keeps: true,
                crosses: true,
                boot: "70c2".into(),
                sizes: true,
                leads: true,
                splits: true,
                version,
            },
        ),
        kind("refused", Reply::Refused("unknown invite".into())),
        kind(
            "refusal",
            Reply::Refusal {
                why: "invite already used".into(),
                kind: Why::InviteUsed,
            },
        ),
        kind("prove", Reply::Prove),
        kind("wipe", Reply::Wipe(vec![line.clone()])),
        kind(
            "why",
            [
                Why::UnknownInvite,
                Why::InviteUsed,
                Why::InviteExpired,
                Why::Paused,
                Why::NotMember,
                Why::Busy,
                Why::Wiped,
                Why::Upgrade,
                Why::Other,
            ],
        ),
        kind("records", vec![line]),
        kind("vector", vector.clone()),
        kind(
            "ask",
            Ask {
                vector,
                provisional: [("e".to_string(), vec![[2, 3]])].into(),
                round: FIRST_ROUND,
                part: Some(Part {
                    base: [("e".to_string(), 1)].into(),
                    skip: 256,
                }),
            },
        ),
        kind("hash", "ab12".to_string()),
        kind("digest", Some(digest)),
        kind("hids", vec!["h".to_string()]),
        kind(
            "ticket",
            Ticket {
                addrs: vec![addr],
                secret: "secret".into(),
                about: About {
                    from: Some("laptop".into()),
                    chain: Some("chain".into()),
                    expires: Some(1_700_000_000),
                    db: Some("home".into()),
                    role: Some("reader".into()),
                    fields: Some(vec!["coffee".into()]),
                    agent: None,
                    reads: None,
                    vault: None,
                },
            },
        ),
    ]
}

const FRAMES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/frames.json");

fn recorded(now: &[(&'static str, Value, Reads)]) -> BTreeMap<String, Value> {
    now.iter()
        .map(|(k, v, _)| (k.to_string(), v.clone()))
        .collect()
}

/// What the recorded frames `old` say of this version's `now`: a kind it
/// no longer reads or writes back, or else a kind or a key path it writes
/// that `old` lacks, which a later release could drop unseen (da-igio7).
fn drift(old: &BTreeMap<String, Value>, now: &[(&str, Value, Reads)]) -> Result<(), String> {
    let broken: Vec<String> = old
        .iter()
        .filter_map(|(name, frame)| match now.iter().find(|k| k.0 == name) {
            None => Some(format!("{name}: no longer written")),
            Some((_, _, reads)) => reads(frame).err().map(|e| format!("{name}: {e}")),
        })
        .collect();
    if !broken.is_empty() {
        return Err(format!(
            "a frame is no longer additive, so a copy one version apart cannot sync with \
             this one; make it additive, or bump ALPN on purpose and record the frames \
             again (the crate doc, «Versions»):\n{}",
            broken.join("\n")
        ));
    }
    let gained: Vec<String> = now
        .iter()
        .filter_map(|(name, frame, _)| match old.get(*name) {
            None => Some(format!("{name}: a new kind")),
            Some(was) => lacks(was, frame, "", false).map(|at| format!("{name}: {at}")),
        })
        .collect();
    if !gained.is_empty() {
        return Err(format!(
            "a frame gained a field: record the frames again \
             (DATUM_SYNC_RECORD_FRAMES=1; the diff only adds):\n{}",
            gained.join("\n")
        ));
    }
    Ok(())
}

/// A copy one version apart reads every frame this one writes, and this
/// one every frame it writes (da-2bnr6): the previous version's frames,
/// kept in `tests/frames.json`, read here, and come back with every field
/// they had. A kind there that this version no longer writes fails too,
/// and so does a kind or a field it writes that the file lacks.
#[test]
fn frames_of_the_previous_version_read_both_ways() {
    let now = kinds();
    if std::env::var_os("DATUM_SYNC_RECORD_FRAMES").is_some() {
        let text = serde_json::to_string_pretty(&recorded(&now)).unwrap();
        std::fs::write(FRAMES, text + "\n").unwrap();
        return;
    }
    let old = serde_json::from_str(&std::fs::read_to_string(FRAMES).unwrap()).unwrap();
    if let Err(e) = drift(&old, &now) {
        panic!("{e}");
    }
}

/// A field this version writes and the recorded frames lack fails until
/// they are recorded again, and recording them only adds (da-igio7).
#[test]
fn a_field_the_frames_lack_fails_until_recorded() {
    #[derive(Serialize, Deserialize)]
    struct Gained {
        #[serde(flatten)]
        hello: Hello,
        #[serde(default)]
        gained: bool,
    }
    let old = serde_json::from_str(&std::fs::read_to_string(FRAMES).unwrap()).unwrap();
    let mut now = kinds();
    let at = now.iter().position(|k| k.0 == "hello").unwrap();
    let hello = serde_json::from_value(now[at].1.clone()).unwrap();
    now[at] = kind(
        "hello",
        Gained {
            hello,
            gained: true,
        },
    );
    let e = drift(&old, &now).unwrap_err();
    assert!(
        e.contains("a frame gained a field") && e.contains("hello: /gained"),
        "{e}"
    );
    let again = recorded(&now);
    for (name, was) in &old {
        assert_eq!(lacks(&again[name], was, "", true), None, "{name}");
    }
    drift(&again, &now).unwrap();
}

/// A link a paste wrapped, a line break or a space anywhere in it, reads
/// as the link (da-uss21).
#[test]
fn a_wrapped_link_reads_as_the_link() {
    let about = About {
        from: Some("laptop".into()),
        ..Default::default()
    };
    let link = Ticket {
        addrs: vec![],
        secret: "s".into(),
        about,
    }
    .link()
    .unwrap();
    for at in [8, JOIN.len() + 5, link.len() - 3] {
        let wrapped = format!(" {}\n {}\t", &link[..at], &link[at..]);
        let t = Ticket::decode(&wrapped).unwrap();
        assert_eq!(t.about.from.as_deref(), Some("laptop"), "{wrapped:?}");
    }
}

/// A ticket says its database and whom it admits, and a ticket made
/// before it said them decodes with neither (da-wm9wb).
#[test]
fn a_ticket_says_its_database_and_role_and_an_old_one_neither() {
    let old = BASE32_NOPAD
        .encode(br#"{"addrs":[],"secret":"s","from":"laptop","chain":"c","expires":1}"#);
    let t = Ticket::decode(&format!("{JOIN}{old}")).unwrap();
    assert_eq!(t.about.from.as_deref(), Some("laptop"));
    assert_eq!(
        (t.about.db, t.about.role, t.about.fields),
        (None, None, None)
    );
    let about = About {
        db: Some("home".into()),
        role: Some("reader".into()),
        fields: Some(vec!["coffee".into(), "tea".into()]),
        ..Default::default()
    };
    let link = Ticket {
        addrs: vec![],
        secret: "s".into(),
        about,
    }
    .link()
    .unwrap();
    let t = Ticket::decode(&link).unwrap();
    assert_eq!(t.about.db.as_deref(), Some("home"));
    assert_eq!(t.about.role.as_deref(), Some("reader"));
    assert_eq!(t.about.fields, Some(vec!["coffee".into(), "tea".into()]));
    // Absent, none is written: a member's ticket of before reads the same.
    let bare = Ticket {
        addrs: vec![],
        secret: "s".into(),
        about: About::default(),
    };
    assert_eq!(
        serde_json::to_string(&bare).unwrap(),
        r#"{"addrs":[],"secret":"s"}"#
    );
}

/// Two copies that speak different ALPNs are told so in a sentence, on
/// the side that dials and the side that answers (da-2bnr6).
#[cfg(not(target_family = "wasm"))]
#[tokio::test]
async fn another_protocol_is_said_in_words() {
    let net = Net::Local("127.0.0.1:0".parse().unwrap());
    let this = bind([1; 32], &net).await.unwrap();
    let other = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Disabled)
        .clear_ip_transports()
        .bind_addr("127.0.0.1:0".parse::<std::net::SocketAddr>().unwrap())
        .unwrap()
        .secret_key(SecretKey::from_bytes(&[2; 32]))
        .alpns(vec![b"datum/sync/3".to_vec()])
        .bind()
        .await
        .unwrap();
    let answering = async { accepted(other.accept().await.unwrap()).await };
    let (dialed, answered) =
        tokio::join!(connect(&this, other.addr(), ALPN, dial_limit()), answering);
    let e = dialed.err().unwrap();
    assert_eq!(failure(&e), Some(Failure::Protocol));
    let id = other.id().to_string();
    assert_eq!(format!("{e:#}"), format!("{}: {OTHER}", short(&id)));
    let e = answered.err().unwrap();
    assert_eq!(
        format!("{e:#}"),
        format!("a copy dialed this one, and {OTHER}")
    );
}

/// A relay's endpoint given an address binds that one alone, and with none
/// every address, which real sync's direct paths need (da_i4fug3am).
#[cfg(not(target_family = "wasm"))]
#[tokio::test]
async fn a_relays_endpoint_binds_the_address_it_is_given() {
    let relay = || "http://127.0.0.1:9".to_string();
    let at = Net::RelayAt(relay(), "127.0.0.1:0".parse().unwrap());
    let ep = bind_dialer([5; 32], &at).await.unwrap();
    let socks = ep.bound_sockets();
    assert!(!socks.is_empty());
    assert!(socks.iter().all(|s| s.ip().is_loopback()), "{socks:?}");

    // It serves nothing, for the moment it is open to the network.
    let ep = bind_dialer([6; 32], &Net::Relay(relay())).await.unwrap();
    let socks = ep.bound_sockets();
    assert!(socks.iter().any(|s| s.ip().is_unspecified()), "{socks:?}");
}

/// A login answers every message, refusing what its check refuses, and
/// waits on until one is taken (da-mzqs4); its link reads back.
#[cfg(not(target_family = "wasm"))]
#[tokio::test]
async fn a_login_refuses_until_one_message_is_taken() {
    let net = Net::Local("127.0.0.1:0".parse().unwrap());
    let cli = bind_login([3; 32], &net).await.unwrap();
    let page = bind_dialer([4; 32], &net).await.unwrap();
    let to = Login {
        addr: cli.addr(),
        nonce: "n1".into(),
    };
    let to = Login::decode(&to.link().unwrap()).unwrap();
    assert_eq!(to.nonce, "n1");
    let waiting = login_wait(&cli, |m| match m {
        b"right" => Ok(m.to_vec()),
        _ => bail!("not for this login"),
    });
    let sending = async {
        let e = login_send(&page, &to, b"wrong").await.unwrap_err();
        assert_eq!(
            format!("{e:#}"),
            "the CLI refused the sign-in: not for this login"
        );
        login_send(&page, &to, b"right").await
    };
    let (taken, sent) = tokio::join!(waiting, sending);
    sent.unwrap();
    assert_eq!(taken.unwrap(), b"right");
}

/// A copy one version apart keeps reading a refusal (da-b6xh6): the
/// frames below are what a copy before it sends and reads.
#[test]
fn a_refusal_reads_across_one_version() {
    let addr = EndpointAddr::new(SecretKey::from_bytes(&[1; 32]).public());
    // An older dialer says nothing of `typed`, and is refused in words.
    let old: Hello = serde_json::from_value(json!({
        "label": "old", "addr": addr, "invite": "s", "chain": "", "holds": 0
    }))
    .unwrap();
    let reply = Reply::refusal(&old, Why::InviteUsed, "invite already used".into());
    assert_eq!(
        serde_json::to_value(&reply).unwrap(),
        json!({"Refused": "invite already used"})
    );
    // A dialer that says so is refused with the kind.
    let typed = Hello { typed: true, ..old };
    let reply = Reply::refusal(&typed, Why::InviteUsed, "invite already used".into());
    assert_eq!(
        serde_json::to_value(&reply).unwrap(),
        json!({"Refusal": {"why": "invite already used", "kind": "invite-used"}})
    );
    // One that says nothing of `proves`, a copy before da-2u95o, is
    // never asked for its records and reads no kind it does not know.
    assert!(!typed.proves);
    let said = |hello: &Hello| {
        serde_json::to_value(Reply::refusal(hello, Why::NotMember, "no".into())).unwrap()
    };
    assert_eq!(said(&typed)["Refusal"]["kind"], "other");
    let proves = Hello {
        proves: true,
        ..typed
    };
    assert_eq!(said(&proves)["Refusal"]["kind"], "not-member");
    // Nor one that says nothing of `busy`, a copy before da-h31wt.
    let said = |hello: &Hello| {
        serde_json::to_value(Reply::refusal(hello, Why::Busy, "busy".into())).unwrap()
    };
    assert_eq!(said(&proves)["Refusal"]["kind"], "other");
    let busy = Hello {
        busy: true,
        ..proves
    };
    assert_eq!(said(&busy)["Refusal"]["kind"], "busy");
    // Nor one that says nothing of a floor, a copy before da-ryhmi.
    let said = |hello: &Hello| {
        serde_json::to_value(Reply::refusal(hello, Why::Upgrade, "update".into())).unwrap()
    };
    assert_eq!(said(&busy)["Refusal"]["kind"], "other");
    let floors = Hello {
        version: Version {
            floor: Some(0),
            ..Version::default()
        },
        ..busy
    };
    assert_eq!(said(&floors)["Refusal"]["kind"], "upgrade");
    // An older acceptor's refusal reads, and «unknown invite» still
    // sends a redeemer on to the next address.
    for (words, kind) in [
        ("unknown invite", Why::UnknownInvite),
        ("Error: unknown invite", Why::UnknownInvite),
        ("invite already used", Why::Other),
    ] {
        let Reply::Refused(why) = serde_json::from_value(json!({ "Refused": words })).unwrap()
        else {
            panic!("{words}: not a refusal");
        };
        let e = refused(why, None);
        assert_eq!(failure(&e), Some(Failure::Refused(kind)), "{words}");
        assert_eq!(e.to_string(), format!("refused: {words}"));
    }
}

/// A copy before da-3zqyv says nothing of what it runs, and its Hello
/// and Welcome still read; a newer copy says both beside the old fields.
#[test]
fn a_handshake_without_a_version_reads() {
    let addr = EndpointAddr::new(SecretKey::from_bytes(&[1; 32]).public());
    let old: Hello = serde_json::from_value(json!({
        "label": "old", "addr": addr, "invite": null, "chain": null, "holds": 0, "typed": true
    }))
    .unwrap();
    assert_eq!(old.version, Version::default());
    let welcome = json!({"Welcome": {"label": "old", "addr": addr}});
    let Reply::Welcome { version, .. } = serde_json::from_value(welcome).unwrap() else {
        panic!("not a welcome");
    };
    assert_eq!(version, Version::default());
    let new = Hello {
        version: Version {
            datum: "3.0.900-beta (abc1234)".into(),
            schema: 57,
            floor: None,
        },
        ..old
    };
    let said = serde_json::to_value(&new).unwrap();
    assert_eq!(said["datum"], "3.0.900-beta (abc1234)");
    assert_eq!(said["schema"], 57);
    assert_eq!(said["label"], "old");
}

/// A copy below the other's sync floor is told to update, from either
/// side, and one at the floor or past it is not (da-ryhmi).
#[test]
fn a_copy_below_a_floor_is_told_to_update() {
    let v = |schema, floor| Version {
        datum: String::new(),
        schema,
        floor,
    };
    let upgrade =
        format!("update datum to sync with new: it needs schema 80, this copy runs 79. {NO_RISK}");
    let behind = format!(
        "old runs schema 79, below this copy's sync floor 80: it must update datum to sync. {NO_RISK}"
    );
    let (old, new) = ((&v(79, Some(70)), "old"), (&v(80, Some(80)), "new"));
    assert_eq!(
        below_floor(old, new),
        Some((upgrade.clone(), behind.clone()))
    );
    assert_eq!(
        below_floor(new, old),
        Some((behind.clone(), upgrade.clone()))
    );
    // The copy that must update is told the datum the other runs (da-esct2).
    let named = Version {
        datum: "3.5.2712 (abc1234)".into(),
        ..v(80, Some(80))
    };
    let told = format!(
        "update datum to sync with new: it needs schema 80, this copy runs 79 (new runs \
         datum 3.5.2712). {NO_RISK}"
    );
    assert_eq!(
        below_floor(old, (&named, "new")).map(|w| w.0),
        Some(told.clone())
    );
    assert_eq!(below_floor((&named, "new"), old).map(|w| w.1), Some(told));
    for at in [v(80, Some(70)), v(81, None)] {
        assert_eq!(below_floor((&at, "at"), new), None);
        assert_eq!(below_floor(new, (&at, "at")), None);
    }
    // The refusal reads in its words alone: they name the other copy.
    let e = refused(upgrade.clone(), Some(Why::Upgrade));
    assert_eq!(e.to_string(), upgrade);
    // A copy before da-95avu says nothing of the risk, and it is added.
    let e = refused("old runs schema 79".into(), Some(Why::Upgrade));
    assert_eq!(e.to_string(), format!("old runs schema 79. {NO_RISK}"));
}

/// A verify between copies that hold different ops is no verdict, and
/// names each one ahead (da-t3ey2); over the same ops it is one.
#[test]
fn a_verify_is_a_mismatch_only_over_the_same_ops() {
    let v = |seqs: &[(&str, i64)]| -> Vector {
        seqs.iter().map(|(e, s)| (e.to_string(), *s)).collect()
    };
    let (mine, theirs) = (v(&[("a", 3), ("b", 1)]), v(&[("b", 2), ("c", 0)]));
    assert_eq!(
        verdict("B", false, &mine, &theirs, None),
        (
            None,
            "not verified: this copy is 3 changes ahead of B, \
             B is 1 change ahead of this copy"
                .into()
        )
    );
    assert_eq!(
        verdict("B", false, &mine, &mine, None),
        (Some(false), "verify MISMATCH".into())
    );
    assert_eq!(
        verdict("B", true, &mine, &theirs, None),
        (Some(true), "verify ok".into())
    );
    // A copy that changed under the verify: hashes that differ are no
    // verdict either (da-o2arv), and ones that agree still are.
    assert_eq!(
        verdict("B", false, &mine, &mine, Some("B")),
        (None, "not verified: B changed as it verified".into())
    );
    assert_eq!(
        verdict("B", true, &mine, &mine, Some("this copy")),
        (Some(true), "verify ok".into())
    );
}

/// A dial gave way to a session between the two copies whether it
/// closed itself or the peer refused it, by the words the peer sends;
/// a refusal as busy applying is no such dial (da-mghh3).
#[test]
fn a_dial_gave_way_closed_or_refused_and_not_when_busy_applying() {
    assert!(gave_way(&closed_carried("phone")));
    let sent = |why: &str| format!("{:#}", anyhow!(why.to_string()));
    assert!(gave_way(&refused(sent(CARRIED_WHY), Some(Why::Busy))));
    assert!(!gave_way(&refused(sent(BUSY_WHY), Some(Why::Busy))));
    let busy = Failure::Refused(Why::Busy);
    let by_this = anyhow!(BUSY_WHY).context(Failed(busy, "refused x".into()));
    assert!(refused_applying(&by_this));
    assert!(!refused_applying(&Failed(busy, "x: closed".into()).into()));
    assert!(!gave_way(&refused(sent(CARRIED_WHY), Some(Why::Other))));
}

/// A session waits 60 s on a silent peer, and only a test says less:
/// the environment natively, [`IDLE_S`] in datum.day (da-eqjri).
#[test]
fn idle_is_a_minute_unless_a_test_says() {
    assert_eq!(env::<u64>("DATUM_SYNC_TIMEOUT_S"), None, "set for this run");
    assert_eq!(idle(), Duration::from_secs(60));
    assert_eq!(idle_of(0), Duration::from_secs(60));
    assert_eq!(idle_of(4), Duration::from_secs(4));
}

/// A dial waits as long as a session unless a test says less, and
/// saying it leaves the session's limit alone (da-c6v27).
#[test]
fn a_dial_waits_as_long_as_a_session_unless_a_test_says() {
    assert_eq!(
        env::<u64>("DATUM_SYNC_DIAL_TIMEOUT_S"),
        None,
        "set for this run"
    );
    assert_eq!(dial_limit(), idle());
    assert_eq!(dial_limit_of(None), idle());
    assert_eq!(dial_limit_of(Some(0)), idle());
    assert_eq!(dial_limit_of(Some(3)), Duration::from_secs(3));
    assert_eq!(idle(), Duration::from_secs(60));
}

/// A dial a person waits on is short, a test's limit still says.
#[test]
fn an_asked_dial_is_short_unless_a_test_says() {
    assert_eq!(asked_limit_of(None), ASKED);
    assert_eq!(asked_limit_of(Some(0)), ASKED);
    assert_eq!(asked_limit_of(Some(1)), Duration::from_secs(1));
    assert_eq!(asked_limit_of(Some(9)), Duration::from_secs(9));
    assert!(ASKED < idle());
}

/// datum.day's endpoint names n0's relays with no trailing dot, which
/// WebKit refuses a certificate for, and dials a peer's dotted relay by
/// the same spelling (da-fbx2s).
#[test]
fn the_browser_names_n0_relays_without_the_dot() {
    let dotted = iroh::defaults::prod::default_relay_map().urls::<Vec<RelayUrl>>();
    assert!(dotted.iter().all(|u| u.host_str().unwrap().ends_with('.')));
    let relays = n0_relays();
    let hosts: Vec<_> = relays.iter().map(|u| u.host_str().unwrap()).collect();
    assert_eq!(hosts.len(), dotted.len(), "{hosts:?}");
    assert!(hosts.iter().all(|h| !h.ends_with('.')), "{hosts:?}");
    assert!(hosts.contains(&"euc1-1.relay.n0.iroh.link"), "{hosts:?}");

    let euc: RelayUrl = "https://euc1-1.relay.n0.iroh.link./".parse().unwrap();
    let addr = EndpointAddr::new(SecretKey::from_bytes(&[1; 32]).public())
        .with_relay_url(euc)
        .with_ip_addr("192.0.2.1:4433".parse().unwrap());
    let addr = undotted_addr(addr);
    let relays: Vec<_> = addr.relay_urls().map(|u| u.to_string()).collect();
    assert_eq!(relays, ["https://euc1-1.relay.n0.iroh.link/"]);
    assert_eq!(addr.ip_addrs().count(), 1);
    let plain: RelayUrl = "https://relay.example:3340/".parse().unwrap();
    assert_eq!(undotted(&plain), plain);
    let pathy: RelayUrl = "https://relay.example.:3340/relay.example./x"
        .parse()
        .unwrap();
    let want = "https://relay.example:3340/relay.example./x";
    assert_eq!(undotted(&pathy).to_string(), want);
}

/// A member known by its id alone is found where a native copy published
/// itself, its relay dotted: the browser dials it undotted (da_darmwrph).
#[tokio::test]
async fn a_relay_found_by_discovery_is_undotted() {
    use iroh::address_lookup::AddressLookup as _;
    use n0_future::StreamExt as _;
    let id = SecretKey::from_bytes(&[1; 32]).public();
    let dotted = "https://euc1-1.relay.n0.iroh.link./".parse().unwrap();
    let published = iroh::address_lookup::MemoryLookup::new();
    published.add_endpoint_info(EndpointAddr::new(id).with_relay_url(dotted));
    let mut found = undotted::Undotted(published).resolve(id).unwrap();
    let addr = found.next().await.unwrap().unwrap().into_endpoint_addr();
    let relays: Vec<_> = addr.relay_urls().map(|u| u.to_string()).collect();
    assert_eq!(
        (addr.id, relays),
        (id, vec!["https://euc1-1.relay.n0.iroh.link/".into()])
    );
}

/// The parenthesis names every kind it counts, entries too, and is left
/// out where all of it is entries (da_bde7c0bb).
#[test]
fn sent_names_every_kind() {
    assert_eq!(of_them(3, 1, 1), " (1 entry, 1 spec, 1 chain record)");
    assert_eq!(of_them(5, 0, 1), " (4 entries, 1 chain record)");
    assert_eq!(of_them(2, 2, 0), " (2 specs)");
    assert_eq!(of_them(4, 0, 0), "");
}

/// A session's line says what it refused and what waits (da_immyclv1): on a
/// page, stderr reaches no one, and a round that kept nothing read «got 0».
#[test]
fn a_report_says_what_it_refused_and_what_waits() {
    let mut rep = Report::new("laptop".into(), "e51e".into(), false, false, vec![]);
    rep.verify = "verify ok".into();
    assert_eq!(
        rep.to_string(),
        "laptop: sent 0, got 0, conflicts 0, verify ok"
    );
    (rep.refused, rep.refused_why) = (257, Some("ab/3: not a member".into()));
    (rep.held, rep.held_why) = (
        9,
        Some("cd/7: a gap, this copy holds its endpoint's ops to 5".into()),
    );
    assert_eq!(
        rep.to_string(),
        "laptop: sent 0, got 0, conflicts 0, refused 257 (first: ab/3: not a member), \
         9 waiting (first: cd/7: a gap, this copy holds its endpoint's ops to 5), verify ok"
    );
}

/// A word's keys come sorted, `at` first (da_hovcm9gb): read by its key.
#[test]
fn a_presence_line_is_told_from_an_address() {
    assert!(is_presence(
        r#"{"at":"2026-12-18T00:00:00Z","presence":"ab","sig":"cd"}"#
    ));
    assert!(!is_presence(r#"{"id":"ab","addrs":[]}"#));
}

/// Chunks grow past [`LANDS`] while the time is mostly the process's own,
/// and stop where it is the ops' (da_1s22oxyu): each run costs `fixed` ms
/// and `per_op` µs an op.
#[test]
fn chunks_grow_where_a_run_costs_seconds_whatever_it_brings() {
    let ends = |fixed: u64, per_op: u64| {
        let (mut size, mut last) = (CHUNK, None);
        for _ in 0..20 {
            let took = Duration::from_micros(fixed * 1000 + per_op * size as u64);
            size = grown(size, (took, true), &mut last, LANDS, MAX_CHUNK);
        }
        size
    };
    assert_eq!(ends(2500, 3000), 2048, "a run of 2.5 s, and 3 ms an op");
    assert_eq!(ends(0, 60_000), 2 * CHUNK, "60 ms an op: one try");
    assert_eq!(ends(0, 3000), 1024, "quick runs double to past LANDS");
    // One short of its size, a round's last, says nothing of a full one's.
    let mut last = Some(Duration::from_secs(4));
    assert_eq!(
        grown(
            64,
            (Duration::from_secs(3), false),
            &mut last,
            LANDS,
            MAX_CHUNK
        ),
        64
    );
}
