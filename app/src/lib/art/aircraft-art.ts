/*
 * Aircraft side views.
 *
 * The five types are not five drawings. They are five sets of numbers fed
 * through one constructor, which is what makes them a family: the same nose
 * curve, the same tail upsweep, windows on the same line, wings at the same
 * fraction of the fuselage. Drawing them separately would have produced five
 * aircraft that happened to sit next to each other.
 *
 * It also makes the scale honest. Every type is drawn into the same box with
 * its nose at the same place, so a 70-seat regional jet occupies less of it
 * than a 380-seat widebody by construction rather than by my judgement. The
 * player is choosing between 28 and 232 million; the difference should be
 * visible before the price column is read.
 *
 * Three detail levels, because one drawing cannot serve a 24 px map marker and
 * a 260 px detail panel: `micro` is the bare silhouette, `inline` adds engines
 * and the livery, `hero` adds windows, doors and gear.
 */

/** The drawing box. Every type shares it; that is the whole point. */
export const BOX = { width: 144, height: 60, centreline: 32, nose: 140 } as const;

export type Detail = 'micro' | 'inline' | 'hero';

interface Shape {
  /** Fuselage length in box units. Ordered by capacity - asserted in the test. */
  length: number;
  /** Fuselage diameter. */
  width: number;
  fin: { height: number; sweep: number; base: number; tip: number };
  /** A T-tail carries the stabiliser on top of the fin instead of on the
   *  tail cone. It is the most recognisable thing about a regional jet. */
  tTail: boolean;
  wing: { at: number; root: number; sweep: number; drop: number; tip: number; winglet: boolean };
  stab: { span: number; chord: number };
  engines: { count: number; mount: 'wing' | 'tail'; size: number };
  windows: number;
  /** Door positions as a fraction of the fuselage, nose to tail. */
  doors: number[];
}

const SHAPES: Record<string, Shape> = {
  'rj-70': {
    length: 62,
    width: 10.5,
    fin: { height: 16, sweep: 8, base: 11, tip: 6 },
    tTail: true,
    wing: { at: 0.46, root: 12, sweep: 10, drop: 9, tip: 5, winglet: false },
    stab: { span: 10, chord: 4 },
    engines: { count: 2, mount: 'tail', size: 5.5 },
    windows: 11,
    doors: [0.16, 0.86],
  },
  'nb-150': {
    length: 88,
    width: 12,
    fin: { height: 17, sweep: 8, base: 13, tip: 6 },
    tTail: false,
    wing: { at: 0.44, root: 14, sweep: 12, drop: 10, tip: 6, winglet: false },
    stab: { span: 11, chord: 5 },
    engines: { count: 2, mount: 'wing', size: 6 },
    windows: 17,
    doors: [0.12, 0.5, 0.88],
  },
  'nb-190': {
    length: 100,
    width: 12,
    fin: { height: 18, sweep: 9, base: 13, tip: 6 },
    tTail: false,
    wing: { at: 0.44, root: 15, sweep: 13, drop: 10.5, tip: 6, winglet: true },
    stab: { span: 11, chord: 5 },
    engines: { count: 2, mount: 'wing', size: 6 },
    windows: 20,
    doors: [0.11, 0.46, 0.9],
  },
  'wb-280': {
    length: 118,
    width: 15.5,
    fin: { height: 20, sweep: 10, base: 16, tip: 7 },
    tTail: false,
    wing: { at: 0.43, root: 19, sweep: 16, drop: 12, tip: 7, winglet: false },
    stab: { span: 13, chord: 6 },
    engines: { count: 2, mount: 'wing', size: 8 },
    windows: 24,
    doors: [0.1, 0.36, 0.64, 0.9],
  },
  'wb-380': {
    length: 136,
    width: 17.5,
    fin: { height: 21, sweep: 11, base: 17, tip: 8 },
    tTail: false,
    wing: { at: 0.43, root: 21, sweep: 18, drop: 12.5, tip: 8, winglet: true },
    stab: { span: 14, chord: 6 },
    engines: { count: 4, mount: 'wing', size: 7.5 },
    windows: 28,
    doors: [0.09, 0.32, 0.58, 0.84],
  },
};

/** What one drawn aircraft consists of. Each field is a layer with its own
 *  fill, so the livery can colour the fin without touching the wings. */
export interface AircraftDrawing {
  fuselage: string;
  fin: string;
  stab: string;
  wing: string;
  /** Winglet, when the type has one. */
  winglet: string | null;
  engines: string[];
  windows: string[];
  cockpit: string;
  doors: string[];
  gear: string[];
  /** The cheatline along the fuselage - the livery's colour band. */
  cheatline: string;
  /** Where the crest sits on the fin, at hero size. */
  crest: { x: number; y: number; size: number };
  /** The drawing's own extent, as a viewBox string.
   *
   * The shared box is what makes the sizes comparable in a list, but it is
   * wrong for a marker standing on its own: a regional jet only fills 43 % of
   * it, so at 26 px it shrank to an eleven-pixel smudge. On the map each
   * aircraft is alone, so it gets its own tight box and the size difference is
   * carried by the marker instead. */
  bounds: string;
  /** Aspect ratio of `bounds`, so a caller can work out the height. */
  aspect: number;
}

const rect = (x: number, y: number, w: number, h: number, r = 0) =>
  r > 0
    ? `M${x + r} ${y} h${w - 2 * r} a${r} ${r} 0 0 1 ${r} ${r} v${h - 2 * r} a${r} ${r} 0 0 1 ${-r} ${r} h${-(w - 2 * r)} a${r} ${r} 0 0 1 ${-r} ${-r} v${-(h - 2 * r)} a${r} ${r} 0 0 1 ${r} ${-r} z`
    : `M${x} ${y} h${w} v${h} h${-w} z`;

const n = (v: number) => Math.round(v * 100) / 100;

/** Builds the drawing for a type id. Unknown ids fall back on capacity, so a
 *  new aircraft in content/aircraft_types.json renders as something sensible
 *  the day it is added rather than as a gap. */
export function drawingFor(typeId: string, seats = 0): AircraftDrawing {
  return build(SHAPES[typeId] ?? fallbackShape(seats));
}

/** The nearest defined shape by capacity. */
function fallbackShape(seats: number): Shape {
  const order = ['rj-70', 'nb-150', 'nb-190', 'wb-280', 'wb-380'];
  const caps = [70, 150, 189, 280, 380];
  let best = 0;
  for (let i = 1; i < caps.length; i++) {
    if (Math.abs(caps[i] - seats) < Math.abs(caps[best] - seats)) best = i;
  }
  return SHAPES[order[best]];
}

function build(s: Shape): AircraftDrawing {
  const cy = BOX.centreline;
  const nose = BOX.nose;
  const tail = nose - s.length;
  const h = s.width;
  const top = cy - h / 2;
  const bottom = cy + h / 2;

  // The fuselage: a rounded nose on the right, a straight tube, and a tail
  // cone that lifts above the centreline the way a real one does. That upsweep
  // is most of what makes a shape read as an airliner rather than a tube.
  const noseIn = nose - h * 1.9;
  const coneIn = tail + h * 1.5;
  const coneTip = cy - h * 0.62;
  const fuselage = [
    `M${n(nose)} ${n(cy)}`,
    `C${n(nose - h * 0.35)} ${n(top)} ${n(noseIn - h * 0.4)} ${n(top)} ${n(noseIn)} ${n(top)}`,
    `L${n(coneIn)} ${n(top)}`,
    `L${n(tail)} ${n(coneTip)}`,
    `L${n(tail + h * 0.5)} ${n(cy + h * 0.16)}`,
    `L${n(noseIn)} ${n(bottom)}`,
    `C${n(noseIn - h * 0.4)} ${n(bottom)} ${n(nose - h * 0.35)} ${n(bottom)} ${n(nose)} ${n(cy)}`,
    'Z',
  ].join(' ');

  // The fin, standing on the tail cone. `base` and `tip` are the chords at
  // root and tip; the sweep comes from the difference between them, with
  // `sweep` only setting how far the tip overhangs the trailing edge.
  const finRoot = tail + h * 0.6;
  const finTipRoot = finRoot - s.fin.sweep * 0.22;
  const finTop = top - s.fin.height;
  const fin = [
    `M${n(finRoot)} ${n(top + h * 0.1)}`,
    `L${n(finTipRoot)} ${n(finTop)}`,
    `L${n(finTipRoot + s.fin.tip)} ${n(finTop)}`,
    `L${n(finRoot + s.fin.base)} ${n(top + h * 0.1)}`,
    'Z',
  ].join(' ');

  // The stabiliser: on top of the fin for a T-tail, on the cone otherwise.
  const stabX = s.tTail ? finTipRoot + s.fin.tip * 0.9 : tail + h * 0.85;
  const stabY = s.tTail ? finTop + 0.8 : cy - h * 0.34;
  const stab = [
    `M${n(stabX)} ${n(stabY)}`,
    `L${n(stabX - s.stab.span)} ${n(stabY - s.stab.span * 0.2)}`,
    `L${n(stabX - s.stab.span + s.stab.chord)} ${n(stabY - s.stab.span * 0.2)}`,
    `L${n(stabX + s.stab.chord)} ${n(stabY)}`,
    'Z',
  ].join(' ');

  // The wing, seen edge-on: it leaves the belly and sweeps back and down.
  const wingX = tail + s.length * s.wing.at + s.wing.root;
  const wingY = bottom - h * 0.12;
  const tipX = wingX - s.wing.sweep - s.wing.root;
  const tipY = wingY + s.wing.drop;
  const wing = [
    `M${n(wingX)} ${n(wingY)}`,
    `L${n(tipX + s.wing.tip)} ${n(tipY)}`,
    `L${n(tipX)} ${n(tipY)}`,
    `L${n(wingX - s.wing.root)} ${n(wingY)}`,
    'Z',
  ].join(' ');
  const winglet = s.wing.winglet
    ? [
        `M${n(tipX)} ${n(tipY)}`,
        `L${n(tipX - s.wing.tip * 0.5)} ${n(tipY + s.wing.tip * 0.9)}`,
        `L${n(tipX + s.wing.tip * 0.45)} ${n(tipY + s.wing.tip * 0.9)}`,
        `L${n(tipX + s.wing.tip)} ${n(tipY)}`,
        'Z',
      ].join(' ')
    : null;

  // Engines. Wing-mounted ones hang ahead of and below the wing root; the
  // regional jet carries its pair on the rear fuselage instead.
  const engines: string[] = [];
  const e = s.engines.size;
  if (s.engines.mount === 'tail') {
    engines.push(rect(tail + h * 1.15, cy - h * 0.6, e * 2.2, e, e * 0.45));
  } else {
    // Under the wing root, where the near engine actually appears in a side
    // view. A second pair is stepped aft by its own length rather than by a
    // fraction of the span, or the two nacelles overlap into one blob.
    const pairs = s.engines.count / 2;
    const ex = wingX - s.wing.root - s.wing.sweep * 0.1;
    const ey = wingY + s.wing.drop * 0.1;
    for (let i = 0; i < pairs; i++) {
      engines.push(
        rect(ex - e * 1.25 - i * e * 2.4, ey - e * 0.12 + i * s.wing.drop * 0.3, e * 2.1, e, e * 0.45),
      );
    }
  }

  // Windows on one line, stopping short of the nose and the tail cone.
  const first = noseIn - h * 0.3;
  const last = coneIn + h * 0.4;
  const step = (first - last) / Math.max(s.windows, 1);
  const wy = cy - h * 0.2;
  const ww = Math.max(step * 0.42, 1.1);
  const windows: string[] = [];
  for (let i = 0; i < s.windows; i++) {
    windows.push(rect(first - step * (i + 0.6), wy, ww, h * 0.19, h * 0.06));
  }

  const cockpit = [
    `M${n(nose - h * 0.55)} ${n(cy - h * 0.34)}`,
    `L${n(nose - h * 1.35)} ${n(cy - h * 0.4)}`,
    `L${n(nose - h * 1.3)} ${n(cy - h * 0.08)}`,
    `L${n(nose - h * 0.42)} ${n(cy - h * 0.06)}`,
    'Z',
  ].join(' ');

  const doors = s.doors.map((f) => rect(nose - h * 1.6 - (s.length - h * 2.4) * f, top + h * 0.14, h * 0.26, h * 0.62, h * 0.12));

  // Gear: nose leg plus a main leg under the wing. Two wheels read as an
  // aircraft on the ground; more just adds noise at this size.
  const gearY = bottom;
  const gear = [
    rect(nose - h * 1.9, gearY, h * 0.14, h * 0.45),
    rect(wingX - s.wing.root * 0.6, gearY, h * 0.16, h * 0.5),
    `M${n(nose - h * 1.83)} ${n(gearY + h * 0.62)} a${n(h * 0.19)} ${n(h * 0.19)} 0 1 0 0.01 0 z`,
    `M${n(wingX - s.wing.root * 0.52)} ${n(gearY + h * 0.68)} a${n(h * 0.22)} ${n(h * 0.22)} 0 1 0 0.01 0 z`,
  ];

  // The cheatline runs the length of the tube, below the windows.
  const cheatline = rect(coneIn - h * 0.2, cy + h * 0.16, first - coneIn + h * 0.9, h * 0.2);

  // The extent of everything `micro` actually draws - gear and doors are not
  // in it, because they are not drawn at that size.
  const pad = 1.5;
  const x0 = Math.min(tail, tipX, stabX - s.stab.span, finTipRoot) - pad;
  const x1 = nose + pad;
  const y0 = Math.min(finTop, stabY - s.stab.span * 0.2) - pad;
  const y1 = Math.max(bottom, tipY + (s.wing.winglet ? s.wing.tip * 0.9 : 0)) + pad;

  return {
    fuselage,
    fin,
    stab,
    wing,
    winglet,
    engines,
    windows,
    cockpit,
    doors,
    gear,
    cheatline,
    bounds: `${n(x0)} ${n(y0)} ${n(x1 - x0)} ${n(y1 - y0)}`,
    aspect: (x1 - x0) / (y1 - y0),
    crest: {
      x: finTipRoot + s.fin.tip * 0.05,
      y: finTop + s.fin.height * 0.14,
      size: s.fin.height * 0.44,
    },
  };
}

/** The type ids this module draws explicitly, for the completeness test. */
export const DRAWN_TYPES = Object.keys(SHAPES);

/** How a cabin of `seats` is laid out.
 *
 * Here rather than inside SeatMap.svelte because it is a rule with cases, and
 * a rule with cases wants a test: the first version gave an eight-abreast
 * widebody one aisle instead of two, because it opened the first aisle at half
 * the row and the mirrored second one landed in the same place.
 */
export interface CabinLayout {
  /** Seats across, aisles excluded. */
  abreast: number;
  /** Seats before the first aisle. A twin-aisle cabin mirrors it, so 8 across
   *  is 2-4-2 and 9 across is 3-3-3. */
  aisleAfter: number;
  rows: number;
  twinAisle: boolean;
  /** Where the aisles fall, as a seat index (1-based) they follow. */
  aisles: number[];
}

export function cabinLayout(seats: number): CabinLayout {
  // Regional jets are four across, narrow bodies six, widebodies eight or
  // nine - which is how real cabins scale, so the plan reads as the right kind
  // of aeroplane without being labelled.
  const abreast = seats <= 90 ? 4 : seats <= 200 ? 6 : seats <= 300 ? 8 : 9;
  const aisleAfter = abreast <= 4 ? 2 : abreast <= 6 ? 3 : abreast === 8 ? 2 : 3;
  const twinAisle = abreast > 6;
  const aisles = twinAisle ? [aisleAfter, abreast - aisleAfter] : [aisleAfter];
  return {
    abreast,
    aisleAfter,
    rows: Math.ceil(Math.max(seats, 1) / abreast),
    twinAisle,
    aisles,
  };
}

/** Fuselage length, so the test can assert the family scales with capacity. */
export function lengthOf(typeId: string): number {
  return (SHAPES[typeId] ?? SHAPES['nb-150']).length;
}
