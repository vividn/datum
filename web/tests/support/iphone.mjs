// The iPhone datum.day's Safari users sync from (da-ssci6, vividn, 2026-12-05:
// «I also suspect that part of the problems come from safari/iOS so if we can
// make our tests more robust to iOS that would be nice»): WebKit on a fresh
// profile, as Playwright's iPhone 13, touch and mobile. A sync test runs its
// flow on each of `SHAPES`, the iPhone's leg beside chromium's.

import { devices, webkit } from 'playwright';

export const IPHONE = { engine: webkit, device: devices['iPhone 13'] };

/**
 * Why the iPhone's legs cannot run here, or false. A box without WebKit skips
 * them with the reason on record; CI, which installs it for them
 * (`DATUM_TEST_WEBKIT=1`, ci.yml), fails instead, so a lost install is never
 * a pass that ran nothing.
 */
export const noWebkit = await webkit.launch().then(
	(b) => b.close().then(() => false),
	(e) => {
		if (process.env.DATUM_TEST_WEBKIT) throw e;
		return 'webkit cannot be launched here (playwright install webkit)';
	}
);

/** Each leg a sync flow runs on: its name, `withApp`'s options for it, and why it is skipped, if it is. */
export const SHAPES = [
	{ name: 'chromium', options: {}, skip: false },
	{ name: 'iPhone (WebKit)', options: IPHONE, skip: noWebkit }
];
