<!--
	The Sync widget (da-x4t0a), redone as a view with its actions under it
	(da-yoef7). vividn: «you have a nice view, and then actions for changing
	sync setup and stuff are on the lower side of the widget together.»

	Top, this device (da-5wlnr, da-yts41): its name, large, and under it,
	smaller, its person's @username; left of them a wifi icon, green while the
	device has a network, red and struck through while it has none; right, ⚙,
	the settings sheet: rename, this copy's iroh relay (`sync relay`) and
	pause. Under them three lines of the page's database: its iroh relay and
	how many devices are online through it, how many are reached directly
	(none in a browser, whose iroh is relay-only), and its sync relays (its
	vault), only where one is set. vividn, 2026-12-07: «show the current
	devices name in a bigger font (and remove the pencil icon)», and «remove
	the text about "! n devices not reached"».

	Under it, the grid (da-n0uj1.7), the only list of devices: every device
	this install's databases know of against the page's database, the others
	behind «other dbs ›» (da-opbpa). A database in no chain is drawn too, with
	this device's row: there is no «Turn on sync», its chain starts as it is
	first shared. A cell is symbolic (da-dxng1): its last sync's mark, 🔒 for a
	reader, ✉ for an invite waiting, and the time since that device last synced
	that database. vividn, 2026-11-10: «I'd keep the grid more symbolic + time
	since last sync. clicking on it shows more information, plus option to
	change membership, etc for just that device x db combo.» Tapped, it opens
	under the grid what is known of the pair and its acts — a role (an invite,
	sealed to the device in a chain both share, or a role change), remove
	(expel), unjoin, wipe, each of the last three confirming in a dialog that
	says what happens to whose data — grayed with the reason where this device
	may not: a reader, or a chain locked by admins nothing here can sign as.
	An expelled or unjoined device is not drawn at all: «completely
	expelled/removed devices should not appear in the sync grid at all». Only
	the CLI's commands: the invite's ticket is the sync worker's, as [Add
	device]'s is. A database's name, tapped, opens its menu: pause or resume,
	and stop syncing, which leaves its chain once a dialog has said what
	happens to whose data («tapping on the database name should give a menu
	where you can pause, stop syncing (leave -- with explanation modal for
	confirmation)»). Another device's name, tapped, opens its menu (da-jlyyr):
	Rename and Remove, in each database it is in, and Sync all, an invite
	sealed to it for each database here it is not in, a database in no chain
	starting one; each the chain's own record, so it syncs, and grayed with
	the reason where this device may not: a reader, or a chain its admins
	lock. vividn, 2026-11-10: «Clicking on a device should let you rename,
	remove, and sync all (which then adds all the databases for syncing).»

	With a sync vault (da_oi2rlnh0), the grid has a row of the vault's own, its icon where a device's link is, each
	cell what this copy's last exchange did; and each device's cell in a database with one a vault mark, as the device
	said it in its describe (`vaultOf`): ● a working grant, ○ no grant there, ⚠ its grant stopped, ? not said.

	The page's database's column wears a small ▾ over its name, so every
	database's name sits on one line (da_jo4qko08). Under the grid, two
	buttons, each a modal: [Add device], which shares the page's database,
	read and write or read only (da-48kc3), or takes another device's code, a
	link or the CLI command carrying one, and opens the join card; and
	[Integrate with AI], the welcome's own sheet (AiSheet.svelte); and, while
	no vault is kept, [Add Sync Vault] (VaultSheet.svelte, da_v9x8za8k), which
	connects the person's grant to Dropbox or an S3-compatible bucket.
	vividn, 2026-12-07: «have "Add device" "Integrate with AI" "Add Sync Vault"
	buttons that appear below the sync grid, each of which open a modal». A share's panel, in the Add device modal: the QR, Copy code
	(the ticket), Copy URL (the join link), the CLI command in its box with
	the copy icon, and until when it works. A database in another chain is
	offered a new database to join with, merging two chains being to come.

	Under the lines, over the grid, the passkey account (da-nf1p4, da_k4l1qvkr, da_xjct6cm1): its head, [Sign in
	with a passkey] and [Create an account], or «Signed in» and [Sign out], which opens SignOut.svelte in a modal.
	The device line's «sync logs» turns the widget into what the sync said, oldest first and the newest at the bottom, kept in view as a
	terminal keeps it while the reader is there (da_bsmmmbz9): each session's end,
	each failure, a member not reached once an absence (da_l5qo86sb), the relay's changes and why, the endpoint's start failing (`SyncState.log`), as much as the level
	chosen beside Copy shows (`LEVELS`, #lib/syncLog.ts), a red «!» on the
	button while an error is under 15 minutes old. vividn, 2026-12-14: «remove showing logs about relay etc, in
	the relay connectivity section». Bottom, for a database in a chain,
	«✓ sync chain protected with your passkey», or «⚠ not protected: any
	device can add devices», and [Manage]: its admins (da-bjxts), added and
	removed, or, with none, protecting it with the passkey. The guide to all
	of it (da-oyvsz) is the docs widget's `widgets/sync.md`, which the tour's
	«read more» opens.
	A share, or `sync chain invite` typed on the page (da-5g0nk), opens one panel — the QR, until when it works,
	and its own buttons at its bottom — with the command under a closed
	«join from a terminal». Once the invite is used, or expired, the QR and
	link go: the panel names the device that joined, or says it expired, and
	offers [Add another device], with the same access (da-2bvxq). The cards a link opens — `/sync/approve#…`,
	which names what the passkey signs before it offers the passkey, since
	a link is anyone's to send, and `/sync/join#…` (da-l9kdr), which names
	the inviting device, its chain and the page's database before it joins
	or says why it cannot — are the same shape, on top. A join kept until a
	member admits this device (da-4qpwf) says under the header that it waits
	for its first sync, or why a member refused it, in place of the shares;
	a link works for days, so its panel says until which day. Notices of new
	members and unlocks stand with the acts until acknowledged.

	Every CLI read and act is #lib/syncView.ts's. Every button is the
	commands widget's `button.command` (app.css): the browser's own grey
	under the page's pale ink had been a contrast of 1.1.
-->
<script lang="ts">
	import { browser } from '$app/env';
	import { resolve as routed } from '$app/paths';
	import { onDestroy, tick, untrack } from 'svelte';
	import { get } from 'svelte/store';
	import Pane from '#lib/Pane.svelte';
	import Sheet from '#lib/Sheet.svelte';
	import SignOut from './SignOut.svelte';
	import AiSheet from './AiSheet.svelte';
	import VaultSheet from './VaultSheet.svelte';
	import Copyable from '#lib/Copyable.svelte';
	import { onAnyChange } from '#lib/changes.ts';
	import { currentDb, INTERNAL_DB, withDb } from '#lib/database.ts';
	import { leave as load } from '#lib/back.ts';
	import { listDatabases } from '#lib/databases.ts';
	import { deliverMs, unheld, inviting, joinLink, pendingWords, suggestedLabel, syncConnect, syncedSince, syncNow, syncOffer, syncAccountRecord, passkeySignIn, readRecordSigned, recognise, signedInWith, recordLapses, signedIn, signInWords, syncLogin, syncStates, ticketAbout, vaultByPasskey, vaultNow, type Invite, type SyncState } from '#lib/sync.ts';
	import {
		ackNotice,
		approvalWords,
		approveInto,
		approving,
		canLeave,
		holdsEntries,
		joinedInto,
		joining,
		loggingIn,
		loginCode,
		dropboxAnswer,
		joinWords,
		newDbName,
		newDbRefusal,
		markOwn,
		newInvite,
		ownKeys,
		unjoinWords,
		unreadWords,
		ago,
		barred,
		cellActs,
		deviceActs,
		expelWords,
		linkOf,
		makeAccounts,
		wipeWords,
		qr,
		readSync,
		redeemer,
		syncAct,
		table,
		ticketOf,
		VAULT_GLYPH,
		vaultCell,
		vaultOf,
		type Admin,
		type DbSync,
		type Grid,
		type GridCell,
		type Cell,
		type Mark,
		type Notice,
		type PurgePreview
	} from '#lib/syncView.ts';
	import type { TicketAbout } from '#lib/syncProtocol.ts';
	import { adminKeyOf, approve, approveRecords, createPasskey, NO_PRF, ONE_MORE_TAP, prfOffered, type Tap } from '#lib/passkey.ts';
	import { account, accountPasskey, provenPasskey } from '#lib/account.ts';
	import { APP_KEY, SIGNING, UNSIGNED, alsoDisconnect, approvePin, connectDropbox, disconnectAll, disconnectStore, finishDropbox, theirGrant, readVault, vaultIs, type Vault } from '#lib/dropbox.ts';
	import { ask, askDeviceName, choose, confirm } from '#lib/confirm.ts';
	import { ENDED } from '#lib/vaultSync.ts';
	import { cliError, QUIET_MS, settled, type RunResult } from '#lib/run.ts';
	import {
		adminAddArgv,
		adminRemoveArgv,
		labelCheckArgv,
		leaveArgv,
		pausedArgv,
		unjoinArgv,
		relayArgv,
		renameArgv,
		unsetRenameArgv,
		expelArgv,
		grantArgv,
		gridArgv,
		roleArgv,
		userArgv,
		wipeArgv
	} from '#lib/calls.ts';
	import { browserDeviceName, deviceName, owedNames, setDeviceName, setOwedNames, setUsername, username, type Owed } from '#lib/clientId.ts';
	import { act } from '#lib/act.ts';
	import { clockSecondsLabel, dateLabel, localTime, now } from '#lib/clock.ts';
	import { LEVELS, logText, shown, type SyncLevel } from '#lib/syncLog.ts';

	let {
		epoch = 0,
		otherDbs = false,
		onchange
	}: {
		epoch?: number;
		/** The grid's other databases unfolded, held for the session (da-opbpa). */
		otherDbs?: boolean;
		onchange?: (otherDbs: boolean) => void;
	} = $props();

	const SYMBOL: Record<Mark, string> = { synced: '✓', syncing: '↻', pending: '◔', offline: '○', error: '!', none: '—' };
	/** A standing still in its chain: an expelled, unjoined or wiped device is drawn nowhere (da-5wlnr). */
	const LIVE = ['member', 'reader', 'writer'];
	const canShare = browser && typeof navigator.share === 'function';

	/** The page's database: the one this widget is about. */
	const db = browser ? currentDb() : '';
	let dbs = $state.raw<DbSync[]>([]);
	/** Devices × chains, as `sync grid` has it; and what the CLI said of the last grid act. */
	let grid = $state.raw<Grid | null>(null);
	let said = $state('');
	let reading = false;
	let again = false;
	/** Writes heard to the databases listed (`later`), and how many of them the latest read began after. */
	let heard = 0;
	let begun = 0;
	let stops: (() => void)[] = [];
	/** An act under way, and how the last one failed. */
	let busy = $state(false);
	let failure = $state('');
	/** What an act under way waits on, in words. */
	let waiting = $state('');
	/** This device's name and username as kept, and as edited in the settings (da-5wlnr, da-yts41). */
	let kept = $state(browser ? { name: deviceName(), user: username() } : { name: '', user: '' });
	/**
	 * The settings open (da-yts41), as edited: `was` the name they began from, so a rename that lands meanwhile is
	 * not read as this one, and `relay` this copy's iroh relay once typed, empty for n0's: untyped, it is never written.
	 */
	let edit = $state<{ name: string; user: string; was: string; relay?: string } | null>(null);
	/** The chains a save has not told: the settings open on what is kept, and Save stays, until every one is, across a reload too (da_zl4dhrg5, da_egdkmpso). */
	let owed = $state.raw<Owed | null>(browser ? owedNames() : null);
	const owe = (to: Owed | null) => setOwedNames((owed = to));
	/**
	 * The last share (da-48kc3): its ticket (the code), join link, QR, until
	 * when it works, its invite's id, whether it names this device's relay,
	 * and whether it shares read access alone.
	 */
	let offer = $state<{ db: string; ticket: string; link: string; svg: string; until: string; expires: number; id: string; relay: boolean; reader: boolean } | null>(
		null
	);
	/** What the share panel copied last, in words; and the code field of «Add device», as typed. */
	let copied = $state('');
	let typed = $state('');
	/** «Add device», «Integrate with AI», «Add Sync Vault» and «Manage» open, each a modal (da_jo4qko08). */
	let adding = $state(false);
	let aiOpen = $state(false);
	let signingOut = $state(false);
	// Signed out, folded again for the next sign-in.
	$effect(() => void (!$account && (signingOut = false)));
	let vaultOpen = $state(false);
	let managing = $state(false);
	/** The approval card's outcome: written here, or the code to paste. */
	let approval: { done?: string; code?: string } = $state({});
	/**
	 * The card's record resolved against the held copy of its chain, before
	 * the passkey is offered: which database (none held: the code), and what
	 * approving it does, in words.
	 */
	let card = $state<{ link: string; db?: string; words: string[]; unread: boolean } | null>(null);

	/**
	 * The join card (da-l9kdr): the ticket of the link the page was opened
	 * on and what it says of itself, the database it joins — one of this
	 * browser's (`target`) or a new one named `fresh` (da-bedyz), each with its
	 * chain and whether it may leave it — and the name it joins as, as typed
	 * over the one offered (da-ec397). Not a join link: `refused`.
	 */
	let join = $state<{
		ticket: string;
		about?: TicketAbout;
		dbs: { db: string; d: DbSync; alone: boolean }[];
		target: string | null;
		fresh: string;
		named?: string;
		user: string;
		refused?: string;
		done?: string;
	} | null>(null);
	/** The database the card joins, as chosen. */
	const into = $derived(join ? (join.target ?? join.fresh.trim()) : '');
	/**
	 * The name the card offers (da-ec397): the one `into`'s chain names this device by, else the one kept here or
	 * the page's chain's, else the browser and its platform's. The name in the field is the label it joins as;
	 * emptied, the chain assembles one (da-xijlw).
	 */
	const offered = (j: NonNullable<typeof join>, into: string): string =>
		j.dbs.find((c) => c.db === into)?.d.this?.label ?? (kept.name || cur.this?.label || browserDeviceName());
	/** What joining `into` does, or why it cannot, in words, before anything is dialed. */
	const joinSaid = $derived.by((): { words: string[]; refused?: string; other?: boolean } => {
		if (!join?.about) return { words: [], refused: join?.refused };
		if (join.target === null) {
			const said = joinWords(join.about, into, undefined, Date.now(), false, true);
			const refused = said.refused ?? newDbRefusal(into, join.dbs.map((c) => c.db));
			return { ...said, refused };
		}
		const c = join.dbs.find((c) => c.db === into);
		return joinWords(join.about, into, c?.d, Date.now(), c?.alone);
	});
	// The page's database is the one a join opens on; what a join into another said is kept across that load,
	// and shown once: the store is cleared as it is read, so no later mount shows it again.
	let joinedSaid = $state(browser ? get(joinedInto) : null);
	if (browser) joinedInto.set(null);

	$effect.pre(() => {
		const asked = $approving;
		if (browser) untrack(() => void resolve(asked));
	});
	$effect.pre(() => {
		const asked = $joining;
		if (browser) untrack(() => void resolveJoin(asked));
	});
	// `sync chain invite` typed on the page (da-5g0nk): the offer «Add device»'s Read and write makes.
	$effect.pre(() => {
		const asked = $inviting;
		if (browser && asked)
			untrack(() => {
				void addDevice(asked);
				inviting.set(null);
			});
	});

	// A used or expired invite admits no one (da-2bvxq): its panel says so in place of the QR.
	const joined = $derived(offer && redeemer(dbs.find((d) => d.db === offer?.db), offer.id));
	const expired = $derived(!!offer && !joined && +$now >= offer.expires);

	$effect.pre(() => {
		const at = epoch;
		if (browser) untrack(() => void read(at));
	});
	const cur = $derived(dbs.find((d) => d.db === db) ?? { db, chain: null, members: [] });
	/** Each device's last sync in each database it is in: a grid cell's state beside its standing. */
	const rows = $derived(table(dbs, $syncStates));
	/** This device as named in the page's database's chain, else as kept here, else as the CLI says its chain will assemble it (da-l341o). */
	const named = $derived(cur.this?.label ?? (kept.name || cur.label || ''));
	/**
	 * The lines under the name (da-yts41), of the page's database: its iroh
	 * relay and the devices online through it, those reached directly, and its
	 * sync relays. vividn, 2026-12-07: «remove the text about "! n devices not
	 * reached" most of the time some of your devices are not online so this
	 * information is unnecessarily alarming».
	 */
	const ours = $derived($syncStates[db]);
	/** As the leader last found it (`checkRelay`), as the logs say it: never this pane's own read of the chain (da_ss3f61sh). */
	const relayIs = $derived(cur.paused ? 'paused' : ours?.endpoint && ours.relayed ? 'connected' : 'off');
	const relaySaid = $derived.by(() => {
		if (relayIs === 'paused') return 'relay paused';
		const why = relayIs === 'off' ? `: ${ours?.endpoint ? (ours.unrelayed ?? 'connecting') : (ours?.broken ?? 'not syncing')}` : '';
		return `relay ${relayIs}${why}${ours?.endpoint && ours.relayAt ? ` (at ${clockSecondsLabel(new Date(ours.relayAt))})` : ''}`;
	});
	/** The sync logs open in place of the widget, and an error in them under 15 minutes old (da_xjct6cm1). */
	let logsOpen = $state(false);
	const alarm = $derived(!!ours?.log?.some((l) => l.error && +$now - l.at < 15 * 60_000));
	/** How much the logs say (da_g51rw4qh): a screen's, never synced. */
	const LOG_LEVEL = 'datum.syncLogLevel';
	let level = $state<SyncLevel>(browser ? (() => { try { return LEVELS.find((l) => l === localStorage.getItem(LOG_LEVEL)); } catch { return undefined; } })() ?? 'INFO' : 'INFO');
	const lines = $derived(shown(ours?.log ?? [], level));
	function setLevel(to: SyncLevel): void {
		level = to;
		try {
			localStorage.setItem(LOG_LEVEL, to);
		} catch {
			// INFO again at the next load.
		}
	}
	const logHead = () => {
		const at = new Date();
		return `sync log, ${level} · datum ${__DATUM_VERSION__} · ${dateLabel(localTime(at))} ${clockSecondsLabel(at)} · ${__DATUM_COMMIT__} · ${navigator.userAgent}`;
	};
	/** The pane's scroller: the logs open at their newest, and a line arriving follows only a reader at the bottom (da_bsmmmbz9). */
	let body = $state<HTMLDivElement>();
	let logsShown = false;
	$effect.pre(() => {
		void lines;
		// What Copy says can wrap the row under the lines taller.
		void copied;
		const b = body;
		if (!logsOpen || !b) return void (logsShown = false);
		const stick = !logsShown || b.scrollHeight - b.scrollTop - b.clientHeight < 4;
		logsShown = true;
		if (stick) tick().then(() => (b.scrollTop = b.scrollHeight));
	});
	const onlineNow = $derived(Object.values(ours?.peers ?? {}).filter((p) => p.reach !== 'offline').length);
	/** A browser's iroh is relay-only (the wire crate's header): no connection of datum.day's is direct. */
	const DIRECT = 0;
	const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
	/** Whether this device has a network now: the browser's word for it, told as it changes. */
	let network = $state(browser ? navigator.onLine : true);
	$effect(() => {
		const on = () => (network = navigator.onLine);
		addEventListener('online', on);
		addEventListener('offline', on);
		return () => (removeEventListener('online', on), removeEventListener('offline', on));
	});
	/** The grid's columns: every chain, then each database in none, which only a copy fills. */
	const columns = $derived([
		...(grid?.chains ?? []),
		...dbs.filter((d) => !d.chain && !grid?.chains.some((c) => c.held && c.db === d.db)).map((d) => ({ chain: null, db: d.db, held: true }))
	]);
	/**
	 * The columns drawn: the page's database first, its chain's or its own,
	 * then the others as above once «other dbs ›» unfolds them (da-opbpa).
	 */
	// `sync grid` names a chain's column after the page's database where it holds it, the others' after theirs.
	const here = $derived(columns.filter((c) => c.held && c.db === db));
	const drawn = $derived(otherDbs ? [...here, ...columns.filter((c) => !here.includes(c))] : here);
	type GridRow = Grid['devices'][number];
	/**
	 * The grid's rows: this device first, drawn where no chain names it yet,
	 * then every other still in a chain or offered one; an expelled or
	 * unjoined device is drawn nowhere.
	 */
	const devices = $derived.by((): GridRow[] => {
		if (!grid) return [];
		const me = grid.devices.find((r) => r.this) ?? { device: grid.device, endpoint: null, label: named, this: true, agent: false, scope: null, cells: {} };
		const live = grid.devices.filter((r) => !r.this && (Object.values(r.cells).some((c) => c && LIVE.includes(c.state)) || Object.keys(r.grants ?? {}).length || r.sealed?.length));
		return [me, ...live];
	});
	/**
	 * Devices no copy here ever synced with or heard of, an invite or grant waiting for none: likely old browser
	 * copies, drawn last under «old devices», each name's menu offering Remove (vividn, 2026-12-17, da_0qytjlc9).
	 */
	const old = $derived(
		devices.filter((r) => !r.this && !Object.keys(r.grants ?? {}).length && !r.sealed?.length && columns.every((c) => {
			const cell = c.chain ? r.cells[c.chain] : null;
			const last = cell && LIVE.includes(cell.state) ? lastSync(r, c, cell) : undefined;
			return !last?.reached;
		}))
	);

	type Col = (typeof columns)[number];
	const colKey = (c: Col): string => c.chain ?? c.db;
	const rowKey = (r: GridRow): string => (r.this ? 'this' : (r.device ?? r.endpoint ?? ''));
	/** Under the grid, a cell's details (both), a database's menu (`col`) or a device's (`row`); tapped again, closed. */
	let open = $state<{ col?: string; row?: string } | null>(null);
	const toggle = (o: { col?: string; row?: string }) => (open = open?.col === o.col && open?.row === o.row ? null : o);

	/** The icon left of a device's name (da-aw109): its copies' reach in each database here, this device's relay connection. */
	function link(row: GridRow, states: Record<string, SyncState>) {
		const held = grid?.chains.filter((c) => c.held) ?? [];
		if (row.this) return linkOf([], Date.now(), held.some((c) => states[c.db]?.relayed));
		// Before a leader posts, its last sync as the database's status says it (da-6boja).
		const peer = (c: (typeof held)[number]) => {
			const cell = row.cells[c.chain];
			return cell && (states[c.db]?.peers[cell.endpoint] ?? { reach: 'offline' as const, lastSeen: lastSync(row, c, cell)?.synced });
		};
		return linkOf(held.map(peer), Date.now());
	}

	/** What a cell draws (da-dxng1): a symbol for the device's standing in the column's database, and the time since it last synced it. */
	function glance(row: GridRow, col: Col, at: number) {
		const standing = col.chain ? row.cells[col.chain] : null;
		// A device expelled or unjoined there is not in it: its row stays only for a chain it is still in.
		const cell = standing && LIVE.includes(standing.state) ? standing : null;
		const grant = col.chain ? row.grants?.[col.chain] : undefined;
		// This device's own cell says what kind of copy it holds, never a sync against itself (da_6vk6z7e4).
		const own = row.this ? copyKind(col, standing, at) : null;
		const kind = own?.kind ?? '';
		const last = lastSync(row, col, cell);
		// Its own cell keeps when this copy last synced with any device, for its details, and draws no mark of it.
		const symbol = last ? SYMBOL[last.mark] : grant ? '✉' : '—';
		const tone = last ? (last.stale ? 'stale' : last.mark) : grant?.state === 'waiting' ? 'pending' : 'none';
		// The time drawn is when it last reached the chain, seen through any copy: its own signed word, passed on, so
		// a device that only reads or syncs with a third copy is not read as stale (da_hovcm9gb, da_0qytjlc9).
		// `elsewhere`: later than its last sync with this device.
		const reached = last?.reached ?? last?.synced;
		const when = reached ? ago(reached, at) : '';
		const elsewhere = !!reached && reached !== last?.synced;
		// What the symbols say, in words, for a screen reader: the button's name is the only text it reads.
		const state = kind || last?.title || grant?.text || 'not in it';
		const said = `${state}${when ? `, ${elsewhere ? 'reached the chain' : 'last synced'} ${when === 'now' ? 'just now' : `${when} ago`}` : ''}`;
		const error = row.this ? own?.why : last?.error;
		return { cell, grant, last, elsewhere, kind, error, apart: row.this ? null : cell?.apart, symbol, tone, reader: !kind && cell?.state === 'reader', when, said };
	}

	/** A device's access to a column's sync vault (da_oi2rlnh0): none where its database has no vault, or it is not in its chain (this device: does not hold it). */
	const vaultAt = (row: GridRow, col: Col, cell: GridCell | null) =>
		(row.this ? col.held : cell) ? vaultOf(dbs.find((d) => d.db === col.db), cell?.endpoint, row.this) : null;

	/** No good sync with any device this long while changes wait to go out reads as a fault (da_6vk6z7e4). */
	const UNSYNCED_MS = 86_400_000;
	/**
	 * A synced copy's word carries its state (vividn, 2026-12-17: «sync -> syncing -> synced … sync<error symbol>»):
	 * «sync⚠» on its own sync's failure, a device's failure while changes wait for it, or a day with no good sync while
	 * changes wait (`why` saying which); «syncing» while one moves changes; «sync» while changes wait; else «synced».
	 */
	function syncWord(d: (typeof dbs)[number] | undefined, at: number): { kind: string; why?: string } {
		const st = d && $syncStates[d.db];
		const live = d?.members.filter((m) => !m.revoked && m.endpoint !== d.this?.endpoint) ?? [];
		const waiting = live.filter((m) => m.to_send > 0);
		const synced = Math.max(0, ...live.map((m) => (m.last_synced ? Date.parse(m.last_synced) : 0)));
		const failed = waiting.find((m) => m.state === 'error' && m.error);
		const why =
			st?.failed ??
			st?.broken ??
			(failed ? `${failed.label}: ${failed.error}` : undefined) ??
			(waiting.length && synced && at - synced > UNSYNCED_MS ? `no sync for ${ago(synced, at)} with changes waiting` : undefined);
		if (why) return { kind: 'sync⚠', why };
		// Something moving: an apply, or a session open with a device changes wait for; an open session alone is no sync.
		if (st?.applying || waiting.some((m) => st?.peers[m.endpoint]?.reach === 'online')) return { kind: 'syncing' };
		return { kind: waiting.length ? 'sync' : 'synced' };
	}

	/** What kind of copy of a column's database this device holds; none where it holds none. */
	function copyKind(col: Col, standing: GridCell | null | undefined, at: number): { kind: string; why?: string } {
		const d = dbs.find((d) => d.db === col.db);
		if (!col.held) return { kind: '' };
		if ((d?.pending && !d.pending.refused) || d?.this?.admitting) return { kind: 'waiting to be admitted' };
		if (!col.chain) return { kind: 'local only' };
		// This row is always drawn: an expelled, unjoined or wiping standing is a copy on its way out of the chain.
		if (standing && !LIVE.includes(standing.state)) return { kind: 'leaving' };
		return standing?.state === 'reader' || d?.this?.reader ? { kind: 'read-only' } : syncWord(d, at);
	}

	/** An act's words in a cell's details: a role is an invite to a device not in it, or a change of a member's. */
	const ACT: Record<string, [string, string]> = {
		member: ['Share, read and write', 'Let it write'],
		reader: ['Share, read only', 'Make read-only'],
		expel: ['Remove', 'Remove'],
		unjoin: ['Unjoin', 'Unjoin'],
		wipe: ['Wipe its copy', 'Wipe its copy']
	};

	/** The cell open, with the acts for that device × database alone and why they are grayed. */
	const pair = $derived.by(() => {
		const row = open?.row && open.col && devices.find((r) => rowKey(r) === open?.row);
		const col = row && drawn.find((c) => colKey(c) === open?.col);
		if (!row || !col) return null;
		const g = glance(row, col, +$now);
		const acts = row.this || !col.chain || !col.held ? [] : cellActs(g.cell?.state, !!row.device);
		return { row, col, g, acts, why: acts.length ? barred(dbs.find((d) => d.db === col.db), $account?.key) : '' };
	});
	/** The database menu open: its column and its sync. */
	const menu = $derived.by(() => {
		const col = open?.col && !open.row && drawn.find((c) => colKey(c) === open?.col);
		return col ? { col, d: dbs.find((d) => d.db === col.db && d.chain) } : null;
	});
	/**
	 * Another device's menu, its name tapped (da-jlyyr): rename, remove and sync all, each in the databases this
	 * device may change, grayed with the reason where it may change none. vividn, 2026-11-10: «Clicking on a device
	 * should let you rename, remove, and sync all (which then adds all the databases for syncing).» This device's
	 * name is the settings', and its leaving each database's menu's.
	 */
	const device = $derived.by(() => {
		const row = open?.row && !open.col && devices.find((r) => !r.this && rowKey(r) === open?.row);
		return row && grid ? { row, ...deviceActs(row, grid.chains, dbs, $account?.key) } : null;
	});

	/** A device's last sync in a column's database, as its row in `table` has it: none where it is not in it. */
	function lastSync(row: GridRow, col: { db: string }, cell: GridCell | null): Cell | undefined {
		const r = row.this ? rows.find((r) => r.here) : cell ? rows.find((r) => r.endpoints[col.db] === cell.endpoint) : undefined;
		const c = r?.cells[col.db];
		return c && c.mark !== 'none' ? c : undefined;
	}

	async function databases(): Promise<string[]> {
		const names = (await listDatabases()).filter((n) => n !== INTERNAL_DB);
		return names.includes(db) ? names : [db, ...names];
	}

	async function read(_epoch?: number): Promise<void> {
		if (reading) return void (again = true);
		reading = true;
		try {
			do {
				again = false;
				begun = heard;
				const listed = await databases();
				if (listed.join() !== dbs.map((d) => d.db).join()) {
					stops.forEach((stop) => stop());
					stops = listed.map((db) => onAnyChange(() => void later(), db));
				}
				// Not the JSON asked for (a process killed mid-write): the view stays as it was.
				dbs = await readSync(listed).catch(() => dbs);
				// After every database is read, so the worker holds each one's file for the grid to open.
				grid = await syncAct(db, gridArgv()).then((r) => (r.code === 0 ? (JSON.parse(r.stdout) as Grid) : grid), () => grid);
			} while (again);
		} finally {
			reading = false;
		}
	}

	/**
	 * Every write to a database listed, read once the page has answered and
	 * been quiet a beat past a layout behind's second (`lag`, Layout.svelte),
	 * unless a read began since (da-77hqt). A write the page's epoch carries
	 * has been read on it by then, in front at once and behind after that
	 * second; what is left is a write the epoch does not carry: to another
	 * database, a sync session's own run, a quiet one. So every write is read
	 * by a read begun after it was heard: the epoch's, its own, or a later
	 * write's. A read of every database at each write, the moment it landed,
	 * made a tap in collect wait on them with this layout behind.
	 */
	async function later(): Promise<void> {
		const mine = ++heard;
		await settled();
		await new Promise((resolve) => setTimeout(resolve, QUIET_MS + 100));
		if (mine === heard && begun < mine) void read();
	}

	onDestroy(() => stops.forEach((stop) => stop()));

	async function resolve(link: string | null): Promise<void> {
		// A new link is a new card: the last one's outcome goes with it.
		card = null;
		approval = {};
		const records = link && approveRecords(link);
		if (!link || !records) return;
		// A batch approves at once (da-7bjai): every record's words. One starting a chain is held by no copy here.
		const all = records[0].type === 'genesis' ? [] : await readSync(await databases());
		const d = all.find((d) => d.chain && d.chain === records[0].chain);
		// None found, and one unread may be that chain's: said, never taken for none held (da_z1eh3lgn).
		const unread = d ? [] : all.filter((d) => d.unread);
		const words = [...records.flatMap((r) => approvalWords(r, d, ownKeys(), !!unread.length)), ...unread.map((d) => `${unreadWords(d)}. It may be in this chain.`)];
		if (link === $approving) card = { link, db: d?.db, words, unread: !!unread.length };
	}

	async function resolveJoin(ticket: string | null): Promise<void> {
		join = null;
		if (!ticket) return;
		const about = await ticketAbout(ticket).catch(() => undefined);
		const names = await databases();
		const dbs = await Promise.all((await readSync(names)).map(async (d) => ({ db: d.db, d, alone: !!d.chain && (await canLeave(d.db)) })));
		// Joining a database that holds entries mixes them with the chain's: a new one is chosen then (da-bedyz),
		// as it is for one in another chain, which a database cannot leave for this one (da-48kc3), and for a
		// reader's invite: its copy is theirs to watch, not to mix into your own (da-wm9wb). One unread stays chosen,
		// for the card to say so and offer a new one (`joinWords`, da_z1eh3lgn).
		const page = dbs.find((c) => c.db === db);
		const elsewhere = !!page?.d.chain && page.d.chain !== about?.chain && !page.alone;
		const target = about?.role === 'reader' || elsewhere || (await holdsEntries(db)) ? null : db;
		const refused = about ? undefined : 'Not a join link: it carries no ticket.';
		const fresh = newDbName(about?.db ?? about?.from, names);
		if (ticket === $joining) join = { ticket, about, dbs, target, fresh, user: username(), refused };
	}

	/**
	 * How far a join is: its apply's `done` of `of` ops, once the ops are in.
	 * Each step holds the database, so a command typed meanwhile waits for it.
	 */
	const joinProgress = (a?: SyncState['applying']) =>
		a
			? `Joining: ${a.done.toLocaleString()} of ${a.of.toLocaleString()} ops applied… A command typed meanwhile waits for the step under way.`
			: 'Joining…';

	const joinHere = (j: NonNullable<typeof join>, into: string) =>
		doing(async () => {
			// The name in the field is kept as typed, and refused before the join
			// as `--label` is; emptied, none: the chain assembles one.
			const typed = (j.named ?? offered(j, into)).trim() || undefined;
			ok(await syncAct(into, labelCheckArgv(typed ?? suggestedLabel(into))));
			if (typed) setDeviceName(typed);
			kept = { ...kept, name: deviceName() };
			// The username is this browser's, which every chain it enters is told (da-xza37).
			setUsername(j.user);
			const r = await syncConnect(into, j.ticket, typed);
			joining.drop();
			// No member answered: the join is kept, and the first sync starts once one is online (da-4qpwf).
			// Across a sync floor it joined, and no entry moved (da-52vdj).
			const from = j.about?.from ?? 'the inviting device';
			const done = r.pending
				? `${r.said ? `${r.said.charAt(0).toUpperCase()}${r.said.slice(1)}. ` : ''}Joined: syncing starts when ${from} or another device in the chain is online.`
				: r.floor
					? `Joined. ${r.floor}`
					: `Joined: ${r.got} op(s) came in from ${r.label}, ${r.sent} went to it.`;
			if (into === db) return void (join = { ...j, done });
			// The page opens on the database joined, so what came in is what is shown (da-bedyz).
			joinedInto.set(done);
			void load(withDb(routed('/sync/join'), into));
		});

	async function doing(what: () => Promise<unknown>): Promise<void> {
		busy = true;
		failure = '';
		try {
			await what();
		} catch (e) {
			failure = (e as Error).message;
		} finally {
			busy = false;
			void read();
		}
	}

	function ok(r: RunResult): RunResult {
		if (r.code !== 0) throw cliError(r.stderr);
		return r;
	}

	// A declaration, hoisted: the effect above runs as it is created, before this line.
	function addDevice(db: string, reader = false): Promise<void> {
		return doing(async () => {
			adding = true;
			copied = '';
			const named = await startName(db);
			if (named) ok(await syncAct(db, labelCheckArgv(named)));
			// The ticket waits for this device to reach its relay, up to 30 s (da-kfhty).
			waiting = 'Making the invite…';
			try {
				const invite = await newInvite(db, reader);
				// The chain it started describes this device: a name typed is its label.
				if (named) ok(await syncAct(db, renameArgv(named)));
				const ticket = await syncOffer(db, invite);
				const { relay = false } = await ticketAbout(ticket);
				const link = joinLink(ticket);
				const expires = Date.parse(invite.expires);
				offer = { db, ticket, link, svg: await qr(link), until: when(expires), expires, id: invite.id, relay, reader };
			} finally {
				waiting = '';
			}
		});
	}

	/** The name a first invite starts `db`'s chain with: the one kept here, unless it is the suggestion; none in a chain. Throws where that can't be read (da_z1eh3lgn). */
	async function startName(db: string): Promise<string | undefined> {
		const [d] = await readSync([db]);
		if (d.unread) throw new Error(unreadWords(d));
		return !d.chain && kept.name && kept.name !== suggestedLabel(db) ? kept.name : undefined;
	}

	const share = (link: string) => navigator.share({ title: 'Join a datum sync chain', url: link }).catch(() => {});

	/** A share of the page's database: a database in no chain starts one as it is first shared, with the name kept in the settings (da-5wlnr, da-yts41). */
	const shareDb = (reader: boolean) => addDevice(db, reader);

	/** The share panel's copy of `what`, said once it is on the clipboard. */
	const copy = (what: string, text: string) =>
		(navigator.clipboard?.writeText(text) ?? Promise.reject()).then(
			() => (copied = `Copied the ${what}.`),
			() => (copied = `This browser did not let the page copy the ${what}.`)
		);

	/** «Add device» closed, by Done or any road the sheet closes by: its share and its code field go with it. */
	function closeAdding(): void {
		adding = false;
		offer = null;
		copied = '';
		typed = '';
	}

	/** A code given in «Add device»: the join card for its ticket, with its database choice (da-bedyz). */
	function enter(typed: string): void {
		const ticket = ticketOf(typed);
		if (!ticket) return;
		closeAdding();
		joining.set(ticket);
	}

	/**
	 * The settings kept: this device renamed in every database it syncs, a
	 * client being one name, and kept here for each chain it starts; the
	 * username beside it this browser's in every chain (da-xza37). An empty
	 * name is none: the chain assembles one (da-xijlw). The relay is the page's
	 * database's copy's, and its endpoint binds through it once written.
	 */
	/** Whether the settings differ from what is kept: Save writes nothing otherwise, so it waits. */
	const unsaved = $derived(
		!!edit && (!!owed || edit.name.trim() !== edit.was.trim() || edit.user.trim() !== kept.user || (edit.relay ?? cur.relay ?? '').trim() !== (cur.relay ?? ''))
	);
	const saveSettings = (e: NonNullable<typeof edit>) =>
		doing(async () => {
			const [name, user, relay] = [e.name.trim(), e.user.trim(), e.relay?.trim()];
			const changed = name !== e.was.trim() || user !== kept.user;
			const renamed = !!owed?.renamed || name !== e.was.trim();
			// Listed here, before anything is kept: `dbs` is empty until the first read ends (da_norae6nv).
			const all = changed || owed ? (await databases()).filter((db) => changed || owed?.dbs.includes(db)) : [];
			if (relay !== undefined && relay !== (cur.relay ?? '')) {
				ok(await syncAct(db, relayArgv(relay || null)));
				// Held as written, so the sheet opened again before the next read shows it.
				dbs = dbs.map((d) => (d.db === db ? { ...d, relay: relay || null } : d));
			}
			if (renamed && name) ok(await syncAct(db, labelCheckArgv(name)));
			setUsername(user);
			if (renamed) setDeviceName(name);
			kept = { name: deviceName(), user: username() };
			// Kept first, since the CLI is handed both from there; one chain's failure keeps no other from being told.
			// All are owed until told, so a reload midway forgets none.
			const untold: string[] = [];
			let left = all;
			const oweLeft = () => owe(left.length ? { renamed, dbs: left } : null);
			oweLeft();
			for (const db of all)
				try {
					const [d] = await readSync([db]);
					if (d.unread) throw new Error(d.unread);
					if (d.this) ok(await syncAct(db, !renamed ? userArgv(user) : name ? renameArgv(name) : unsetRenameArgv()));
					left = left.filter((other) => other !== db);
					oweLeft();
				} catch (e) {
					untold.push(`${db} (${(e as Error).message})`);
				}
			if (untold.length) throw new Error(`Not told yet, Save tries again: ${untold.join(', ')}`);
			edit = null;
		});

	/**
	 * `act`, an expel of `label` from `dbs`, and their vaults disconnected after it where the person says so
	 * (da_7qwl86wl). What `act` returns, the CLI's words, says where another person's own grant goes on (da_31jt4m03).
	 */
	async function expelling(label: string, dbs: string[], act: () => Promise<string>): Promise<void> {
		const cut = await alsoDisconnect(label, dbs);
		if (!cut) return;
		const theirs = theirGrant(await act(), cut.length > 0);
		if (!cut.length && !theirs) return;
		vaultSaid = [await disconnectAll(cut), theirs].filter(Boolean).join(' ');
		readVaultHere();
	}

	const expel = (label: string, endpoint: string, d = db) =>
		doing(async () => {
			if (!(await confirm(expelWords(label, [d]), 'expel'))) return;
			await expelling(label, [d], async () => ok(await syncAct(d, expelArgv(endpoint))).stdout);
		});

	/** The device menu's acts (da-jlyyr): each the chain's own record, so it syncs as any membership change. */
	const renameDevice = (label: string, ins: { db: string; endpoint: string }[]) =>
		doing(async () => {
			const name = (await ask(`Rename ${label}. The name every device of ${ins.map((x) => x.db).join(', ')} shows for it:`, 'rename', label))?.trim();
			if (!name || name === label) return;
			ok(await syncAct(ins[0].db, labelCheckArgv(name)));
			for (const x of ins) ok(await syncAct(x.db, renameArgv(name, x.endpoint)));
		});

	const removeDevice = (label: string, ins: { db: string; endpoint: string }[]) =>
		doing(async () => {
			const dbs = ins.map((x) => x.db);
			if (!(await confirm(expelWords(label, dbs), 'remove'))) return;
			await expelling(label, dbs, async () => {
				const said: string[] = [];
				for (const x of ins) said.push(ok(await syncAct(x.db, expelArgv(x.endpoint))).stdout);
				return said.join('\n');
			});
			open = null;
		});

	/** Sync all: an invite sealed to the device for each database here it is not in, a database in none starting its chain. */
	const syncAll = (device: string, to: { db: string }[]) =>
		doing(async () => {
			const lines: string[] = [];
			// Every name before the first grant: one unread stops them all, none granted unsaid.
			const names = await Promise.all(to.map((t) => startName(t.db)));
			for (const [i, t] of to.entries()) {
				const named = names[i];
				if (named) ok(await syncAct(t.db, labelCheckArgv(named)));
				const invite = await newInvite(t.db);
				if (named) ok(await syncAct(t.db, renameArgv(named)));
				lines.push(await granting(t.db, device, 'member', undefined, invite));
			}
			said = lines.join('\n');
		});

	/** An unjoin previews first (da-ry11c): the confirm names the device and what goes. */
	const unjoin = (label: string, endpoint: string, d = db) =>
		doing(async () => {
			const preview = JSON.parse(ok(await syncAct(d, unjoinArgv(endpoint))).stdout) as PurgePreview;
			if (!(await confirm(unjoinWords(label, d, preview), 'unjoin', label))) return;
			await expelling(label, [d], async () => ok(await syncAct(d, unjoinArgv(endpoint, true))).stdout);
		});

	/** A wipe takes typing the device's name, as an unjoin does. */
	const wipe = (label: string, endpoint: string, d: string) =>
		doing(async () => {
			if (!(await confirm(wipeWords(label, d), 'wipe', label))) return;
			await expelling(label, [d], async () => {
				const { stdout } = ok(await syncAct(d, wipeArgv(endpoint)));
				said = stdout.split('\n').filter((l) => !theirGrant(l)).join('\n').trim();
				return stdout;
			});
		});

	/**
	 * `device` invited to `d` as `role`, the invite's ticket made here as a share's is: what the CLI says of it.
	 * Each chain the device is live in here is synced, so the invite reaches it now if it is online: the
	 * CLI picks one of them as the carrier (one this copy writes to) and does not say which, so all are
	 * pushed, and one that fails is a device away, which the invite waits for in the chain.
	 */
	async function granting(d: string, device: string, role: 'member' | 'reader', name?: string, made?: Invite): Promise<string> {
		waiting = 'Making the invite…';
		try {
			const invite = made ?? (await newInvite(d, role === 'reader'));
			const said = ok(await syncAct(d, grantArgv(device, role, await syncOffer(d, invite), invite.id, name))).stdout.trim();
			const row = grid?.devices.find((r) => r.device === device);
			for (const c of grid?.chains ?? []) if (c.db !== d && LIVE.includes(row?.cells[c.chain]?.state ?? '')) void syncNow(c.db).catch(() => {});
			return said;
		} finally {
			waiting = '';
		}
	}

	/** A cell's dropdown chose `what`: a role is an invite, or a role change for a live member; the rest confirm first. */
	function cellAct(row: GridRow, col: { chain: string | null; db: string }, what: string): void {
		const cell = col.chain ? row.cells[col.chain] : null;
		if (what === 'expel' && cell) return void expel(row.label, cell.endpoint, col.db);
		if (what === 'unjoin' && cell) return void unjoin(row.label, cell.endpoint, col.db);
		if (what === 'wipe' && cell) return void wipe(row.label, cell.endpoint, col.db);
		const role = what as 'member' | 'reader';
		void doing(async () => {
			if (cell && LIVE.includes(cell.state)) return void (said = ok(await syncAct(col.db, roleArgv(cell.endpoint, role))).stdout.trim());
			if (!row.device) return;
			const name = await ask(`Invite ${row.label} to ${col.db} as a ${role === 'reader' ? 'reader' : 'member'}. The name it takes on that device:`, 'invite', col.db);
			if (name) said = await granting(col.db, row.device, role, name === col.db ? undefined : name);
		});
	}

	const addAdmin = (d: DbSync) =>
		doing(async () => {
			// Signed in, the admin passkey is the sign-in passkey, no second credential (da-wsx4k); one this browser
			// cannot name is made anew, for signing in and admin. A stored one proves itself first, by an
			// assertion: a locked chain's approval, checked before the record is written. A chain with no admin
			// is «Use login key as admin»'s, below.
			let passkey = $account && ((await recognise(dbs.flatMap((x) => x.admins ?? []))) ? provenPasskey() : accountPasskey());
			let expect: string | undefined;
			if (passkey && !provenPasskey() && d.admins?.length) expect = adminKeyOf(passkey) ?? undefined;
			if ($account && !passkey) {
				const one = await movedToOne();
				if (!one) return void (said = 'No admin added: no passkey was named.');
				if (one.moved.includes(d.db)) return;
				passkey = one.passkey;
			}
			if (!passkey) {
				const label = await ask('Name the passkey', 'add', 'passkey');
				if (!label) return;
				passkey = await createPasskey(label);
			}
			// A locked chain its account is no admin of takes the account too, in the one approval: so the chain is
			// the account's, and this is how a chain the move to one passkey missed is moved.
			if ($account && d.admins?.length && !d.admins.some((a) => a.key === $account.key)) passkey = JSON.stringify({ ...JSON.parse(passkey), account: $account.key });
			ok(await syncAct(d.db, adminAddArgv(passkey), undefined, expect));
			// Made or proved in this tab, every way here: an approval card in it may say the key is this browser's.
			const key = adminKeyOf(passkey);
			if (key) markOwn([key]);
		});

	/**
	 * «Use login key as admin» (da-3y39q): the chain takes the account key and the sign-in passkey, and the account
	 * record is published then, so a device signing in finds it (`makeAccounts`, which the logo's menu runs too,
	 * da-wfa65). The passkey kept here, or named by a chain here, among its admins or those it removed (da-eyxgc).
	 */
	const useLoginKey = (d: DbSync) => doing(() => makeAccounts(d.db, dbs.flatMap((x) => [...(x.admins ?? []), ...(x.removed ?? [])])));

	/**
	 * A new passkey that signs in and approves, for an account whose sign-in passkey this browser cannot name as
	 * an admin (one made before da-wsx4k): signed in with it, a new account, and each chain here the old account
	 * administers takes it and its account as admins, the older passkey approving. Its public key and the
	 * databases moved; null if none was named.
	 */
	async function movedToOne(): Promise<{ passkey: string; moved: string[] } | null> {
		const label = await ask('Name the passkey', 'make', 'datum');
		if (!label) return null;
		const old = $account?.key;
		const was = signedInWith();
		const { key, prf } = await signedIn(label, undefined, tap);
		const passkey = accountPasskey()!;
		const moved: string[] = [];
		const missed: string[] = [];
		for (const d of dbs.filter((d) => d.chain && d.admins?.some((a) => a.key === old))) {
			waiting = `Approve with your older passkey: ${d.db} takes the new one as its admin…`;
			// One not approved is said, and the rest go on: «Add passkey» on it moves it later, the older passkey approving.
			const r = await syncAct(d.db, adminAddArgv(JSON.stringify({ ...JSON.parse(passkey), account: key })), was).catch((e: Error) => ({ code: 1, stderr: e.message }));
			(r.code === 0 ? moved : missed).push(d.db);
		}
		waiting = '';
		await syncAccountRecord(prf);
		oneSaid = missed.length
			? `One passkey now signs you in. ${missed.join(', ')} did not take it: «Add passkey» there, approved with your older passkey, moves ${missed.length === 1 ? 'it' : 'each'}; keep the older passkeys until then.`
			: 'One passkey now signs you in and approves. Your older datum passkeys can be removed from your password manager.';
		return { passkey, moved };
	}
	let oneSaid = $state('');

	/**
	 * The account and admins (`asking`) whose check found the sign-in passkey no admin, '' for none; and the accounts told
	 * «Not now». A check still out, or of admins read before, offers nothing (da_26qpglq0).
	 * Offered only where this tab signed in, whose assertion matched no admin: after a reload nothing tells a
	 * passkey from before apart from one synced here, and «Add admin» finds out as it is asked.
	 */
	let stranger = $state('');
	const NOT_NOW = 'datum.onePasskeyNotNow';
	let notNow = $state<string[]>(browser ? (() => { try { return JSON.parse(localStorage.getItem(NOT_NOW) ?? '[]'); } catch { return []; } })() : []);
	const admins = $derived(dbs.flatMap((d) => d.admins ?? []));
	const asking = $derived([$account?.key, ...admins.map((a) => a.key)].join());
	$effect(() => {
		const of = asking;
		if (!signedInWith()) return void (stranger = '');
		void recognise(admins).then((k) => {
			if (of === asking) stranger = k ? '' : of;
		});
	});
	// A chain with no admin is «Use login key as admin»'s: offered only where a chain here is locked (da-3y39q).
	const offerOne = $derived(!!$account && stranger === asking && !notNow.includes($account.key) && admins.length > 0);
	function notNowOne(): void {
		notNow = [...notNow, $account!.key];
		try {
			localStorage.setItem(NOT_NOW, JSON.stringify(notNow));
		} catch {
			// Offered again at the next load.
		}
	}

	/**
	 * Sign this tab in to sync with a passkey, a new one when `make` (da-nf1p4); with an old one, what its account's
	 * record listed and joined is said, a failure where a chain is neither here nor on its way (da-hapmy, da-0u543).
	 */
	const signInHere = (make: boolean) =>
		doing(async () => {
			signSaid = '';
			const r = await passkeySignIn(make ? () => ask('Name the passkey', 'make', 'datum') : undefined, tap, askDeviceName);
			if (r && !make) [failure, signSaid] = r.ok ? ['', r.said] : [r.said, ''];
		});
	let signSaid = $state('');

	/**
	 * A new passkey's sign-in waiting for a tap of its own, which Safari asks after the create (da-9xx29): its
	 * button runs the ceremony from its own handler. Cancelled, the passkey stays made and unused.
	 */
	let oneTap = $state<{ run: () => void; cancel: () => void } | null>(null);
	const tap: Tap = (run) =>
		new Promise((ok, no) => {
			oneTap = {
				run: () => ((oneTap = null), void run().then(ok, no)),
				cancel: () => ((oneTap = null), no(new Error('Not signed in with your new passkey: it is made, and signing in with a passkey uses it.')))
			};
		});

	// The relay drops the account record 7 days after its signing (da-6vmak): read
	// when it was, signed in and each half hour, no passkey asked.
	$effect(() => {
		if (!$account) return;
		void readRecordSigned().catch(() => {});
		const timer = setInterval(() => void readRecordSigned().catch(() => {}), 30 * 60_000);
		return () => clearInterval(timer);
	});
	/** What the record's notice says: within 2 days of its lapsing on the last relay, when; else null. */
	const lapsing = $derived.by(() => {
		const at = $recordLapses;
		if (!$account || at === undefined) return null;
		// None on the relay (lapsed, or never published): said only where a chain here is the account's.
		if (at === null)
			return dbs.some((d) => d.admins?.some((a) => a.key === $account.key)) ? 'Your account’s chain list isn’t on the relay: a device signing in won’t find these chains' : null;
		if (at - $now.getTime() >= 2 * 86_400_000) return null;
		const days = Math.max(1, Math.ceil((at - $now.getTime()) / 86_400_000));
		return `Your account’s chain list on the relay lapses in ${days} ${days === 1 ? 'day' : 'days'}`;
	});
	/** Sign the record again, the passkey asked once: only on the press. */
	const renewRecord = () =>
		doing(async () => {
			const { prf } = await signedIn();
			await syncAccountRecord(prf);
		});

	/** What signing a CLI in said (da-mzqs4), once it is signed in. */
	let loginSaid = $state<string | null>(null);

	/** Sign in the `datum sync login` this page was opened for, the tab signed in first if it is not. */
	const loginHere = (link: string) =>
		doing(async () => {
			let prf: string | undefined;
			if (!$account) {
				if (!(await prfOffered())) throw new Error(NO_PRF);
				prf = (await signedIn()).prf;
			}
			await syncLogin(link, prf);
			loggingIn.set(null);
			// This tab signed in just now joins the account's chains as a sign-in does (da_xn25dqg6).
			const joined = prf ? ` ${signInWords(await syncAccountRecord(prf, askDeviceName)).said}` : '';
			loginSaid = `The CLI is signed in to your account, and joins its chains.${joined}`;
		});

	/**
	 * The sync vault's store this database keeps (da-ogywr), and what its connect said: «Add Sync Vault» (da_v9x8za8k).
	 */
	let vault = $state<Vault | null>(null);
	/** The sync vault is this database's one sync relay: its ops kept for devices not online together (da-ogywr). */
	const syncRelays = $derived(vault?.store ? 1 : 0);
	let vaultSaid = $state('');
	/** Whether this load came back from Dropbox's Allow screen, which cleared the passkey's PRF output (da_qq995hf3). */
	let fromDropbox = $state(false);
	const readVaultHere = () =>
		void readVault(db)
			.then((v) => (vault = v))
			.catch(() => {});
	$effect(() => {
		// Again after each of its leader's exchanges, whose waits it says (da_qq995hf3).
		void ours?.vaulted;
		if (browser && db) untrack(readVaultHere);
	});
	// Dropbox's Allow screen's answer, once the page is back on the database it began on.
	$effect(() => {
		const answer = $dropboxAnswer;
		if (!answer) return;
		untrack(() =>
			doing(async () => {
				dropboxAnswer.set(null);
				fromDropbox = true;
				vaultSaid = await finishDropbox(answer, () => (vaultSaid = SIGNING));
				// Its first exchange says whether the account's door waits on the passkey (da_qq995hf3).
				await vaultNow(db);
				readVaultHere();
			})
		);
	});
	/** The vault's account door, waiting on the passkey a reload cleared (da_qq995hf3): one touch reads it. */
	const readVaultByPasskey = () =>
		doing(async () => {
			await vaultByPasskey(db);
			readVaultHere();
		});
	/** A locked chain's vault waiting for its pin (da_0p5824qz): the passkey approves it, as «Add Sync Vault» does. */
	const approveVaultPin = () =>
		doing(async () => {
			vaultSaid = await approvePin(db).then(
				() => '',
				() => UNSIGNED
			);
			readVaultHere();
		});
	/** To Dropbox's Allow screen, for this database or, `read`, its readers. */
	const connectVault = (read = false) => void connectDropbox(db, vault?.client_id || APP_KEY, read);
	const disconnectVault = () =>
		doing(async () => {
			const dropbox = vault?.store === 'dropbox';
			const words = dropbox
				? `Disconnect ${db}’s vault from Dropbox? This browser forgets its grant. Your other devices go on with it; where none has it, it is ended at Dropbox. The vault’s files stay in the app folder.`
				: `Disconnect ${db}’s vault from ${vault ? vaultIs(vault) : 'its store'}? Its key is forgotten in this browser, not ended: delete it at the provider. The vault’s files stay.`;
			if (dropbox && vault?.full) {
				const every = 'every device';
				const picked = await choose(`${words} Or disconnect every device and agent: its access is ended at Dropbox, and you connect it once more.`, ['this browser', every], 'cancel', 'run');
				if (!picked) return;
				if (picked === every) {
					vaultSaid = await disconnectAll([db]);
					return readVaultHere();
				}
			} else if (!(await confirm(words, 'disconnect'))) return;
			await disconnectStore(db);
			vaultSaid = dropbox ? 'Disconnected from Dropbox.' : 'Disconnected: the key is forgotten here; delete it at the provider.';
			readVaultHere();
		});

	const removeAdmin = (d: DbSync, a: Admin) =>
		doing(async () => {
			const last = d.admins?.length === 1;
			const unlock = 'This unlocks the chain: any device can add, expel or rename devices.';
			if (last && !(await confirm(unlock, 'unlock'))) return;
			ok(await syncAct(d.db, adminRemoveArgv(a.key, last)));
		});

	const ack = (db: string, n: Notice) => doing(async () => ok(await ackNotice(db, n)));

	/** Stop syncing: leave the chain from any chain, for a fresh start (da-j8c4l). */
	const leave = (d: DbSync) =>
		doing(async () => {
			const words = `Stop syncing ${d.db} on this device? It leaves ${d.db}’s sync chain and sends and receives nothing more. This device keeps every entry, its own and those it received. The chain’s other devices keep their copies, with what this device wrote until now: nothing is deleted anywhere. Sharing ${d.db} again starts a new chain.`;
			if (!(await confirm(words, 'stop syncing'))) return;
			// A departure leaves only once a member holds it (da-dsob1), which this page's sync
			// delivers: each session it ends well is a reason to try again (da-2o19r).
			const until = Date.now() + deliverMs();
			try {
				for (;;) {
					const since = Date.now();
					const r = await syncAct(d.db, leaveArgv());
					if (!unheld(r)) return void ok(r);
					waiting = 'Telling the chain’s other devices that this one is leaving…';
					if (!(await syncedSince(d.db, since, until - Date.now()))) break;
				}
			} finally {
				waiting = '';
			}
			const unheard = `No device of the chain could be reached to receive this device’s departure. ${d.db} stays in the chain, writing nothing, until a sync delivers it; press Stop syncing again then. Stop now, telling no one?`;
			if (!(await confirm(unheard, 'stop anyway'))) return;
			// A member may have come up while the question was open (da-48g3o): one sync, and the leave again, which forces only if still unheard.
			await syncNow(d.db);
			const again = await syncAct(d.db, leaveArgv());
			ok(unheld(again) ? await syncAct(d.db, leaveArgv(true)) : again);
		});

	const pause = (d: DbSync) => doing(async () => ok(await syncAct(d.db, pausedArgv(!d.paused))));

	const approveHere = (c: { link: string; db?: string }) =>
		doing(async () => {
			const code = await approve(c.link);
			if (!c.db) return void (approval = { code });
			ok(await approveInto(c.db, c.link, code));
			approving.drop();
			approval = {
				done: `Approved in ${c.db}. It reaches the device that asked when it next syncs: press Enter at its prompt — nothing to paste.`
			};
		});

	function dismiss(): void {
		approving.set(null);
		approval = {};
	}

	const hm = (at: number) => new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: false });
	/** How long ago `t` was, in words: «just now», «3h ago». */
	const agoWords = (t: number) => {
		const a = ago(t, +$now);
		return a === 'now' ? 'just now' : `${a} ago`;
	};
	/** `at` as a link's «until»: the time today, the date and time on another day — an invite lasts days (da-4qpwf). */
	const when = (at: number) =>
		new Date(at).toDateString() === new Date().toDateString() ? hm(at) : `${new Date(at).toLocaleDateString([], { month: 'short', day: 'numeric' })} ${hm(at)}`;
</script>

<Pane title="sync" bind:body>
	<div class="sync">
		{#if $approving}
			<section class="card approve">
				<p class="head">Approve with your passkey?</p>
				{#if card}
					<ul class="what">
						{#each card.words as line}<li>{line}</li>{/each}
					</ul>
				{:else if !approveRecords($approving)}
					<p class="failure selectable">Not an approve link: it carries no record.</p>
				{/if}
				{#if approval.done}
					<p class="done selectable">{approval.done}</p>
				{:else if approval.code}
					<p>{card?.unread ? 'No database this browser could read is in that chain.' : 'This browser holds no copy of that chain’s database.'} Paste this at the prompt that asked:</p>
					<code class="code selectable">{approval.code}</code>
				{/if}
				<div class="actions">
					{#if !approval.done && !approval.code}
						<button type="button" class="command" use:act={'run'} disabled={busy || !card} onclick={() => card && approveHere(card)}>Approve with passkey</button>
					{/if}
					<button type="button" class="command close" use:act={'show'} onclick={dismiss}>Dismiss</button>
				</div>
			</section>
		{/if}
		{#if $loggingIn}
			<!-- `datum sync login`'s link (da-mzqs4): the account goes to whoever made it, so it asks first. -->
			<section class="card login">
				<p class="head">Sign in a datum CLI?</p>
				<p>The CLI that printed this link gets your account: it joins your account’s chains and reads which they are. It keeps no key that signs for the account: adding or expelling a device asks your passkey each time.</p>
				<p class="only">
					Only if you ran <code>datum sync login</code> yourself, just now, and it shows the code <code class="code selectable">{loginCode($loggingIn)}</code>.
					If someone sent you this link, close it.
				</p>
				<div class="actions">
					<button type="button" class="command" use:act={'open'} disabled={busy} onclick={() => $loggingIn && loginHere($loggingIn)}
						>{$account ? 'Sign in the CLI' : 'Sign in with a passkey'}</button
					>
					<button type="button" class="command close" use:act={'show'} onclick={() => loggingIn.set(null)}>Dismiss</button>
				</div>
			</section>
		{/if}
		{#if loginSaid}
			<section class="card login">
				<p class="done selectable">{loginSaid}</p>
				<div class="actions">
					<button type="button" class="command close" use:act={'show'} onclick={() => (loginSaid = null)}>Dismiss</button>
				</div>
			</section>
		{/if}
		{#if joinedSaid && !$joining}
			<section class="card join" data-db={db}>
				<p class="head">Joined a sync chain</p>
				<p class="done selectable">{joinedSaid}</p>
				<div class="actions">
					<button type="button" class="command close" use:act={'show'} onclick={() => (joinedSaid = null)}>Dismiss</button>
				</div>
			</section>
		{/if}
		{#if $joining}
			<section class="card join" data-db={join ? into : undefined}>
				<p class="head">Join a sync chain?</p>
				{#if join}
					{#if join.about && !join.done}
						<!-- Which database joins: one of this browser's, or a new one (da-bedyz). -->
						<label class="name into"
							>Join with
							<select
								disabled={busy}
								value={join.target ?? ''}
								onchange={(e) => join && (join.target = e.currentTarget.value || null)}
							>
								{#each join.dbs as c (c.db)}<option value={c.db}>{c.db === db ? `${c.db} (this page’s)` : c.db}</option>{/each}
								<option value="">a new database</option>
							</select></label
						>
						{#if join.target === null}
							<label class="name fresh"
								>New database’s name <input type="text" bind:value={join.fresh} disabled={busy} spellcheck="false" autocomplete="off" /></label
							>
						{/if}
					{/if}
					<ul class="what">
						{#each joinSaid.words as line}<li>{line}</li>{/each}
					</ul>
					{#if join.done}
						<p class="done selectable">{join.done}</p>
					{:else if busy}
						<!-- A first join of years of history takes a while: it says how far it is (da-89ujs). -->
						<p class="quiet joining selectable" role="status">{joinProgress($syncStates[into]?.applying)}</p>
					{:else if joinSaid.refused}
						<p class="failure selectable">{joinSaid.refused}</p>
					{:else if !joinSaid.other}
						<label class="name"
							>This device’s name <input
								type="text"
								value={join.named ?? offered(join, into)}
								oninput={(e) => join && (join.named = e.currentTarget.value)}
								spellcheck="false"
								autocomplete="off"
							/></label
						>
						<label class="name user">Your username (optional) <input type="text" bind:value={join.user} spellcheck="false" autocomplete="username" /></label>
					{/if}
				{/if}
				<div class="actions">
					{#if join && !join.done && !joinSaid.refused && joinSaid.other}
						<button type="button" class="command" use:act={'show'} disabled={busy} onclick={() => join && (join.target = null)}>Join as a new database</button>
					{:else if join && !join.done && !joinSaid.refused}
						<button type="button" class="command" use:act={'run'} disabled={busy} onclick={() => join && joinHere(join, into)}>Join</button>
					{/if}
					<button type="button" class="command close" use:act={'show'} onclick={() => joining.set(null)}>Dismiss</button>
				</div>
			</section>
		{/if}

		{#if logsOpen}
			<!-- The sync logs (da_xjct6cm1): the whole widget, oldest first, until Back; its buttons under the newest, in view wherever it is scrolled (da_w9x6brct). -->
			<section class="logs" data-db={db}>
				<ul class="selectable">
					{#each lines as l (l.at + l.level + l.text)}
						<li class:failure-text={l.error}><time>{clockSecondsLabel(new Date(l.at))}</time> <span data-sync-trouble={l.trouble}>{#each l.text.split('\n') as part}<span>{part}</span>{/each}</span></li>
					{:else}
						<li class="quiet">Nothing said yet.</li>
					{/each}
				</ul>
				<div class="actions">
					<button type="button" class="command" use:act={'show'} onclick={() => ((logsOpen = false), (copied = ''))}>Back</button>
					<!-- To paste from a phone (da_1s22oxyu): the build and the browser first, as they are half the answer. -->
					<button type="button" class="command" use:act={'copy'} onclick={() => copy('logs', logText(logHead(), lines, clockSecondsLabel))}>Copy</button>
					<!-- vividn: «different standard levels. DEBUG, INFO, WARN, ERROR […] a radio style set of buttons». -->
					<div class="levels" role="radiogroup" aria-label="how much the logs say">
						{#each LEVELS as l (l)}<button type="button" role="radio" aria-checked={level === l} onclick={() => setLevel(l)}>{l}</button>{/each}
					</div>
					<span role="status">{copied}</span>
				</div>
			</section>
		{:else}
		<header data-db={db}>
			<!-- This device's network now (da-yts41): green wifi, or a red one struck through. -->
			<svg class="net" data-net={network ? 'online' : 'offline'} viewBox="0 0 24 24" role="img" aria-label={network ? 'online' : 'no network'}
				><title>{network ? 'online' : 'no network'}</title><path d="M2 9a15 15 0 0 1 20 0M5.5 12.5a10 10 0 0 1 13 0M9 16a5 5 0 0 1 6 0" /><circle
					cx="12"
					cy="19.5"
					r="1.2"
				/>{#if !network}<path d="M3 3l18 18" />{/if}</svg
			>
			<span class="me selectable"><span class="device">{named}</span>{#if kept.user}<span class="user">@{kept.user}</span>{/if}</span>
			<!-- Rename, the relay and pause, in one sheet (da-yts41). -->
			<button
				type="button"
				class="info settings"
				use:act={'open'}
				disabled={busy}
				aria-label="sync settings"
				title="sync settings"
				onclick={() => {
					const name = owed?.renamed ? kept.name : named;
					edit = { name, user: kept.user, was: name };
				}}>⚙</button
			>
			<!-- What the sync said (da_xjct6cm1), a red «!» while an error is under 15 minutes old; the guide is the Help place's. -->
			<button type="button" class="info open-logs" use:act={'show'} onclick={() => ((logsOpen = true), (copied = ''))}
				>sync logs{#if alarm}<span class="alarm" role="img" aria-label="an error in the last 15 minutes" title="an error in the last 15 minutes">!</span>{/if}</button
			>
		</header>
		<ul class="links selectable" data-db={db}>
			<li class="relay" data-relay={relayIs}>
				<!-- Green connected, red not, grey paused or with no endpoint (da_xjct6cm1); its label says why, and when that was found. -->
				⤷ <span class="dot" role="img" aria-label={relaySaid} title={relaySaid} data-on={relayIs === 'connected' ? 'true' : relayIs === 'off' && ours?.endpoint ? 'false' : 'idle'}></span>relay{relayIs === 'connected' ? '' : ` ${relayIs}`} →
				<span class="dot" data-on={onlineNow > 0}></span>{plural(onlineNow, 'online device')}
			</li>
			<li class="direct">⤷ <span class="dot" data-on={DIRECT > 0}></span>{plural(DIRECT, 'device')} (direct connection)</li>
			{#if syncRelays}<li class="relays">⤷ <span class="dot" data-on="true"></span>{plural(syncRelays, 'sync relay')}</li>{/if}
		</ul>
		<!-- The account a passkey signs in to (da-nf1p4): kept in this browser until «Sign out» (da-wsx4k), at the pane's top
		     (da_k4l1qvkr: «combine these two widgets into one interface because they are getting at the same idea»). -->
		<div class="actions account" data-signed={$account ? 'in' : 'out'}>
			<svg class="head" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0z" /></svg>
			{#if oneTap}
				<span class="one-tap selectable" role="status">{ONE_MORE_TAP}</span>
				<button type="button" class="command one-tap" use:act={'open'} onclick={oneTap.run}>Sign in with it</button>
				<button type="button" class="command" use:act={'show'} onclick={oneTap.cancel}>cancel</button>
			{:else if $account}
				<span class="signed-in" title={$account.key}>Signed in</span>
				<!-- Signing out leaves the account's chains, or clears them: SignOut's alone, in a modal (da_2k5n0l1i, da_xjct6cm1). -->
				<button type="button" class="command" use:act={'open'} aria-haspopup="dialog" disabled={busy} onclick={() => (signingOut = true)}>Sign out</button>
				{#if offerOne}
					<span class="one selectable">Your sign-in passkey isn’t an admin passkey here: one passkey can do both</span>
					<button type="button" class="command make-one" use:act={'open'} disabled={busy} onclick={() => doing(movedToOne)}>Make one passkey for signing in and admin</button>
					<button type="button" class="command" use:act={'show'} disabled={busy} onclick={notNowOne}>Not now</button>
				{/if}
				{#if signSaid}<span class="quiet sign-said selectable" role="status">{signSaid}</span>{/if}
				{#if oneSaid}<span class="quiet one-said selectable" role="status">{oneSaid}</span>{/if}
				{#if lapsing}
					<span class="lapsing selectable">{lapsing}</span>
					<button type="button" class="command renew" use:act={'open'} disabled={busy} onclick={renewRecord}>Renew with passkey</button>
				{/if}
			{:else}
				<button type="button" class="command" use:act={'open'} disabled={busy} onclick={() => signInHere(false)}>Sign in with a passkey</button>
				<button type="button" class="command" use:act={'open'} disabled={busy} onclick={() => signInHere(true)}>Create an account</button>
			{/if}
		</div>
		{#if $account && signingOut}
			<Sheet title="Sign out" open data-sign-out-sheet onclose={() => (signingOut = false)}><SignOut /></Sheet>
		{/if}
		{#if edit}
			<Sheet title="Sync settings" open data-sync-settings onclose={() => (edit = null)}>
				<form
					class="settings"
					onsubmit={(e) => {
						e.preventDefault();
						if (edit) void saveSettings(edit);
					}}
				>
					<label class="name">This device’s name <input type="text" bind:value={edit.name} disabled={busy} spellcheck="false" autocomplete="off" /></label>
					<label class="name user"
						>Your username (optional) <input type="text" bind:value={edit.user} disabled={busy} spellcheck="false" autocomplete="username" /></label
					>
					<!-- A database in no chain runs no endpoint, and its status is not read: its relay is set once it syncs. -->
					{#if cur.chain}
						<label class="name relay"
							>iroh relay (this database) <input type="url" bind:value={() => edit?.relay ?? cur.relay ?? '', (relay) => edit && (edit.relay = relay)} disabled={busy} placeholder="n0’s relays (default)" spellcheck="false" autocomplete="off" /></label
						>
					{/if}
					<div class="actions">
						<button type="submit" class="command" use:act={'run'} disabled={busy || !unsaved}>Save</button>
						{#if cur.chain}
							<button type="button" class="command" use:act={'run'} disabled={busy} onclick={() => pause(cur as DbSync)}>{cur.paused ? 'Resume sync' : 'Pause sync'}</button>
						{/if}
					</div>
					{#if failure}<p class="failure selectable" role="alert">{failure}</p>
					{:else if owed && !busy}<p class="failure selectable" role="alert">Not told yet, Save tries again: {owed.dbs.join(', ')}</p>{/if}
				</form>
			</Sheet>
		{/if}
		{#if !cur.chain && cur.pending?.devices?.length}
			<!-- The chain's devices as the account's pages listed them at the sign-in, before any is online (da_buol0ko5). -->
			<section class="listed" data-listed>
				<p class="head">Your account lists {cur.pending.devices.length} {cur.pending.devices.length === 1 ? 'device' : 'devices'} in this chain:</p>
				<ul>
					{#each cur.pending.devices as d (d.id)}<li class="selectable" data-kind={d.kind}>{d.label}{d.kind === 'member' ? '' : ` (${d.kind})`}</li>{/each}
				</ul>
			</section>
		{/if}
		{#if !cur.chain && cur.pending?.vault && vault && !vault.store}
			<!-- Its vault, which a device let in by its account alone reaches once a member seals it the person's grant, or by
			     a login of its own (docs/sync-vault.md §3.3): vividn, 2026-12-16, a very visible «OAuth Login». -->
			<div class="listed-vault" data-vault={cur.pending.vault}>
				{#if cur.pending.vault === 'dropbox'}
					<p>This chain has a sync vault in Dropbox. It connects by itself once a device of yours is online.{#if APP_KEY}{' '}To read it now, log in:{/if}</p>
					{#if APP_KEY}<button type="button" class="command oauth" use:act={'run'} disabled={busy} onclick={() => connectVault()}>OAuth Login</button>{/if}
				{:else}
					<p>This chain has a sync vault{cur.pending.vault === 's3' ? ' in an S3 bucket' : ''}. Connect this device to it with a key of its own:</p>
					<button type="button" class="command oauth" use:act={'open'} disabled={busy} onclick={() => (vaultOpen = true)}>Connect vault</button>
				{/if}
			</div>
		{/if}
		{#if !cur.chain && cur.pending}
			<!-- A join kept until a member admits this device: waiting, never an error (da-4qpwf). -->
			<p class="quiet pending selectable" class:failure={!!cur.pending.refused} data-pending={cur.pending.refused ? 'refused' : 'waiting'}>{pendingWords(cur.pending)}</p>
		{/if}
		{#if cur.this?.admitting}
			<!-- Its admission is dated ahead of this clock (da_yxjrlgek). -->
			<p class="quiet pending selectable" data-pending="admitting">Waiting for a device to admit this one: it is listed, and its name is written once it is admitted.</p>
		{/if}

		{#each dbs as d (d.db)}
			{#each d.notices ?? [] as n (n.subject + n.kind)}
				<p class="notice selectable" data-db={d.db}>
					⚠ {d.db}: {n.text}
					<button type="button" class="command" use:act={'run'} disabled={busy} onclick={() => ack(d.db, n)}>OK</button>
				</p>
			{/each}
			{#each d.clock ?? [] as c (c.endpoint)}
				<p class="notice clock selectable" data-db={d.db}>⚠ {d.db}: {c.text}</p>
			{/each}
		{/each}
		{#if grid && drawn.length}
			<section class="grid">
				<div class="scroll">
					<table>
						<thead>
							<tr>
								<th></th>
								{#each drawn as col (col.chain ?? col.db)}
									<th data-db={col.db} class:here={here.includes(col)}
										>{#if here.includes(col)}<span class="at" role="img" aria-label="this page’s database" title="this page’s database">▾</span>{/if}<button
											type="button"
											class="name"
											use:act={'show'}
											aria-haspopup="true"
											aria-expanded={!!menu && menu.col === col}
											title="pause, resume or stop syncing {col.db}"
											onclick={() => toggle({ col: colKey(col) })}>{col.db}</button
										></th
									>
								{/each}
								{#if columns.length > here.length}
									<th
										><button type="button" class="command fold" use:act={'show'} aria-expanded={otherDbs} onclick={() => onchange?.(!otherDbs)}
											>{otherDbs ? '‹ fewer' : 'other dbs ›'}</button
										></th
									>
								{/if}
							</tr>
						</thead>
						<tbody>
							{#snippet deviceRow(row: GridRow, first = false)}
							{@const l = link(row, $syncStates)}
							<tr data-device={row.device ?? row.endpoint} class:here={row.this} class:first-old={first}>
								<th
									data-sealed={row.sealed?.length || undefined}
									title={[row.this ? `${row.label}: this device` : row.label, ...(row.sealed ?? []).map((g) => g.text)].join('\n')}
									><span class="link" data-link={l.reach} role="img" aria-label={l.words} title={l.words}></span
									>{#if row.this}{row.label}{:else}<button
											type="button"
											class="name"
											use:act={'show'}
											aria-haspopup="true"
											aria-expanded={device?.row === row}
											onclick={() => toggle({ row: rowKey(row) })}>{row.label}</button
										>{/if}{#if row.agent}<span class="kind">agent</span>{#if row.scope}<span class="kind scope" title={row.scope === 'any' ? 'It may change and delete any entry, yours too' : 'It changes and deletes only the entries it made'}>{row.scope === 'any' ? 'any entry' : 'own entries'}</span>{/if}{/if}</th
								>
								{#each drawn as col (col.chain ?? col.db)}
									{@const g = glance(row, col, +$now)}
									{@const v = vaultAt(row, col, g.cell)}
									<td
										data-db={col.db}
										data-state={g.cell?.state ?? 'none'}
										data-mark={g.kind ? undefined : g.last?.mark}
										data-grant={g.grant?.state}
										data-apart={g.apart?.updates}
										data-kind={g.kind || undefined}
										title={[g.kind, !g.kind && g.last?.title, g.grant?.text, g.apart?.words].filter(Boolean).join('\n') || undefined}
									>
										<button
											type="button"
											class="cell"
											aria-label="{row.label} in {col.db}: {g.said}"
											aria-expanded={pair?.row === row && pair.col === col}
											onclick={() => toggle({ col: colKey(col), row: rowKey(row) })}
											>{#if g.kind}<span class="copy" class:failing={!!g.error}>{g.kind}</span>{:else}<span class="{g.last ? 'mark' : 'glyph'} {g.tone}">{g.symbol}</span>{/if}{#if g.reader}<span class="ro" title="read-only">🔒&#xFE0E;</span>{/if}{#if g.when && !g.kind}<span
													class="ago">{g.when}</span
												>{/if}{#if g.apart}<span class="apart">⚠</span>{/if}{#if v}<span class="vault-mark" data-vault={v.mark} role="img" aria-label="vault: {v.words}" title="vault: {v.words}">{VAULT_GLYPH[v.mark]}</span>{/if}</button
										>
									</td>
								{/each}
							</tr>
							{/snippet}
							{#each devices.filter((r) => !old.includes(r)) as row (row.device ?? row.endpoint)}{@render deviceRow(row)}{/each}
							<!-- Devices that never synced with any copy this one knows of, likely old browser copies, last under a heading (da_0qytjlc9). -->
							{#each old as row, i (row.device ?? row.endpoint)}{@render deviceRow(row, i === 0)}{/each}
							{#if drawn.some((col) => vaultCell(dbs.find((d) => d.db === col.db)))}
								<!-- The sync vault as a row of its own (da_oi2rlnh0): its icon where a device's link is, and per database what its last exchange here did. -->
								<tr class="vault-row" data-device="vault">
									<th
										><svg class="vault-icon" viewBox="0 0 16 16" role="img" aria-label="sync vault"
											><rect x="1.5" y="2.5" width="13" height="11" rx="1.5" /><circle cx="8" cy="8" r="2.5" /><path d="M8 5.5v-1M10.5 8h1" /></svg
										>vault</th
									>
									{#each drawn as col (col.chain ?? col.db)}
										{@const c = vaultCell(dbs.find((d) => d.db === col.db))}
										<td data-db={col.db} data-store={c?.store || undefined} title={c ? [c.store, c.error].filter(Boolean).join(': ') || undefined : undefined}>
											{#if c}<span class="cell"
													><span class="mark {c.error ? 'error' : c.last ? 'synced' : 'none'}">{c.error ? '!' : c.last ? '✓' : '—'}</span>{#if c.last}<span class="ago">{ago(c.last, +$now)}</span>{/if}</span
												>{/if}
										</td>
									{/each}
								</tr>
							{/if}
						</tbody>
					</table>
				</div>
				{#if pair}
					{@const { row, col, g } = pair}
					<!-- What is known of that device × database, and the acts for that pair alone (da-dxng1). -->
					<div class="card pair" data-device={rowKey(row)} data-db={col.db}>
						<p class="head">{row.this ? `${row.label} (this device)` : row.label} × {col.db}</p>
						<ul class="what">
							<li class="standing">
								{#if !col.held}not on this device
								{:else if g.kind === 'local only'}local only: no other device has it yet
								{:else if g.kind}{g.kind}
								{:else if g.cell}{g.cell.state === 'reader' ? 'reads it, writing nothing' : g.cell.state === 'writer' ? 'writes it, passing on nothing of others’' : 'reads and writes it'}{#if g.last}: {g.last.title}{/if}
								{:else}not in it{/if}
							</li>
							{#if g.cell}<li class="last">{g.last?.synced ? `last synced with this device ${when(g.last.synced)}, ${agoWords(g.last.synced)}` : 'never synced with this device'}</li>{/if}
							{#if g.elsewhere && g.last?.reached}<li class="reached">reached the chain {when(g.last.reached)}, {agoWords(g.last.reached)} (seen through another device)</li>{/if}
							{#if g.last?.heard && g.last.heard !== g.last.synced}<li class="heard">wrote its newest entry {when(g.last.heard)}, {agoWords(g.last.heard)} (seen through another device)</li>{/if}
							{#if g.error}<li class="failure-text selectable">{g.error}</li>{/if}
							{#if g.grant}<li>{g.grant.text}</li>{/if}
							{#if g.apart}<li>⚠ {g.apart.words}</li>{/if}
						</ul>
						{#if pair.acts.length}
							<div class="actions">
								{#each pair.acts as a (a)}
									<button
										type="button"
										class="command"
										data-do={a}
										use:act={['member', 'reader'].includes(a) ? 'run' : 'open'}
										disabled={busy || !!pair.why}
										title={pair.why || undefined}
										onclick={() => cellAct(row, col, a)}>{ACT[a][g.cell ? 1 : 0]}</button
									>
								{/each}
							</div>
							{#if pair.why}<p class="quiet why selectable">{pair.why}</p>{/if}
						{/if}
					</div>
				{/if}
				{#if menu}
					{@const { col, d } = menu}
					<!-- A database's menu (da-dxng1): pause or resume, and stop syncing, which asks first. -->
					<div class="card dbmenu" data-db={col.db}>
						<p class="head">{col.db}</p>
						{#if !col.held}
							<p class="quiet">Not on this device: it was shared with it, and arrives as it next syncs.</p>
						{:else if !d}
							<p class="quiet">Only on this device: sharing it with a device starts its sync.</p>
						{:else}
							<p class="quiet">{d.paused ? 'Paused: this device sends and receives nothing for it until resumed.' : 'Syncing with its chain’s other devices.'}</p>
							<!-- Two devices' databases of one name may be two chains: the id tells them apart (da_0qytjlc9). -->
							<p class="quiet chain">Chain <span class="selectable">{d.chain?.slice(0, 8)}</span>: a device showing {col.db} under another chain holds a separate {col.db} of its own.</p>
							<div class="actions">
								<button type="button" class="command" use:act={'run'} disabled={busy} onclick={() => pause(d)}>{d.paused ? 'Resume sync' : 'Pause sync'}</button>
								<button type="button" class="command" use:act={'open'} disabled={busy} onclick={() => leave(d)}>Stop syncing</button>
							</div>
						{/if}
					</div>
				{/if}
				{#if device}
					{@const { row, change, changeWhy, add, addWhy } = device}
					<!-- A device's menu (da-jlyyr): what it does reaches the databases named, and a grayed act says why. -->
					<div class="card devmenu" data-device={rowKey(row)}>
						<p class="head">{row.label}</p>
						<div class="actions">
							<button type="button" class="command" data-do="rename" use:act={'open'} disabled={busy || !change.length} title={changeWhy || undefined} onclick={() => renameDevice(row.label, change)}
								>Rename</button
							>
							<button type="button" class="command" data-do="remove" use:act={'open'} disabled={busy || !change.length} title={changeWhy || undefined} onclick={() => removeDevice(row.label, change)}
								>Remove</button
							>
							<button
								type="button"
								class="command"
								data-do="all"
								use:act={'run'}
								disabled={busy || !add.length || !row.device}
								title={addWhy || undefined}
								onclick={() => row.device && syncAll(row.device, add)}>Sync all</button
							>
						</div>
						{#if changeWhy}<p class="quiet why selectable" data-for="change">{change.length ? `Rename and Remove reach ${change.map((x) => x.db).join(', ')} alone. ` : 'Rename and Remove: '}{changeWhy}</p>{/if}
						{#if addWhy}<p class="quiet why selectable" data-for="all">{add.length ? `Sync all adds ${add.map((x) => x.db).join(', ')} alone. ` : 'Sync all: '}{addWhy}</p>{/if}
					</div>
				{/if}
				{#if said}<p class="quiet said selectable" role="status">{said}</p>{/if}
			</section>
		{/if}
		<div class="actions add" data-db={db}>
			<button type="button" class="command" data-add="device" use:act={'open'} disabled={busy} onclick={() => (adding = true)}>Add device</button>
			<button type="button" class="command" data-add="ai" use:act={'open'} onclick={() => (aiOpen = true)}>Integrate with AI</button>
			{#if vault && !vault.store}<button type="button" class="command" data-add="vault" use:act={'open'} disabled={busy} onclick={() => (vaultOpen = true)}>Add Sync Vault</button>{/if}
		</div>
		<!-- «Add device» (da_jo4qko08): this device shares the page's database, read and write or read only (da-48kc3), or
		     joins another device's chain by its code. vividn, 2026-12-07: «have "Add device" "Integrate with AI" "Add Sync
		     Vault" buttons that appear below the sync grid, each of which open a modal and walk the user through doing
		     this». -->
		{#if adding}
			<Sheet title="Add device" open data-add-device onclose={closeAdding}>
				{#if offer}
					<section class="card offer" data-db={offer.db} data-role={offer.reader ? 'reader' : 'member'}>
						{#if joined}
							<p class="head joined">{joined.label} joined at {hm(Date.parse(joined.at))}.</p>
						{:else if expired}
							<p class="head expired selectable">This invite expired at {offer.until}, unused.</p>
						{:else if !offer.relay}
							<p class="head unreachable selectable">This device has not reached its relay yet, so no other device can reach this invite. Check the connection and try again.</p>
						{:else}
							<p class="head">
								{offer.reader ? `Share read access to ${offer.db}: the other device reads it, writing nothing.` : `Share write access to ${offer.db}: the other device reads and writes it.`}
								Scan this with it, or give it the code or the URL. It works once, until {offer.until}.
							</p>
							<div class="qr">{@html offer.svg}</div>
							<details class="terminal">
								<summary>join from a terminal</summary>
								<div class="code ticket"><Copyable text={`datum sync chain join '${offer.link}'`} label="Copy CLI command" /></div>
							</details>
						{/if}
						<div class="actions">
							{#if joined || expired}
								<button type="button" class="command" use:act={'run'} disabled={busy} onclick={() => offer && addDevice(offer.db, offer.reader)}>Add another device</button>
							{:else if !offer.relay}
								<button type="button" class="command" use:act={'run'} disabled={busy} onclick={() => offer && addDevice(offer.db, offer.reader)}>Try again</button>
							{:else}
								<!-- vividn: «the share links should let you copy code, copy url, copy cli command, and show qr code». -->
								<button type="button" class="command" use:act={'copy'} onclick={() => offer && copy('code', offer.ticket)}>Copy code</button>
								<button type="button" class="command" use:act={'copy'} onclick={() => offer && copy('URL', offer.link)}>Copy URL</button>
								{#if canShare}<button type="button" class="command" use:act={'open'} onclick={() => offer && share(offer.link)}>Share</button>{/if}
							{/if}
							<button type="button" class="command" use:act={'show'} onclick={closeAdding}>Done</button>
						</div>
						{#if copied}<p class="quiet copied" role="status">{copied}</p>{/if}
					</section>
				{:else}
					{#if !(!cur.chain && cur.pending && !cur.pending.refused)}
						<!-- Waiting for its first sync: nothing to share yet (da-4qpwf). -->
						<p>Share {db} with another device: this device makes a code the other scans or pastes.</p>
						<div class="actions ways" data-db={db}>
							<button type="button" class="command" data-share="write" use:act={'run'} disabled={busy} onclick={() => shareDb(false)}>Read and write</button>
							<button type="button" class="command" data-share="read" use:act={'run'} disabled={busy} onclick={() => shareDb(true)}>Read only</button>
						</div>
					{/if}
					<!-- A code or a link, or the CLI command carrying one, opens the join card (da-48kc3). -->
					<form
						class="enter"
						onsubmit={(e) => {
							e.preventDefault();
							enter(typed);
						}}
					>
						<label class="name"
							>Or join another device’s: its code or link <input
								type="text"
								bind:value={typed}
								spellcheck="false"
								autocomplete="off"
								placeholder="paste what the other device shares"
							/></label
						>
						<div class="actions">
							<button type="submit" class="command" data-share="enter" use:act={'show'} disabled={!ticketOf(typed)}>Open</button>
						</div>
					</form>
				{/if}
				{#if waiting}<p class="quiet waiting selectable" role="status">{waiting}</p>{/if}
				{#if failure}<p class="failure selectable" role="alert">{failure}</p>{/if}
			</Sheet>
		{/if}
		<AiSheet {db} bind:open={aiOpen} ondone={() => void read()} />
		<VaultSheet
			{db}
			chained={!!cur.chain}
			bind:open={vaultOpen}
			ondone={(s) => {
				vaultSaid = s;
				readVaultHere();
			}}
		/>
		<!-- While a sheet is open the failure is its own, said in it over the page. -->
		{#if failure && !edit && !adding && !managing}<p class="failure selectable" role="alert">{failure}</p>{/if}
		{#if waiting && !adding}<p class="quiet waiting selectable" role="status">{waiting}</p>{/if}
		{#if vaultSaid}<p class="quiet vault-said selectable" role="status">{vaultSaid}</p>{/if}

		<!-- The sync vault's store (da-ogywr), named by its kind (da_71y0a87k), while one is kept: «Add Sync Vault» connects
		     one (da_v9x8za8k). -->
		{#if vault?.store}
			{@const waits = vault.waits ?? []}
			<div class="actions vault" data-store={vault.store}>
				<span class="vault-is selectable">Vault connected: {vaultIs(vault)}{#if waits.length}<span class="vault-waits">, waits for {waits.join(', ')}</span>{/if}</span>
				{#if vault.passkey}
					<span class="vault-passkey selectable">Touch your passkey to read the vault: {fromDropbox ? 'the Dropbox page cleared it' : 'reloading the page cleared it'}.</span>
					<button type="button" class="command read-vault" use:act={'open'} disabled={busy} onclick={readVaultByPasskey}>Read with passkey</button>
				{/if}
				{#if vault.error}<span class="failure-text vault-error selectable">Its last sync failed: {vault.error}</span>{/if}
				{#if vault.error?.includes(ENDED) && vault.store === 'dropbox'}
					<button type="button" class="command oauth" use:act={'run'} disabled={busy} onclick={() => connectVault()}>OAuth Login</button>
				{:else if vault.read_wanted && !vault.error}
					<span class="vault-readers selectable">Readers of this chain need a read-only access of their own:</span>
					<button type="button" class="command allow-readers" use:act={'run'} disabled={busy} onclick={() => connectVault(true)}>Allow readers</button>
				{/if}
				{#if vault.approve}<button type="button" class="command approve-pin" use:act={'open'} disabled={busy} onclick={approveVaultPin}>Approve with passkey</button>{/if}
				<button type="button" class="command disconnect-vault" use:act={'open'} disabled={busy} onclick={disconnectVault}>Disconnect {vault.store === 'dropbox' ? 'Dropbox' : 'vault'}</button>
			</div>
		{/if}
		<!-- vividn, 2026-12-07: «at the bottom put "<check> sync chain protected with your passkey" and a <manage> button
		     which let's you do admin operations» (da_jo4qko08); with no admin, Manage offers to protect it. -->
		{#if cur.chain}
			<div class="actions protect" data-db={db} data-protected={cur.admins?.length ? 'yes' : 'no'}>
				<span class="selectable">{cur.admins?.length ? '✓ sync chain protected with your passkey' : '⚠ not protected: any device can add devices'}</span>
				<button type="button" class="command" use:act={'open'} onclick={() => (managing = true)}>Manage</button>
			</div>
			{#if managing}
				<Sheet title="Manage sync chain" open data-manage onclose={() => (managing = false)}>
					<div class="actions chain" data-db={db}>
						{#if cur.admins?.length}
							<span>Its admins: only they add, expel or rename devices, each act asking a passkey of theirs.</span>
							{#each cur.admins as a (a.key)}
								<button type="button" class="command admin" use:act={cur.admins.length === 1 ? 'open' : 'run'} disabled={busy} aria-label="remove {a.label}" onclick={() => removeAdmin(cur, a)}
									>{a.label} ×</button
								>
							{/each}
							<button type="button" class="command" use:act={'open'} disabled={busy} onclick={() => addAdmin(cur)}>Add passkey</button>
						{:else}
							<span>Not protected: any device of the chain can add, expel or rename devices. Protect it with your passkey, and each of those acts asks it.</span>
							{#if $account}
								<button type="button" class="command login-key" use:act={'open'} disabled={busy} onclick={() => useLoginKey(cur)}>Use login key as admin</button>
							{:else}
								<button type="button" class="command" use:act={'open'} disabled={busy} onclick={() => addAdmin(cur)}>Add admin</button>
							{/if}
						{/if}
					</div>
					<p class="quiet">Remove a device, change what it may do or rename it: tap its name or its cell in the grid.</p>
					{#if failure}<p class="failure selectable" role="alert">{failure}</p>{/if}
				</Sheet>
			{/if}
		{/if}
		{/if}
	</div>
</Pane>

<style>
	.sync {
		--synced: #6fcf97;
		font-family: monospace;
		overflow-wrap: anywhere;
	}
	header {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 0 0.6rem;
		padding: 0.3rem 0;
		border-bottom: 1px solid var(--rule);
	}
	header .me {
		flex: 1;
		min-width: 0;
		color: var(--ink-bright);
	}
	header .device {
		font-size: 1.4em;
	}
	header .net {
		align-self: center;
		width: 1.2em;
		height: 1.2em;
		fill: none;
		stroke: var(--synced);
		stroke-width: 2;
		stroke-linecap: round;
	}
	header .net circle {
		fill: var(--synced);
		stroke: none;
	}
	header .net[data-net='offline'] {
		stroke: var(--error);
	}
	header .net[data-net='offline'] circle {
		fill: var(--error);
	}
	.links {
		padding: 0.2rem 0 0.3rem 1.6rem;
		color: var(--muted);
	}
	/* A green dot while any is there, an empty red circle at none (vividn, 2026-12-07). */
	.links .dot {
		display: inline-block;
		width: 0.6em;
		height: 0.6em;
		margin-right: 0.35em;
		box-sizing: border-box;
		border: 2px solid var(--error);
		border-radius: 50%;
	}
	.links .dot[data-on='true'] {
		background: var(--synced);
		border-color: var(--synced);
	}
	.links .dot[data-on='idle'] {
		border-color: var(--muted);
	}
	.alarm {
		margin-left: 0.2em;
		font-weight: bold;
		color: var(--error);
	}
	.account .head {
		width: 1.4em;
		height: 1.4em;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.8;
	}
	/* The chosen one solid and bold, the others a tint (web-conventions §29). */
	.levels {
		display: flex;
	}
	.levels button {
		min-block-size: 24px;
		margin-inline-start: -1px;
		padding: 0.35rem 0.5rem;
		background: var(--tint);
		border: 1px solid var(--rule);
		color: var(--ink);
		font: inherit;
		font-size: 0.85rem;
		cursor: pointer;
	}
	.levels button:first-child {
		border-radius: 3px 0 0 3px;
	}
	.levels button:last-child {
		border-radius: 0 3px 3px 0;
	}
	.levels button[aria-checked='true'] {
		background: var(--accent);
		border-color: var(--accent);
		color: var(--page);
		font-weight: bold;
	}
	/* Held at the pane's foot as the lines scroll under it, over the pane's own padding too (Pane.svelte). */
	.logs .actions {
		position: sticky;
		bottom: -0.33rem;
		margin-bottom: -0.33rem;
		padding-block: 0.33rem;
		background: var(--ground);
		border-top: 1px solid var(--rule);
	}
	/* Small enough that a phone holds a part on one line. */
	.logs li {
		font-size: 0.85em;
		display: grid;
		grid-template-columns: auto 1fr;
		gap: 0 0.6em;
		font-variant-numeric: tabular-nums;
	}
	.logs time {
		color: var(--muted);
	}
	/* A line breaks between its parts, and inside one only where it is wider than the pane. */
	.logs li > span {
		display: flex;
		flex-wrap: wrap;
		column-gap: 1.2em;
		overflow-wrap: anywhere;
	}
	form.settings .name {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 0.2rem 0.6rem;
		margin-bottom: 0.4rem;
	}
	/* The username under the name, smaller (vividn: «a smaller @username under the device name»). */
	.me .user {
		display: block;
		font-size: 0.8em;
		color: var(--muted);
	}
	ul {
		margin: 0;
		padding: 0;
		list-style: none;
	}
	.state {
		white-space: nowrap;
	}
	.kind {
		margin-left: 0.4rem;
		font-size: 0.8em;
		color: var(--muted);
	}
	.synced {
		color: var(--synced);
	}
	.syncing {
		color: var(--accent);
	}
	.pending {
		color: var(--warn);
	}
	.listed ul {
		margin: 0.25rem 0;
		padding-left: 1.25rem;
	}
	.listed-vault {
		border: 2px solid var(--accent);
		border-radius: 6px;
		padding: 0.5rem 0.75rem;
	}
	.listed-vault .oauth {
		font-size: 1.1em;
		font-weight: 600;
	}
	.error {
		color: var(--error);
	}
	.none,
	.offline,
	.stale {
		color: var(--muted);
	}
	.quiet {
		color: var(--muted);
	}
	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.4rem;
		margin-top: 0.6rem;
	}
	.account {
		margin: 0 0 0.6rem;
	}
	.chain span {
		flex: 1 1 100%;
		color: var(--muted);
	}
	.card,
	.notice,
	.failure {
		margin: 0 0 0.5rem;
		padding: 0.5rem;
		border: 1px solid var(--rule);
	}
	.card .actions {
		margin-top: 0.5rem;
	}
	.join .name,
	.enter .name {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 0.2rem 0.6rem;
	}
	.name.user {
		margin-top: 0.3rem;
	}
	.join .into,
	.join .fresh {
		margin-bottom: 0.3rem;
	}
	.join input,
	.join select,
	form.settings input,
	.enter input {
		flex: 1 1 14ch;
		min-width: 0;
		background: var(--page);
		border: 1px solid var(--rule);
		border-radius: 4px;
		padding: 0.2rem 0.4rem;
		color: var(--ink-bright);
		font: inherit;
	}
	.head {
		margin: 0;
		color: var(--ink-bright);
	}
	.notice {
		color: var(--warn);
	}
	.failure {
		color: var(--error);
	}
	.qr :global(svg) {
		display: block;
		width: min(12rem, 100%);
		height: auto;
		aspect-ratio: 1;
		margin: 0.5rem 0;
	}
	.terminal summary {
		color: var(--muted);
		cursor: pointer;
	}
	.code {
		display: block;
		margin-top: 0.3rem;
		user-select: all;
		font-size: 0.8em;
	}
	/* A login's code is four groups that split nowhere (da-ntp5c). */
	.login .code {
		white-space: nowrap;
	}
	.what {
		margin: 0.3rem 0;
		padding-left: 1.2rem;
		list-style: disc;
		color: var(--ink-bright);
	}
	.info {
		padding: 0 0.2rem;
		font: inherit;
		color: var(--ink);
		background: none;
		border: 0;
		cursor: pointer;
	}
	.info:focus-visible {
		outline: 1px solid var(--accent);
	}
	.grid .scroll {
		overflow-x: auto;
	}
	.grid table {
		border-collapse: collapse;
		font-size: 0.85em;
	}
	.grid th,
	.grid td {
		padding: 0.2rem 0.4rem;
		border-bottom: 1px solid var(--rule);
		text-align: left;
		font-weight: normal;
		white-space: nowrap;
	}
	.grid thead th {
		vertical-align: bottom;
		color: var(--ink-bright);
	}
	.grid thead .name {
		display: block;
	}
	/* Room for a browser's own name, «datum.day (datum)», on a phone (vremya, 2026-11-11). */
	.grid tbody th {
		max-width: 24ch;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.grid tbody .name {
		max-width: 100%;
		overflow: hidden;
		text-overflow: ellipsis;
		vertical-align: bottom;
	}
	/* Online a dot, answered within the minute a ring, offline an empty red circle. */
	.grid .link {
		display: inline-block;
		width: 0.6em;
		height: 0.6em;
		margin-right: 0.35em;
		box-sizing: border-box;
		border: 2px solid var(--synced);
		border-radius: 50%;
	}
	.grid .link[data-link='online'] {
		background: var(--synced);
	}
	.grid .link[data-link='offline'] {
		border-color: var(--error);
	}
	.grid .vault-icon {
		width: 0.9em;
		height: 0.9em;
		margin-right: 0.25em;
		vertical-align: -0.1em;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.5;
	}
	.grid .vault-mark {
		margin-left: 0.25em;
		font-size: 0.75em;
		color: var(--synced);
	}
	.grid .vault-mark[data-vault='failed'] {
		color: var(--error);
	}
	.grid .vault-mark[data-vault='unknown'],
	.grid .vault-mark[data-vault='none'] {
		color: var(--muted);
	}
	.grid .here th {
		color: var(--ink-bright);
	}
	/* A cell and a database's name are buttons drawn as the text they are. */
	.grid .cell,
	.grid .name {
		padding: 0;
		font: inherit;
		color: inherit;
		background: none;
		border: 0;
		cursor: pointer;
	}
	.grid .cell {
		min-width: 2.5rem;
		text-align: left;
	}
	.grid .name {
		text-decoration: underline dotted;
	}
	.grid .cell:focus-visible,
	.grid .name:focus-visible {
		outline: 1px solid var(--accent);
	}
	.grid [aria-expanded='true'] {
		outline: 1px solid var(--accent);
	}
	.grid thead .here .name {
		font-weight: bold;
	}
	.grid .copy {
		color: var(--muted);
		font-size: 0.85em;
	}
	.grid .copy.failing {
		color: var(--warn);
	}
	.grid .ago {
		margin-left: 0.3rem;
		color: var(--muted);
	}
	.grid .ro,
	.grid .apart {
		margin-left: 0.2rem;
	}
	.grid .apart {
		color: var(--warn);
	}
	.pair,
	.dbmenu,
	.devmenu {
		margin-top: 0.5rem;
	}
	.failure-text {
		color: var(--error);
	}
	/* Over the page's database's name, so every name sits on one line. */
	.grid thead .at {
		display: block;
		font-size: 0.7em;
		line-height: 1;
		color: var(--muted);
	}
	/* Drawn, not text: every row of the grid stays a device's. */
	.grid tr.first-old th::before {
		content: 'old devices, never synced: a name opens Remove';
		display: block;
		font-weight: normal;
		color: var(--muted);
		white-space: nowrap;
	}
	.grid .fold {
		padding: 0.1rem 0.3rem;
		font-size: 0.85em;
	}
	.said {
		white-space: pre-line;
	}
</style>
