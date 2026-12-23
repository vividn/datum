// One command of the CLI on an instance of its own, as a process of its own
// ran it before the module was a reactor (#lib/instance.ts, da-jm4sv): its
// exit code. A trap is thrown, as `WASI.start` threw it.

import { WASIProcExit } from '../../src/lib/vendor/browser_wasi_shim/index.js';

export function exec(module, wasi) {
	const instance = new WebAssembly.Instance(module, { wasi_snapshot_preview1: wasi.wasiImport });
	wasi.inst = instance;
	// The shim sizes argv in characters and writes it in bytes: sized as #lib/instance.ts does.
	const sizes = wasi.wasiImport.args_sizes_get;
	wasi.wasiImport.args_sizes_get = (count, size) => {
		sizes(count, size);
		new DataView(instance.exports.memory.buffer).setUint32(size, wasi.args.reduce((n, arg) => n + Buffer.byteLength(arg) + 1, 0), true);
		return 0;
	};
	try {
		return instance.exports.datum_line();
	} catch (e) {
		if (e instanceof WASIProcExit) return e.code;
		throw e;
	}
}
