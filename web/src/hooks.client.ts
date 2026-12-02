// What the page says when it cannot be drawn (da-pdmc3): SvelteKit's own
// answer to an error it did not expect is «Internal Error», whatever threw,
// so the page carries the error's own words instead, and the console the
// error itself, as SvelteKit's default does.
import type { HandleClientError } from '@sveltejs/kit/hooks';
import { failure } from '#lib/failure.ts';

export const handleError: HandleClientError = ({ error, kind }) => {
	if (kind !== 'unknown') return;
	console.error(error);
	return { message: failure(error) };
};
