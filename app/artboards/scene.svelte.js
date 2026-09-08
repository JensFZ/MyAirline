/*
 * Reactive state for the map artboard.
 *
 * Runes only work inside Svelte-compiled modules, and an .html artboard is
 * plain JavaScript - so the one piece of state the artboard has to push into a
 * mounted component lives here, in a file the Svelte plugin compiles.
 */
export const scene = $state({ aircraft: [] });
