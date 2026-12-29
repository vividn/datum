// What a press on «↑ new» shows, and when its page asked to reload.

/** Before the page's first load: keep when it calls `location.reload()`, for `reloadedAt`. */
export const watchReload = (context) =>
	context.addInitScript(() =>
		navigation.addEventListener('navigate', (e) => e.navigationType === 'reload' && sessionStorage.setItem('test-reloaded-at', String(Date.now())))
	);

/** When the page last asked to reload, on the wall clock. */
export const reloadedAt = (page) => page.evaluate(() => Number(sessionStorage.getItem('test-reloaded-at')));

/** The longest from the press, or from the end of what it waits for, to the reload, in ms: some 10 to 100 on a quiet box. */
export const SOON = 2000;

/** The button as drawn: its box, whether its words show, its circle's animation, and its sentence. */
export const drawn = (button) =>
	button.evaluate((b) => {
		const { x, y, width, height } = b.getBoundingClientRect();
		const circle = getComputedStyle(b, '::after');
		return {
			box: [x, y, width, height],
			words: getComputedStyle(b).color !== 'rgba(0, 0, 0, 0)',
			circle: circle.content !== 'none' && circle.borderRadius === '50%',
			spins: circle.animationName !== 'none',
			label: b.getAttribute('aria-label'),
			title: b.title
		};
	});
