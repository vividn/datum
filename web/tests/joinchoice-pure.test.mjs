// The join card's database choice, its words alone (da-bedyz): a new
// database's name suggested from the inviter's label and refused where it
// cannot be one, and what joining says for the database chosen.

import test from 'node:test';
import assert from 'node:assert/strict';
import { resolveLibAsSource } from './support/libhook.mjs';

resolveLibAsSource();
const { joinWords, newDbName, newDbRefusal, ticketOf } = await import('../src/lib/syncView.ts');

const about = { from: 'Laptop (Home)', chain: 'c0ffee12345678', expires: 0 };
const NOW = Date.UTC(2026, 10, 10);

test('a new database is named after the inviter, as a name none here has', () => {
	assert.equal(newDbName('Laptop (Home)', ['datum']), 'laptop-home');
	assert.equal(newDbName('Laptop (Home)', ['laptop-home', 'laptop-home-2']), 'laptop-home-3');
	assert.equal(newDbName(undefined, []), 'shared');
	assert.equal(newDbName('…', ['shared']), 'shared-2');
	for (const from of ['a/b', '.hidden', 'x.db', '_internal']) assert.equal(newDbRefusal(newDbName(from, []), []), undefined, from);
});

test('a new database’s name is refused where it is none, or names one here', () => {
	assert.match(newDbRefusal('', ['datum']), /Name the new database/);
	for (const name of ['a/b', '.x', 'x.db', '_internal']) assert.match(newDbRefusal(name, []), /cannot be a database’s name/, name);
	assert.match(newDbRefusal('datum', ['datum']), /«datum» is here already: choose it from the list/);
	assert.equal(newDbRefusal('friends', ['datum']), undefined);
});

test('the words follow the database chosen: a new one, one of this browser’s, one in another chain', () => {
	const fresh = joinWords(about, 'laptop-home', undefined, NOW, false, true);
	assert.match(fresh.words[0], /with a new database «laptop-home» in this browser/);
	assert.equal(fresh.refused, undefined);

	const mine = joinWords(about, 'datum', { db: 'datum', chain: null, members: [] }, NOW);
	assert.match(mine.words[0], /with this browser’s database «datum»: what each holds, both will/);
	assert.equal(mine.refused, undefined);

	// A database in another chain is no refusal (da-48kc3): the card offers a new database instead.
	const taken = joinWords(about, 'work', { db: 'work', chain: 'beef', members: [] }, NOW, false);
	assert.equal(taken.refused, undefined);
	assert.equal(taken.other, true);
	assert.match(taken.words.at(-1), /«work» is in another sync chain.*join with a new database instead/);
	assert.doesNotMatch(taken.words.join(' '), /\?db=/);

	// One whose chain could not be read may be in another (da_z1eh3lgn): the same offer, saying so.
	const unread = joinWords(about, 'work', { db: 'work', chain: null, members: [], unread: 'no such luck' }, NOW);
	assert.equal(unread.other, true);
	assert.match(unread.words.at(-1), /Couldn’t read «?work»?’s sync state: no such luck.*join with a new database instead/);
});

test('a reader’s invite says read only, a filtered one which fields; a member’s says neither (da-wm9wb)', () => {
	const said = (more) => joinWords({ ...about, ...more }, 'home', undefined, NOW, false, true).words.join(' ');
	assert.match(said({ role: 'reader' }), /Read only: you’ll receive what they log here; nothing you log in it goes to them\./);
	assert.match(said({ role: 'reader', fields: ['coffee', 'tea'] }), /Read only, of «coffee», «tea»: you’ll receive what they log of those/);
	for (const more of [{ role: 'member' }, {}]) assert.doesNotMatch(said(more), /Read only/);
	// A writer's (da-o5o6m): what you log goes to them, and of theirs what its filter lets through.
	assert.match(said({ role: 'writer' }), /As a writer: what you log goes to them, and you’ll receive what they log, passing none of it on\. You change only the entries you log\./);
	assert.match(said({ role: 'writer', fields: ['coffee'] }), /As a writer, of «coffee»: what you log of those goes to them, and you’ll receive what they log of those\. You change only the entries you log\./);
	assert.match(said({ role: 'writer', fields: [] }), /you’ll receive nothing of theirs/);
	assert.doesNotMatch(said({ role: 'writer' }), /Read only/);
	// A new database is named after the inviter's database, where the ticket names it.
	assert.equal(newDbName('home', ['datum']), 'home');
});

test('Enter code takes a bare code, a join link, or the CLI command carrying one (da-48kc3)', () => {
	const code = 'endpointabc234xyz';
	for (const typed of [code, `  ${code}\n`, `https://datum.day/sync/join#${code}`, `datum sync chain join 'https://datum.day/sync/join#${code}'`, `"${code}"`])
		assert.equal(ticketOf(typed), code, typed);
	// A link with no ticket in it is none: Open stays off.
	for (const typed of ['', '   ', 'https://datum.day/sync/join', "datum sync chain join 'https://datum.day/sync/join'"]) assert.equal(ticketOf(typed), '', typed);
});
