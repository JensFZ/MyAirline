/*
 * Vector portraits for the eight rivals.
 *
 * docs/art-prompts.md holds eight prompts for painted portraits, but painting
 * them needs an external image generator this project has no access to. These
 * are the same eight characters drawn instead - by hand, in the game's own
 * hand, the way the aircraft and the crests already are. Portrait.svelte tries
 * a painted file first (in case one is ever dropped in), then this, and only
 * falls back to the bare crest for a name neither of them recognises - which
 * today is nobody but the player.
 *
 * Built the way aircraft-art.ts builds a fleet: one bust constructor fed eight
 * sets of numbers, so every character shares the same skull, neck and collar
 * construction and only the numbers that make a face particular - jaw width,
 * hairline, brow angle - differ. Drawing eight faces separately would have
 * produced eight heads that happened to sit in the same box.
 *
 * The palette is fixed hex, not tokens.css: a portrait is a painting standing
 * in an illustration slot, the same reasoning KeyArt.svelte already applies to
 * its apron scene. The one link back to the rest of the UI is deliberate - the
 * garment picks up the airline's own crest colour, so a rival's portrait and
 * its mark read as the same identity.
 */

import { crestFor } from './crest.ts';

const n = (v: number) => Math.round(v * 100) / 100;

/** The drawing box. 64 wide, 78 tall - a little more air below the shoulders
 *  than above the head, the way a head-and-shoulders portrait is framed. */
export const BOX = { width: 64, height: 78, cx: 32 } as const;

type Mouth = 'grin' | 'halfSmile' | 'smile' | 'neutral' | 'pursed';
type Hair =
  | 'thinning'
  | 'tiedBack'
  | 'silverSidePart'
  | 'chignon'
  | 'beard'
  | 'updo'
  | 'tousled'
  | 'bob';
type Accessory =
  | 'badge'
  | 'headset'
  | 'glasses'
  | 'pearlEarrings'
  | 'pipe'
  | 'readingGlasses'
  | 'sunglasses'
  | 'pointingHand';

interface Person {
  skin: string;
  skinShade: string;
  hair: Hair;
  hairColor: string;
  /** Skull width, jaw width, head height - in box units. */
  head: { w: number; jaw: number; h: number };
  browAngle: number;
  mouth: Mouth;
  garment: 'shirt' | 'suit' | 'blazer' | 'polo' | 'jacket';
  garmentShade: string;
  accessories: Accessory[];
  /** Degrees the head turns off-centre - the prompt's "slightly off-camera". */
  turn: number;
}

const PEOPLE: Record<string, Person> = {
  'nordwind-express': {
    skin: '#e3ab7c',
    skinShade: '#c98f5f',
    hair: 'thinning',
    hairColor: '#8a7256',
    head: { w: 17.5, jaw: 12.5, h: 21 },
    browAngle: 6,
    mouth: 'grin',
    garment: 'shirt',
    garmentShade: '#c7c2b6',
    accessories: ['badge'],
    turn: -5,
  },
  'baltic-wings': {
    skin: '#eec19a',
    skinShade: '#d2a274',
    hair: 'tiedBack',
    hairColor: '#3c2c22',
    head: { w: 16.5, jaw: 11.5, h: 21.5 },
    browAngle: -4,
    mouth: 'pursed',
    garment: 'polo',
    garmentShade: '#6f7a63',
    accessories: ['headset'],
    turn: 4,
  },
  lufttransal: {
    skin: '#e8bd93',
    skinShade: '#cc9e70',
    hair: 'silverSidePart',
    hairColor: '#c9c7c2',
    head: { w: 18, jaw: 13.5, h: 21 },
    browAngle: 3,
    mouth: 'halfSmile',
    garment: 'suit',
    garmentShade: '#2b3038',
    accessories: ['glasses'],
    turn: 6,
  },
  alpina: {
    skin: '#eec6a0',
    skinShade: '#d3a67c',
    hair: 'chignon',
    hairColor: '#4a3a2c',
    head: { w: 16, jaw: 11, h: 22 },
    browAngle: -2,
    mouth: 'neutral',
    garment: 'blazer',
    garmentShade: '#3a3f47',
    accessories: ['pearlEarrings'],
    turn: -6,
  },
  'hanseatic-air': {
    skin: '#d9a476',
    skinShade: '#bb885d',
    hair: 'beard',
    hairColor: '#9a9a96',
    head: { w: 18.5, jaw: 15, h: 20 },
    browAngle: 8,
    mouth: 'pursed',
    garment: 'jacket',
    garmentShade: '#425064',
    accessories: ['pipe'],
    turn: 0,
  },
  'danube-air': {
    skin: '#eabf95',
    skinShade: '#cd9f6e',
    hair: 'updo',
    hairColor: '#5a4536',
    head: { w: 16.5, jaw: 12, h: 21 },
    browAngle: -3,
    mouth: 'neutral',
    garment: 'blazer',
    garmentShade: '#5a5142',
    accessories: ['readingGlasses'],
    turn: 3,
  },
  'vuelo-sur': {
    skin: '#dca678',
    skinShade: '#bd875c',
    hair: 'tousled',
    hairColor: '#241c16',
    head: { w: 16.5, jaw: 12.5, h: 20.5 },
    browAngle: 10,
    mouth: 'grin',
    garment: 'shirt',
    garmentShade: '#d8d2c4',
    accessories: ['sunglasses'],
    turn: -8,
  },
  iberflight: {
    skin: '#e0ac7e',
    skinShade: '#c28d5e',
    hair: 'bob',
    hairColor: '#241a14',
    head: { w: 16.5, jaw: 11.5, h: 21.5 },
    browAngle: 9,
    mouth: 'smile',
    garment: 'blazer',
    garmentShade: '#6b2f2f',
    accessories: ['pointingHand'],
    turn: 8,
  },
};

export interface PortraitDrawing {
  /** Filled shapes, back to front: garment, neck, head, shading, hair. */
  base: { d: string; fill: string }[];
  /** Ink linework over the base. */
  lines: { d: string; width: number }[];
  /** Small filled dots (eyes, buttons). */
  dots: { cx: number; cy: number; r: number; fill: string }[];
  /** The field colour behind the bust - the airline's own crest colour. */
  field: string;
}

/** The skull: a rounded top tapering to a narrower, rounded jaw. */
function headPath(cx: number, cy: number, w: number, h: number, jaw: number): string {
  const top = cy - h * 0.56;
  const cheekY = cy - h * 0.02;
  const chinY = cy + h * 0.56;
  return [
    `M${n(cx - w / 2)} ${n(cheekY)}`,
    `C${n(cx - w / 2)} ${n(top + h * 0.06)} ${n(cx - w * 0.3)} ${n(top)} ${n(cx)} ${n(top)}`,
    `C${n(cx + w * 0.3)} ${n(top)} ${n(cx + w / 2)} ${n(top + h * 0.06)} ${n(cx + w / 2)} ${n(cheekY)}`,
    `C${n(cx + w / 2)} ${n(cy + h * 0.3)} ${n(cx + jaw / 2)} ${n(cy + h * 0.42)} ${n(cx)} ${n(chinY)}`,
    `C${n(cx - jaw / 2)} ${n(cy + h * 0.42)} ${n(cx - w / 2)} ${n(cy + h * 0.3)} ${n(cx - w / 2)} ${n(cheekY)}`,
    'Z',
  ].join(' ');
}

/** Shoulders and collar: narrow at the neck, wide at the frame's bottom edge. */
function garmentPath(cx: number, collarY: number, neckW: number, bottomY: number): string {
  const shoulderY = collarY + 4;
  const halfWide = 30;
  return [
    `M${n(cx - neckW / 2)} ${n(collarY)}`,
    `Q${n(cx - neckW * 0.9)} ${n(shoulderY - 1)} ${n(cx - halfWide)} ${n(bottomY)}`,
    `L${n(cx + halfWide)} ${n(bottomY)}`,
    `Q${n(cx + neckW * 0.9)} ${n(shoulderY - 1)} ${n(cx + neckW / 2)} ${n(collarY)}`,
    'Z',
  ].join(' ');
}

const MOUTHS: Record<Mouth, (cx: number, y: number) => string> = {
  grin: (cx, y) => `M${n(cx - 4.4)} ${n(y)} Q${n(cx)} ${n(y + 4.4)} ${n(cx + 4.4)} ${n(y)}`,
  halfSmile: (cx, y) => `M${n(cx - 3.6)} ${n(y + 0.6)} Q${n(cx + 1)} ${n(y + 2.4)} ${n(cx + 4)} ${n(y - 0.6)}`,
  smile: (cx, y) => `M${n(cx - 4)} ${n(y - 0.4)} Q${n(cx)} ${n(y + 3.4)} ${n(cx + 4)} ${n(y - 0.4)}`,
  neutral: (cx, y) => `M${n(cx - 3.4)} ${n(y)} H${n(cx + 3.4)}`,
  pursed: (cx, y) => `M${n(cx - 3)} ${n(y)} Q${n(cx)} ${n(y + 0.8)} ${n(cx + 3)} ${n(y)}`,
};

/** Builds the drawing for one of the eight rivals. Unknown names get nothing -
 *  the caller falls back to the crest, which every name gets. */
export function portraitFor(slug: string, airlineName: string): PortraitDrawing | null {
  const person = PEOPLE[slug];
  if (!person) return null;

  const cx = BOX.cx + person.turn * 0.12;
  const cy = 30;
  const { w, jaw, h } = person.head;
  const chinY = cy + h * 0.56;
  const neckW = jaw * 0.62;
  const collarY = chinY + 3;
  const field = crestFor(airlineName).primary;

  const base: PortraitDrawing['base'] = [];
  const lines: PortraitDrawing['lines'] = [];
  const dots: PortraitDrawing['dots'] = [];

  // Garment, drawn first so the neck and head sit in front of it.
  base.push({ d: garmentPath(BOX.cx, collarY, neckW, BOX.height), fill: person.garmentShade });
  if (person.garment === 'suit' || person.garment === 'blazer') {
    // A lapel: two triangles meeting at a point below the collar - reads as
    // tailoring without drawing buttons or fabric folds.
    base.push({
      d: `M${n(BOX.cx - neckW / 2)} ${n(collarY)} L${n(BOX.cx - 7)} ${n(BOX.height - 4)} L${n(BOX.cx - 1)} ${n(collarY + 6)} Z`,
      fill: person.skinShade,
    });
    base.push({
      d: `M${n(BOX.cx + neckW / 2)} ${n(collarY)} L${n(BOX.cx + 7)} ${n(BOX.height - 4)} L${n(BOX.cx + 1)} ${n(collarY + 6)} Z`,
      fill: person.skinShade,
    });
  }
  if (person.garment === 'shirt' && person.accessories.includes('badge')) {
    // Nordwind's loosened tie: two flat triangles, off-centre and skewed.
    base.push({
      d: `M${n(BOX.cx - 1)} ${n(collarY + 1)} L${n(BOX.cx + 2.5)} ${n(collarY + 10)} L${n(BOX.cx - 0.5)} ${n(collarY + 12)} L${n(BOX.cx - 3)} ${n(collarY + 2)} Z`,
      fill: '#6b2f2f',
    });
  }

  // Neck.
  base.push({
    d: `M${n(BOX.cx - neckW / 2)} ${n(chinY - 2)} L${n(BOX.cx - neckW / 2)} ${n(collarY + 1)} L${n(BOX.cx + neckW / 2)} ${n(collarY + 1)} L${n(BOX.cx + neckW / 2)} ${n(chinY - 2)} Z`,
    fill: person.skinShade,
  });

  // Head, with a crescent of shadow along the far cheek - the "one darker
  // shade per surface" rule, drawn as its own thin shape rather than by
  // clipping the skull in half.
  const skull = headPath(cx, cy, w, h, jaw);
  base.push({ d: skull, fill: person.skin });
  base.push({
    d: [
      `M${n(cx + w * 0.1)} ${n(cy - h * 0.48)}`,
      `Q${n(cx + w * 0.5)} ${n(cy - h * 0.28)} ${n(cx + w * 0.46)} ${n(cy + h * 0.08)}`,
      `Q${n(cx + jaw * 0.34)} ${n(cy + h * 0.46)} ${n(cx + w * 0.02)} ${n(cy + h * 0.5)}`,
      `Q${n(cx + w * 0.2)} ${n(cy + h * 0.1)} ${n(cx + w * 0.1)} ${n(cy - h * 0.48)}`,
      'Z',
    ].join(' '),
    fill: person.skinShade,
  });
  lines.push({ d: skull, width: 1.4 });

  // Brow and eyes, set by `turn`: both sit further from the leading edge, the
  // way a three-quarter view compresses the far side of a face.
  const eyeY = cy - h * 0.08;
  const eyeDx = w * 0.24;
  const browTilt = person.browAngle * 0.12;
  for (const side of [-1, 1] as const) {
    const ex = cx + side * eyeDx;
    dots.push({ cx: n(ex), cy: n(eyeY), r: 1.15, fill: '#22222a' });
    lines.push({
      d: `M${n(ex - 2.4)} ${n(eyeY - 3.2 - side * browTilt)} L${n(ex + 2.4)} ${n(eyeY - 2.6 + side * browTilt)}`,
      width: 1.3,
    });
  }
  // Nose: one short stroke, not a filled shape - a filled nose reads as a
  // blemish at this size.
  lines.push({ d: `M${n(cx + person.turn * 0.05)} ${n(eyeY + 1)} L${n(cx + 0.6)} ${n(eyeY + 5.6)}`, width: 1.1 });
  lines.push({ d: MOUTHS[person.mouth](cx, cy + h * 0.3), width: 1.4 });

  // Hair, on top of the skull.
  base.push(...hairShapes(person, cx, cy, w, h));

  // Accessories, on top of everything.
  for (const acc of person.accessories) {
    const shapes = accessoryShapes(acc, cx, cy, eyeY, w, h, person, BOX.cx, collarY);
    base.push(...shapes.base);
    lines.push(...shapes.lines);
    if (shapes.dots) dots.push(...shapes.dots);
  }

  return { base, lines, dots, field };
}

function hairShapes(p: Person, cx: number, cy: number, w: number, h: number): { d: string; fill: string }[] {
  const top = cy - h * 0.56;
  const c = p.hairColor;
  switch (p.hair) {
    case 'thinning':
      // A thin band, receded well back from the hairline - the comb-over of
      // someone who has stopped pretending otherwise.
      return [
        {
          d: `M${n(cx - w * 0.46)} ${n(top + h * 0.16)} Q${n(cx)} ${n(top - h * 0.02)} ${n(cx + w * 0.46)} ${n(top + h * 0.16)} L${n(cx + w * 0.42)} ${n(top + h * 0.24)} Q${n(cx)} ${n(top + h * 0.1)} ${n(cx - w * 0.42)} ${n(top + h * 0.24)} Z`,
          fill: c,
        },
      ];
    case 'tiedBack':
      return [
        {
          d: `M${n(cx - w * 0.52)} ${n(top + h * 0.3)} Q${n(cx)} ${n(top - h * 0.08)} ${n(cx + w * 0.52)} ${n(top + h * 0.3)} Q${n(cx + w * 0.5)} ${n(top + h * 0.02)} ${n(cx)} ${n(top - h * 0.04)} Q${n(cx - w * 0.5)} ${n(top + h * 0.02)} ${n(cx - w * 0.52)} ${n(top + h * 0.3)} Z`,
          fill: c,
        },
        // The tie itself, behind the head.
        { d: `M${n(cx + w * 0.46)} ${n(cy - h * 0.1)} q6 8 -1 16 q5 -6 1 -16 Z`, fill: c },
      ];
    case 'silverSidePart':
      return [
        {
          d: `M${n(cx - w * 0.5)} ${n(top + h * 0.26)} Q${n(cx - w * 0.1)} ${n(top - h * 0.06)} ${n(cx + w * 0.14)} ${n(top - h * 0.02)} Q${n(cx + w * 0.5)} ${n(top + h * 0.04)} ${n(cx + w * 0.52)} ${n(top + h * 0.3)} Q${n(cx + w * 0.1)} ${n(top + h * 0.08)} ${n(cx - w * 0.46)} ${n(top + h * 0.34)} Z`,
          fill: c,
        },
      ];
    case 'chignon':
      return [
        {
          d: `M${n(cx - w * 0.5)} ${n(top + h * 0.24)} Q${n(cx)} ${n(top - h * 0.1)} ${n(cx + w * 0.5)} ${n(top + h * 0.24)} L${n(cx + w * 0.46)} ${n(top + h * 0.3)} Q${n(cx)} ${n(top + h * 0.02)} ${n(cx - w * 0.46)} ${n(top + h * 0.3)} Z`,
          fill: c,
        },
        // The bun itself, at the back of the head - well outside the face
        // contour, or it reads as a growth on the cheek rather than hair.
        { d: `M${n(cx + w * 0.58)} ${n(cy - h * 0.28)} a3.4 3.4 0 1 0 0.01 0 z`, fill: c },
      ];
    case 'beard':
      return [
        {
          d: `M${n(cx - w * 0.44)} ${n(top + h * 0.1)} Q${n(cx)} ${n(top - h * 0.06)} ${n(cx + w * 0.44)} ${n(top + h * 0.1)} L${n(cx + w * 0.4)} ${n(top + h * 0.2)} Q${n(cx)} ${n(top + h * 0.04)} ${n(cx - w * 0.4)} ${n(top + h * 0.2)} Z`,
          fill: c,
        },
        // The beard covers the lower face - drawn over the jaw, in the same
        // colour, so the jawline it hides is not left showing through.
        {
          d: `M${n(cx - w * 0.4)} ${n(cy + h * 0.06)} Q${n(cx - w * 0.2)} ${n(cy + h * 0.62)} ${n(cx)} ${n(cy + h * 0.6)} Q${n(cx + w * 0.2)} ${n(cy + h * 0.62)} ${n(cx + w * 0.4)} ${n(cy + h * 0.06)} Q${n(cx + w * 0.22)} ${n(cy + h * 0.22)} ${n(cx)} ${n(cy + h * 0.24)} Q${n(cx - w * 0.22)} ${n(cy + h * 0.22)} ${n(cx - w * 0.4)} ${n(cy + h * 0.06)} Z`,
          fill: c,
        },
      ];
    case 'updo':
      return [
        {
          d: `M${n(cx - w * 0.48)} ${n(top + h * 0.22)} Q${n(cx)} ${n(top - h * 0.16)} ${n(cx + w * 0.48)} ${n(top + h * 0.22)} Q${n(cx + w * 0.3)} ${n(top - h * 0.06)} ${n(cx)} ${n(top - h * 0.1)} Q${n(cx - w * 0.3)} ${n(top - h * 0.06)} ${n(cx - w * 0.48)} ${n(top + h * 0.22)} Z`,
          fill: c,
        },
      ];
    case 'tousled':
      return [
        {
          d: `M${n(cx - w * 0.5)} ${n(top + h * 0.2)} Q${n(cx - w * 0.3)} ${n(top - h * 0.22)} ${n(cx - w * 0.06)} ${n(top - h * 0.02)} Q${n(cx + w * 0.1)} ${n(top - h * 0.22)} ${n(cx + w * 0.3)} ${n(top - h * 0.02)} Q${n(cx + w * 0.5)} ${n(top - h * 0.1)} ${n(cx + w * 0.5)} ${n(top + h * 0.22)} L${n(cx + w * 0.44)} ${n(top + h * 0.28)} Q${n(cx)} ${n(top + h * 0.04)} ${n(cx - w * 0.44)} ${n(top + h * 0.28)} Z`,
          fill: c,
        },
      ];
    case 'bob':
      return [
        {
          d: `M${n(cx - w * 0.54)} ${n(cy + h * 0.1)} Q${n(cx - w * 0.56)} ${n(top - h * 0.1)} ${n(cx)} ${n(top - h * 0.12)} Q${n(cx + w * 0.56)} ${n(top - h * 0.1)} ${n(cx + w * 0.54)} ${n(cy + h * 0.1)} L${n(cx + w * 0.42)} ${n(cy + h * 0.06)} Q${n(cx + w * 0.44)} ${n(top + h * 0.02)} ${n(cx)} ${n(top - h * 0.02)} Q${n(cx - w * 0.44)} ${n(top + h * 0.02)} ${n(cx - w * 0.42)} ${n(cy + h * 0.06)} Z`,
          fill: c,
        },
      ];
  }
}

function accessoryShapes(
  acc: Accessory,
  cx: number,
  cy: number,
  eyeY: number,
  w: number,
  h: number,
  p: Person,
  bcx: number,
  collarY: number,
): { base: { d: string; fill: string }[]; lines: { d: string; width: number }[]; dots?: { cx: number; cy: number; r: number; fill: string }[] } {
  switch (acc) {
    case 'badge':
      // A cheap plastic name badge, clipped to the pocket: a small pin, not a
      // hollow box - a drawn outline with nothing inside it reads as an empty
      // checkbox rather than a badge.
      return {
        base: [{ d: `M${n(bcx - 6.4)} ${n(collarY + 9)} h4 v5 h-4 z`, fill: '#d8d4c6' }],
        lines: [{ d: `M${n(bcx - 5.6)} ${n(collarY + 10.6)} h2.4`, width: 0.8 }],
      };
    case 'headset':
      // A small ear cup and a boom mic that stops at the corner of the mouth
      // - it must not cross the cheek like a duelling scar.
      return {
        base: [{ d: `M${n(cx + w * 0.47)} ${n(eyeY + 1)} a1.2 1.2 0 1 0 0.01 0 z`, fill: '#2b2b30' }],
        lines: [
          {
            d: `M${n(cx + w * 0.44)} ${n(eyeY)} Q${n(cx + w * 0.62)} ${n(eyeY - h * 0.3)} ${n(cx + w * 0.1)} ${n(cy - h * 0.56)}`,
            width: 1,
          },
          {
            d: `M${n(cx + w * 0.44)} ${n(eyeY + 1.6)} Q${n(cx + w * 0.5)} ${n(cy + h * 0.16)} ${n(cx + w * 0.16)} ${n(cy + h * 0.28)}`,
            width: 1,
          },
        ],
      };
    case 'glasses':
      return {
        base: [],
        lines: [
          { d: `M${n(cx - w * 0.36)} ${n(eyeY)} a3 3 0 1 0 0.01 0 z`, width: 1.3 },
          { d: `M${n(cx + w * 0.12)} ${n(eyeY)} a3 3 0 1 0 0.01 0 z`, width: 1.3 },
          { d: `M${n(cx - w * 0.06)} ${n(eyeY - 0.6)} h${n(w * 0.12)}`, width: 1.3 },
        ],
      };
    case 'readingGlasses':
      // Pushed up into the hair, not on the face - the prompt's detail.
      return {
        base: [],
        lines: [
          { d: `M${n(cx - w * 0.3)} ${n(cy - h * 0.5)} a2.4 2.4 0 1 0 0.01 0 z`, width: 1.1 },
          { d: `M${n(cx + w * 0.06)} ${n(cy - h * 0.5)} a2.4 2.4 0 1 0 0.01 0 z`, width: 1.1 },
          { d: `M${n(cx - w * 0.06)} ${n(cy - h * 0.5)} h${n(w * 0.12)}`, width: 1.1 },
        ],
      };
    case 'sunglasses':
      return {
        base: [
          {
            d: `M${n(cx - w * 0.42)} ${n(eyeY - 2.4)} h${n(w * 0.28)} v3.6 h-${n(w * 0.28)} Z`,
            fill: '#22222a',
          },
          {
            d: `M${n(cx + w * 0.14)} ${n(eyeY - 2.4)} h${n(w * 0.28)} v3.6 h-${n(w * 0.28)} Z`,
            fill: '#22222a',
          },
        ],
        lines: [{ d: `M${n(cx - w * 0.14)} ${n(eyeY - 0.8)} h${n(w * 0.28)}`, width: 1.2 }],
      };
    case 'pearlEarrings':
      return {
        base: [],
        lines: [],
        dots: [
          { cx: n(cx - w * 0.5), cy: n(cy + h * 0.14), r: 1.1, fill: '#efe9d8' },
          { cx: n(cx + w * 0.5), cy: n(cy + h * 0.14), r: 1.1, fill: '#efe9d8' },
        ],
      };
    case 'pipe':
      // Held at the corner of the mouth: a short stem meeting the bowl, not a
      // block floating beside the jaw.
      return {
        base: [
          {
            d: `M${n(cx + w * 0.18)} ${n(cy + h * 0.3)} L${n(cx + w * 0.44)} ${n(cy + h * 0.44)} L${n(cx + w * 0.42)} ${n(cy + h * 0.62)} L${n(cx + w * 0.34)} ${n(cy + h * 0.62)} L${n(cx + w * 0.3)} ${n(cy + h * 0.46)} Z`,
            fill: '#5a3a24',
          },
        ],
        lines: [
          {
            d: `M${n(cx + w * 0.18)} ${n(cy + h * 0.3)} L${n(cx + w * 0.44)} ${n(cy + h * 0.44)}`,
            width: 1,
          },
        ],
      };
    case 'pointingHand':
      // A pointing arm reaching in from the frame edge - the "off-frame"
      // energy without drawing a second full figure.
      return {
        base: [
          {
            d: `M60 52 L${n(cx + w * 0.7)} ${n(cy + h * 0.64)} L${n(cx + w * 0.62)} ${n(cy + h * 0.86)} L60 60 Z`,
            fill: p.skin,
          },
        ],
        lines: [],
      };
  }
}

/** The slugs this module draws explicitly, for the completeness test. */
export const DRAWN_PORTRAITS = Object.keys(PEOPLE);
