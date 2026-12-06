// datum.day's Content-Security-Policy header (da-j9iix): the text the Cloudflare
// rule sends beside COOP and HSTS (DEPLOY.md, step 4, which a test holds to this),
// and what every test's preview enforces (vite.config.ts). Each opening past
// `default-src 'self'` is named for what needs it.
//
// `'unsafe-inline'` in `script-src` is for SvelteKit's inline bootstrap, whose
// text (the build's version) changes every build, so no header written once can
// name its hash. `kit.csp` does, in a `<meta http-equiv>` the build writes into
// the shell, with app.html's own boot retry's: a document obeys both policies, so
// there only those run inline.
// A worker obeys its own response's header alone, and runs no inline script.

/** @type {Record<string, string[]>} */
export const CSP = {
	'default-src': ["'self'"],
	// WebAssembly: the CLI (db.worker.ts) and the sync worker's wire crate.
	'script-src': ["'self'", "'wasm-unsafe-eval'", "'unsafe-inline'"],
	// Style attributes in markup: app.html's, a component's, the CLI's drawn SVGs.
	'style-src': ["'self'", "'unsafe-inline'"],
	// data: an image a text widget keeps (TextWidget's `keep`), and an attachment.
	'img-src': ["'self'", 'data:'],
	// Any https and wss host: a person's own S3 bucket or WebDAV, the pkarr relay, the
	// sync chain's relays (n0's or the chain's own), and an image a text widget keeps.
	'connect-src': ["'self'", 'https:', 'wss:'],
	'worker-src': ["'self'"],
	'object-src': ["'none'"],
	'base-uri': ["'none'"],
	'form-action': ["'self'"],
	// 'self', not 'none': the docs play a widget's demos in frames of /demo.
	'frame-ancestors': ["'self'"]
};

/**
 * A policy as a header's value.
 * @param {Record<string, string[]>} csp
 */
export const cspText = (csp) =>
	Object.entries(csp)
		.map(([name, values]) => [name, ...values].join(' '))
		.join('; ');
