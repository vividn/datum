# Deploying datum.day

The web app is a **static bundle** — no server, no backend, no sync. `npm run build`
emits `web/build/`, and that directory is the whole site. It goes in a bucket with a
CDN in front.

vividn provisions the infrastructure; `web/deploy.sh` does the upload.

---

## Storage, and a correction to an earlier draft of this file

**Entries persist without any special headers. This was measured, and it corrects what this
document said before.**

An earlier draft called COOP/COEP a hard requirement and warned that without them the site would
silently fall back to an in-memory database. **That is wrong.** The app stores through
SQLite-WASM's `SyncAccessHandlePoolVFS`, which uses OPFS sync access handles inside a Worker and
needs neither `SharedArrayBuffer` nor cross-origin isolation. The isolation requirement belongs
to SQLite-WASM's *other* VFS — the one that let **two tabs hold the database at once**, which is
gone (see step 4). Single-tab persistence never needed it.

Measured against the real bundle on a plain `python3 -m http.server`, sending no headers at all:

```
crossOriginIsolated: false
logged an entry      ->  visible
reloaded the page    ->  STILL VISIBLE
```

So headers are not a launch blocker. `npm run dev`/`preview` set them via a vite plugin, and
they are what `SharedArrayBuffer` would need if anything ever wants it, but **nothing about
persistence depends on them.**

### What IS worth verifying, because it does fail quietly

Storage can still be unavailable for other reasons: a browser with no OPFS support, private
browsing, a locked profile. The app then falls back to an in-memory database and **says so**. The
banner reports the storage the database actually opened with, so it is evidence rather than
decoration:

- *"Your entries are stored in this browser only"* — persistent, working
- *"held in memory only — reloading this page discards them"* — degraded; entries vanish on reload
- *"The database could not be opened, so nothing you log here will be saved"* — broken

**Before the demo: load datum.day, read the banner, log something, reload, confirm it is still
there.** One minute, and it tests the whole chain rather than a proxy for it.

## Step 1: the bucket

Any S3-compatible object storage. Scaleway Object Storage is the intended one.

- Create a bucket, e.g. `datum-day`, in a region near the users (`fr-par`).
- Enable **static website hosting**; index document `index.html`.
- Set the **error document to `index.html` as well** — SvelteKit is a single-page app, so a
  deep link like `/nowview` must serve the app rather than a 404.

  **This one is load-bearing, and it was verified rather than assumed.** The build emits exactly
  one HTML file (`build/index.html`); there is no `nowview.html`. Served without a fallback,
  `/nowview` is a hard 404:

  ```
  $ python3 -m http.server        # a naive static server, no fallback
  /          -> 200 OK
  /nowview   -> 404 File not found
  ```

  So verify it on the deployed site, not in the dashboard — **and verify it by CONTENT, not by
  status code.** S3 website hosting serves the error document *with the error status*, so a correctly
  configured bucket answers `/nowview` with **404 carrying the whole app**, and the browser routes
  client-side. Asserting 200 there failed against a bucket that was already right, for an hour on
  2026-09-08, and sent someone to re-check a setting that needed no change (`justfile`'s `verify`
  recipe carries the same warning, and is what you should actually run):

  ```sh
  just verify        # / is 200, and /nowview's body is compared against /'s

  # by hand, if you want to see it:
  curl -sS -o /tmp/root.html https://datum.day/
  curl -sS -o /tmp/deep.html https://datum.day/nowview
  cmp /tmp/root.html /tmp/deep.html && echo "the deep link serves the app"
  ```

  A deep link is BROKEN when the body is the bucket's own XML or an error page — not when the status
  says 404. Note this differs from local `npm run preview`, which redirects and falls back on its
  own, so a route can behave differently there than in the bucket.

  What this `cmp` proves is the FALLBACK, not `/nowview` in particular: every path is served by the
  same `index.html` (`web/src/routes/[name]/+page.svelte` is one catch-all route, and the build emits
  no file per name), so `/banana` would compare equal too. The path is `/nowview` because that is the
  CANONICAL built-in layout name (`web/src/lib/layout/defaults.ts`); it was `/now`, which still works
  but is a legacy alias in that file's `ALIASES`, and a deploy check should not be the last place a
  retired spelling lives. That the NAME resolves is the browser's job, tested in
  `web/tests/shell.test.mjs`; that the BUCKET serves the app for it is this check's job.
- Generate an API key scoped to this bucket only.

## Step 2: DNS and CDN

`datum.day` is registered. Point it at the bucket through Cloudflare:

- Add `datum.day` to Cloudflare; set the nameservers at the registrar.
- `CNAME` the apex at the bucket's **website** endpoint, **proxied** (orange cloud).
- `www` is a **redirect, not a second CNAME**. Scaleway selects the bucket from the Host
  header, so a `www.datum.day` request reaching the bucket answers
  `NoSuchBucket: www.datum.day` — measured 2026-09-09 14:2x on the live site (HTTP 404, XML
  body, `server: cloudflare`). Give `www` a proxied DNS record (any target; Cloudflare answers
  before the origin is reached) and a Redirect Rule:

  ```
  Rules -> Redirect Rules -> Create
    when:  Hostname equals www.datum.day
    then:  Dynamic redirect, expression concat("https://datum.day", http.request.uri.path)
           status 301, preserve query string
  ```

  Verify on the deployed site: `curl -sI https://www.datum.day/nowview | head -3` must show a
  redirect with `location: https://datum.day/nowview`. Live since 2026-09-09 15:0x as a **302**;
  a **301** is the better setting for a permanent www → apex move (browsers cache it, and
  search engines treat the apex as canonical) — flip it when convenient, nothing depends on it.

  ⚠ The website endpoint is not the S3 API endpoint, and the console tends to show you the latter:

  ```
  datum-webview.s3.fr-par.scw.cloud          <- S3 API. Serves XML errors. NOT this one.
  datum-webview.s3-website.fr-par.scw.cloud  <- website endpoint. Index and error documents. This one.
  ```

  The API endpoint has no index document and no SPA fallback, so pointing the CNAME at it
  gives `AccessDenied` XML in place of the app.

- ⚑ **Name the bucket after the domain, and CNAME at the GENERIC endpoint.** Scaleway identifies
  the bucket from the **Host header**, on the website endpoint as well as the API one. A proxied
  Cloudflare CNAME forwards the visitor's Host — so if the bucket is named `datum.day`, the Host
  selects it and nothing else is needed:

  ```
  CNAME  datum.day  ->  s3-website.fr-par.scw.cloud     (generic — NO bucket prefix, proxied)
  ```

  **Do not use `<bucket>.s3-website.<region>.scw.cloud` as the CNAME target.** Measured 2026-09-08
  against the live endpoint:

  ```
  https://datum.day.s3-website.fr-par.scw.cloud/       TLS FAILS TO VERIFY
      cert SANs: *.s3-website.fr-par.scw.cloud, *.s3.fr-par.scw.cloud (+ the bare names)
      a wildcard matches ONE label; `datum.day` is two -> Full (strict) has no valid origin cert

  https://s3-website.fr-par.scw.cloud/  Host: datum.day  -> 404 NoSuchKey: index.html   (correct)
  https://s3-website.fr-par.scw.cloud/  no Host override -> 301 "Request does not contain a bucket name"
  ```

  The second pair is the control: same URL, same moment, differing only in the header, so it is the
  Host that selects the bucket. Pointing at the generic endpoint keeps SNI on a name the wildcard
  covers, so **Full (strict)** validates.

  *(An earlier draft of this file advised the opposite — a bucket with a neutral name plus an Origin
  Rule Host override. That works too, and it is strictly more configuration. The TLS objection to a
  dotted bucket name was correct about the bucket-prefixed hostname and wrong as an argument against
  the name, because the generic endpoint was never tested.)*
- SSL/TLS mode **Full (strict)**.

The proxy is not optional-in-practice: it is where the headers get set (step 4).

## Step 0: the one tool you need

`deploy.sh` uses the **AWS CLI** — Scaleway Object Storage is S3-compatible, so `aws s3` talks to
it with `--endpoint-url`. Nothing else is required; the script refuses with a pointer to this file
if `aws` is missing.

```sh
aws --version                      # already there?
# Debian/Ubuntu:  apt install awscli
# or:             pipx install awscli
```

*(This section exists because `deploy.sh` said "aws CLI not found; see web/DEPLOY.md" and this file
did not mention the aws CLI anywhere — a pointer to a document that did not answer the question.
Caught 2026-09-04 by reading these instructions as someone following them.)*

### Make the objects publicly readable

`deploy.sh` sets **no ACL**. It passes `--cache-control public,max-age=...`, which is a caching
directive and not an access one — easy to misread as covering this. Without a grant, the upload
succeeds and every object is private, so the website endpoint returns **403 on a deploy that
reported success**.

Grant it once at the bucket rather than per object, so future uploads are covered too: a bucket
policy allowing `s3:GetObject` on `arn:aws:s3:::<bucket>/*` to `*`.

## Step 3: credentials and first deploy

```sh
export DATUM_DAY_BUCKET=datum-day
export DATUM_DAY_ENDPOINT=https://s3.fr-par.scw.cloud
export AWS_ACCESS_KEY_ID=...
export AWS_SECRET_ACCESS_KEY=...

just deploy              # build and upload
just deploy-dry          # the same thing without writing
just verify              # what the live site actually serves
```

The recipes wrap `web/deploy.sh`, which still works directly if you prefer it.

The script sets cache headers deliberately: hashed assets under `_app/immutable/` get a
one-year immutable cache; HTML and the service worker get `no-cache` so a deploy is visible
immediately. It also forces `Content-Type: application/wasm`, because a `.wasm` served as
`application/octet-stream` cannot be stream-compiled.

### Step 3b: the same thing from CI

`.github/workflows/deploy.yml` runs `web/deploy.sh --yes` and then `just verify` on every
push to **`main`**, and on demand from the Actions tab. The CLI module is not committed
(da-0qa4x), so the deploy BUILDS it first from its own checkout, with
`web/scripts/ensure-wasm.mjs --no-fetch` and the pinned toolchain, about 73 s plus the
toolchain. It never takes the `wasm` branch's: nothing checks those bytes, and the branch is
a cache any pusher can write (da-8gps3). A newer push cancels a deploy still running.

Until da-causk the deploy ran on the push to `wasm` instead, so every deploy waited for a
forge PR-CI lane, and `GITHUB_SHA` — the gear menu's hash — was the `wasm` commit's. Now it
is main's.

If the `production` environment restricts deployment branches, it must allow
**`main`** — an environment still restricted to `wasm` refuses every deploy at the gate.

It is **inert until the repository is configured** — it reads four values and none of them
have defaults:

- a GitHub **Environment** named `production`, holding
- secrets `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY` (the same bucket-scoped key as above), and
- variables `DATUM_DAY_BUCKET` and `DATUM_DAY_ENDPOINT` (variables, not secrets — a bucket
  name is not a credential, and keeping them readable means a failed run says *which* bucket
  it tried).

The manual path above keeps working and stays the right one for a rollback, which is a
checkout of an older `web/` and so has no push behind it to trigger on.

## Step 4: headers — the Cloudflare rule alone isolates the site, and nothing needs it

**Nothing in the app needs cross-origin isolation now.** It was for SQLite-WASM's shared VFS, which let
two tabs hold the database at once through `SharedArrayBuffer`. That runner is gone: the CLI runs as
WASI in a worker on its sync access handles, the tabs taking turns under a Web Lock, with no
`SharedArrayBuffer`, `Atomics` or threaded wasm anywhere.

**The app no longer sends the headers itself** (da-dkq6c). Its service worker used to add COOP/COEP to
everything it served, and a first visit reloaded once to pick them up. A desktop password manager's
passkey prompt may not reach a page under `require-corp` (vividn, 2026-12-02: 1Password's extension never
showed, the browser's QR code did), so the worker now passes the host's headers through as they are
served: whether datum.day is isolated is the Cloudflare rule's alone, switched on or off in the
dashboard, a reload later on every browser (navigations go to the network first).
`web/tests/isolation.test.mjs` holds both ways.

The rule, while it is kept, sets on every response:

*Rules → Transform Rules → Modify Response Header → Create*

- If: hostname equals `datum.day`
- Then set static:
  - `Cross-Origin-Opener-Policy` = `same-origin`
  - `Cross-Origin-Embedder-Policy` = `require-corp`

**Verify from outside**, not from the dashboard — a rule can read as active and not reach the
response:

```sh
curl -sI https://datum.day/ | grep -i cross-origin
```

In the browser, `crossOriginIsolated` says what the page got.

### The Content-Security-Policy and framing (da-j9iix)

Set in the same rule, and kept on when isolation is switched off:

- `Content-Security-Policy` = `default-src 'self'; script-src 'self' 'wasm-unsafe-eval' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' https: wss:; worker-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'self'`

`web/scripts/csp.mjs` is where it comes from, each opening named for what needs it, and a test holds
this line to it. Every test's preview enforces it and fails on any refusal (`web/vite.config.ts`).
`frame-ancestors` is `'self'`, not `'none'`, because the docs play a widget's demos in frames of `/demo`.
Its `'unsafe-inline'` in `script-src` is for the shell's two inline scripts alone, SvelteKit's
bootstrap and app.html's boot retry: each build writes a meta policy naming their hashes, and a page
obeys both. That holds only for the shell: any other
page obeys the header alone, so `web/tests/csp.test.mjs` names every `.html` the build holds (the
shell and the script-free `kits/index.html`), and a new one fails it until it is read.
`connect-src 'self' https: wss:` is wide on purpose, not an oversight: the page talks to hosts a
person chooses, their own S3 bucket or WebDAV and their sync chain's relays, besides the pkarr
relay, so no list of hosts written here could hold. It is as wide as it should go: plain `http:` and
`ws:` stay out. No `X-Frame-Options`: every browser that runs the app reads `frame-ancestors`.

```sh
curl -sI https://datum.day/ | grep -i content-security-policy
```

## Step 5: mark it beta

Already in the app — a persistent banner stating it is early software and that entries live
only in this browser. **Keep that wording honest as persistence changes.** While storage is
memory-only the banner must say so; once OPFS-in-a-Worker lands (`da-5iqw`) the claim changes
and the banner has to change with it, in the same commit. A stale reassurance is worse than
no banner, because someone will trust it.

---

## Rollback

Deploys are a file sync, so rollback is redeploying a previous build. Check out the WHOLE
commit, not just `web/`: the module is not in the tree, and `deploy.sh` fetches the one the
`wasm` branch holds for that commit (or builds it) and refuses one that is not HEAD's:

```sh
git checkout --detach <previous-main-commit>
./web/deploy.sh --yes
git checkout -
```

There is no server state to migrate. Users' data lives in their own browsers and is not
touched by a deploy — which is the point of local-first, and also means a bad deploy cannot
destroy anyone's entries.

## What is deliberately not here

- **No sync**, by decision. The app is entirely client-side.
- **No analytics.** If that changes, note that a third-party script will fail under
  `require-corp` unless it sends CORP headers, while the Cloudflare rule isolates the site.
- **No approval gate on the deploy.** Every push to `main` goes to production (step 3b). That
  is affordable only because a deploy is a file sync with no state behind it; if that stops
  being true, the `production` environment is where a required reviewer goes.
