//! The command tree: what is hidden, what is gone, what bare `sync` says, and
//! `pause`.

use super::*;

#[test]
fn the_network_workers_commands_are_hidden_and_endpoint_key_is_the_secret() {
    let a = Copy::new();
    let key = a.ok(&["sync", "endpoint-key"]);
    assert_eq!(
        key.trim(),
        a.query("SELECT endpoint_secret FROM sync_local")
    );
    let help = format!("{}{}", a.ok(&["sync", "--help"]), a.ok(&["help", "sync"]));
    assert!(help.contains("rename") && help.contains("status"), "{help}");
    for hidden in [
        "endpoint-key",
        "datum sync holds",
        "record-session",
        "handshake",
        "new-invite",
        "sync pipe",
        "datum sync run",
    ] {
        assert!(!help.contains(hidden), "{hidden} in help");
    }
    let found = a.ok(&["__complete", "2", "--", "datum", "sync", ""]);
    assert!(
        found.contains("status") && found.contains("chain"),
        "{found}"
    );
    for hidden in [
        "endpoint-key",
        "holds",
        "record-session",
        "handshake",
        "new-invite",
        "pipe",
        "run",
    ] {
        assert!(!found.contains(hidden), "{hidden}: {found}");
    }
}

/// The tree regrouped (da-aam46), after device-to-device pairing, `init`
/// and `add-endpoint` went (da-6177s): every old spelling is gone from
/// help, from completion, and as a command; the groups complete, and the
/// hidden commands do not.
#[test]
fn the_old_spellings_are_gone_and_the_groups_complete() {
    let a = Copy::new();
    let help = format!("{}{}", a.ok(&["sync", "--help"]), a.ok(&["help", "sync"]));
    let complete = |words: &[&str]| {
        let at = (words.len() + 2).to_string();
        let argv = [
            &["__complete", &at, "--", "datum", "sync"][..],
            words,
            &[""],
        ]
        .concat();
        let found = a.ok(&argv);
        found
            .split_whitespace()
            .map(String::from)
            .collect::<Vec<_>>()
    };
    let top = complete(&[]);
    for gone in [
        "init",
        "add-endpoint",
        "add-client",
        "peers",
        "forget",
        "now",
        "invite",
        "connect",
        "members",
        "rename",
        "ack",
        "revoke",
        "add-admin",
        "remove-admin",
        "rekey",
        "vector",
        "ops",
        "apply",
        "verify",
    ] {
        assert!(!help.contains(&format!("sync {gone}")), "{gone} in help");
        let out = a.fails(&["sync", gone, "x"], "");
        assert!(out.contains("unknown sync subcommand"), "{gone}: {out}");
    }
    assert_eq!(
        top,
        [
            "status", "grid", "pause", "resume", "relay", "login", "logout", "pin", "unpin",
            "diff", "check", "refold", "restore", "chain", "vault", "admin", "daemon"
        ]
    );
    assert_eq!(
        complete(&["chain"]),
        [
            "invite", "join", "agent", "leave", "list", "rename", "expel", "purge", "role", "ack",
            "rekey", "reenter", "upgrade"
        ]
    );
    // `revoke` and `revert` were renamed `expel` and `unjoin`, and cut
    // (da-n0uj1.1): each is unknown, naming the verbs there are.
    // `chain copy` is `chain invite --like`, and cut too (da-pvax0).
    let copy = a.fails(&["sync", "chain", "copy", "--from", "x"], "");
    assert!(copy.contains("unknown sync chain subcommand"), "{copy}");
    // `grant` is `chain invite <DEVICE>` or `--like`, and cut too (da-p76eu).
    let grant = a.fails(&["sync", "grant", "x", "member"], "");
    assert!(grant.contains("unknown sync subcommand"), "{grant}");
    // `connect` is `join`, and cut too (da-ka4iw).
    let connect = a.fails(&["sync", "chain", "connect", "x"], "");
    assert!(
        connect.contains("unknown sync chain subcommand"),
        "{connect}"
    );
    // `unjoin` and `wipe` are `expel --unjoin` and `--wipe`, and cut too (da-zfss8).
    for gone in ["revoke", "revert", "unjoin", "wipe"] {
        let out = a.fails(&["sync", "chain", gone, "x"], "");
        assert!(
            out.contains("unknown sync chain subcommand") && out.contains("expel"),
            "{gone}: {out}"
        );
    }
    let purge = a.fails(&["sync", "chain", "purge", "x"], "");
    assert!(
        purge.contains("`sync chain expel <WHO> --unjoin`"),
        "{purge}"
    );
    assert_eq!(complete(&["admin"]), ["list", "add", "remove"]);
    // `sync --auto | --no-auto` turn it on and off; the words install and
    // uninstall still parse, and only `status` is offered (da-tsna7).
    assert_eq!(complete(&["daemon"]), ["status"]);
    // `datum sync help` is the page.
    assert_eq!(a.ok(&["sync", "help"]), a.ok(&["help", "sync"]));
}

/// Bare `sync` in no chain says how to join one, and is no failure.
#[test]
fn bare_sync_in_no_chain_says_how_to_start_one() {
    let out = Copy::new().ok(&["sync"]);
    assert!(
        out.contains("`datum sync chain invite` on this device")
            && out.contains("`datum sync chain join <TICKET>`"),
        "{out}"
    );
}

/// `datum sync relay` (da-yts41): this copy's relay, n0's until a URL is
/// set, kept in `_meta` where nothing syncs it, and named by `status --json`
/// for datum.day's endpoint to bind through.
#[test]
fn relay_is_this_copys_and_status_names_it() {
    let (a, b) = chained();
    let relay = |c: &Copy| {
        c.ok(&["sync", "status", "--json"])
            .contains(r#""relay":"https://r.example/""#)
    };
    assert_eq!(a.ok(&["sync", "relay"]).trim(), "relay n0 (default)");
    assert!(!relay(&a));
    assert_eq!(
        a.ok(&["sync", "relay", "https://r.example/"]).trim(),
        "relay https://r.example/"
    );
    assert_eq!(a.ok(&["sync", "relay"]).trim(), "relay https://r.example/");
    assert!(relay(&a));
    // Never synced: the other copy keeps n0's.
    b.send(&a);
    a.send(&b);
    assert!(!relay(&b));
    // Refused as typed exactly where the endpoint's parser (iroh's
    // `RelayUrl`, a `url::Url`) could not bind it, and only there (da-3id8q).
    for (bad, why) in [
        ("r.example", "an http or https URL"),
        ("notaurl", "an http or https URL"),
        ("ftp://x/", "an http or https URL"),
        ("", "an http or https URL"),
        (" ", "an http or https URL"),
        ("https://", "names its host"),
        ("https://:443/", "names its host"),
        ("https://r .example", "not a relay URL"),
        ("https://r.example:99999/", "not a relay URL"),
    ] {
        let said = a.fails(&["sync", "relay", bad], "");
        assert!(
            said.contains(why) && said.contains(&format!("'{bad}'")),
            "{bad}: {said}"
        );
    }
    assert_eq!(a.ok(&["sync", "relay"]).trim(), "relay https://r.example/");
    // A scheme is any case, a special URL's extra slashes are skipped, and
    // what is kept is the URL the endpoint binds.
    for (typed, kept) in [
        ("Https://relay.example", "https://relay.example/"),
        ("https:///x", "https://x/"),
        (" http://127.0.0.1:9/ ", "http://127.0.0.1:9/"),
        ("https://[::1]:3340/", "https://[::1]:3340/"),
    ] {
        assert_eq!(
            a.ok(&["sync", "relay", typed]).trim(),
            format!("relay {kept}")
        );
    }
    assert_eq!(
        a.ok(&["sync", "relay", "--unset"]).trim(),
        "relay n0 (default)"
    );
    assert!(!relay(&a));
}

/// `datum sync pause` (da-wlbyx): the copy neither sends nor receives — its
/// pipe and its handshake refuse, and bare `sync` names when and the fix —
/// `status` leads with it, and only this copy is paused. `resume` lets the
/// same ops through.
#[test]
fn pause_stops_the_pipe_and_resume_lets_it_through() {
    let (a, b) = chained();
    let b_id = b.id();
    a.ok(&["occur", "tea"]);
    assert!(a.ok(&["sync", "pause"]).contains("sync paused"));
    let at = a.query("SELECT paused_at FROM sync_local");
    let refusal = format!("sync is paused on this copy since {at}");
    for why in [
        a.fails(&["sync", "pipe", "ops"], ""),
        b.send(&a).1,
        a.fails(
            &["sync", "handshake", &b_id, "--label", "b", "--addr", "{}"],
            "",
        ),
    ] {
        assert!(
            why.contains(&refusal) && why.contains("`datum sync resume`"),
            "{why}"
        );
    }
    let status = a.ok(&["sync", "status"]);
    let named = a.fails(&["sync"], "");
    assert!(
        named.contains("sync is paused on this copy since "),
        "{named}"
    );
    assert!(status.contains("\n⚠ paused since "), "{status}");
    assert_eq!(
        json(&a.ok(&["sync", "status", "--json"]))["paused"],
        at.as_str()
    );
    assert!(json(&b.ok(&["sync", "status", "--json"]))["paused"].is_null());
    assert!(a.ok(&["sync", "pause"]).contains("already paused, since "));

    assert!(a.ok(&["sync", "resume"]).contains("sync resumed"));
    assert!(a.send(&b).0);
    assert!(b.has("tea"));
    assert!(!a.ok(&["sync", "status"]).contains("paused"));
}
