// Firefox (da_r50fo0he): datum.day as a Firefox PWA on a phone never synced
// past its first round, and nothing in the suite ran Firefox. A test that
// must hold there launches it with `FIREFOX`, on a fresh profile.

import { firefox } from 'playwright';

export const FIREFOX = { engine: firefox };

/**
 * Why a Firefox leg cannot run here, or false. A box without Firefox skips it
 * with the reason on record; CI, which installs it (`DATUM_TEST_FIREFOX=1`,
 * ci.yml), fails instead, so a lost install is never a pass that ran nothing.
 */
export const noFirefox = await firefox.launch().then(
	(b) => b.close().then(() => false),
	(e) => {
		if (process.env.DATUM_TEST_FIREFOX) throw e;
		return 'firefox cannot be launched here (playwright install firefox)';
	}
);
