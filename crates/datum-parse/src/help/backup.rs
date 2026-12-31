//! `datum backup`'s page, apart from `commands.rs` for its size.

pub(super) const BACKUP_BODY: &str = "USAGE:
  datum backup <PATH | -> [--overwrite] [--current]
  datum backup [--to DIR] (--auto | --every DUR) [--slots N] [--all] [--dry-run [--span DUR]]
  datum backup [--to DIR] --no-auto [--all]
  datum backup --list DIR
  datum backup status
  datum backup connect dropbox [--app-key <KEY>]
  datum backup connect s3 --endpoint <URL> --bucket <B> [--prefix <P>] [--region <R>] [--access-key-id <ID>]
  datum backup disconnect (dropbox | s3)

OPTIONS:
  --overwrite           Replace the file at PATH if there is one, else refused
  --current             Only the live entries, with no history
  --auto                Back up into DIR on a schedule, every 30m
  --every DUR           Back up into DIR every DUR, not every 30m
  --no-auto             Stop the schedule into DIR, or with no --to every one
  --to DIR              The rotation's folder, or `dropbox:` or `s3:`
                        (default: backups/ in datum's data directory)
  --slots N             Keep at most N rotating slots beside the first backup
                        (default: they grow with time)
  --all                 Every database datum knows, not only this one
  --dry-run             Say what --auto would set up, and write nothing
  --span DUR            With --dry-run: the slots held after DUR
  --list DIR            The backups in DIR, newest first
  --app-key <KEY>       The Dropbox app's key
                        (default: $DATUM_DROPBOX_BACKUP_APP_KEY)
  --endpoint <URL>      The S3 store's address, https only
  --bucket <B>          The bucket the backups go in
  --prefix <P>          Keep them under this path of the bucket
  --region <R>          The bucket's region (default: the one an AWS endpoint
                        names, else auto)
  --access-key-id <ID>  The S3 key's id (default: $AWS_ACCESS_KEY_ID)

A backup to PATH is one file of the database's entries and their history:
the live entries, one line each, then every op it holds, one line each as
`datum db ops export` prints them, so each entry's earlier versions and
each deletion come with it. JSONL, gzipped when PATH ends in .gz, a tar.gz
(its entries.jsonl) when it ends in .tar.gz or .tgz, and JSONL on stdout
when PATH is `-`. `datum db restore` of it gives back the live entries and
the history, `datum history` the same versions and the deletions there, in
a copy in no sync chain, --hard too; a copy in one, and --merge, take the
live entries alone. The history lands first, on its own: a restore that
fails after it leaves it applied, and run again finishes. --current writes
the live entries alone, and its restore gives back those, each one version,
and no deletion. A rotation's slots carry the history. It starts no
rotation and installs no timer. `datum db backup` is the same command, and
`datum db restore` reads any of its files back.

--auto backs the database up on a schedule: a systemd user timer and the
one-shot service it starts, named datum-backup-<db>-<hash of DIR>, take a
backup into a rotation in DIR every 30m. --every DUR takes one every DUR
instead, and is --auto too. DIR defaults to backups/ in datum's data
directory. The first is taken as it installs, and one each time your user
session starts; a user's timers stop at logout unless `loginctl
enable-linger`. A database has one timer per DIR: --auto again into a DIR
replaces its timer, and another DIR adds one, say a rotation every 15m here
and a daily one to an external drive. --no-auto stops and removes the
database's timer into DIR, or with no --to every one of its timers, naming
each. With no systemd (macOS) --auto installs no timer: it sets the
rotation up in DIR and says what to run from what starts jobs there.
--db a,b,c sets up or removes one for each database, as each --db alone
would; a comma always splits, so a path whose name holds one is named by
DATUM_DB. --all is one timer whose run backs up every database datum knows
as it runs, one made since included; a run that fails for one names it,
takes the rest, and fails. Each timer runs at a fixed random delay, a tenth
of DUR up to five minutes, so timers installed together do not run
together.

The rotation is a Tower of Hanoi: slot 0 is the first backup taken in DIR
and is kept forever; each later one lands, by its period p since slot 0, in
slot 1 + trailing_zeros(p), replacing what that slot held. --slots caps the
rotating slots (default: they grow with time). Each slot carries the whole
op log, so each is a whole backup's size. DIR records the period and the
cap, and each run reads them there; --auto with another --every counts its
periods from slot 0 at the new rhythm, so the slots already held are read
at it. Each database's rotation lives in a subdirectory of its own,
DIR/<db>/: its slots, each a .jsonl.gz, and the index.json that lists them,
so any number of databases share DIR. A DIR with an index.json at its top
holds a rotation begun there before, and is rotated where it is.

Each run that takes a backup runs `datum check db` first, SQLite's check of
every page of the file, and says so: a file it finds malformed gets no
backup, since its slot would take a good one's place, and the run fails
naming what SQLite said. `datum db info` shows that check's last result.

--dry-run (or --plan) writes nothing: it says which timer --auto would
install, and with --span DUR which slots the rotation holds after DUR and
how far back each reaches.

--list reads every index in DIR, newest first.

Backups off this device. Where Dropbox's, iCloud's or Syncthing's own
client runs, the simplest needs no grant at all: `datum backup --to <a
folder it syncs> --auto`. Otherwise give the backups a store of their own,
never the sync vault's: `connect dropbox` is «datum backup», a Dropbox app
apart from the vault's, named by --app-key or
DATUM_DROPBOX_BACKUP_APP_KEY. Make it an App folder app, never Full
Dropbox, whose grant would reach your whole Dropbox; it prints a link to
Dropbox's Allow screen, and you paste the code it shows. `connect s3` is a
bucket (S3, R2), or a prefix with a key of its own, its flags those of
`sync vault connect s3` and its secret AWS_SECRET_ACCESS_KEY or stdin.

Then DIR is `dropbox:` or `s3:`, and --auto, --every, --slots, --list and
--no-auto take it as any DIR: each run puts its slot in the store, and
deletes the slot it replaced there. This backup is readable by you and by
your storage provider (Dropbox, or whoever holds the bucket). It isn't
encrypted, so you can always open it. The rotation's index stays on this
device, in the data directory's backup-stores/, with the grant, readable
by your user alone (and so by any program you run: no chain record carries
it, but a process of yours reads it); nothing is read back from the store,
so the grant asks only to write: on Dropbox files.content.write and
files.metadata.read, never files.content.read; on S3 a key with PutObject,
and DeleteObject to rotate (without it, `connect s3` says so, and a
lifecycle rule on the bucket removes old slots).

To restore, download a backup from Dropbox's website or the bucket's
console, then `datum db restore <file>`.

Only your own devices hold the grant, never an agent helping you with your
data (a resident backing up its own database holds its own): if one is lost,
Disconnect «datum backup» in Dropbox's Connected apps (or delete the
bucket's key), which ends every device's grant, and `connect dropbox`
again on the others; the sync vault is untouched. Until then a stolen
device's grant cannot read a backup on Dropbox, or with an S3 key scoped
to write (on R2 the key reads too), but can overwrite or delete every
backup there, the older ones included. Dropbox keeps a deleted file and a
file's earlier versions for 30 days (Basic, Plus, Family; longer on its
other plans), restored from its website, and the grant cannot delete for
good. On AWS, turn the bucket's versioning on and leave
s3:DeleteObjectVersion and s3:PutLifecycleConfiguration out of the key: an
overwrite or a delete then keeps the earlier version, restored from the
console, and a lifecycle rule expiring noncurrent versions frees what the
rotation deletes, its days the time an undo has. R2 has no versioning: a
bucket lock rule keeps each backup for its days, and the rotation's
deletes wait for it, tried again at each run. `disconnect` ends the grant
(an S3 key is only forgotten here: delete it at the provider); the backups
stay.

status lists every timer installed (with --db, those databases'): its
database, DIR and period, when it last ran and whether that run succeeded,
and whether its timer is running, then each store connected; for every database's, each one's newest
backup in DIR. `datum check` names each one stopped or failing, by its DIR,
and of every database's, a database its failed run missed. `backup daemon
install | uninstall | status`, the older spelling, still works, its install
taking --every.
";
