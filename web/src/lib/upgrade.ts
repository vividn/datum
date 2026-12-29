// The page's own upgrade (da-ylkin): the root bar's «↑ new», shown once
// SvelteKit's `updated` has read a `/_app/version.json` naming another build,
// loads the deployed one past every cache. vividn, 2026-11-04: «This does a
// forced refresh without cache and should always go to the latest version».
// The page's build, not the CLI's `datum upgrade`.
//
// It waits for the commands out to this tab's CLI, since a local-first page
// must never lose a write to its own upgrade, and says so (`Wait`). A sync
// session is cut, not waited out (da_prs82rwd): a 3000-op batch held the
// reload 25 s. Each of its CLI processes commits whole, so the one under way
// is waited for and no other starts, and the session resumes at the next load
// as one cut by a closed tab does. A pane's refresh and the bar's own reads
// write nothing, and are not waited for (da_g9b2e90u). Then the worker is unregistered
// and its caches dropped, so the reload is no navigation of the old worker's,
// whose network-first answer falls back to the shell it cached once the origin
// is 3 s late, and the next load registers the deployed worker and precaches
// afresh. A wait that never ends leaves both in place: a command stuck that
// long holds every other command too.

import { keepLine } from './bar.ts';
import { leave } from './db.ts';
import { asking } from './run.ts';
import { cutSync, syncing } from './sync.ts';

/** What a press waits for: a command's answer, the sync process under way, or the deployed page. */
export type Wait = 'command' | 'sync' | 'page';

/** Resolves once nothing that may write is out to the CLI, saying what it waits for meanwhile. */
async function idle(say: (wait: Wait) => void): Promise<void> {
	const out = () => asking() || syncing();
	for (;;) {
		if (out()) say(asking() ? 'command' : 'sync');
		// A task later: a command's answer may send its next.
		else if ((await new Promise((resolve) => setTimeout(resolve)), !out())) return;
		await new Promise((resolve) => setTimeout(resolve, 10));
	}
}

/** Cut the sync, and once the CLI is idle unregister the service worker, drop its caches, and reload, the line not yet sent kept. */
export async function upgrade(say: (wait: Wait) => void): Promise<void> {
	say('page');
	const resume = cutSync();
	leave(true);
	try {
		await idle(say);
		say('page');
		await (await navigator.serviceWorker?.getRegistration())?.unregister();
		for (const key of (await globalThis.caches?.keys()) ?? []) await caches.delete(key);
		await idle(say);
		say('page');
		keepLine();
		location.reload();
	} catch (e) {
		leave(false);
		resume();
		throw e;
	}
}
