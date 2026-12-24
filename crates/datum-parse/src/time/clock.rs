//! Pluggable wall-clock for `DatumTime::now()`.
//!
//! Production code installs nothing, so [`DatumTime::now`] falls through
//! to [`SystemClock`] (the host's zone, as [`host_iana_tz_name`]). Tests can install a
//! [`MockClock`] on the current thread via [`install`] / [`uninstall`]
//! to make timestamps deterministic without rewriting call sites.
//!
//! The clock is a thread-local — `cargo test` runs threads in parallel,
//! so each test owns its own mock without leaking into siblings.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, FixedOffset, Offset, Utc};
use jiff::Timestamp;

use crate::time::chrono_compat::timestamp;
use crate::time::datum_time::DatumTime;
use crate::time::resolve::iana;

/// Resolve the host's effective IANA timezone name, or `None` when the host
/// cannot report one.
///
/// Honors `TZ` first (so per-invocation overrides like
/// `TZ=America/Los_Angeles dm occur sleep` produce a matching
/// `at_tz`, paralleling chrono::Local's offset behavior), then
/// [`iana_time_zone::get_timezone`], then `/etc/localtime` resolved through
/// its whole symlink chain.
///
/// A `TZ` chrono reads but no IANA name spells (`UTC-5`, `<+22>-22`, a rule)
/// is `None`: the storage column documents an IANA zone, and [`host_offset`]
/// is that `TZ`'s. One nothing reads falls to the host's zone, as chrono's
/// offset does, and says so once (da-4nsb5).
///
/// `None` means *we could not find out*, and it is deliberately not spelled
/// `"UTC"`: [`DatumTime::timezone`] documents that naming a zone we were not
/// given invents history. Callers pair `None` with [`host_offset`], which is
/// read from the tzfile's contents and is correct either way (da-2pgd).
pub fn host_iana_tz_name() -> Option<String> {
    let tz = std::env::var("TZ").ok();
    if let Some(zone) = tz.as_deref().and_then(zone_of_tz) {
        return zone;
    }
    let name = iana_time_zone::get_timezone()
        .ok()
        .filter(|name| iana(name).is_some())
        .or_else(tz_name_from_localtime);
    match tz {
        Some(tz) => warn_tz_unread_once(&tz, name.as_deref()),
        None if name.is_none() => warn_zone_unknown_once(),
        None => {}
    }
    name
}

/// What `TZ` says, by chrono's own reading of it (`from_posix_tz`), which
/// [`host_offset`] follows: `None` where it reads nothing and takes the host's
/// zone without a word, `Some(None)` where it reads an offset no IANA name
/// spells. chrono reads `TZ` only on unix, so on wasm a name is all there is.
fn zone_of_tz(tz: &str) -> Option<Option<String>> {
    if tz.is_empty() {
        return Some(Some("UTC".to_string()));
    }
    // POSIX permits a leading ':' to hint "use the file" — strip it so
    // `TZ=:America/Los_Angeles` resolves the same as the bare form.
    let file = tz.strip_prefix(':');
    let candidate = file.unwrap_or(tz);
    if iana(candidate).is_some() {
        return Some(Some(candidate.to_string()));
    }
    if !cfg!(unix) {
        return None;
    }
    if let Some(path) = tz_file(tz, candidate) {
        let name = std::fs::canonicalize(path)
            .ok()
            .and_then(|path| tz_name_from_zoneinfo_path(&path));
        return Some(name);
    }
    (file.is_none() && is_posix_tz(tz)).then_some(None)
}

/// The tzfile `TZ` names, where chrono looks for one.
fn tz_file(tz: &str, candidate: &str) -> Option<PathBuf> {
    let is_tzfile = |path: &Path| std::fs::read(path).is_ok_and(|b| b.starts_with(b"TZif"));
    if tz == "localtime" {
        return Some(PathBuf::from("/etc/localtime")).filter(|path| is_tzfile(path));
    }
    if Path::new(candidate).is_absolute() {
        return Some(PathBuf::from(candidate)).filter(|path| is_tzfile(path));
    }
    [
        "/usr/share/zoneinfo",
        "/share/zoneinfo",
        "/etc/zoneinfo",
        "/usr/share/lib/zoneinfo",
    ]
    .iter()
    .map(|dir| Path::new(dir).join(candidate))
    .find(|path| is_tzfile(path))
}

/// Whether chrono reads `tz` as a POSIX rule, which it cannot say itself, as
/// read off chrono 0.4.44's `from_tz_string` (check it again on an upgrade):
/// `std offset`, or `std offset dst [offset],start[/time],end[/time]`. It wants
/// a daylight rule's dates spelled, so `AEST-10AEDT` is no rule to it. An
/// offset of a day or more it reads, and panics on using, so that is none.
fn is_posix_tz(tz: &str) -> bool {
    fn name(s: &str) -> Option<&str> {
        let (name, rest) = match s.strip_prefix('<') {
            Some(quoted) => quoted.split_once('>')?,
            None => s.split_at(
                s.find(|c: char| !c.is_ascii_alphabetic())
                    .unwrap_or(s.len()),
            ),
        };
        let allowed = |b: u8| b.is_ascii_alphanumeric() || b == b'+' || b == b'-';
        ((3..=7).contains(&name.len()) && name.bytes().all(allowed)).then_some(rest)
    }
    fn int(s: &str, range: std::ops::RangeInclusive<i32>) -> Option<(i32, &str)> {
        let digits = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        let n = s[..digits].parse().ok().filter(|n| range.contains(n))?;
        Some((n, &s[digits..]))
    }
    /// `h[:m[:s]]` in seconds.
    fn clock(s: &str) -> Option<(i32, &str)> {
        let (h, mut rest) = int(s, 0..=24)?;
        let mut secs = h * 3600;
        for unit in [60, 1] {
            let Some(next) = rest.strip_prefix(':') else {
                break;
            };
            let (n, after) = int(next, 0..=59)?;
            (secs, rest) = (secs + n * unit, after);
        }
        Some((secs, rest))
    }
    /// A POSIX offset, west of UTC being positive.
    fn offset(s: &str) -> Option<(i32, &str)> {
        let (sign, s) = match s.strip_prefix('-') {
            Some(s) => (-1, s),
            None => (1, s.strip_prefix('+').unwrap_or(s)),
        };
        let (secs, rest) = clock(s)?;
        Some((sign * secs, rest))
    }
    fn rule(s: &str) -> Option<&str> {
        let rest = if let Some(s) = s.strip_prefix('M') {
            let (_, s) = int(s, 1..=12)?;
            let (_, s) = int(s.strip_prefix('.')?, 1..=5)?;
            int(s.strip_prefix('.')?, 0..=6)?.1
        } else if let Some(s) = s.strip_prefix('J') {
            int(s, 1..=365)?.1
        } else {
            int(s, 0..=365)?.1
        };
        match rest.strip_prefix('/') {
            Some(time) => Some(clock(time)?.1),
            None => Some(rest),
        }
    }
    fn read(tz: &str) -> Option<()> {
        const DAY: i32 = 24 * 3600;
        let (std, rest) = offset(name(tz)?)?;
        (std.abs() < DAY).then_some(())?;
        if rest.is_empty() {
            return Some(());
        }
        let rest = name(rest)?;
        let (dst, rest) = match rest.strip_prefix(',') {
            Some(_) => (std - 3600, rest),
            None => offset(rest)?,
        };
        (dst.abs() < DAY).then_some(())?;
        rule(rule(rest.strip_prefix(',')?)?.strip_prefix(',')?)?
            .is_empty()
            .then_some(())
    }
    read(tz.trim_matches(|c: char| c.is_ascii_whitespace())).is_some()
}

/// The host's current UTC offset, read by chrono from the *contents* of the
/// tzfile rather than from a zone name.
///
/// This is the layer `chrono::Local` tries first and the one datum lost when
/// `TimeBuilder` started resolving both of its arms through a named zone: an
/// unnameable host then had no offset either, and every timestamp landed at
/// UTC. The kernel follows `/etc/localtime` on `open(2)` wherever it points,
/// so the contents are readable even on hosts whose *path* yields no name.
#[allow(clippy::disallowed_types, clippy::disallowed_methods)] // the one sanctioned read of `chrono::Local`
pub fn host_offset() -> FixedOffset {
    chrono::Local::now().offset().fix()
}

/// Zoneinfo roots an IANA name can be read off a resolved path.
const ZONEINFO_ROOTS: [&str; 3] = [
    "/usr/share/zoneinfo/",
    "/etc/zoneinfo/",
    // macOS keeps the database here and symlinks /etc/localtime into it.
    "/var/db/timezone/zoneinfo/",
];

/// Read the zone name off `/etc/localtime`, following the *whole* symlink
/// chain.
///
/// `iana-time-zone` deliberately matches only the link's immediate target
/// against these roots, so a legitimate setup that hops through an
/// intermediate — `/etc/localtime -> ~/.localtime -> /usr/share/zoneinfo/X`,
/// as cross-device timezone sync produces — yields no name at all. We choose
/// differently: canonicalizing costs one `realpath` on a path we already
/// trust, and every other program on such a host reports the zone correctly
/// because it never needs the name (da-2pgd).
fn tz_name_from_localtime() -> Option<String> {
    tz_name_from_zoneinfo_path(&std::fs::canonicalize("/etc/localtime").ok()?)
}

/// The IANA name a fully-resolved zoneinfo path denotes, if it denotes one.
fn tz_name_from_zoneinfo_path(path: &Path) -> Option<String> {
    let path = path.to_str()?;
    let name = ZONEINFO_ROOTS
        .iter()
        .find_map(|root| path.strip_prefix(root))?;
    // `posix/` and `right/` are alternate encodings of the same zones.
    let name = name
        .strip_prefix("posix/")
        .or_else(|| name.strip_prefix("right/"))
        .unwrap_or(name);
    iana(name).map(|_| name.to_string())
}

/// Say once, on stderr, that the zone name is unknown.
///
/// Three lookups can fail here and the old code reported one word ("UTC"),
/// which gave a user no way to tell "the zone is UTC" from "we could not find
/// out". Once per process, never on the happy path.
fn warn_zone_unknown_once() {
    static WARNED: AtomicBool = AtomicBool::new(false);
    if !WARNED.swap(true, Ordering::Relaxed) {
        eprintln!(
            "datum: warning: could not determine this host's IANA timezone name \
             (TZ unset, iana-time-zone found none, and \
             /etc/localtime does not resolve into a zoneinfo directory). \
             Recording the host's UTC offset with no zone name."
        );
    }
}

/// Say once, on stderr, that `TZ` was passed over and for what: a wrong time
/// with no word is what da-4nsb5 removes, and refusing would lose a log for it.
fn warn_tz_unread_once(tz: &str, used: Option<&str>) {
    static WARNED: AtomicBool = AtomicBool::new(false);
    if !WARNED.swap(true, Ordering::Relaxed) {
        let used = match used {
            Some(name) => name.to_string(),
            None => format!("this host's UTC offset, {}", host_offset()),
        };
        eprintln!("datum: warning: cannot read TZ={tz:?} as a time zone; using {used}");
    }
}

/// A source of "now" for [`DatumTime::now`].
pub trait Clock: Send + Sync + 'static {
    fn now(&self) -> DatumTime;
}

/// Reads from the host's real clock + local timezone.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DatumTime {
        let utc = system_now();
        match host_iana_tz_name() {
            // The offset is the named zone's, so the two cannot disagree.
            // `chrono::Local` knows no zone under wasm32-wasip1 and put +0
            // beside the `TZ` name there (da-y6ej). `host_iana_tz_name` only
            // returns names that parse.
            Some(name) => DatumTime::from_utc_and_tz(utc, &name)
                .expect("host zone name must be a valid IANA name"),
            // No name: the host's offset is the whole of what we know.
            None => DatumTime::from_stored(utc, host_offset().local_minus_utc() / 60, None),
        }
    }
}

/// Test clock backed by an interior-mutable [`DatumTime`]. `now()` always
/// returns the currently-stored instant; [`set`](MockClock::set) and [`advance`](MockClock::advance) mutate it.
pub struct MockClock {
    time: Mutex<DatumTime>,
}

impl MockClock {
    pub fn new(t: DatumTime) -> Self {
        Self {
            time: Mutex::new(t),
        }
    }

    pub fn set(&self, t: DatumTime) {
        *self.time.lock().expect("MockClock poisoned") = t;
    }

    pub fn advance(&self, delta: chrono::Duration) {
        let mut t = self.time.lock().expect("MockClock poisoned");
        *t = t
            .at_utc(t.utc() + delta)
            .expect("MockClock's zone has rules");
    }
}

impl Clock for MockClock {
    fn now(&self) -> DatumTime {
        self.time.lock().expect("MockClock poisoned").clone()
    }
}

thread_local! {
    static CURRENT_CLOCK: RefCell<Option<Arc<dyn Clock>>> = const { RefCell::new(None) };
}

/// Install `clock` on the current thread. Returns the previously-installed
/// clock (if any) so callers can implement nesting / restoration.
pub fn install(clock: Arc<dyn Clock>) -> Option<Arc<dyn Clock>> {
    CURRENT_CLOCK.with(|c| c.replace(Some(clock)))
}

/// Drop the current-thread clock so [`now`] falls back to [`SystemClock`].
pub fn uninstall() -> Option<Arc<dyn Clock>> {
    CURRENT_CLOCK.with(|c| c.replace(None))
}

/// Borrow the currently-installed clock, if any.
pub fn current() -> Option<Arc<dyn Clock>> {
    CURRENT_CLOCK.with(|c| c.borrow().clone())
}

/// Return "now" via the installed clock, or [`SystemClock`] when none is set.
/// This is the entry point used by [`DatumTime::now`].
pub fn now() -> DatumTime {
    match current() {
        Some(c) => c.now(),
        None => SystemClock.now(),
    }
}

/// The person's time, as a bare instant: what their entries and every read of
/// them are judged by, so an installed clock (`script --now`) moves it.
pub fn utc_now() -> DateTime<Utc> {
    current().map_or_else(system_now, |c| c.now().utc())
}

/// [`utc_now`] as jiff's.
pub fn now_timestamp() -> Timestamp {
    timestamp(utc_now())
}

/// [`system_now`] as jiff's.
pub fn system_timestamp() -> Timestamp {
    timestamp(system_now())
}

/// The machine's time: what another machine or a later run judges (an op's
/// HLC, an invite's expiry, a signature, a backup), so no installed clock moves it.
#[allow(clippy::disallowed_methods)] // the one sanctioned read of `Utc::now`
pub fn system_now() -> DateTime<Utc> {
    #[cfg(any(test, feature = "test-util"))]
    if let Some(t) = PINNED_SYSTEM.get() {
        return t;
    }
    Utc::now()
}

#[cfg(any(test, feature = "test-util"))]
thread_local! {
    static PINNED_SYSTEM: std::cell::Cell<Option<DateTime<Utc>>> = const { std::cell::Cell::new(None) };
}

/// Pin [`system_now`] on this thread (`None` lets it go): tests alone, never a flag.
#[cfg(any(test, feature = "test-util"))]
pub fn pin_system(t: Option<DateTime<Utc>>) {
    PINNED_SYSTEM.set(t);
}

/// Test-only `TZ` override guard, shared crate-wide.
///
/// `TZ` is process-wide state and `cargo test` runs tests as parallel
/// threads in one process, so anything that mutates `TZ` must serialize on
/// the process-wide `datum_test_util::env_lock`. Living at `pub(crate)`
/// lets the `builder` DST tests reuse the same lock as the `clock` tests
/// instead of racing them across a second, independent mutex.
#[cfg(test)]
pub(crate) mod test_tz {
    use datum_test_util::{env_lock, ScopedEnv};

    pub(crate) struct TzGuard {
        // Field order: env restores before the lock releases.
        _env: ScopedEnv,
        _lock: std::sync::MutexGuard<'static, ()>,
    }

    impl TzGuard {
        pub(crate) fn set(value: Option<&str>) -> Self {
            let lock = env_lock();
            let env = match value {
                Some(v) => ScopedEnv::set("TZ", v),
                None => ScopedEnv::remove("TZ"),
            };
            TzGuard {
                _env: env,
                _lock: lock,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_tz::TzGuard;
    use super::*;

    #[test]
    fn tz_env_iana_name_overrides_host_zone() {
        let _g = TzGuard::set(Some("America/Los_Angeles"));
        assert_eq!(host_iana_tz_name().as_deref(), Some("America/Los_Angeles"));
    }

    #[test]
    fn tz_env_leading_colon_is_stripped() {
        // POSIX permits `TZ=:America/Los_Angeles`; we honor the same name.
        let _g = TzGuard::set(Some(":America/Los_Angeles"));
        assert_eq!(host_iana_tz_name().as_deref(), Some("America/Los_Angeles"));
    }

    #[test]
    fn tz_env_posix_form_names_no_zone() {
        // chrono reads an inline rule, and its text must not leak into the
        // storage column: the offset stands alone.
        let _g = TzGuard::set(Some("EST5EDT,M3.2.0/2,M11.1.0/2"));
        assert_eq!(host_iana_tz_name(), None);
    }

    #[test]
    fn tz_env_unreadable_falls_to_a_real_name_or_nothing() {
        let _g = TzGuard::set(Some("Nonsense/Zone"));
        if let Some(name) = host_iana_tz_name() {
            assert!(iana(&name).is_some(), "fallback must be IANA: {name}");
        }
    }

    #[test]
    fn tz_env_empty_is_utc() {
        let _g = TzGuard::set(Some(""));
        assert_eq!(host_iana_tz_name().as_deref(), Some("UTC"));
    }

    #[test]
    fn is_posix_tz_holds_its_grammar() {
        for tz in [
            "UTC-5",
            "<+22>-22",
            "<-03>3",
            "UTC0",
            "AAA+5:30:15",
            " ABC5 ",
            "CET-1CEST,M3.5.0,M10.5.0/3",
            "EST5EDT4,J60/2,300/1:30",
        ] {
            assert!(is_posix_tz(tz), "{tz}");
        }
        for tz in [
            "",
            "Nonsense/Zone",
            "Nonsense",
            "5",
            "AB5",
            "ABCDEFGH5",
            "UTC-24",
            "UTC-25",
            "UTC-5:60",
            "AEST-10AEDT",
            "CET-1CEST,M3.5.0",
            "CET-1CEST,M13.5.0,M10.5.0",
            "CET-1CEST,M3.5.0,M10.5.0x",
            "AAA-23:30BBB,M1.1.0,M12.1.0",
        ] {
            assert!(!is_posix_tz(tz), "{tz}");
        }
    }

    #[test]
    fn tz_env_iana_legacy_alias_is_accepted() {
        // `PST8PDT`, `US/Pacific`, etc. are deprecated but still recognized
        // IANA zones — tzdb has them, so we honor them as written.
        let _g = TzGuard::set(Some("PST8PDT"));
        assert_eq!(host_iana_tz_name().as_deref(), Some("PST8PDT"));
    }

    #[test]
    fn tz_env_unset_yields_a_real_name_or_nothing() {
        let _g = TzGuard::set(None);
        // Never a fabricated "UTC": either the host names its zone or we say
        // we do not know (da-2pgd).
        if let Some(name) = host_iana_tz_name() {
            assert!(
                iana(&name).is_some(),
                "detected name must be valid IANA: {name}"
            );
        }
    }

    #[test]
    fn tz_env_sync_with_systemclock() {
        // Regression for da-flbu: SystemClock.now() must report the same
        // timezone name as host_iana_tz_name() — they're meant to agree.
        let _g = TzGuard::set(Some("America/New_York"));
        assert_eq!(SystemClock.now().timezone(), Some("America/New_York"));
    }

    #[test]
    fn systemclock_offset_is_the_named_zones() {
        // da-y6ej: under wasm32-wasip1 `chrono::Local` knows no zone and put
        // +0 beside the `TZ` name, which `datum check` flags on every row.
        let _g = TzGuard::set(Some("Europe/Berlin"));
        let now = SystemClock.now();
        assert_eq!(
            now.expected_offset_minutes().unwrap(),
            Some(now.offset_minutes())
        );
    }

    #[test]
    fn systemclock_offset_stands_without_a_name() {
        // The offset comes from the tzfile, so it is right even when the name
        // is missing — the pairing da-2pgd exists to restore.
        let _g = TzGuard::set(Some("America/New_York"));
        let now = SystemClock.now();
        assert_eq!(now.offset_minutes(), host_offset().local_minus_utc() / 60);
    }

    /// The fixture that would have caught da-2pgd: a `/etc/localtime` that
    /// reaches zoneinfo through an intermediate hop, as cross-device timezone
    /// sync produces. Any fixture linking straight at `/usr/share/zoneinfo`
    /// passes both the old code and the new and proves nothing.
    #[test]
    fn zone_name_survives_a_symlink_hop_through_a_user_directory() {
        let zoneinfo = Path::new("/usr/share/zoneinfo/Europe/Berlin");
        if !zoneinfo.exists() {
            return; // no tzdata on this host; nothing to resolve
        }
        let dir = tempfile::tempdir().expect("tempdir");
        let hop = dir.path().join(".localtime");
        let localtime = dir.path().join("localtime");
        std::os::unix::fs::symlink(zoneinfo, &hop).expect("hop symlink");
        std::os::unix::fs::symlink(&hop, &localtime).expect("localtime symlink");

        // The immediate target is the hop, not a zoneinfo path — which is
        // exactly what `iana-time-zone` refuses to follow.
        assert_eq!(
            tz_name_from_zoneinfo_path(&std::fs::read_link(&localtime).unwrap()),
            None
        );
        assert_eq!(
            tz_name_from_zoneinfo_path(&std::fs::canonicalize(&localtime).unwrap()).as_deref(),
            Some("Europe/Berlin"),
        );
    }

    #[test]
    fn a_path_outside_zoneinfo_names_no_zone() {
        assert_eq!(
            tz_name_from_zoneinfo_path(Path::new("/home/x/.localtime")),
            None
        );
        // Inside zoneinfo but not a zone: still no name.
        assert_eq!(
            tz_name_from_zoneinfo_path(Path::new("/usr/share/zoneinfo/Not/AZone")),
            None
        );
    }

    #[test]
    fn zoneinfo_posix_and_right_subtrees_name_the_plain_zone() {
        assert_eq!(
            tz_name_from_zoneinfo_path(Path::new("/usr/share/zoneinfo/posix/Europe/Berlin"))
                .as_deref(),
            Some("Europe/Berlin")
        );
        assert_eq!(
            tz_name_from_zoneinfo_path(Path::new("/usr/share/zoneinfo/right/Europe/Berlin"))
                .as_deref(),
            Some("Europe/Berlin")
        );
    }
}
