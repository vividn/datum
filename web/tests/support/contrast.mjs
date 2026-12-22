/** WCAG's contrast ratio of two computed colours, `rgb(r, g, b)` or a `color-mix`'s `color(srgb r g b)`. */
export function contrast(a, b) {
	const luminance = (color) => {
		const scale = color.startsWith('color(') ? 1 : 255;
		const [r, g, b] = color.match(/[\d.]+/g).slice(0, 3).map((v) => ((v /= scale) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
		return 0.2126 * r + 0.7152 * g + 0.0722 * b;
	};
	const [x, y] = [luminance(a), luminance(b)].sort((m, n) => n - m);
	return (x + 0.05) / (y + 0.05);
}
