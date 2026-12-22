# Signed releases, rotating the key, kept releases

Its rules hold as `AGENTS.md`'s do. Change it in the same commit as the behavior it describes.

Each push to main publishes the prebuilt binaries with a SHA256SUMS signed
by minisign (`.github/workflows/release.yml`, the secret key in the GitHub
`release` environment). `release/minisign.pub` is the public half, built
into every datum by `include_str!`, and `datum upgrade` refuses a release
that key did not sign, trusting no line of SHA256SUMS before (da-0b55k).
Each binary goes up under its build's name, `datum-<arch>-<os>-<sha7>`, with
the signature as `SHA256SUMS-<sha7>.minisig`, and SHA256SUMS, which names them,
last (`release/publish.sh`, da-mzhau): install.sh and `datum upgrade` take the
name from it and check that build's signature, so a run cut short, or a cache
serving the previous SHA256SUMS, leaves every install on the previous build. The fixed names go up after it, for a datum from
before build names to upgrade by.
The signature's trusted comment, which minisign signs too, is the build's
`datum --version` line, and a plain `datum upgrade`, the daily one and `datum
check`'s update check take a release only when that version is newer than
their own, saying «up to date» otherwise: a stale cache, or an older signed
release served as the latest, downgrades nothing, and `--to` installs an older
one by name (da-izpys).
A binary trusts only the key it was built with, so a new key ships in a
release still signed by the old one: change `release/minisign.pub` (and
its copies in `web/static/install.sh`, `README.md` and
`web/static/agents.md`, which a test holds to it) in one commit while the
old secret still signs, and switch the secret, made with `minisign -G -W`
(no password: the job cannot type one), only once that release is out. A binary that skips it refuses every later
release, and is reinstalled with install.sh. A test build may trust a
throwaway key (`DATUM_TEST_RELEASE_KEY`, read only under datum-commands'
`test-util` feature); a release build has no such door.

A release is KEPT, by version, at each build that raises the sync floor and
the build before it (da-ec8y8): `release/kept-tags.sh` names them,
`.forgejo/workflows/kept-releases.yml` tags each `v3.<minor>.<height>` on the forge
(never moving a tag), and the mirror's tag runs `release.yml` into a release
of that tag, never pruned, and `deploy.yml` into datum.day at
`/v/3.<minor>.<height>/` (`DATUM_BASE`), whose service worker keeps a cache of its
own. `datum upgrade --to 3.<minor>.<height>` installs one, verified as the latest is
and refused unless it prints that version. Each floor raises the minor
version (`Cargo.toml`'s minor is `SYNC_FLOORS.len()`, a test holds it), the
patch staying the commit height. The web fixtures name the minor they were captured
with (`capturedWith`): a floor runs `pnpm run test:fixtures` too, or CI is red. Where the minor moves, the build before is
also tagged `v3.<minor>`, its minor's last, so `datum upgrade --to 3.<minor>`
reads that release, or the latest while that minor is the current one.
