/**
 * What an error thrown while drawing says, so a pane or the page that failed
 * names its cause rather than a bare «500 Internal Error» (da-pdmc3): its
 * kind and its message, as the console would show them.
 */
export function failure(error: unknown): string {
	if (error == null) return 'an error with no message';
	const { name, message } = error as { name?: unknown; message?: unknown };
	if (typeof message !== 'string') return String(error);
	return [name, message].filter((part) => typeof part === 'string' && part).join(': ') || 'an error with no message';
}
