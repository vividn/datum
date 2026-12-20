// Whether the build `vite preview` serves was made with the test levers
// (`DATUM_TEST_LEVERS=1`, da-ha2pe). vite.config.ts writes `test-levers` into
// such a build alone; test.mjs refuses to run without it, since a plain
// `pnpm run build` fails a dozen tests for no reason of their own and sends
// the sync tests' PUTs to the production pkarr relays (da_1tt0reyh).

import { existsSync } from 'node:fs';
import { join } from 'node:path';

export const LEVERS = 'test-levers';

/**
 * The line test.mjs stops on when the client build at `client` has no levers, or undefined.
 * @param {string} client
 */
export function noLevers(client) {
	if (existsSync(join(client, LEVERS))) return undefined;
	return 'test: this build has no test levers; build with `DATUM_TEST_LEVERS=1 pnpm run build`, or run `pnpm test`';
}
