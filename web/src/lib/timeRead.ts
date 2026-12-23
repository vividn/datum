import { timeReadArgv, type Reads } from './calls.js';
import { run } from './run.js';

/** The instant a typed time names, as the CLI's `-t` reads it, and the now it was read at; null where it is none. */
export async function readTime(said: string): Promise<{ at: number; now: number } | null> {
	const got = await run(timeReadArgv(said));
	try {
		const { at_ms, now_ms } = JSON.parse(got.stdout) as Reads['timeReadArgv'];
		return got.code === 0 && at_ms != null ? { at: at_ms, now: now_ms } : null;
	} catch {
		return null;
	}
}
