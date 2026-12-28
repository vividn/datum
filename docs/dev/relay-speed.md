# What a relay costs a sync

Measured 2026-12-24 (da_v3w6fn7k), iroh and `iroh-relay` 1.3.0. **datum.day's 40 KB/s is n0's public relay limiting
each client, not our round trips.** A round is one request and one stream of ops, so it costs one round trip however many
changes it carries. A relay of our own, with no limit set, removes the limit; ours is declared in
[infra/pkarr-relay/](../../infra/pkarr-relay/README.md).

## The numbers

Two native copies, relay-only (no UDP), one joining the other: a first sync in rounds of 1,024 changes (1.41 MB, as the
phone's were). «Network» is from sending a round's request to its last change; the times are of the median full round.

| way | changes | network, all rounds | rate | first change after | whole round after |
|---|---|---|---|---|---|
| the phone's log, 2026-12-24 11:43 | 1,024 | 35.6 s | 40 KB/s | | 35.6 s |
| n0's relay (`euc1-1`) | 3,004 | 93.0 s | 44 KB/s | 95 ms | 34.8 s |
| n0's, two pairs at the same time, each | 1,504 | 45.0 s | 46 KB/s | 105, 117 ms | 30.6 s |
| local relay | 10,004 | 0.9 s | 14,683 KB/s | 45 ms | 0.10 s |
| local, 107 ms between the copies | 10,004 | 3.7 s | 3,683 KB/s | 147 ms | 0.28 s |
| local, 204 ms | 10,004 | 6.5 s | 2,121 KB/s | 248 ms | 0.50 s |
| local, 503 ms | 10,004 | 15.1 s | 910 KB/s | 544 ms | 1.16 s |
| local, 204 ms, limited to 48,000 bytes/s a client | 1,504 | 45.8 s | 45 KB/s | 220 ms | 31.0 s |

- **It is no round trip.** At half a second between the copies a round still takes 1.2 s, thirty times less than
  through n0's. n0's first change comes in about 0.1 s; the other 30 s are the stream, held to a rate.
- **The limit is per client.** Two pairs at once each got the full 46 KB/s, so it was not the relay's load.
- **Our own relay, given a limit, gives n0's figures**: the same rate, and the same signature, a round trip that grows
  to 8 s and more as the sender's bytes queue. About 48,000 bytes/s is inferred from that; n0 publishes no figure.
  Its docs say that the public relays are limited, on what each client sends, and that a relay's own default is no
  limit: <https://docs.iroh.computer/relays/rate-limiting>.
- **The `runs` in the sync logs are CLI processes** (`sync pipe ops`, then an apply a chunk), not round trips. Bigger
  frames or pipelined rounds would gain nothing through n0's relay, and at most one round trip a round through another.

Not measured: 10,000 changes through n0's (five minutes at this rate; 3,004 already show it flat), a browser copy, and
the phone's own round trip, which its log does not say. The added latency is a proxy in front of the relay, with no loss
and no bandwidth cap, so a phone's own link may be slower than the local rows.

### Several senders at once

Measured 2026-12-28 (da_vyivb6v4), native copies, one catching up from members that hold the same history: the whole
`datum sync`, one run each. The limit is on what each client sends, so a catch-up split between members
([how](../sync-architecture.md#a-session-handshake-rounds-verify)) goes as many times faster, and direct it gains little:
there the time is the applying.

| way | changes | senders | time | received | changes from each |
|---|---|---|---|---|---|
| n0's relay | 1,000 | 1 | 31.9 s | 1.38 MB | 1,000 |
| n0's | 1,000 | 2 | 16.7 s | 1.39 MB | 501, 500 |
| n0's | 1,000 | 3 | 12.2 s | 1.39 MB | 320, 348, 334 |
| direct, one machine | 10,000 | 1 | 22.2 s | 13.87 MB | 10,000 |
| direct, one machine | 10,000 | 2 | 20.6 s | 13.87 MB | 6,080, 3,921 |

Not measured: a page catching up from several through n0's, and members on real links of different speeds.

### Whose relay carries a session

The dialed copy's, both ways:

| dialed copy, sending | dialing copy, receiving | rate |
|---|---|---|
| n0's | our own | 46 KB/s |
| our own | n0's | 28,695 KB/s |

Either copy may dial, so each copy needs the setting.

## A relay of our own

Ours, relay.datum.day, is declared in [infra/pkarr-relay/](../../infra/pkarr-relay/README.md): this `iroh-relay` as a
systemd unit on 127.0.0.1, behind Caddy, which holds the Let's Encrypt certificate. `tofu output -raw relay_url` there
is the URL, token and all, for the one setting below. The rest of this section is a relay standing alone.

One `iroh-relay` process on a small host with a public address, a DNS name, and TCP 80 and 443 open. It forwards what it
cannot read (the copies' QUIC is end to end) and keeps nothing but its certificate. datum.day is served over HTTPS, so
the relay needs TLS; its CSP already allows any `https:` and `wss:` host.

`relay.toml`:

```toml
http_bind_addr = "[::]:80"
enable_metrics = false
access.shared_token = ["<a long random token>"]   # else anyone may relay through it
# No [limits]: that is the point.

[tls]
https_bind_addr = "[::]:443"
hostname = ["relay.example.org"]
cert_mode = "LetsEncrypt"
contact = "you@example.org"
cert_dir = "/var/lib/iroh-relay"
```

A systemd service (`iroh-relay` 1.3.0, the binary and sha256 `web/tests/support/sync.mjs` pins, or the same version
from a package set):

```ini
[Service]
ExecStart=/usr/local/bin/iroh-relay --config-path /etc/iroh-relay/relay.toml
DynamicUser=yes
StateDirectory=iroh-relay
AmbientCapabilities=CAP_NET_BIND_SERVICE
# It shuts down cleanly on SIGINT alone.
KillSignal=SIGINT
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

Then **the one setting**, on each copy, kept in it and never synced: in datum.day, the Sync pane's settings, «iroh
relay (this database)»; in a terminal, `datum sync relay 'https://relay.example.org/?token=<token>'`
(`--unset` goes back to n0's). The token rides in the URL, so an invite and the chain's members carry it.

Tried here: the token in the URL (a sync goes through with it, and does not without), the setting taking such a URL, and
this config over TLS with a certificate of our own on other ports. datum.day through a relay with a token is tested in
`web/tests/sync-native.test.mjs`. Not tried: this config's own Let's Encrypt, and the service above.

Nor, as of 2026-12-24, infra/pkarr-relay on its real host: relay.datum.day has no DNS record yet. Its README has the
steps and the check after each: the plan after the real imports
([Moving the box that was clicked together](../../infra/pkarr-relay/README.md#moving-the-box-that-was-clicked-together),
steps 3 and 6), Caddy's certificate (step 6), and the units on a real Debian
([Changing it](../../infra/pkarr-relay/README.md#changing-it)).

## Run it again

The measuring `datum` is a patched build: no UDP, a `WIRE` line a round, a `PATH` line a session. Build it in a clone of
its own, never in your worktree, and never use it for your data:

```bash
git clone --shared . /tmp/relay-speed && cd /tmp/relay-speed
git apply web/scripts/measure-relay.patch
CARGO_TARGET_DIR=$PWD/target cargo build --release -p datum-cli
cd web && pnpm install
export DATUM_BIN=$PWD/../target/release/datum
node scripts/measure-relay.mjs local local+50 local+100 local+250   # a copy's round trip to the relay, in ms
node scripts/measure-relay.mjs n0 --entries 1500                    # a minute
node scripts/measure-relay.mjs local+100@48000 --entries 1500       # n0's limit, on ours
node scripts/measure-peers.mjs n0 3                                 # three senders at once
```

Each connection to the relay is delayed, so `local+100` puts 200 ms between the copies. The generated history is
synthetic, and `n0` sends it, encrypted, through n0's public relays.
