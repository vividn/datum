//! A writer's bounds (da-mogvf, vividn, 2026-11-12: «Both limits»): a
//! writer (da-o5o6m) writes only its filter's fields, where it names any,
//! and a spec of one of them, since a first log writes its field's spec; no
//! alias or other entry about the database; and changes only an entry whose
//! create is its own. Every copy's fold refuses the rest as it refuses a
//! reader's op, and the writer's own copy refuses it as it is typed.

use rusqlite::{Connection, OptionalExtension};
use serde_json::{Map, Value};

use std::collections::BTreeSet;

use super::chain::{Chain, Filter, Member, Role, Step};
use super::{
    belongs_to, endpoint, fetch_by_hid, fold, join, ops_of, own_alone, read_only, row, Endpoint,
    Op, READ_ONLY,
};
use crate::action::Action;
use crate::db::{is_meta_field, Db, SPEC_FIELD};
use crate::entry::Entry;
use crate::error::{DatumError, Result};
use crate::field_spec::VERB_CHOICES;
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

/// Why a writer's spec carrying aliases its spec does not derive is refused:
/// a reader runs a spec's `derived_aliases` as written, so any word no one
/// had claimed would run the writer's command (da-wmfko).
const WRITES_DERIVED: &str = "a writer in the sync chain: a spec it writes carries only aliases \
     of the forms datum derives, each logging to the spec's own field";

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
/// at a slug not under its own field ([`misplaced`]), or a spec carrying
/// aliases its spec does not derive ([`derived`]); and `own()` whether the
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
    let member = chain.member(&op.endpoint);
    if op.kind == "restore" && member.is_some_and(|m| m.role_at(&op.hlc, op.seq) == Role::Writer) {
        return Ok(Err(WRITES_NO_RESTORE.into()));
    }
    let (before, after) = rows(conn, op)?;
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
                _ if !derived(before.as_ref(), after.as_ref()) => Err(WRITES_DERIVED),
                _ => Ok(()),
            })
        },
        || owns(conn, chain, op),
    )
}

/// The rows of `op`'s entry before it and after it, as its signer saw them:
/// none and its create, or the fold of the ops of the entry it saw and its
/// edit folded over them. Never its header's `field`, which its signer
/// writes as it likes (da-km3bq): judged by it, a writer of «coffee»
/// created a «tea» row by saying «coffee».
#[allow(clippy::type_complexity)]
fn rows(
    conn: &Connection,
    op: &Op,
) -> Result<(Option<Map<String, Value>>, Option<Map<String, Value>>)> {
    if let Some(Value::Object(c)) = op.effect.get("create") {
        return Ok((None, Some(c.clone())));
    }
    let mut seen = ops_of(conn, &op.hid)?;
    seen.retain(|o| op.saw(o));
    let before = fold(&seen, None);
    seen.push(op.clone());
    Ok((before, fold(&seen, None)))
}

/// Whether a spec row `after` carries the derived aliases it carried
/// `before`, or else only aliases of the forms datum derives, each logging
/// to the spec's own field ([`derivable`]), and none under `no_autoalias`,
/// whose list is the person's (da-wmfko). Any other row passes. A reader
/// runs the list as written, so a writer's own words would run as commands
/// wherever no one had claimed them. Judged by shape from the spec's own
/// data, never by equality with what this build derives, which has changed
/// from build to build: an honest writer's spec reads alike on every copy.
/// The list it carried before is one a member wrote or this check passed,
/// so keeping it gives a writer nothing: an `--any-entry` writer may edit a
/// member's spec and leave the member's own list.
fn derived(before: Option<&Map<String, Value>>, after: Option<&Map<String, Value>>) -> bool {
    underived(before, after).is_none()
}

/// The aliases of spec row `after` that [`derived`] refuses, each its name
/// and its expansion, if it refuses the row: every alias under
/// `no_autoalias` or on a spec naming no field, else each not
/// [`derivable`]; a list that is neither null nor an array is one, named
/// `derived_aliases`. What a writer's bounds refuse (da-wmfko), and what
/// `datum check aliases` lists of an op applied before they did (da-sg215).
fn underived(
    before: Option<&Map<String, Value>>,
    after: Option<&Map<String, Value>>,
) -> Option<Vec<(String, String)>> {
    let spec_data = |r: Option<&Map<String, Value>>| {
        r.filter(|r| r.get("field").and_then(Value::as_str) == Some(SPEC_FIELD))
            .and_then(|r| r.get("data"))
            .cloned()
    };
    let data = spec_data(after)?;
    let list = |d: &Value| d.get("derived_aliases").cloned().unwrap_or_default();
    if spec_data(before).is_some_and(|b| list(&b) == list(&data)) {
        return None;
    }
    let field = data.get("field").and_then(Value::as_str);
    let states = data.get("allowed_states").and_then(Value::as_array);
    let states: Vec<&str> = states
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let off = data.get("no_autoalias").and_then(Value::as_bool) == Some(true);
    let said = |d: &Value| {
        let text = |k: &str| d.get(k).and_then(Value::as_str).map(str::to_owned);
        (
            text("state").unwrap_or_default(),
            text("expands_to").unwrap_or_else(|| d.to_string()),
        )
    };
    let found: Vec<_> = match list(&data) {
        Value::Null => return None,
        Value::Array(a) => (a.iter())
            .filter(|d| off || field.is_none_or(|f| !derivable(d, f, &states)))
            .map(said)
            .collect(),
        other => vec![("derived_aliases".into(), other.to_string())],
    };
    (!found.is_empty()).then_some(found)
}

/// Whether `d` is a derived alias of one of the forms datum derives for the
/// spec of `field` with `states`, each logging to `field` alone: its own
/// word, `<field>` → `<a spec's verb> <field>`, the verb spelled as
/// `regenerate_derived_aliases` spells it (a `note` field's too), a
/// built-in command, so the expansion is one step: `On`, `RECORD` or `all
/// day` would be looked up as an alias again (da-puq0f); `<field>e` →
/// `end <field>`; a state's, `<s>` → `switch <field> <s>`. Neither the field nor a state
/// may read as a flag, `--db=…` among them, a number such as `-1` aside. A
/// new kind of derived alias is a
/// new form here, which every copy must hold before a writer signs it;
/// `regenerate_passes` fails until it is.
fn derivable(d: &Value, field: &str, states: &[&str]) -> bool {
    let name = d.get("state").and_then(Value::as_str);
    let to = d.get("expands_to").and_then(Value::as_str);
    let (Some(name), Some(to)) = (name, to) else {
        return false;
    };
    // A word a log line reads as a flag, not as its field or its state.
    let flag = |t: &str| {
        t.strip_prefix('-')
            .is_some_and(|n| !n.starts_with(|c: char| c.is_ascii_digit()))
    };
    if flag(field) {
        return false;
    }
    let to = datum_parse::shell_split(to);
    match to.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [verb, f] if name == field => {
            let verbs = VERB_CHOICES.iter().chain([&Action::Note]);
            f == field && verbs.map(Action::to_string).any(|v| v == verb)
        }
        ["end", f] => f == field && name == format!("{field}e"),
        ["switch", f, s] => f == field && name == s && states.contains(&s) && !flag(s),
        _ => false,
    }
}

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
                _ if !derived(pre.map(row).as_ref(), Some(&after)) => Err(WRITES_DERIVED),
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
            let Some((field, slug)) = misplaced(&op, rows(conn, &op)?.1.as_ref()) else {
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

/// An applied op a writer signed that left a spec carrying aliases its spec
/// does not derive (da-sg215): what [`underived`] refuses since da-wmfko,
/// held by a copy that applied it before. A reader runs a spec's list as
/// written, so such an alias still runs the writer's command wherever no
/// one claims its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Underived {
    pub hid: String,
    /// The writer, whose signature the op carries.
    pub endpoint: String,
    pub seq: i64,
    /// The field the spec it left specifies, as its signer saw it.
    pub field: String,
    /// Each alias refused, its name and its expansion.
    pub aliases: Vec<(String, String)>,
}

impl Db {
    /// [`Underived`] ops of every spec entry, a deleted one's too; none at
    /// all in a chain that never had a writer.
    pub fn sync_writer_underived(&self) -> Result<Vec<Underived>> {
        let conn = self.conn();
        let Some(chain) = had_writer(conn)? else {
            return Ok(Vec::new());
        };
        let hids: Vec<String> = conn
            .prepare_cached("SELECT hid FROM entries WHERE field = ?1")?
            .query_map([SPEC_FIELD], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut found = Vec::new();
        for (hid, op) in writers_applied(conn, &chain, &hids)? {
            let (before, after) = rows(conn, &op)?;
            let Some(aliases) = underived(before.as_ref(), after.as_ref()) else {
                continue;
            };
            let field = after.as_ref().and_then(belongs_to).unwrap_or_default();
            found.push(Underived {
                hid,
                endpoint: op.endpoint,
                seq: op.seq,
                field,
                aliases,
            });
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field_spec::FieldSpec;

    /// Every list this build derives is of the forms a writer's spec may
    /// carry ([`derivable`]), and so is one an older build derived: a
    /// never-false field's `<field>e` (before 2a38523f8). A new kind of
    /// derived alias fails here until `derivable` holds it.
    #[test]
    fn regenerate_passes() {
        let row = |spec: &FieldSpec| {
            let mut r = Map::new();
            r.insert("field".into(), SPEC_FIELD.into());
            r.insert("data".into(), serde_json::to_value(spec).unwrap());
            r
        };
        let mut specs = vec![];
        for verb in [
            Action::Occur,
            Action::Start,
            Action::Switch,
            Action::Add,
            Action::Note,
            Action::AllDay,
        ] {
            for field in ["mood", "tea time"] {
                let mut spec = FieldSpec::new(field, verb);
                spec.allowed_states = Some(vec!["happy".into(), "very sad".into(), "-1".into()]);
                specs.push(spec.clone());
                spec.never_false = true;
                specs.push(spec.clone());
                spec.no_autoalias = true;
                specs.push(spec);
            }
        }
        for mut spec in specs {
            spec.regenerate_derived_aliases();
            assert!(derived(None, Some(&row(&spec))), "{spec:?}");
        }
        let mut old = FieldSpec::new("env", Action::Switch);
        old.never_false = true;
        old.regenerate_derived_aliases();
        old.derived_aliases.push(crate::field_spec::DerivedAlias {
            name: "enve".into(),
            expands_to: "end env".into(),
            kind: crate::field_spec::DerivedAliasKind::TerminalEnd,
        });
        assert!(derived(None, Some(&row(&old))));
    }

    /// A spec's own word expands to a verb only as datum spells it: a
    /// synonym or another case is no built-in command, and would be looked
    /// up as an alias again (da-puq0f).
    #[test]
    fn its_own_word_is_spelled_as_derived() {
        let bare = |to: &str| {
            derivable(
                &serde_json::json!({"state": "coffee", "expands_to": to}),
                "coffee",
                &[],
            )
        };
        for to in ["occur", "start", "switch", "add", "note", "allday"] {
            assert!(bare(&format!("{to} coffee")), "{to}");
        }
        for to in [
            "On",
            "on",
            "moment",
            "RECORD",
            "Occur",
            "stop",
            "block",
            "'all day'",
        ] {
            assert!(!bare(&format!("{to} coffee")), "{to}");
        }
    }

    /// A writer's invite says what it writes.
    #[test]
    fn a_writers_invite_says_what_it_writes() {
        let said = |f: &[&str]| writes_said(&f.iter().map(|f| f.to_string()).collect::<Vec<_>>());
        assert_eq!(said(&["mood", "tea"]), "«mood», «tea», its own entries");
        assert_eq!(said(&[]), "its own entries, of any field");
    }
}
