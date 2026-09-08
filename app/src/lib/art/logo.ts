/*
 * The game's mark and wordmark.
 *
 * The seven letters are drawn rather than set in a font. A logo typeset with
 * `font-family: system-ui` is a different logo on Windows, macOS and Android -
 * which is the same objection that got the Unicode glyphs replaced in the
 * navigation. Only six shapes are needed, all of them constructions of
 * straight lines and one bowl, so drawing them costs less than the problem.
 *
 * They are stroked with the icon set's round caps and joins, on a 100-unit cap
 * height, so the wordmark is visibly the same hand as everything else.
 */

interface Glyph {
  /** Stroked paths on a 100-unit cap height, baseline at y = 100. */
  d: string[];
  /** How far the pen moves on. Tracking is added between glyphs. */
  advance: number;
}

const GLYPHS: Record<string, Glyph> = {
  A: { d: ['M2 100 L36 4 L70 100', 'M15 66 H57'], advance: 72 },
  I: { d: ['M8 4 V100'], advance: 16 },
  R: {
    d: ['M4 100 V4', 'M4 4 H42 a25 25 0 0 1 0 50 H4', 'M34 54 L70 100'],
    advance: 72,
  },
  L: { d: ['M4 4 V100 H64'], advance: 66 },
  N: { d: ['M4 100 V4 L68 100 V4'], advance: 72 },
  E: { d: ['M66 4 H4 V100 H66', 'M4 52 H54'], advance: 68 },
};

/** Space between glyphs. Wide, because the mark is set in caps and reads as a
 *  plate rather than as a word at small sizes. */
const TRACKING = 22;

export interface Wordmark {
  /** One stroked path per stem, with the x offset it is drawn at. */
  groups: { x: number; d: string }[];
  /** Width of the set word, excluding the stroke's own overhang. */
  width: number;
  /** Cap height. */
  height: number;
}

/** Sets a word from the drawn alphabet. Unknown letters are skipped rather
 *  than throwing, so a caller experimenting with another word gets something
 *  on screen instead of a blank. */
export function wordmark(word = 'AIRLINE'): Wordmark {
  const groups: { x: number; d: string }[] = [];
  let x = 0;
  for (const letter of word.toUpperCase()) {
    const glyph = GLYPHS[letter];
    if (!glyph) continue;
    for (const d of glyph.d) groups.push({ x, d });
    x += glyph.advance + TRACKING;
  }
  return { groups, width: Math.max(0, x - TRACKING), height: 100 };
}

/* --- the mark ------------------------------------------------------------
 *
 * A dark plate with a red corner wedge and a cream aircraft. The structure is
 * inherited from the icon the project already shipped, because that icon is
 * sitting in taskbars and a mark that changes shape stops being findable; the
 * drawing inside it is what has been redone.
 *
 * The aircraft is the fleet's own silhouette, not a fourth drawing of an
 * aeroplane. Two shapes were tried before it: the crests' wing charge, which
 * reads as a leaf without a shield around it to give it context, and the
 * navigation's `fleet` icon, whose deliberately chunky 16 px proportions look
 * crude blown up to 1024.
 */
// The extension is explicit because tools/mark-paths.mjs imports this module
// through Node, which does not do bundler-style resolution. Vite and
// svelte-check accept it either way.
import { drawingFor } from './aircraft-art.ts';

/** Plate, on a 32-unit grid. */
export const MARK_PLATE =
  'M6.4 0 H25.6 A6.4 6.4 0 0 1 32 6.4 V25.6 A6.4 6.4 0 0 1 25.6 32 H6.4 A6.4 6.4 0 0 1 0 25.6 V6.4 A6.4 6.4 0 0 1 6.4 0 Z';

/** The red corner wedge, clipped to the plate. */
export const MARK_WEDGE = 'M32 0 V15.5 L15.5 0 Z';

/** Padding between the aircraft and the plate's edge, in grid units. */
const CRAFT_INSET = 3.6;

const CRAFT = drawingFor('nb-190');
const [craftX, craftY, craftW, craftH] = CRAFT.bounds.split(' ').map(Number);
const CRAFT_SCALE = (32 - CRAFT_INSET * 2) / craftW;

/** The aircraft's parts, in the order they are painted. */
export const MARK_CRAFT: readonly string[] = [
  CRAFT.wing,
  CRAFT.winglet,
  CRAFT.stab,
  CRAFT.fin,
  CRAFT.fuselage,
].filter((d): d is string => Boolean(d));

/** What puts the aircraft on the plate, centred in its own bounds rather than
 *  in the drawing box - the box has empty space in front of a short type. */
export const MARK_CRAFT_TRANSFORM = `translate(${round(
  CRAFT_INSET - craftX * CRAFT_SCALE,
)} ${round((32 - craftH * CRAFT_SCALE) / 2 - craftY * CRAFT_SCALE)}) scale(${round(CRAFT_SCALE)})`;

function round(value: number): number {
  return Math.round(value * 1000) / 1000;
}

export const MARK_COLORS = {
  plate: '#26262a',
  wedge: '#c1272d',
  craft: '#f7f5ef',
} as const;
