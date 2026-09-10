/*
 * The icon set.
 *
 * Every icon lives on a 24x24 grid, is drawn in `currentColor`, and uses a
 * single stroke weight with round caps and joins - the handwriting from
 * docs/art-direction.md. Because they are stroked in `currentColor` and
 * inlined as SVG rather than loaded as images, one definition serves the light
 * management chrome and the dark live theme, at both densities, and inherits
 * hover and active states for free.
 *
 * These replace the Unicode glyphs the UI used to draw. A text glyph renders
 * differently on every platform and belongs to whichever font happened to
 * supply it, so it can never be part of a deliberate look.
 */

/** A stroked circle: `[cx, cy, r]`. */
type Circle = [number, number, number];
/** A rectangle: `[x, y, width, height, radius]`. */
type Rect = [number, number, number, number, number];

interface IconDef {
  /** Stroked paths - the usual case. */
  s?: string[];
  /** Filled paths, for solid shapes like a play triangle or a silhouette. */
  f?: string[];
  /** Stroked circles. */
  c?: Circle[];
  /** Filled circles, for dots and the tittle of an `i`. */
  fc?: Circle[];
  /** Stroked rectangles. */
  r?: Rect[];
  /** Filled rectangles. */
  fr?: Rect[];
}

export const icons = {
  // --- navigation ---------------------------------------------------------
  hub: {
    s: ['M3.2 11.4 L12 4.2 L20.8 11.4', 'M5.6 9.6 V19.6 H18.4 V9.6', 'M9.9 19.6 v-5.2 h4.2 v5.2'],
  },
  network: {
    s: ['M12 12 L6.2 6.6', 'M12 12 L18.4 8.2', 'M12 12 L8.8 18.4'],
    c: [[12, 12, 2.5]],
    fc: [
      [6.2, 6.6, 1.8],
      [18.4, 8.2, 1.8],
      [8.8, 18.4, 1.8],
    ],
  },
  fleet: {
    // Side view, nose right - the same silhouette language the aircraft
    // illustrations use, reduced to what survives at 15 px. Three solid
    // masses (fuselage, fin, wing) rather than one outline, because an
    // outlined aircraft turns to mush below 20 px.
    f: [
      'M22.6 13.6 c0 0.9 -1 1.5 -2.6 1.7 l-15.4 1.1 c-1.6 0.1 -2.4 -0.5 -2.4 -1.5 v-2.6 c0 -1 0.8 -1.6 2.4 -1.5 l15.4 1.1 c1.6 0.2 2.6 0.8 2.6 1.7 z',
      'M4.4 11.4 L7.6 4.8 h1.7 l0.9 6.6 z',
      'M17 15 L9 20.4 h3.6 L19 15.4 z',
    ],
  },
  market: {
    s: [
      'M20.5 3.6 h-7.2 L3.7 13.3 a1.7 1.7 0 0 0 0 2.4 l4.6 4.6 a1.7 1.7 0 0 0 2.4 0 L20.5 10.8 z',
    ],
    fc: [[16.5, 7.6, 1.15]],
  },
  finance: {
    r: [[2, 6.4, 20, 11.2, 1.6]],
    s: ['M15.2 9.6 a3.6 3.6 0 1 0 0 4.8', 'M9.8 11.3 h5', 'M9.8 13 h5'],
  },
  marketing: {
    // A megaphone: the horn carries the shape at 15 px, the two arcs say what
    // it is doing. Anything more - a handle, a grip - closes up at that size.
    s: [
      'M4.2 10 L13.6 5.4 V18.6 L4.2 14 Z',
      'M16.8 9.4 a4 4 0 0 1 0 5.2',
      'M19.2 7.2 a7.4 7.4 0 0 1 0 9.6',
    ],
  },
  charter: {
    // A clipboard: the board work is posted on. The clip at the top is what
    // stops it reading as a plain rectangle at 15 px.
    s: ['M5.6 5.4 h12.8 v13.2 h-12.8 z', 'M9.4 5.4 v-1.6 h5.2 v1.6 z', 'M9 10.4 h6', 'M9 14 h6'],
  },
  suppliers: {
    // A fuel drum, seen from the side: two hoops and a lid line. The hoops are
    // what make it a drum rather than a box at 15 px.
    s: ['M6.4 5.6 h11.2 v12.8 h-11.2 z', 'M6.4 9.8 h11.2', 'M6.4 14.2 h11.2', 'M9 5.6 v12.8'],
  },
  menu: { s: ['M3.6 7 h16.8', 'M3.6 12 h16.8', 'M3.6 17 h16.8'] },

  // --- time control -------------------------------------------------------
  pause: {
    fr: [
      [7.4, 5.2, 3.3, 13.6, 1],
      [13.3, 5.2, 3.3, 13.6, 1],
    ],
  },
  play: { f: ['M8 5.4 L19 12 L8 18.6 Z'] },
  fast: { f: ['M3 5.6 L11.6 12 L3 18.4 Z', 'M12.4 5.6 L21 12 L12.4 18.4 Z'] },
  skipDay: {
    f: ['M4 5.6 L13.4 12 L4 18.4 Z'],
    fr: [[15.6, 5.6, 3, 12.8, 1]],
  },

  // --- operations ---------------------------------------------------------
  airport: {
    // A control tower: flared cab, tapered mast, apron line. The earlier
    // version carried radio arcs as well and read as clutter at 15 px - the
    // silhouette alone is the recognisable part.
    s: [
      'M8.6 11.6 L9.7 7.4 h4.6 l1.1 4.2 z',
      'M9.3 9.5 h5.4',
      'M10.6 11.6 L9.9 20.4',
      'M13.4 11.6 L14.1 20.4',
      'M6.6 20.4 h10.8',
      'M12 7.4 V4.2',
    ],
  },
  passengers: {
    c: [[12, 7.4, 3.3]],
    s: ['M5.2 20.4 a6.8 6.8 0 0 1 13.6 0'],
  },
  maintenance: {
    s: [
      'M20.2 5.1 a4.6 4.6 0 0 1 -6.1 6.1 L6.4 19 a2.1 2.1 0 0 1 -3 -3 l7.8 -7.7 a4.6 4.6 0 0 1 6.1 -6.1 l-2.9 2.9 0.6 2.9 2.9 0.6 z',
    ],
  },
  delay: {
    c: [[12, 12, 8.6]],
    s: ['M12 7 V12 l3.5 2.2'],
  },
  weather: {
    s: ['M7.6 18.4 a4.4 4.4 0 0 1 -0.6 -8.7 a5.6 5.6 0 0 1 10.7 1.2 a3.8 3.8 0 0 1 -0.6 7.5 z'],
  },
  warning: {
    s: ['M12 3.8 L22 20.2 H2 Z', 'M12 9.6 v4.6'],
    fc: [[12, 17.2, 1.05]],
  },
  credit: {
    s: [
      'M2.6 9.6 L12 4.4 L21.4 9.6',
      'M5 9.6 V17.4',
      'M9.7 9.6 V17.4',
      'M14.3 9.6 V17.4',
      'M19 9.6 V17.4',
      'M2.6 19.8 H21.4',
    ],
  },

  // --- files --------------------------------------------------------------
  save: {
    s: [
      'M4.4 3.6 h11.8 L20.4 7.8 V19 a1.4 1.4 0 0 1 -1.4 1.4 H4.4 A1.4 1.4 0 0 1 3 19 V5 a1.4 1.4 0 0 1 1.4 -1.4 z',
      'M7.4 3.6 v5.2 h7 V3.6',
      'M7.4 20.4 v-5.8 h9.2 v5.8',
    ],
  },
  load: {
    s: [
      'M2.6 6.6 a1.4 1.4 0 0 1 1.4 -1.4 h4.6 l2.2 2.6 h9.2 a1.4 1.4 0 0 1 1.4 1.4 v8.8 a1.4 1.4 0 0 1 -1.4 1.4 H4 a1.4 1.4 0 0 1 -1.4 -1.4 z',
    ],
  },

  // --- table and dialogue affordances -------------------------------------
  sortAsc: {
    s: ['M7 19.2 V5', 'M3.4 8.6 L7 5 L10.6 8.6', 'M13.6 7.4 h7', 'M13.6 12 h4.8', 'M13.6 16.6 h2.8'],
  },
  sortDesc: {
    s: ['M7 5 V19.2', 'M3.4 15.6 L7 19.2 L10.6 15.6', 'M13.6 7.4 h2.8', 'M13.6 12 h4.8', 'M13.6 16.6 h7'],
  },
  info: {
    c: [[12, 12, 8.8]],
    s: ['M12 11.2 v5.2'],
    fc: [[12, 8.1, 1.05]],
  },
  close: { s: ['M5.8 5.8 L18.2 18.2', 'M18.2 5.8 L5.8 18.2'] },
  back: { s: ['M14.6 5.4 L8 12 l6.6 6.6'] },
  forward: { s: ['M9.4 5.4 L16 12 l-6.6 6.6'] },
  expand: { s: ['M5.4 9.4 L12 16 l6.6 -6.6'] },
  check: { s: ['M4.6 12.6 L9.6 17.6 L19.4 6.4'] },
  plus: { s: ['M12 5 v14', 'M5 12 h14'] },
  minus: { s: ['M5 12 h14'] },
} satisfies Record<string, IconDef>;

export type IconName = keyof typeof icons;

/** Every icon name, for the contact sheet and the completeness test. */
export const iconNames = Object.keys(icons) as IconName[];
