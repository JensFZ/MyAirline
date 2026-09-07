/*
 * Airline crests, derived from the airline's name.
 *
 * Eight rivals could have been given eight drawn logos. The player could not:
 * they name their airline freely, and a player without a mark standing next to
 * eight rivals with one would read as the odd one out. So the mark is
 * generated - the same rule for everybody, the player included.
 *
 * Deterministic by construction: the name is the only input, so a crest needs
 * no storage, survives every save format, and is identical in every session
 * and on every platform. A test freezes the output for the eight names in
 * content/competitors.json.
 *
 * The palette deliberately excludes `--accent` (#c1272d). That red means
 * "active navigation" everywhere else in the UI; an airline wearing it would
 * pull the eye to the wrong place. See docs/art-direction.md.
 */

/** FNV-1a. Small, fast, and stable across engines - the last part matters,
 *  because the crest must not depend on the JavaScript implementation. */
function hash(text: string): number {
  let h = 0x811c9dc5;
  const normalised = text.trim().toLowerCase();
  for (let i = 0; i < normalised.length; i++) {
    h ^= normalised.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h >>> 0;
}

/** xorshift32, seeded from the hash. One stream per crest. */
function stream(seed: number): () => number {
  let s = seed || 0x9e3779b9;
  return () => {
    s ^= s << 13;
    s >>>= 0;
    s ^= s >>> 17;
    s ^= s << 5;
    s >>>= 0;
    return s;
  };
}

export type ShieldShape = 'round' | 'pointed' | 'circle' | 'hexagon' | 'banner' | 'lozenge';
export type Division = 'plain' | 'fess' | 'bend' | 'chevron' | 'annulet';
export type Charge =
  | 'wing'
  | 'crane'
  | 'star'
  | 'anchor'
  | 'mountain'
  | 'wave'
  | 'sun'
  | 'dart'
  | 'monogram';

export interface Crest {
  shape: ShieldShape;
  division: Division;
  charge: Charge;
  /** The field. Always dark, so the cream charge reads on it. */
  primary: string;
  /** The divided portion. Always light. */
  secondary: string;
  /** Up to two initials, used when the charge is a monogram. */
  monogram: string;
}

const SHAPES: ShieldShape[] = ['round', 'pointed', 'circle', 'hexagon', 'banner', 'lozenge'];
const DIVISIONS: Division[] = ['plain', 'fess', 'bend', 'chevron', 'annulet'];
const CHARGES: Charge[] = [
  'wing',
  'crane',
  'star',
  'anchor',
  'mountain',
  'wave',
  'sun',
  'dart',
  'monogram',
];

/** Twelve curated pairs: a dark field and a light division that hold together.
 *  Not generated from the hash, because random hues collide with the value
 *  scale the tables use and with each other. */
const PALETTE: [string, string][] = [
  ['#1f4e79', '#9dc0e2'],
  ['#2f5d3a', '#aad19c'],
  ['#5a2d5c', '#cbaacc'],
  ['#8a5a10', '#f0c46a'],
  ['#0f4f4f', '#84c3c0'],
  ['#3c3f8f', '#a7abe2'],
  ['#6b2f2f', '#db9f94'],
  ['#43434c', '#b6b6c0'],
  ['#1d5c4a', '#93d2b7'],
  ['#7a3b1f', '#e2ac86'],
  ['#2b3a55', '#a3b7d6'],
  ['#4f5a1c', '#c6d180'],
];

/** The ink the outline and the charge are drawn in - the cream from the
 *  management surface, so a crest looks like it belongs to this UI. */
export const CREST_INK = '#f7f5ef';
export const CREST_OUTLINE = '#22222a';

function initials(name: string): string {
  const words = name
    .trim()
    .split(/[\s-]+/)
    .filter((w) => /[a-zA-ZÀ-ÿ]/.test(w));
  if (words.length === 0) return '?';
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return (words[0][0] + words[1][0]).toUpperCase();
}

/** The crest for an airline name. Same name, same crest, always. */
export function crestFor(name: string): Crest {
  const next = stream(hash(name));
  const pick = <T>(list: T[]): T => list[next() % list.length];
  const shape = pick(SHAPES);
  const division = pick(DIVISIONS);
  const charge = pick(CHARGES);
  const [primary, secondary] = pick(PALETTE);
  return { shape, division, charge, primary, secondary, monogram: initials(name) };
}

// --- geometry -------------------------------------------------------------
// Everything below is drawn on a 32x32 grid with a 2 unit margin, so a crest
// tucks into a 16 px table cell and still holds up at 96 px in a detail panel.

export const SHAPE_PATH: Record<ShieldShape, string> = {
  round: 'M4 5 H28 V16 C28 23 23 27 16 30 C9 27 4 23 4 16 Z',
  pointed: 'M4 4 H28 V16.5 L16 30 L4 16.5 Z',
  circle: 'M16 2.6 A13.4 13.4 0 1 1 15.99 2.6 Z',
  hexagon: 'M16 2.6 L28 9.7 V22.3 L16 29.4 L4 22.3 V9.7 Z',
  banner: 'M5 3.4 H27 V29 L16 23.2 L5 29 Z',
  lozenge: 'M16 2.4 L29.6 16 L16 29.6 L2.4 16 Z',
};

/** The area painted in the secondary colour, clipped to the shape. `plain`
 *  has none - a third of the crests are a single flat field on purpose, so the
 *  set does not look uniformly busy. */
export const DIVISION_PATH: Record<Division, string | null> = {
  plain: null,
  fess: 'M0 0 H32 V15 H0 Z',
  bend: 'M0 0 H32 L0 32 Z',
  chevron: 'M16 9 L32 25 V32 H0 V25 Z',
  annulet: null, // drawn as a stroked circle instead, see Crest.svelte
};

/** The charge, drawn in cream over the field. Each entry is a filled path or a
 *  set of stroked paths; the renderer gives both a dark outline so they read
 *  over the light half of a divided field as well. */
export const CHARGE_ART: Record<
  Exclude<Charge, 'monogram'>,
  { f?: string[]; s?: string[]; c?: [number, number, number][] }
> = {
  wing: {
    f: [
      'M7.5 21.5 C11 14.8 16.5 10.8 24.5 9.8 C23.2 15.6 19.4 20.4 14.2 22.6 C11.4 23.8 9 23.4 7.5 21.5 Z',
    ],
  },
  crane: {
    f: [
      'M6.8 21.4 C10 17 13.8 14.8 17.6 14.2 L21.4 10.2 L22.3 13 L25 13.6 L22.2 15.8 C21.2 20.6 17.2 24.4 12.4 25 C14.4 22.8 15.4 20.8 15.4 18.8 C12.4 20.4 9.6 21.9 6.8 21.4 Z',
    ],
  },
  star: {
    f: ['M16 7.4 L18.7 13 L24.8 13.9 L20.4 18.2 L21.4 24.3 L16 21.4 L10.6 24.3 L11.6 18.2 L7.2 13.9 L13.3 13 Z'],
  },
  anchor: {
    s: ['M16 10.6 V23.4', 'M16 23.4 C11.6 23.4 9 20.6 8.6 16.8', 'M16 23.4 C20.4 23.4 23 20.6 23.4 16.8', 'M11.4 14 H20.6'],
    c: [[16, 8.4, 2.2]],
  },
  mountain: {
    f: ['M4.4 23.4 L12 11.2 L16.6 18 L20 13.4 L27.6 23.4 Z'],
  },
  wave: {
    s: [
      'M5.4 14.6 C7.9 12 10.4 12 12.9 14.6 S17.9 17.2 20.4 14.6 S25.4 12 27 14.6',
      'M5.4 20.4 C7.9 17.8 10.4 17.8 12.9 20.4 S17.9 23 20.4 20.4 S25.4 17.8 27 20.4',
    ],
  },
  sun: {
    c: [[16, 16, 4.6]],
    s: [
      'M16 6.4 V9.2',
      'M16 22.8 V25.6',
      'M6.4 16 H9.2',
      'M22.8 16 H25.6',
      'M9.2 9.2 L11.2 11.2',
      'M20.8 20.8 L22.8 22.8',
      'M22.8 9.2 L20.8 11.2',
      'M11.2 20.8 L9.2 22.8',
    ],
  },
  dart: {
    f: ['M8.6 23.6 L16 9.4 L23.4 23.6 L16 19.4 Z'],
  },
};
