<!--
	The account sheet (da_2k5n0l1i), opened from the welcome and from the Sync
	widget's account line. vividn, 2026-12-07: «if not signed in, then it offers
	to make new account/sign in with passkey; if signed in, then it offers to:
	"sign out, keep data on device" … "sign out, clear account's data" if any
	data on device is not synced into the chain, a warning should be here».

	Signed out means syncing nothing: either way out leaves each chain of the
	account's here (`sync chain leave`, its departure told a member), and only
	those databases are ever cleared, a local one never (vividn, 16:06). The
	count is the CLI's, `sync status --json`'s `unheld`.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { account, setAccount } from '#lib/account.ts';
	import { act } from '#lib/act.ts';
	import { leaveArgv } from '#lib/calls.ts';
	import { ask, askDeviceName, confirm } from '#lib/confirm.ts';
	import { removeAll } from '#lib/damaged.ts';
	import { currentDb, INTERNAL_DB } from '#lib/database.ts';
	import { listDatabases } from '#lib/databases.ts';
	import { cliError, type RunResult } from '#lib/run.ts';
	import Sheet from '#lib/Sheet.svelte';
	import { deliverMs, passkeySignIn, syncedSince, unheld } from '#lib/sync.ts';
	import { readSync, syncAct } from '#lib/syncView.ts';

	let { open = $bindable(false) }: { open?: boolean } = $props();

	/** Each database of the account's here: no other member in its chain, what only it holds, and whether a vault keeps it. */
	interface Mine {
		db: string;
		alone: boolean;
		unheld: number;
		vault: boolean;
	}
	let plan = $state<{ mine: Mine[]; local: string[] } | null>(null);
	let busy = $state(false);
	let failure = $state('');
	let said = $state('');
	/** The databases whose leave reached no member, and whether the sign-out clears this device. */
	let stuck = $state<{ dbs: string[]; clear: boolean } | null>(null);

	$effect(() => {
		const key = $account?.key;
		if (open && key) void survey(key).then((p) => (plan = p), (e: Error) => (failure = e.message));
	});

	async function survey(key: string): Promise<{ mine: Mine[]; local: string[] }> {
		const all = await readSync((await listDatabases()).filter((db) => db !== INTERNAL_DB));
		const of = (d: (typeof all)[number]) => !!d.chain && !!d.admins?.some((a) => a.key === key);
		return {
			mine: all.filter(of).map((d) => ({
				db: d.db,
				alone: !d.members.some((m) => !m.revoked && !m.reader),
				unheld: d.unheld ?? 0,
				vault: !!d.vault?.store
			})),
			local: all.filter((d) => !of(d)).map((d) => d.db)
		};
	}

	const many = (n: number) => `${n} ${n === 1 ? 'entry' : 'entries'}`;
	const alone = $derived(!!plan?.mine.length && plan.mine.every((m) => m.alone));
	/** Lost for good: what no vault keeps of a database no other device holds. */
	const gone = $derived(plan?.mine.filter((m) => m.alone && !m.vault).reduce((n, m) => n + m.unheld, 0) ?? 0);
	/** Not synced, said as a warning: all of it, but what the only device's words already said. */
	const warned = $derived((plan?.mine.reduce((n, m) => n + m.unheld, 0) ?? 0) - (alone ? gone : 0));

	const doing = async (job: () => Promise<void>) => {
		busy = true;
		failure = '';
		try {
			await job();
		} catch (e) {
			failure = (e as Error).message;
		} finally {
			busy = false;
		}
	};

	const signIn = (make: boolean) =>
		doing(async () => {
			const r = await passkeySignIn(make ? () => ask('Name the passkey', 'make', 'datum') : undefined, undefined, askDeviceName);
			said = r?.said ?? '';
		});

	/** `db` out of its chain, its departure delivered by this page's sync for as long as `deliverMs` (da-dsob1). */
	async function leave(db: string): Promise<RunResult> {
		const until = Date.now() + deliverMs();
		for (;;) {
			const since = Date.now();
			const r = await syncAct(db, leaveArgv());
			if (!unheld(r) || !(await syncedSince(db, since, until - Date.now()))) return r;
		}
	}

	/** Leave `dbs`, forced where `force` or no other device is in its chain; sign out where every one left. */
	const out = (clear: boolean, dbs: string[], force = false) =>
		doing(async () => {
			if (clear && !stuck && gone && !(await confirm(`This deletes ${many(gone)} for good: no other device and no vault holds them. Type «delete» to go on.`, 'delete for good', 'delete'))) return;
			stuck = null;
			const left: string[] = [];
			for (const db of dbs) {
				const one = plan!.mine.find((m) => m.db === db);
				const r = force || one?.alone ? await syncAct(db, leaveArgv(true)) : await leave(db);
				if (unheld(r)) left.push(db);
				else if (r.code !== 0) throw new Error(`${db}: could not leave its chain: ${cliError(r.stderr).message}`);
			}
			if (left.length) return void (stuck = { dbs: left, clear });
			setAccount(null);
			const mine = plan!.mine.map((m) => m.db);
			plan = null;
			if (clear && mine.length) await removeAll(mine, mine.includes(currentDb()) ? resolve('/') : location.href);
		});
</script>

<Sheet title="Account" bind:open onclose={() => ((stuck = null), (failure = ''))} data-account-sheet>
	{#if !$account}
		<p>An account joins your devices: sign in on each with the same passkey, and they sync.</p>
		<p>
			<button type="button" class="command" use:act={'open'} disabled={busy} onclick={() => signIn(true)}>Create an account</button>
			<button type="button" class="command" use:act={'open'} disabled={busy} onclick={() => signIn(false)}>Sign in with a passkey</button>
		</p>
	{:else}
		<p class="who">Signed in to account <code title={$account.key}>{$account.key.slice(0, 16)}…</code></p>
		{#if said}<p class="quiet said" role="status">{said}</p>{/if}
		{#if !plan}
			<p class="quiet">Reading this device’s databases…</p>
		{:else if stuck}
			<p class="stuck" role="alert">
				No device of {stuck.dbs.join(', ')}’s sync chain could be reached to hear this one leave. Signing out anyway leaves without telling
				them: the chain’s other devices keep listing this one as a member.
			</p>
			<p>
				<button type="button" class="command" use:act={'open'} disabled={busy} onclick={() => out(stuck!.clear, stuck!.dbs)}>Try again</button>
				<button type="button" class="command" use:act={'show'} disabled={busy} onclick={() => out(stuck!.clear, stuck!.dbs, true)}>Sign out anyway</button>
			</p>
		{:else}
			{#if plan.mine.length}
				<p class="mine">This account’s on this device: {plan.mine.map((m) => m.db).join(', ')}</p>
			{/if}
			{#if plan.local.length}
				<p class="local">Not the account’s, left as they are: {plan.local.join(', ')}</p>
			{/if}
			<p class="keep-words">
				{#if !plan.mine.length}
					No database here syncs with this account.
				{:else if alone}
					This is the only device syncing this account: your data stays here, on this device only.
				{:else}
					This device leaves the account’s sync chains: its entries stay here, syncing with nothing.
				{/if}
				Joining again later is a new join.
			</p>
			<p>
				<button type="button" class="command" data-out="keep" use:act={'show'} disabled={busy} onclick={() => out(false, plan!.mine.map((m) => m.db))}
					>Sign out, keep data on this device</button
				>
			</p>
			{#if plan.mine.length}
				{#if alone}
					<p class="clear-words">
						{gone
							? `This is the only device holding this account’s data: clearing it deletes your data for good (${many(gone)})`
							: 'This is the only device holding this account’s data: the vault keeps a copy'}
					</p>
				{/if}
				{#if warned}<p class="warning" role="alert">WARNING: {many(warned)} {warned === 1 ? 'is' : 'are'} not synced and will be lost</p>{/if}
				<p>
					<button type="button" class="command" data-out="clear" use:act={'show'} disabled={busy} onclick={() => out(true, plan!.mine.map((m) => m.db))}
						>Sign out and clear this device</button
					>
				</p>
			{/if}
		{/if}
	{/if}
	{#if failure}<p class="failure" role="alert">{failure}</p>{/if}
</Sheet>

<style>
	p {
		margin: 0 0 0.5rem;
	}

	button.command {
		border-color: var(--accent);
		color: var(--ink-bright);
	}

	.warning,
	.stuck,
	.failure {
		color: var(--error);
	}
</style>
