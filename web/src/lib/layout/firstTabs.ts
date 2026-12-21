/**
 * The root tabs a first visit opens, and a reset (`fresh` in shell.ts): Home, Fields, Collect, Analyze, Sync.
 * Its own module, importing nothing, so the web suite's `ON_COLLECT` reads it in node and cannot drift (da_0ccbux5q).
 */
export const FIRST_TABS: readonly string[] = ['welcome', 'fieldlist', 'collect', 'analyze', 'sync'];
