// The undo mark (da_l19cs81q), on a 24×24 box: a half-loop back to an open chevron, vividn's pick on #2642.
// UndoIcon.svelte draws it; `ICONS.undo` (commands.ts) is its paths, for a command's mark.

/** Each stroke's path, and the stroke's weight. */
export const UNDO: { paths: { d: string }[]; weight: number } = {
	paths: [{ d: 'M4 9h10.5a5.5 5.5 0 0 1 0 11H11' }, { d: 'M9 14 4 9l5-5' }],
	weight: 2.5
};
