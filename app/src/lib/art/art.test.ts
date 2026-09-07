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

const here = dirname(fileURLToPath(import.meta.url));
const contentDir = join(here, '..', '..', '..', '..', 'content');
const competitors: { name: string }[] = JSON.parse(
  readFileSync(join(contentDir, 'competitors.json'), 'utf8'),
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
  // The five screens the shell can show. Kept here rather than imported from
  // App.svelte, which the Node runner cannot load.
  for (const name of ['hub', 'network', 'fleet', 'market', 'finance'] as const) {
    assert.ok(name in icons, `no icon for ${name}`);
  }
});
