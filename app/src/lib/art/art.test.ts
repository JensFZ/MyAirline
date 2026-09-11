/*
 * Checks on the art layer, run with the Node test runner and its native
 * TypeScript stripping - no test framework, in keeping with the rule that the
 * graphics work adds no dependencies.
 *
 *   node --test --experimental-strip-types app/src/lib/art/art.test.ts
 *
 * Two things are worth asserting. First, that a crest is genuinely a function
 * of the name: the whole design rests on it, because nothing about a crest is
 * ever stored. Second, that the registries stay complete as content grows -
 * adding an aircraft type or a rival should turn this red rather than quietly
 * render a gap.
 */

import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

import { crestFor, SHAPE_PATH, DIVISION_PATH, CHARGE_ART } from './crest.ts';
import { icons, iconNames } from './icons.ts';
import { drawingFor, lengthOf, cabinLayout, DRAWN_TYPES, BOX } from './aircraft-art.ts';
import {
  wordmark,
  MARK_PLATE,
  MARK_WEDGE,
  MARK_CRAFT,
  MARK_CRAFT_TRANSFORM,
  MARK_COLORS,
} from './logo.ts';
import { slug, portraitPath, profileFor, DESCRIBED_PERSONALITIES } from './portraits.ts';
import { portraitFor, DRAWN_PORTRAITS } from './portrait-art.ts';

const here = dirname(fileURLToPath(import.meta.url));
const contentDir = join(here, '..', '..', '..', '..', 'content');
const competitors: { name: string }[] = JSON.parse(
  readFileSync(join(contentDir, 'competitors.json'), 'utf8'),
);
const aircraftTypes: { id: string; seats: number }[] = JSON.parse(
  readFileSync(join(contentDir, 'aircraft_types.json'), 'utf8'),
);

test('a crest is a pure function of the name', () => {
  for (const { name } of competitors) {
    assert.deepEqual(crestFor(name), crestFor(name));
  }
});

test('the crest ignores surrounding whitespace and case', () => {
  assert.deepEqual(crestFor('Nordwind Express'), crestFor('  nordwind express  '));
});

/* The frozen output. If a change to the hash, the palette or the shape list
 * moves these, every rival in every save silently changes its identity - so
 * that has to be a deliberate edit to this table, not a side effect. */
test('the crests of the eight rivals are frozen', () => {
  const expected: Record<string, string> = {
    'Nordwind Express': 'round|plain|anchor',
    Lufttransal: 'round|plain|mountain',
    'Hanseatic Air': 'pointed|chevron|wing',
    'Vuelo Sur': 'lozenge|chevron|monogram',
    Alpina: 'lozenge|chevron|crane',
    'Baltic Wings': 'banner|annulet|monogram',
    'Danube Air': 'circle|fess|star',
    Iberflight: 'hexagon|chevron|star',
  };
  for (const { name } of competitors) {
    const c = crestFor(name);
    assert.equal(`${c.shape}|${c.division}|${c.charge}`, expected[name], name);
  }
});

test('every rival gets a distinguishable crest', () => {
  const seen = new Set(
    competitors.map((c) => {
      const crest = crestFor(c.name);
      return `${crest.shape}|${crest.division}|${crest.charge}|${crest.primary}`;
    }),
  );
  assert.equal(seen.size, competitors.length, 'two rivals share a mark');
});

test('every crest part the generator can pick is actually drawn', () => {
  for (const shape of Object.keys(SHAPE_PATH)) {
    assert.ok(SHAPE_PATH[shape as keyof typeof SHAPE_PATH].length > 0, shape);
  }
  // `annulet` is drawn as a stroked circle rather than a path, so a null entry
  // is correct for it - and for `plain`, which is a bare field.
  for (const [division, path] of Object.entries(DIVISION_PATH)) {
    if (division !== 'plain' && division !== 'annulet') {
      assert.ok(path && path.length > 0, division);
    }
  }
  for (const [charge, art] of Object.entries(CHARGE_ART)) {
    const strokes = (art.f?.length ?? 0) + (art.s?.length ?? 0) + (art.c?.length ?? 0);
    assert.ok(strokes > 0, `charge ${charge} draws nothing`);
  }
});

test('every icon draws something', () => {
  assert.ok(iconNames.length > 0);
  for (const name of iconNames) {
    const def = icons[name] as Record<string, unknown[]>;
    const parts = ['s', 'f', 'c', 'fc', 'r', 'fr'].reduce(
      (sum, key) => sum + (def[key]?.length ?? 0),
      0,
    );
    assert.ok(parts > 0, `icon ${name} draws nothing`);
  }
});

test('every navigation target has an icon', () => {
  // The screens the shell can show. Kept here rather than imported from
  // App.svelte, which the Node runner cannot load - so it has to be updated by
  // hand when a screen is added, which is the point: a new nav entry without an
  // icon renders as a hole.
  for (const name of [
    'hub',
    'network',
    'fleet',
    'passengers',
    'airport',
    'market',
    'marketing',
    'suppliers',
    'charter',
    'credit',
    'finance',
  ] as const) {
    assert.ok(name in icons, `no icon for ${name}`);
  }
});

test('every aircraft type in the catalogue is drawn', () => {
  for (const type of aircraftTypes) {
    assert.ok(DRAWN_TYPES.includes(type.id), `no drawing for ${type.id}`);
  }
});

/* The point of the shared drawing box: the player should see the difference
 * between a 70-seat regional jet and a 380-seat widebody before reading the
 * price column. That only holds if length tracks capacity. */
test('the drawings scale with capacity', () => {
  const bySeats = [...aircraftTypes].sort((a, b) => a.seats - b.seats);
  for (let i = 1; i < bySeats.length; i++) {
    assert.ok(
      lengthOf(bySeats[i].id) > lengthOf(bySeats[i - 1].id),
      `${bySeats[i].id} (${bySeats[i].seats} seats) is not longer than ${bySeats[i - 1].id}`,
    );
  }
});

test('every drawing stays inside the shared box', () => {
  for (const type of aircraftTypes) {
    const [x, y, w, h] = drawingFor(type.id, type.seats).bounds.split(' ').map(Number);
    assert.ok(x >= -2, `${type.id} runs off the left of the box`);
    assert.ok(y >= -2, `${type.id} runs off the top of the box`);
    assert.ok(x + w <= BOX.width + 2, `${type.id} runs off the right of the box`);
    assert.ok(y + h <= BOX.height + 2, `${type.id} runs off the bottom of the box`);
  }
});

test('every drawing draws every part', () => {
  for (const type of aircraftTypes) {
    const d = drawingFor(type.id, type.seats);
    for (const part of ['fuselage', 'fin', 'stab', 'wing', 'cheatline', 'cockpit'] as const) {
      assert.ok(d[part].length > 0, `${type.id}: ${part} is empty`);
    }
    assert.ok(d.engines.length > 0, `${type.id}: no engines`);
    assert.ok(d.windows.length > 0, `${type.id}: no windows`);
    assert.ok(d.aspect > 0, `${type.id}: bad aspect`);
  }
});

test('an unknown type falls back on the nearest capacity', () => {
  // A type added to content before it has a drawing must render as something,
  // not as a hole in the table.
  const small = drawingFor('not-a-type', 60);
  const large = drawingFor('not-a-type', 400);
  assert.ok(small.fuselage.length > 0);
  assert.notEqual(small.fuselage, large.fuselage, 'the fallback ignores capacity');
});

test('the wordmark sets every letter of the name', () => {
  const set = wordmark('AIRLINE');
  // A I R L I N E: 2 + 1 + 3 + 1 + 1 + 1 + 2 stems.
  assert.equal(set.groups.length, 11);
  assert.ok(set.width > 0);
  // Left to right, and no glyph on top of the one before it.
  for (let i = 1; i < set.groups.length; i++) {
    assert.ok(set.groups[i].x >= set.groups[i - 1].x, 'glyphs run backwards');
  }
});

test('the wordmark skips letters it cannot draw rather than failing', () => {
  // A caller trying another word should get something on screen, not a crash
  // and not a blank.
  const set = wordmark('AIRLINEXYZ');
  assert.equal(set.groups.length, wordmark('AIRLINE').groups.length);
  assert.equal(wordmark('').groups.length, 0);
  assert.equal(wordmark('').width, 0);
});

test('the wordmark is case-insensitive', () => {
  assert.deepEqual(wordmark('airline'), wordmark('AIRLINE'));
});

/* The mark is drawn twice - as SVG in the app, and rasterised into the app
 * icon by tools/build_icon.py through tools/mark-paths.mjs. Both read these
 * exports, so what has to hold is that they exist and stay in the shape the
 * icon tool can parse. */
test('the mark exposes what the icon tool needs', () => {
  assert.ok(MARK_PLATE.startsWith('M'));
  assert.match(MARK_PLATE, /A\s*[\d.]+/, 'the plate has no corner radius to read');
  assert.ok(MARK_WEDGE.startsWith('M'));
  assert.ok(MARK_CRAFT.length >= 3, 'the aircraft lost its parts');
  assert.match(MARK_CRAFT_TRANSFORM, /^translate\(-?[\d.]+ -?[\d.]+\) scale\(-?[\d.]+\)$/);
  for (const key of ['plate', 'wedge', 'craft'] as const) {
    assert.match(MARK_COLORS[key], /^#[0-9a-f]{6}$/i, key);
  }
});

test('the mark uses the fleet geometry rather than its own aeroplane', () => {
  const drawing = drawingFor('nb-190');
  for (const part of [drawing.fuselage, drawing.fin, drawing.wing]) {
    assert.ok(MARK_CRAFT.includes(part), 'the mark has drifted from the aircraft module');
  }
});

test('the mark fits inside its plate', () => {
  const match = /^translate\((-?[\d.]+) (-?[\d.]+)\) scale\((-?[\d.]+)\)$/.exec(
    MARK_CRAFT_TRANSFORM,
  );
  assert.ok(match);
  const [, dx, dy, scale] = match.map(Number);
  const [bx, by, bw, bh] = drawingFor('nb-190').bounds.split(' ').map(Number);
  const left = bx * scale + dx;
  const top = by * scale + dy;
  assert.ok(left >= 0 && left < 8, `aircraft starts at ${left}`);
  assert.ok(left + bw * scale <= 32, 'aircraft runs off the plate');
  assert.ok(top >= 0 && top + bh * scale <= 32, 'aircraft runs off the plate vertically');
});

/* The portrait contract: a file dropped into app/public/art/portraits/ has to
 * be found without any code change, which only holds if the slug is stable and
 * matches what docs/art-prompts.md tells someone to name the file. */
test('every rival has a portrait path, and they are all distinct', () => {
  const paths = new Set<string>();
  for (const { name } of competitors) {
    const path = portraitPath(name);
    assert.match(path, /^\/art\/portraits\/[a-z0-9-]+\.webp$/, name);
    paths.add(path);
  }
  assert.equal(paths.size, competitors.length, 'two rivals share a portrait file');
});

test('the documented filenames are the ones the code asks for', () => {
  // These strings are also in docs/art-prompts.md. If the slug rule changes,
  // the eight files someone has already generated stop being found.
  assert.equal(slug('Nordwind Express'), 'nordwind-express');
  assert.equal(slug('Lufttransal'), 'lufttransal');
  assert.equal(slug('Hanseatic Air'), 'hanseatic-air');
  assert.equal(slug('Vuelo Sur'), 'vuelo-sur');
  assert.equal(slug('Alpina'), 'alpina');
  assert.equal(slug('Baltic Wings'), 'baltic-wings');
  assert.equal(slug('Danube Air'), 'danube-air');
  assert.equal(slug('Iberflight'), 'iberflight');
});

test('the slug survives what a player can type', () => {
  assert.equal(slug('  Condor   Air  '), 'condor-air');
  assert.equal(slug('Lufthansa Cityline GmbH & Co.'), 'lufthansa-cityline-gmbh-co');
  // Umlauts are transliterated, not dropped: `luftbrucke` would be a different
  // word, and a stripped accent silently changes the filename.
  assert.equal(slug('Luftbrücke'), 'luftbruecke');
  assert.equal(slug('Åsa Air'), 'asa-air');
  assert.equal(slug('Straße Air'), 'strasse-air');
});

/* The vector-portrait contract: every rival Portrait.svelte can fall back to
 * a painted file for must also draw as a stand-in when no file exists, since
 * this project has no image generator to produce the painted ones with. */
test('every rival has a vector portrait', () => {
  for (const { name } of competitors) {
    assert.ok(DRAWN_PORTRAITS.includes(slug(name)), `${name} has no vector portrait`);
    assert.ok(portraitFor(slug(name), name), `${name}'s vector portrait did not build`);
  }
});

test('a vector portrait is a pure function of the slug and the airline name', () => {
  for (const { name } of competitors) {
    assert.deepEqual(portraitFor(slug(name), name), portraitFor(slug(name), name));
  }
});

test('an unknown slug gets no vector portrait, so the crest fallback takes over', () => {
  assert.equal(portraitFor('some-new-rival', 'Some New Rival'), null);
});

test('every vector portrait picks up its airline crest colour', () => {
  for (const { name } of competitors) {
    const drawing = portraitFor(slug(name), name);
    assert.equal(drawing?.field, crestFor(name).primary);
  }
});

test('every personality the content uses is described', () => {
  const used = new Set(
    (
      JSON.parse(
        readFileSync(join(contentDir, 'competitors.json'), 'utf8'),
      ) as { personality: string }[]
    ).map((c) => c.personality),
  );
  for (const personality of used) {
    assert.ok(
      DESCRIBED_PERSONALITIES.includes(personality),
      `${personality} has no description on the competition screen`,
    );
  }
});

test('an unknown personality reads as unknown rather than throwing', () => {
  // A new variant in sim-ai should degrade, not break the screen.
  const profile = profileFor('SomethingNew');
  assert.ok(profile.label.length > 0);
  assert.ok(profile.summary.length > 0);
});

/* The cabin plan. The first version put both of a widebody's aisles in the
 * same place and drew one, which is exactly the sort of thing that looks
 * fine until someone counts. */
test('every cabin seats everybody', () => {
  for (const type of aircraftTypes) {
    const layout = cabinLayout(type.seats);
    assert.ok(
      layout.rows * layout.abreast >= type.seats,
      `${type.id}: ${layout.rows} rows of ${layout.abreast} cannot hold ${type.seats}`,
    );
    // And not a wasted row: the last one may be short, never empty.
    assert.ok((layout.rows - 1) * layout.abreast < type.seats, `${type.id}: an empty last row`);
  }
});

test('a widebody has two aisles and a narrow body one', () => {
  for (const type of aircraftTypes) {
    const layout = cabinLayout(type.seats);
    assert.equal(
      layout.aisles.length,
      layout.twinAisle ? 2 : 1,
      `${type.id} (${layout.abreast} abreast)`,
    );
    // Two aisles in the same place is one aisle.
    assert.equal(new Set(layout.aisles).size, layout.aisles.length, `${type.id}: aisles collide`);
    for (const aisle of layout.aisles) {
      assert.ok(aisle > 0 && aisle < layout.abreast, `${type.id}: aisle outside the row`);
    }
  }
});

test('cabins get wider with capacity, never narrower', () => {
  const bySeats = [...aircraftTypes].sort((a, b) => a.seats - b.seats);
  for (let i = 1; i < bySeats.length; i++) {
    assert.ok(
      cabinLayout(bySeats[i].seats).abreast >= cabinLayout(bySeats[i - 1].seats).abreast,
      `${bySeats[i].id} is narrower than a smaller aircraft`,
    );
  }
});

test('an absurd cabin still lays out', () => {
  for (const seats of [0, 1, 2, 999]) {
    const layout = cabinLayout(seats);
    assert.ok(layout.rows >= 1 && layout.abreast >= 1, `seats=${seats}`);
  }
});
