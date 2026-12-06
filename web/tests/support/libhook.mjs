// Importing `#lib/layout/registry.ts` into node, where its components
// cannot be loaded: every `.svelte` import becomes an empty stub, and a
// relative `./x.js` under our own `src/` becomes `./x.ts`. `#lib/x.ts` needs
// nothing: node reads it from package.json's `imports`.
//
// ⚠ The `.js` → `.ts` rewrite applies to OUR sources ONLY, which is what
// `context.parentURL` decides. A package's own relative imports are really
// `.js` — `svelte/store` reaches `./internal/index.js` that way — and
// rewriting those resolves a file that does not exist. The pure tests
// (`nowpoint-pure`, `selection-pure`) always had that guard;
// the two registry importers did not, and it went unnoticed until registry
// first reached a module that imports `svelte/store` (da-7q8r). `src/lib/vendor/`
// is a package's too.
//
// `$app/env` is SvelteKit's, and node cannot resolve it: it becomes
// `browser = false`, which is the honest value there. `database.ts`,
// `changes.ts`, `cliStore.ts` and `storageState.ts` import it, so without
// this nothing that reaches `run.ts` loads in node at all (da-mgxdt).
// `$app/navigation` and `$app/state` are the way back's (`back.ts`, da-iw3j8),
// which `changes.ts` and the shell reach: a history that never moves, on `/`.
//
// One copy, because three files needed the same fix and a fourth wanted the
// hook: a rule kept in three places is a rule that gets fixed in one of them.

import { registerHooks } from 'node:module';

const EMPTY_MODULE = 'data:text/javascript,export default {}';
const APP_ENV = 'data:text/javascript,export const browser = false';
const APP = {
	'$app/env': APP_ENV,
	'$app/navigation': 'data:text/javascript,export const pushState = () => {}; export const replaceState = () => {}',
	'$app/state': `data:text/javascript,export const page = { route: { id: '/' }, state: {} }`
};

/** Register the resolve hook, and define what vite defines for a test build:
 * `__DATUM_TEST_LEVERS__`, so sync's levers read here as in `pnpm test`'s build (da-ha2pe). */
export function resolveLibAsSource() {
	globalThis.__DATUM_TEST_LEVERS__ = true;
	registerHooks({
		resolve(specifier, context, next) {
			if (specifier.endsWith('.svelte')) return { url: EMPTY_MODULE, shortCircuit: true };
			if (specifier in APP) return { url: APP[specifier], shortCircuit: true };
			const parent = context.parentURL;
			const ours = specifier.startsWith('.') && parent?.includes('/src/lib/') && !new URL(specifier, parent).pathname.includes('/src/lib/vendor/');
			return next(ours ? specifier.replace(/\.js$/, '.ts') : specifier, context);
		}
	});
}
