# datum's docs

For using datum:

- [basics.md](basics.md): why keep data, the terms, and the kinds of data a field holds; the tutorial's words.
- [concepts.md](concepts.md): the model in one page, from an entry to tracked fields.
- [commands.md](commands.md): every command, generated from the help `datum help` prints.
- [grammar-tokens.md](grammar-tokens.md): the grammar's punctuation, every example a real run.
- [aliases.md](aliases.md): aliases, from a shortcut to several entries at once.
- [sync.md](sync.md): syncing copies of a database, peer to peer.
- [actions.md](actions.md): datum.day's action links: a button that goes to a tab, opens a place or logs a line, and a field's button in a text widget.
- [configuration.md](configuration.md): flags, environment variables and `datumrc.toml`.
- [install.md](install.md): installing and upgrading the CLI.
- [agents.md](agents.md): datum for AI agents, their own record and their person's.

Design notes, kept for the reasons behind the code: [alias-system-design.md](alias-system-design.md),
[trailing-and-slots.md](trailing-and-slots.md), [tracking-protocol.md](tracking-protocol.md),
[visual-parity-analysis.md](visual-parity-analysis.md), [web-conventions.md](web-conventions.md),
[sync-architecture.md](sync-architecture.md), [cold-test-triage.md](cold-test-triage.md), [parity-audit/](parity-audit/README.md),
[dev/relay-speed.md](dev/relay-speed.md) (what a relay costs a sync, measured).

For changing datum's code, each pointed to by [AGENTS.md](../AGENTS.md): [dev/data-model.md](dev/data-model.md),
[dev/storage.md](dev/storage.md), [dev/cli.md](dev/cli.md), [dev/web.md](dev/web.md), [dev/tests.md](dev/tests.md),
[dev/ci.md](dev/ci.md), [dev/integration-branches.md](dev/integration-branches.md), [dev/releases.md](dev/releases.md).
