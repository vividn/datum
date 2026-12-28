import assert from 'node:assert/strict';

/**
 * Take a handle on `datum.db` from another page of the app's origin, and keep it outside the lock, as a page gone
 * whose worker has not let go yet; resolves to what lets it go. The take alone waits its turn at the lock: during a
 * command of the app's it is refused (NoModificationAllowedError, da_s7n3qn9i).
 */
export async function holdFile(app) {
	// A plain text file of the site, so no app of its own boots there.
	// Only its commit is waited for: WebKit can sit 30 s short of `load` (da_kzf9y1hm).
	const holder = await app.page.context().newPage();
	await holder.goto(new URL('/llms.txt', app.page.url()).href, { waitUntil: 'commit' });
	const held = await holder.evaluate(async () => {
		const source = `onmessage = async (e) => {
			if (e.data === 'go') { self.handle.close(); return postMessage('gone'); }
			try {
				const dir = await (await navigator.storage.getDirectory()).getDirectoryHandle('datum-cli');
				const file = await dir.getFileHandle('datum.db');
				await navigator.locks.request('datum-cli-files', async () => { self.handle = await file.createSyncAccessHandle(); });
				postMessage('held');
			} catch (e) { postMessage('not held: ' + e); }
		}`;
		window.holder = new Worker(URL.createObjectURL(new Blob([source], { type: 'text/javascript' })));
		return new Promise((resolve) => {
			window.holder.onmessage = (e) => resolve(e.data);
			window.holder.postMessage('take');
		});
	});
	assert.equal(held, 'held');
	return async () => {
		await holder.evaluate(
			() =>
				new Promise((resolve) => {
					window.holder.onmessage = () => resolve();
					window.holder.postMessage('go');
				})
		);
		await holder.close();
	};
}
