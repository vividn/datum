//! A writer's bounds (da-mogvf, vividn, 2026-11-12: «Both limits»): a
//! writer (da-o5o6m) writes only its filter's fields, where it names any,
//! and a spec of one of them, since a first log writes its field's spec; no
//! alias or other entry about the database; and changes only an entry whose
//! create is its own. Every copy's fold refuses the rest as it refuses a
//! reader's op, and the writer's own copy refuses it as it is typed.

use rusqlite::{Connection, OptionalExtension};
use serde_json::{Map, Value};

use std::collections::BTreeSet;

use super::chain::{hlc_time, Chain, Filter, Member, Role, Step};
use super::{
    belongs_to, endpoint, fetch_by_hid, fold, join, ops_of, own_alone, read_only, row, Endpoint,
    Op, READ_ONLY,
};
use crate::db::{is_meta_field, Db, SPEC_FIELD};
use crate::entry::Entry;
use crate::error::{DatumError, Result};
use crate::ids::Hid;

/// Why a writer's alias or other entry about the database is refused.
const WRITES_NO_META: &str = "a writer in the sync chain: it writes entries and their fields' \
     specs, and no alias or other entry about the database";

/// Why a writer's entry at a slug under another field is refused: there it
/// would be one entry with that field's, an alias's at `alias:<name>` among
/// them, and take its content or its identity (da-rfax1).
const WRITES_OWN_SLUG: &str = "a writer in the sync chain: it writes an entry only at a slug \
     under the entry's own field";

/// Why a writer's op whose header names another slug than the one its
/// effect gives its row is refused: which entries share a slug is read from
/// the headers (da-7piyf), so one naming another would hide its row there.
const WRITES_NAMED_SLUG: &str = "a writer in the sync chain: an op it signs names the slug it \
     gives its row";

/// Why a writer's spec that changes which state words its field takes is
/// refused (da-wsvvv): a word two fields list goes to the first set up
/// unless a spec's `takes_words` gives it to another, and that is a
/// member's to say.
const WRITES_NO_WORDS: &str = "a writer in the sync chain: which field a state word two fields \
     list changes is a member's to say (`takes_words`)";

/// Why a writer's edit of another's entry that changes its `create_time`
/// is refused (da-wsvvv, ístina and vremya on #2394): the time an entry was
/// set up is its creator's provenance, and a shared state word goes to the
/// field whose spec was set up first, so an `--any-entry` writer dating a
/// member's spec ahead would take the word.
const WRITES_NO_CREATE_TIME: &str = "a writer in the sync chain: an entry's create_time is its \
     creator's, and no edit of another's entry changes it";

/// Why a writer's `restore` op is refused: the `deps` that order where a
/// restore lands are its signer's to write, so one too short lands where it
/// arrives, and the copies differ (da-oeeus, ístina on #2340).
const WRITES_NO_RESTORE: &str = "a writer in the sync chain: it brings no entry in as a \
     restore (`db restore --merge`, `rename --merge`)";

/// Why a writer's change to an entry another copy created is refused.
const WRITES_OWN: &str = "a writer in the sync chain: it changes only the entries it created";

/// How a writer of some fields is refused another's: «a writer of «tea» in
/// the sync chain, and this is «coffee»».
const WRITES_FIELDS: &str = "a writer of ";

/// What a writer of `fields` writes, as its invite says it: «mood», its
/// own entries; with none named, its own entries of any field.
pub fn writes_said<'a>(fields: impl IntoIterator<Item = &'a String>) -> String {
    match words(fields) {
        w if w.is_empty() => "its own entries, of any field".into(),
        w => format!("{w}, its own entries"),
    }
}

/// Fields in words: «mood», «tea».
fn words<'a>(fields: impl IntoIterator<Item = &'a String>) -> String {
    let words: Vec<_> = fields.into_iter().map(|f| format!("«{f}»")).collect();
    words.join(", ")
}

/// Whether an entry of `field` describes the database, a spec aside.
fn meta(field: &str) -> bool {
    field != SPEC_FIELD && is_meta_field(field)
}

/// Why an entry op of member `m` at `hlc` and `seq`, a writer then, is
/// refused, if it is, by the step it is judged by, its fields among it
/// (da-l0as8): `field` is the one its entry belongs to after it (a spec's,
/// the field it specifies), `meta` whether its row is an alias or the like,
/// `shaped()` why the row it leaves is no writer's to leave, if it is not:
/// at a slug not under its own field ([`misplaced`]); and `own()` whether the
/// entry is the writer's to change ([`owns`]). Anyone else's op is no
/// writer's, and passes.
fn bounds(
    m: Option<&Member>,
    hlc: &str,
    seq: i64,
    field: Option<&str>,
    meta: bool,
    shaped: impl FnOnce() -> Result<std::result::Result<(), &'static str>>,
    own: impl FnOnce() -> Result<bool>,
) -> Result<std::result::Result<(), String>> {
    let Some(step) = m.and_then(|m| m.step_at(hlc, seq)) else {
        return Ok(Ok(()));
    };
    if step.role != Role::Writer {
        return Ok(Ok(()));
    }
    // Sent no field (`--fields ''`, a sensor), it writes any.
    let writes = step.filter.as_ref().and_then(|f| f.fields.as_ref());
    let writes = writes.filter(|w| !w.is_empty());
    if meta {
        return Ok(Err(WRITES_NO_META.into()));
    }
    if let Err(why) = shaped()? {
        return Ok(Err(why.into()));
    }
    // Whose entry before its field: an edit of an entry whose create it
    // never saw leaves no row to read a field from ([`rows`]).
    Ok(match () {
        _ if !step.any_entry && !own()? => Err(WRITES_OWN.into()),
        _ if writes.is_some_and(|w| field.is_none_or(|f| !w.contains(f))) => Err(format!(
            "{WRITES_FIELDS}{} in the sync chain, and this is {}",
            writes.map_or(String::new(), words),
            field.map_or("no field".into(), |f| format!("«{f}»")),
        )),
        _ => Ok(()),
    })
}

/// Why the chain refuses entry op `op`, if it does: its endpoint's
/// membership, then a writer's restore ([`WRITES_NO_RESTORE`]) and bounds.
/// Never a chain record: `settle` judges those by the chain's fold, and only
/// an entry op is ever refused.
pub(super) fn allowed(
    conn: &Connection,
    chain: &Chain,
    op: &Op,
) -> Result<std::result::Result<(), String>> {
    if let Err(why) = chain.allows(&op.endpoint, &op.hlc, op.seq) {
        return Ok(Err(why));
    }
    if let Some(why) = chain.bare(op) {
        return Ok(Err(why));
    }
    let member = chain.member(&op.endpoint);
    if op.kind == "restore" && member.is_some_and(|m| m.role_at(&op.hlc, op.seq) == Role::Writer) {
        return Ok(Err(WRITES_NO_RESTORE.into()));
    }
    let after = rows(conn, op)?;
    let field = |r: &Map<String, Value>| r.get("field").and_then(Value::as_str).map(str::to_owned);
    let row_field = after.as_ref().and_then(field);
    bounds(
        member,
        &op.hlc,
        op.seq,
        after.as_ref().and_then(belongs_to).as_deref(),
        row_field.as_deref().is_some_and(meta),
        || {
            Ok(match () {
                _ if misplaced(op, after.as_ref()).is_some() => Err(WRITES_OWN_SLUG),
                _ if given(op).is_some_and(|g| g.as_str() != Some(&op.slug)) => {
                    Err(WRITES_NAMED_SLUG)
                }
                _ if retakes(before(conn, op)?.as_ref(), after.as_ref()) => Err(WRITES_NO_WORDS),
                _ if redated(before(conn, op)?.as_ref(), after.as_ref())
                    && !owns(conn, chain, op)? =>
                {
                    Err(WRITES_NO_CREATE_TIME)
                }
                _ => Ok(()),
            })
        },
        || owns(conn, chain, op),
    )
}

/// The row of `op`'s entry after it, as its signer saw it: its create, or
/// the fold of the ops of the entry it saw and its edit folded over them.
/// Never its header's `field`, which its signer writes as it likes
/// (da-km3bq): judged by it, a writer of «coffee» created a «tea» row by
/// saying «coffee».
fn rows(conn: &Connection, op: &Op) -> Result<Option<Map<String, Value>>> {
    if let Some(Value::Object(c)) = op.effect.get("create") {
        return Ok(Some(c.clone()));
    }
    let mut seen = ops_of(conn, &op.hid)?;
    seen.retain(|o| op.saw(o));
    seen.push(op.clone());
    Ok(fold(&seen, None))
}

/// The row of `op`'s entry before it, as its signer saw it: none for a
/// create, else the fold of the ops of the entry it saw.
fn before(conn: &Connection, op: &Op) -> Result<Option<Map<String, Value>>> {
    if op.effect.get("create").is_some() {
        return Ok(None);
    }
    let mut seen = ops_of(conn, &op.hid)?;
    seen.retain(|o| op.saw(o));
    Ok(fold(&seen, None))
}

/// Whether spec row `after` takes other state words than `before` did
/// (`takes_words`, da-wsvvv): what a writer's bounds refuse, so a writer
/// neither gives a word to its field nor gives one back. Keeping a member's
/// list, as an `--any-entry` edit of a member's spec does, changes nothing.
fn retakes(before: Option<&Map<String, Value>>, after: Option<&Map<String, Value>>) -> bool {
    let takes = |r: Option<&Map<String, Value>>| {
        r.filter(|r| r.get("field").and_then(Value::as_str) == Some(SPEC_FIELD))
            .and_then(|r| r.get("data")?.get("takes_words"))
            .filter(|v| !v.is_null() && v.as_array().is_none_or(|a| !a.is_empty()))
            .cloned()
    };
    takes(before) != takes(after)
}

/// For each spec row of `hids`, the instant it counts as set up no earlier
/// than, where writers alone created it (da-wsvvv, ístina and vremya on
/// #2394): the latest HLC of the role steps its creates are judged by. A
/// writer writes its create's `create_time` and its HLC as it likes, and may
/// date the HLC before its admission, which its first step then judges, so
/// by either it would take a state word from a member's field set up before
/// it joined. Where a member created it too, a writer's create merged into
/// it at its slug included ([`entry_creates`], as [`owns`] judges), the
/// earliest member create's `create_time` instead (da_v2z4bl1y, ístina on
/// #2394): the merged row may be the writer's, dated as it likes, and no
/// writer moves a member's spec either way. None for a row only members
/// created, and for every row in no chain. Read from the ops and the chain,
/// which every copy holding them holds alike.
pub(crate) fn set_up_floors(conn: &Connection, hids: &[String]) -> Result<Vec<Option<String>>> {
    let chain = Chain::load(conn)?;
    if !chain.exists() {
        return Ok(vec![None; hids.len()]);
    }
    // A writer's create: the HLC of the step it is judged by.
    let step = |o: &Op| {
        let s = chain.member(&o.endpoint)?.step_at(&o.hlc, o.seq)?;
        (s.role == Role::Writer).then(|| hlc_time(&s.hlc).to_owned())
    };
    // A member's: its row's `create_time` in the HLC's spelling, or, where
    // that is missing or unparseable, its HLC's time, so one member's
    // `create_time` and another's HLC order as strings when the earliest is
    // taken.
    let made = |o: &Op| {
        let at = o.effect.get("create")?.get("create_time")?.as_str()?;
        let at = chrono::DateTime::parse_from_rfc3339(at).ok()?;
        Some(at.to_utc().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
    };
    hids.iter()
        .map(|hid| {
            let (mut writers, mut members) = (Vec::new(), Vec::new());
            for o in entry_creates(conn, hid)? {
                match step(&o) {
                    Some(s) => writers.push(s),
                    None => members.push(made(&o).unwrap_or_else(|| hlc_time(&o.hlc).to_owned())),
                }
            }
            Ok(match (writers.is_empty(), members.into_iter().min()) {
                (true, _) => None,
                (false, Some(m)) => Some(m),
                (false, None) => writers.into_iter().max(),
            })
        })
        .collect()
}

/// Whether an edit gives row `before` another `create_time` in `after`.
fn redated(before: Option<&Map<String, Value>>, after: Option<&Map<String, Value>>) -> bool {
    let at = |r: Option<&Map<String, Value>>| r.map(|r| r.get("create_time").cloned());
    before.is_some() && at(before) != at(after)
}

// A writer's spec carried a list of aliases a reader ran as written, so
// its bounds held that list to the forms datum derived (da-wmfko, #2276,
// #2282), and `datum check aliases` listed one applied before (da-sg215,
// #2283). No spec stores a list now: a spec's words are read from its field
// and states (da-oklbf), whose bounds are the writer's fields, so the class
// can no longer arise and those checks went with the list.

/// The field and slug of the row `op` leaves, `after` ([`rows`]), where
/// the slug its effect gives that row is not under that field, `<field>:…`,
/// as every slug datum derives is; with no row, under none. What a writer's
/// bounds refuse (da-rfax1), and what `datum check slugs` lists of an op
/// applied before they did (da-k2o3x): one judgement, as its signer saw it.
fn misplaced(op: &Op, after: Option<&Map<String, Value>>) -> Option<(String, String)> {
    let effect = op.effect.get("create").or_else(|| op.effect.get("set"));
    let slug = effect.and_then(|r| r.get("slug")).and_then(Value::as_str)?;
    let field = after.and_then(|r| r.get("field")).and_then(Value::as_str);
    let placed = field.is_some_and(|f| under(slug, f));
    (!placed).then(|| (field.unwrap_or_default().to_owned(), slug.to_owned()))
}

/// The slug `op`'s effect gives its row, if it gives one, as it is written:
/// a value that is no string is no slug its header can name.
fn given(op: &Op) -> Option<&Value> {
    let effect = op.effect.get("create").or_else(|| op.effect.get("set"));
    effect.and_then(|r| r.get("slug"))
}

/// Whether `slug` is under `field`.
fn under(slug: &str, field: &str) -> bool {
    slug.split_once(':').is_some_and(|(f, _)| f == field)
}

/// Every create of `hid` this copy holds, applied, waiting or refused: the
/// set ownership is judged from, which only grows, so every copy holding
/// the same creates judges alike, in whatever order they came (da-lgvu8).
pub(super) fn creates_of(conn: &Connection, hid: &str) -> Result<Vec<Op>> {
    let mut ops: Vec<Op> = conn
        .prepare_cached("SELECT body FROM ops WHERE hid = ?1 AND applied IN (0, 1, 2)")?
        .query_map([hid], |r| r.get::<_, String>(0))?
        .map(|b| Op::parse(&b?))
        .collect::<Result<_>>()?;
    ops.retain(|o| o.effect.get("create").is_some());
    Ok(ops)
}

/// Every hid that shares a slug with `hid` (da-7piyf): some op of each,
/// applied, waiting or refused, names a slug some op of `hid` names. Read
/// from the ops alone, never from which rows are merged now, which a retime
/// undoes: the set only grows, so every copy holding the same ops reads the
/// same set, in whatever order they came. A purge alone shrinks it, scrubbing
/// the ops it takes, and then `reconsider` judges every refused op again on
/// what is left. A writer's op names the slug it gives its row
/// ([`WRITES_NAMED_SLUG`]), as every honest op does.
pub(super) fn sharing(conn: &Connection, hid: &str) -> Result<BTreeSet<String>> {
    let found = conn
        .prepare_cached(
            "SELECT DISTINCT b.hid FROM ops a JOIN ops b ON b.slug = a.slug
             WHERE a.hid = ?1 AND a.applied IN (0, 1, 2) AND b.applied IN (0, 1, 2)",
        )?
        .query_map([hid], |r| r.get(0))?
        .collect::<rusqlite::Result<BTreeSet<String>>>()?;
    Ok(found.into_iter().chain([hid.to_owned()]).collect())
}

/// Every create of every hid sharing a slug with `hid` ([`sharing`]).
fn entry_creates(conn: &Connection, hid: &str) -> Result<Vec<Op>> {
    let mut creates = Vec::new();
    for h in sharing(conn, hid)? {
        creates.extend(creates_of(conn, &h)?);
    }
    Ok(creates)
}

/// Whether writer op `op` keeps to its own entry, judged from the creates
/// this copy holds, and never by a clock, which a writer sets for itself
/// (da-lgvu8). Its create stands unless a member created its hid too, or it
/// saw another's create of it: a member's entry is never a writer's, and a
/// create made over another's is no create of its own. So a writer forging
/// a create of another writer's entry, saying it saw none, freezes it —
/// neither's edits stand — and is a conflict on each key it gives another
/// value: it takes nothing silently and erases nothing. A writer naming
/// another writer's slug in an op's header, its effect giving none, freezes
/// that entry the same way, its hid sharing the slug ([`sharing`]), refused
/// or not: a second route to the same freeze, and never to a member's entry.
///
/// Any other op stands only where every create of every hid sharing a slug
/// with its own is its own ([`sharing`]; da-7piyf, vividn, 2026-12-02: «the
/// merge happens, but you assume ownership of the data»): a writer's create
/// at a member's entry's slug is one entry with it, as one instant logged
/// twice is, and the member's, so the writer's edits of its own hid, which
/// would stand on that entry, are refused, made before the merge or after,
/// and after either row moves away. Both sets only grow, so every copy
/// holding the same ops judges alike in any arrival order.
fn owns(conn: &Connection, chain: &Chain, op: &Op) -> Result<bool> {
    let writer = |o: &Op| {
        chain
            .member(&o.endpoint)
            .is_some_and(|m| m.role_at(&o.hlc, o.seq) == Role::Writer)
    };
    let mine = |c: &Op| c.endpoint == op.endpoint;
    Ok(if op.effect.get("create").is_some() {
        !creates_of(conn, &op.hid)?
            .iter()
            .any(|c| !mine(c) && (!writer(c) || op.saw(c)))
    } else {
        let creates = entry_creates(conn, &op.hid)?;
        !creates.is_empty() && creates.iter().all(mine)
    })
}

/// Why this copy may not sign the change that left `post`, if it may not:
/// a reader's or a departing copy's, or a writer's past its bounds, judged
/// as of now, the latest role, which sorts after every HLC. An entry with no
/// op is this copy's own, which the chain never saw: the baseline `emit`
/// signs for it is the create every copy's fold reads as the writer's.
pub(super) fn may_sign(
    conn: &Connection,
    ep: &Endpoint,
    pre: Option<&Entry>,
    post: &Entry,
    hid: &Hid,
) -> Result<()> {
    if let Some(why) = read_only(conn, ep)? {
        return Err(DatumError::Other(why.into()));
    }
    let pending = joining(conn)?;
    if !own_alone(conn, ep)? && pending.is_none() {
        return Ok(());
    }
    let chain = Chain::load(conn)?;
    let Some(m) = judged_as(&chain, &ep.id, pending)? else {
        return Ok(());
    };
    judged(conn, &m, &ep.id, pre, post, hid)?.map_err(DatumError::Other)
}

/// Why this copy may not sign a `restore` op, if it may not: a writer's,
/// which every copy's fold refuses ([`WRITES_NO_RESTORE`]).
pub(super) fn may_restore(conn: &Connection, ep: &Endpoint) -> Result<()> {
    let chain = Chain::load(conn)?;
    match judged_as(&chain, &ep.id, joining(conn)?)? {
        Some(m) if m.role() == Role::Writer => Err(DatumError::Other(format!(
            "this copy is {WRITES_NO_RESTORE}{}",
            fix(WRITES_NO_RESTORE)
        ))),
        _ => Ok(()),
    }
}

/// The join this copy is still trying, if any: one a member refused for
/// good joins nothing, and judges nothing.
fn joining(conn: &Connection) -> Result<Option<join::PendingJoin>> {
    Ok(join::pending(conn)?.filter(|j| j.refused.is_none()))
}

/// The member this copy, `me`, is judged as: the chain's record of it, else,
/// while its join is pending, what the ticket says it joins as (da-8jd6s),
/// so a writer's refusal reads the same before its first sync as after. A
/// reader's ticket refuses every write, as the reader's record does.
fn judged_as(
    chain: &Chain,
    me: &str,
    pending: Option<join::PendingJoin>,
) -> Result<Option<Member>> {
    if let Some(m) = chain.member(me) {
        return Ok(Some(m.clone()));
    }
    let Some(join) = pending else {
        return Ok(None);
    };
    let role = join
        .role
        .as_deref()
        .and_then(Role::parse)
        .unwrap_or(Role::Member);
    if !role.writes() {
        return Err(DatumError::Other(READ_ONLY.into()));
    }
    let fields: Option<BTreeSet<String>> = join.fields.map(|f| f.into_iter().collect());
    let filter = fields.map(|f| Filter {
        fields: Some(f),
        of: 0,
        window: None,
        specs: false,
    });
    Ok(Some(Member {
        endpoint: me.into(),
        roles: vec![Step {
            hlc: String::new(),
            seq: None,
            role,
            filter: filter.clone(),
            any_entry: false,
        }],
        filter,
        ..Default::default()
    }))
}

/// Why writer `me`, judged as `m`, may not sign `post`, `pre` the row
/// before it, in `may_sign`'s words, if it may not.
fn judged(
    conn: &Connection,
    m: &Member,
    me: &str,
    pre: Option<&Entry>,
    post: &Entry,
    hid: &Hid,
) -> Result<std::result::Result<(), String>> {
    // An entry with no create here is this copy's own.
    let own = || {
        let creates = entry_creates(conn, hid.as_str())?;
        Ok(creates.iter().all(|c| c.endpoint == me))
    };
    let after = row(post);
    let field = belongs_to(&after);
    Ok(bounds(
        Some(m),
        "~",
        i64::MAX,
        field.as_deref(),
        meta(&post.field),
        || {
            Ok(match () {
                _ if !under(&post.slug.0, &post.field) => Err(WRITES_OWN_SLUG),
                _ if retakes(pre.map(row).as_ref(), Some(&after)) => Err(WRITES_NO_WORDS),
                _ if redated(pre.map(row).as_ref(), Some(&after))
                    && !entry_creates(conn, hid.as_str())?
                        .iter()
                        .all(|c| c.endpoint == me) =>
                {
                    Err(WRITES_NO_CREATE_TIME)
                }
                _ => Ok(()),
            })
        },
        own,
    )?
    .map_err(|why| format!("this copy is {why}{}", fix(&why))))
}

/// What lets a writer write what `why` refused, said after it on the writer's
/// own copy, which the person who made its code reads (da-esct2).
fn fix(why: &str) -> &'static str {
    match why {
        WRITES_OWN => "; another's takes a code made with --any-entry",
        WRITES_NO_META => "; a member writes it",
        WRITES_NO_RESTORE => "; a member restores it",
        WRITES_NO_WORDS => "; a member sets it",
        _ if why.starts_with(WRITES_FIELDS) => "; a code whose --fields name it writes it",
        _ => "",
    }
}

impl Db {
    /// Where this copy is a writer in its sync chain, why it may not sign
    /// an entry, in `may_sign`'s words, if it may not (da-vspq5): a path
    /// that writes rows with no op, as `import` does, judges each before it
    /// writes, since the baseline signed for it later is refused by every
    /// other copy. None for a copy that is no writer, or in no chain. A
    /// reader's or a departing copy's is refused whole, as a log of it is,
    /// since its rows would sync nowhere (da-xe39u).
    #[allow(clippy::type_complexity)]
    pub fn sync_writer_bounds(
        &self,
    ) -> Result<Option<Box<dyn Fn(&Entry) -> Result<Option<String>> + '_>>> {
        let conn = self.conn();
        let chain = Chain::load(conn)?;
        let pending = joining(conn)?;
        if !chain.exists() && pending.is_none() {
            return Ok(None);
        }
        let ep = endpoint(conn)?;
        if let Some(why) = read_only(conn, &ep)? {
            return Err(DatumError::Other(why.into()));
        }
        let me = ep.id;
        let m = judged_as(&chain, &me, pending)?;
        let writer = m.filter(|m| m.role_at("~", i64::MAX) == Role::Writer);
        Ok(writer.map(|m| {
            Box::new(move |e: &Entry| {
                let pre = fetch_by_hid(conn, e.hid.as_str())?;
                Ok(judged(conn, &m, &me, pre.as_ref(), e, &e.hid)?.err())
            }) as Box<dyn Fn(&Entry) -> Result<Option<String>>>
        }))
    }
}

/// An applied op a writer signed that put its row at a slug under another
/// field (da-k2o3x): what [`misplaced`] refuses since da-rfax1, held by a copy
/// that applied it before. Only a create or a slug move coming to its entry
/// judges an applied op again (da-7piyf), so such a takeover stands until one
/// does, and only the ops show it: at an earlier create time the
/// writer's hid keeps the identity while the row shows the member's alias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Misplaced {
    pub hid: String,
    /// The row it shows in: the hid's `superseded_by`, else its own.
    pub row: String,
    /// The writer, whose signature the op carries.
    pub endpoint: String,
    pub seq: i64,
    /// The field of the row it left, as its signer saw it ([`rows`]), and
    /// the slug its effect gave it.
    pub field: String,
    pub slug: String,
}

impl Db {
    /// [`Misplaced`] ops of the entries `hids`; none at all in a chain
    /// that never had a writer.
    pub fn sync_writer_misplaced(&self, hids: &[String]) -> Result<Vec<Misplaced>> {
        let conn = self.conn();
        let Some(chain) = had_writer(conn)? else {
            return Ok(Vec::new());
        };
        let mut found = Vec::new();
        for (hid, op) in writers_applied(conn, &chain, hids)? {
            let Some((field, slug)) = misplaced(&op, rows(conn, &op)?.as_ref()) else {
                continue;
            };
            let row: Option<String> = (conn
                .prepare_cached("SELECT superseded_by FROM entries WHERE hid = ?1")?)
            .query_row([&hid], |r| r.get(0))
            .optional()?
            .flatten();
            found.push(Misplaced {
                row: row.unwrap_or_else(|| hid.clone()),
                hid,
                endpoint: op.endpoint,
                seq: op.seq,
                field,
                slug,
            });
        }
        Ok(found)
    }
}

/// The chain, where it ever had a writer.
fn had_writer(conn: &Connection) -> Result<Option<Chain>> {
    let chain = Chain::load(conn)?;
    let writer = |m: &Member| m.roles.iter().any(|s| s.role == Role::Writer);
    Ok(chain.members.iter().any(writer).then_some(chain))
}

/// The applied ops of `hids` in `chain` each signed while its endpoint was
/// a writer, with its hid. Nothing re-judges an applied op, so what a
/// writer's bounds refuse since a build stands where a copy applied it
/// before.
fn writers_applied(conn: &Connection, chain: &Chain, hids: &[String]) -> Result<Vec<(String, Op)>> {
    let mut ops = conn.prepare_cached("SELECT body FROM ops WHERE hid = ?1 AND applied = 1")?;
    let mut found = Vec::new();
    for hid in hids {
        for body in ops.query_map([hid], |r| r.get::<_, String>(0))? {
            let op = Op::parse(&body?)?;
            let by_writer = (chain.member(&op.endpoint))
                .is_some_and(|m| m.role_at(&op.hlc, op.seq) == Role::Writer);
            if by_writer {
                found.push((hid.clone(), op));
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A writer's invite says what it writes.
    #[test]
    fn a_writers_invite_says_what_it_writes() {
        let said = |f: &[&str]| writes_said(&f.iter().map(|f| f.to_string()).collect::<Vec<_>>());
        assert_eq!(said(&["mood", "tea"]), "«mood», «tea», its own entries");
        assert_eq!(said(&[]), "its own entries, of any field");
    }
}
