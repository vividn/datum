//! One catch-up split over every peer in a session with this copy
//! (da_vyivb6v4). A relay may limit what each peer sends (docs/dev/relay-speed.md),
//! and each used to send the same ops.
//!
//! A chunk is a place in the ops past one vector, `base`, lowest HLC first:
//! peers holding the same ops cut them alike. A session takes the next chunk
//! as it ends its last, sized by how fast that came, so the faster peer
//! brings more, and nobody measures anyone. One come early waits in memory
//! and all apply in order: ops held in the database are read again at every
//! apply. One lost with its session goes to another, and once none is left,
//! or a [`round`](super::round) waits, a session asks for one on its way for
//! longer than it would take itself, so the slowest is waited for by no one.
//!
//! Peers that hold not quite the same ops cut a few apart, and what is missing
//! between two chunks holds up all after it: they wait while a small request
//! by this copy's own vector brings it ([`HOLE`]).
//!
//! None of it is relied on: once nothing is on its way the next request is by
//! this copy's own vector again, which brings whatever the chunks did not,
//! as from peers that hold different ops.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{ahead, Vector};

/// The least ops worth a chunk of their own, and a hole's first request,
/// which doubles up to [`HOLES`]: past that, it is left to the next request by
/// the vector.
const HOLE: usize = 64;
const HOLES: usize = 1024;

/// A chunk's request: past `base`, all but the `skip` lowest by HLC,
/// [`Ask::round`](super::Ask) of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub base: Vector,
    pub skip: usize,
}

/// What a session asks its peer for next.
#[derive(Debug, PartialEq)]
pub enum Next {
    /// So many ops by this copy's own vector, or a [`Part`] of them.
    Ask(Option<Part>, usize),
    /// Nothing yet: another session brings what is left, or applies it.
    Wait,
}

/// Where it begins past `base`, and its length.
type Chunk = (usize, usize);

#[derive(Default)]
struct Session {
    /// The chunk it last asked for, and whether that is on its way.
    chunk: Option<Chunk>,
    out: bool,
    /// When it asked, and how long its last chunk took an op.
    asked: Duration,
    pace: Duration,
    /// The chunks its peer was asked for of this `base`.
    tried: BTreeSet<usize>,
    /// Its peer holds no more past this `base`.
    ended: bool,
    /// The ops it brought that applied since [`Split::credit`] was read.
    credit: usize,
}

/// One copy's catch-up, over its open sessions.
#[derive(Default)]
pub struct Split {
    ids: u64,
    /// Every session's peer since the first opened, the ended ones' too.
    labels: BTreeMap<u64, String>,
    open: BTreeMap<u64, Session>,
    base: Vector,
    /// Where the next chunk begins, and up to where all have applied.
    next: usize,
    at: usize,
    /// Chunks whose session ended, or whose peer lacked some of it.
    lost: Vec<Chunk>,
    /// By place, the chunks here and not applied: who brought each, its length
    /// and its lines, more where a word came too or HLCs tie at its end.
    here: BTreeMap<usize, (u64, usize, Vec<String>)>,
    /// Who applies the chunk at `at`, and its length.
    applying: Option<(u64, usize)>,
    /// The ops this copy holds waiting, as last applied, and the fewest since
    /// the first chunk: more, and one is missing.
    pub holds: usize,
    held: Option<usize>,
    /// How many ops to ask for to find it, who asks, and who could not bring it.
    hole: Option<usize>,
    filling: Option<u64>,
    missed: BTreeSet<u64>,
    /// The time now, by any clock.
    pub now: Duration,
    /// How often a chunk was let go: a session waiting looks again.
    pub freed: usize,
    /// The ops applied since the first session opened, of how many, and
    /// how many there were at `base`.
    pub done: usize,
    pub of: usize,
    at_base: usize,
}

impl Split {
    pub fn open(&mut self, label: &str) -> u64 {
        if self.open.is_empty() {
            *self = Split {
                ids: self.ids,
                ..Split::default()
            };
        }
        self.ids += 1;
        self.open.insert(self.ids, Session::default());
        self.labels.insert(self.ids, label.into());
        self.ids
    }

    /// Log each op refused, `whys`, as from the peer of session `by`, open or
    /// ended, which sent it: the first for the report of session `id`, which
    /// applied it, and names that peer where it is another's.
    pub fn refused(&self, id: u64, by: u64, whys: &[String]) -> Option<String> {
        let from = self.labels.get(&by).map_or("", String::as_str);
        for why in whys {
            eprintln!("refused from {from}: {why}");
        }
        whys.first().map(|why| match by == id {
            true => why.clone(),
            false => format!("{why}, from {from}"),
        })
    }

    pub fn close(&mut self, id: u64) {
        self.freed += 1;
        let s = self.open.remove(&id);
        if let Some(chunk) = s.filter(|s| s.out).and_then(|s| s.chunk) {
            self.lose(chunk.0, chunk);
        }
        self.filling.take_if(|f| *f == id);
        if let Some((_, len)) = self.applying.take_if(|a| a.0 == id) {
            self.lost.push((self.at, len));
        }
    }

    /// The chunks on their way that are still wanted, lowest first.
    fn out(&self) -> BTreeSet<Chunk> {
        let out = self.open.values().filter(|s| s.out);
        out.filter_map(|s| s.chunk)
            .filter(|c| c.0 >= self.at && !self.here.contains_key(&c.0))
            .collect()
    }

    /// `rest` of the chunk at `skip` goes to another session, unless one
    /// brings that chunk, or did.
    fn lose(&mut self, skip: usize, rest: Chunk) {
        let brought = skip < self.at || self.here.contains_key(&skip);
        if !brought && self.out().iter().all(|c| c.0 != skip) {
            self.lost.push(rest);
        }
    }

    /// What session `id` asks for, at most `n` ops: `mine` is this copy's
    /// vector, `theirs` its peer's as last heard, and `splits` whether that
    /// peer reads a [`Part`].
    pub fn next(
        &mut self,
        id: u64,
        mine: &Vector,
        theirs: Option<&Vector>,
        n: usize,
        splits: bool,
    ) -> Next {
        let mut s = self.open.remove(&id).unwrap_or_default();
        (s.chunk, s.out) = (None, false);
        let out = self.out();
        // Another's chunk may bring it all, but not to a peer that has none.
        let behind = theirs.is_none_or(|t| ahead(t, mine) > 0);
        if !behind || !splits {
            self.missed.insert(id);
        }
        if self.missed.contains(&id) && self.open.keys().all(|o| self.missed.contains(o)) {
            self.filled_in();
        }
        let still = out.is_empty() && self.applying.is_none() && self.hole.is_none();
        let idle = still && self.here.is_empty();
        if !behind || !splits && !idle {
            self.open.insert(id, s);
            return Next::Ask(None, n);
        }
        if let (Some(few), None, false) = (self.hole, self.filling, self.missed.contains(&id)) {
            self.filling = Some(id);
            self.open.insert(id, s);
            return Next::Ask(None, few);
        }
        let waiting: usize = self.here.values().map(|h| h.2.len()).sum();
        let ended = s.ended && self.open.values().all(|o| o.ended);
        s.chunk = if let Some(i) = self.lost.iter().position(|_| !s.ended) {
            Some(self.lost.remove(i))
        } else if idle || still && ended {
            // All that came has applied: from this copy's own vector again.
            (self.base, self.next, self.at) = (mine.clone(), n, 0);
            self.at_base = self.done;
            self.lost.clear();
            self.here.clear();
            for o in self.open.values_mut().chain([&mut s]) {
                (o.ended, o.out, o.tried) = Default::default();
            }
            Some((0, n))
        } else if !s.ended && waiting < super::round() {
            // The last ops are shared out, so the sessions end together.
            let left = theirs.map_or(0, |t| ahead(t, &self.base) as usize);
            let share = left.saturating_sub(self.next).div_ceil(self.open.len() + 1);
            let n = match self.open.is_empty() || share == 0 {
                true => n,
                false => n.min(share.max(HOLE)),
            };
            // What waits, or is on its way, is lost with this copy: with
            // this, no more than a round a session, but for chunks asked for
            // twice. So the last before the limit may be under a HOLE.
            let n = n.min(super::round() - waiting);
            self.next += n;
            Some((self.next - n, n))
        } else {
            let late = |c: &Chunk| {
                let asked = self.open.values().filter(|o| o.out && o.chunk == Some(*c));
                let since = asked.map(|o| o.asked).min().unwrap_or_default();
                self.now.saturating_sub(since) >= s.pace * c.1 as u32
            };
            out.into_iter().find(|c| !s.tried.contains(&c.0) && late(c))
        };
        (s.out, s.asked) = (s.chunk.is_some(), self.now);
        s.tried.extend(s.chunk.map(|c| c.0));
        let chunk = s.chunk;
        self.open.insert(id, s);
        match chunk {
            None => Next::Wait,
            Some((0, n)) if self.base == *mine => Next::Ask(None, n),
            Some((skip, n)) => {
                let base = self.base.clone();
                Next::Ask(Some(Part { base, skip }), n)
            }
        }
    }

    /// `ops` came to session `id`, whose peer's vector is `theirs`: its chunk
    /// waits its [`turn`](Split::turn), and what is of no chunk comes back, to
    /// apply now. A chunk short of its length says the peer holds no more only
    /// where that is all its vector counts, or none came: ops whose HLC ties
    /// with the last before a chunk went with that one.
    pub fn came(&mut self, id: u64, ops: Vec<String>, theirs: &Vector) -> Option<Vec<String>> {
        let n = ops.len();
        let s = self.open.get_mut(&id)?;
        let out = std::mem::take(&mut s.out);
        let Some((skip, len)) = s.chunk else {
            self.of = self.of.max(self.done + n);
            return Some(ops);
        };
        let past = ahead(theirs, &self.base) as usize;
        s.ended |= n == 0 || n < len && skip + n >= past;
        if n > 0 {
            s.pace = self.now.saturating_sub(s.asked) / n as u32;
        }
        self.freed += 1;
        // Another brought it first, or the base it was of is gone.
        if !out || skip < self.at || self.here.contains_key(&skip) {
            return None;
        }
        // Its peer lacks some of a chunk another brings whole.
        if n < len && self.out().iter().any(|c| c.0 == skip) {
            return None;
        }
        let all = self.at_base + past;
        if n < len && self.next == skip + len {
            self.next = skip + n;
        } else if n < len {
            self.lose(skip, (skip + n, len - n));
        }
        if n > 0 {
            self.here.insert(skip, (id, n.min(len), ops));
        }
        let alone = self.out().is_empty() && self.lost.is_empty();
        self.of = match n < len && alone {
            true => self.done + self.here.values().map(|h| h.2.len()).sum::<usize>(),
            false => self.of.max(all).max(self.done + n),
        };
        None
    }

    /// The next chunk to apply, with who brought it, if it is here and no
    /// other session applies: `id` then does, and says [`applied`](Split::applied).
    pub fn turn(&mut self, id: u64) -> Option<(u64, Vec<String>)> {
        if self.applying.is_some() || self.hole.is_some() {
            return None;
        }
        let (by, len, ops) = self.here.remove(&self.at)?;
        self.applying = Some((id, len));
        Some((by, ops))
    }

    pub fn applied(&mut self) {
        self.freed += 1;
        self.at += self.applying.take().map_or(0, |a| a.1);
        let held = *self.held.get_or_insert(self.holds);
        self.held = Some(held.min(self.holds));
        if self.holds > held {
            self.hole = Some(HOLE);
        }
    }

    /// The `n` ops session `id` asked for by the vector have applied: what
    /// waited has too, or it asks for more, or another does.
    pub fn filled(&mut self, id: u64, n: usize) {
        let Some(few) = self.hole.filter(|_| self.filling == Some(id)) else {
            return;
        };
        self.freed += 1;
        self.filling = None;
        if self.held.is_some_and(|h| self.holds <= h) {
            self.filled_in();
        } else if n < few || few >= HOLES {
            self.missed.insert(id);
        } else {
            self.hole = Some(2 * few);
        }
    }

    /// No hole now, or none that anyone here can fill.
    fn filled_in(&mut self) {
        if self.hole.take().is_some() {
            self.held = Some(self.holds);
        }
        self.missed.clear();
    }

    /// `n` of the ops session `by` brought applied.
    pub fn brought(&mut self, by: u64, n: usize) {
        if let Some(s) = self.open.get_mut(&by) {
            s.credit += n;
        }
    }

    /// How many of what session `id` brought applied since this was read.
    pub fn credit(&mut self, id: u64) -> usize {
        let s = self.open.get_mut(&id);
        s.map_or(0, |s| std::mem::take(&mut s.credit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(n: i64) -> Vector {
        [("e".to_string(), n)].into()
    }

    fn part(base: i64, skip: usize, n: usize) -> Next {
        let base = at(base);
        Next::Ask(Some(Part { base, skip }), n)
    }

    fn ops(n: usize) -> Vec<String> {
        vec![String::new(); n]
    }

    /// Apply every chunk whose turn it is; how many ops they held.
    fn apply(s: &mut Split, id: u64) -> usize {
        let mut n = 0;
        while let Some((_, ops)) = s.turn(id) {
            n += ops.len();
            s.done += ops.len();
            s.applied();
        }
        n
    }

    /// The peer that comes back first takes the next chunk, each waits for those before it, and the last still on its
    /// way is asked of the one with nothing left to do.
    #[test]
    fn a_faster_peer_brings_more_and_takes_the_slow_ones_last_chunk() {
        let mut s = Split::default();
        let (slow, fast) = (s.open(""), s.open(""));
        let theirs = at(40);
        assert_eq!(s.next(slow, &at(0), None, 10, true), Next::Ask(None, 10));
        for skip in [10, 20, 30] {
            let next = s.next(fast, &at(0), Some(&theirs), 10, true);
            assert_eq!(next, part(0, skip, 10));
            assert_eq!(s.came(fast, ops(10), &theirs), None);
            assert_eq!((s.of, apply(&mut s, fast)), (40, 0));
        }
        let next = s.next(fast, &at(0), Some(&theirs), 10, true);
        assert_eq!(next, part(0, 40, 10));
        s.came(fast, ops(0), &theirs);
        let next = s.next(fast, &at(0), Some(&theirs), 10, true);
        assert_eq!(next, Next::Ask(None, 10));
        s.came(fast, ops(10), &theirs);
        assert_eq!((apply(&mut s, fast), s.done, s.of), (40, 40, 40));
        // The slow one's comes late, and is dropped.
        assert_eq!(s.came(slow, ops(10), &theirs), None);
        assert_eq!(apply(&mut s, slow), 0);
        for id in [slow, fast] {
            let next = s.next(id, &at(40), Some(&theirs), 10, true);
            assert_eq!(next, Next::Ask(None, 10));
        }
    }

    /// A session that ends leaves its chunk to the next to ask, one on its way or one it was applying.
    #[test]
    fn a_lost_chunk_goes_to_another_peer() {
        for applying in [false, true] {
            let mut s = Split::default();
            let (a, b) = (s.open(""), s.open(""));
            let theirs = at(100);
            s.next(a, &at(0), Some(&theirs), 10, true);
            let next = s.next(b, &at(0), Some(&theirs), 10, true);
            assert_eq!(next, part(0, 10, 10));
            if applying {
                s.came(a, ops(10), &theirs);
                assert!(s.turn(a).is_some());
            }
            s.close(a);
            s.came(b, ops(10), &theirs);
            assert_eq!(apply(&mut s, b), 0);
            let next = s.next(b, &at(0), Some(&theirs), 10, true);
            assert_eq!(next, Next::Ask(None, 10));
            s.came(b, ops(10), &theirs);
            assert_eq!(apply(&mut s, b), 20);
        }
    }

    /// A peer that holds less waits and asks nothing twice; what it lacked is another's to bring.
    #[test]
    fn a_peer_holding_less_waits_and_the_other_brings_the_rest() {
        let mut s = Split::default();
        let (more, less) = (s.open(""), s.open(""));
        s.next(more, &at(0), None, 10, true);
        s.next(less, &at(0), None, 10, true);
        s.came(less, ops(0), &at(5));
        let next = s.next(less, &at(0), Some(&at(5)), 10, true);
        assert_eq!(next, Next::Ask(None, 10));
        s.came(less, ops(5), &at(5));
        assert_eq!(apply(&mut s, less), 0);
        let next = s.next(less, &at(0), Some(&at(5)), 10, true);
        assert_eq!(next, Next::Wait);
        s.came(more, ops(10), &at(30));
        assert_eq!(apply(&mut s, more), 10);
        let next = s.next(more, &at(10), Some(&at(30)), 10, true);
        assert_eq!(next, Next::Ask(None, 10));
    }

    /// No more than a round waits for a chunk: then the one that blocks is asked for.
    #[test]
    fn a_peer_far_ahead_asks_for_the_chunk_that_blocks() {
        let mut s = Split::default();
        let (stuck, fast) = (s.open(""), s.open(""));
        let theirs = at(100_000);
        const AHEAD: usize = crate::ROUND;
        s.next(stuck, &at(0), Some(&theirs), 256, true);
        s.next(fast, &at(0), Some(&theirs), 5000, true);
        s.came(fast, ops(5000), &theirs);
        let next = s.next(fast, &at(0), Some(&theirs), 5000, true);
        assert_eq!(next, part(0, 5256, AHEAD - 5000), "the room left");
        s.came(fast, ops(AHEAD - 5000), &theirs);
        let next = s.next(fast, &at(0), Some(&theirs), AHEAD, true);
        assert_eq!(next, Next::Ask(None, 256));
        s.came(fast, ops(256), &theirs);
        assert_eq!(apply(&mut s, fast), 256 + AHEAD);
    }

    /// Peers an op apart leave one missing between two chunks: a few asked for by the vector bring it, and only then
    /// does what came after apply.
    #[test]
    fn an_op_missing_between_chunks_is_asked_for_alone() {
        let mut s = Split::default();
        let (a, b) = (s.open(""), s.open(""));
        let theirs = at(1000);
        s.next(a, &at(0), None, 256, true);
        s.next(b, &at(0), None, 256, true);
        s.came(a, ops(256), &theirs);
        assert_eq!(apply(&mut s, a), 256);
        s.came(b, ops(256), &theirs);
        assert!(s.turn(b).is_some());
        s.holds = 256;
        s.applied();
        let next = s.next(b, &at(256), Some(&theirs), 512, true);
        assert_eq!(next, Next::Ask(None, HOLE));
        let next = s.next(a, &at(256), Some(&theirs), 512, true);
        assert_eq!(next, part(0, 512, 244));
        s.came(a, ops(244), &theirs);
        assert_eq!(apply(&mut s, a), 0, "waits for the hole");
        assert_eq!(s.came(b, ops(HOLE), &theirs), Some(ops(HOLE)));
        s.holds = 0;
        s.filled(b, HOLE);
        assert_eq!(apply(&mut s, b), 244);
    }

    /// One nobody here can bring stops no one.
    #[test]
    fn a_hole_no_peer_fills_is_given_up_on() {
        let mut s = Split::default();
        let (a, old) = (s.open(""), s.open(""));
        let theirs = at(1000);
        for held in [0, 9] {
            s.next(a, &at(0), Some(&theirs), 10, true);
            s.came(a, ops(10), &theirs);
            assert!(s.turn(a).is_some());
            s.holds = held;
            s.applied();
        }
        assert_eq!(
            s.next(a, &at(10), Some(&theirs), 10, true),
            Next::Ask(None, HOLE)
        );
        s.came(a, ops(3), &theirs);
        s.filled(a, 3);
        s.next(old, &at(10), Some(&theirs), 10, false);
        let next = s.next(a, &at(10), Some(&theirs), 10, true);
        assert!(
            matches!(next, Next::Ask(..)) && s.hole.is_none(),
            "{next:?}"
        );
    }

    /// A chunk on its way is left to its session for as long as this one would take.
    #[test]
    fn a_chunk_is_asked_for_again_only_once_late() {
        let mut s = Split::default();
        let (a, b) = (s.open(""), s.open(""));
        let theirs = at(20);
        s.next(a, &at(0), Some(&theirs), 10, true);
        s.next(b, &at(0), Some(&theirs), 10, true);
        s.now = Duration::from_secs(8);
        s.came(b, ops(10), &theirs);
        s.next(b, &at(0), Some(&theirs), 10, true);
        s.came(b, ops(0), &theirs);
        s.now = Duration::from_secs(7);
        assert_eq!(s.next(b, &at(0), Some(&theirs), 10, true), Next::Wait);
        s.now = Duration::from_secs(8);
        assert_eq!(
            s.next(b, &at(0), Some(&theirs), 10, true),
            Next::Ask(None, 10)
        );
    }

    /// A peer that reads no part is asked by the vector, as before, and what it brings applies now.
    #[test]
    fn a_peer_before_parts_is_asked_for_none() {
        let mut s = Split::default();
        let (a, old) = (s.open(""), s.open(""));
        s.next(a, &at(0), None, 10, true);
        assert_eq!(s.next(old, &at(0), None, 10, false), Next::Ask(None, 10));
        assert_eq!(s.came(old, ops(3), &at(3)), Some(ops(3)));
    }

    /// Two peers bring `hlcs`, cut as `Db::sync_ops_round` cuts, the first one chunk as the other brings four, each
    /// with `words` lines more that are no op: the rounds asked, and the ops sent.
    fn rounds(hlcs: &[usize], words: usize) -> (usize, usize) {
        let mut s = Split::default();
        let ids = [s.open(""), s.open("")];
        let (theirs, mut mine) = (at(hlcs.len() as i64), 0);
        let (mut asked, mut sent, mut out) = (0, 0, [None, None]);
        for i in [0, 1, 1, 1, 1].into_iter().cycle() {
            if let Some((from, skip, n)) = out[i].take() {
                let past: &[usize] = &hlcs[from..];
                let nth = |n: usize| past.get(n - 1).copied().unwrap_or(usize::MAX);
                let brings = |h| (skip == 0 || h > nth(skip)) && h <= nth(skip + n);
                let ops = (from..hlcs.len()).filter(|i| brings(hlcs[*i]));
                let mut ops: Vec<String> = ops.map(|i| i.to_string()).collect();
                sent += ops.len();
                if !ops.is_empty() {
                    ops.extend(vec![String::new(); words]);
                }
                s.came(ids[i], ops, &theirs);
                while let Some((_, ops)) = s.turn(ids[i]) {
                    for op in ops.iter().filter_map(|o| o.parse::<usize>().ok()) {
                        assert!(op <= mine, "{op} applied before {mine}");
                        mine = mine.max(op + 1);
                    }
                    s.applied();
                }
            }
            if mine == hlcs.len() {
                break;
            }
            let next = s.next(ids[i], &at(mine as i64), Some(&theirs), 100, true);
            out[i] = match next {
                Next::Ask(Some(p), n) => Some((p.base["e"] as usize, p.skip, n)),
                Next::Ask(None, n) => Some((mine, 0, n)),
                Next::Wait => None,
            };
            asked += usize::from(out[i].is_some());
            assert!(asked < 1000, "stuck at {mine}");
        }
        (asked, sent)
    }

    /// Ops whose HLCs tie across a chunk's end go with it, and a sender's `purged` word comes beside each: either cost a
    /// catch-up its split, every chunk after sent again (da_54x0fjo2).
    #[test]
    fn a_tie_or_a_word_at_a_chunks_end_costs_no_round() {
        let plain: Vec<usize> = (0..2000).collect();
        let (asked, sent) = rounds(&plain, 0);
        assert_eq!(rounds(&plain, 1), (asked, sent));
        for (at, n) in [(100, 1), (200, 5), (300, 50), (1000, 1)] {
            let mut tied = plain.clone();
            tied[at..at + n].fill(at - 1);
            let (a, s) = rounds(&tied, 0);
            assert!(a <= asked && s <= sent + 2 * n, "{n} at {at}: {a}, {s}");
        }
    }

    /// Whichever session applies it, and though the sender's has ended.
    #[test]
    fn a_refusal_names_the_peer_that_sent_the_op() {
        let mut s = Split::default();
        let (a, b) = (s.open("a"), s.open("b"));
        s.next(a, &at(0), None, 10, true);
        s.next(b, &at(0), None, 10, true);
        s.came(b, ops(10), &at(20));
        s.close(b);
        s.came(a, ops(10), &at(20));
        let mut from = Vec::new();
        while let Some((by, _)) = s.turn(a) {
            from.extend(s.refused(a, by, &["bad".into()]));
            s.applied();
        }
        assert_eq!(from, ["bad", "bad, from b"]);
    }
}
