/*
 * Geometry checks for the projection.
 *
 *   node --test --experimental-strip-types app/src/lib/map/map.test.ts
 *
 * `distanceKm` and `destination` exist for the range ring in the aircraft
 * market, and both are the sort of thing that is easy to get subtly wrong and
 * impossible to notice by looking: a range boundary that is five per cent off
 * still looks like a plausible curve.
 */

import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

import { distanceKm, destination, greatCirclePoint, bearing } from './projection.ts';

const here = dirname(fileURLToPath(import.meta.url));
const airports: { code: string; lat: number; lon: number }[] = JSON.parse(
  readFileSync(join(here, '..', '..', '..', '..', 'content', 'airports.json'), 'utf8'),
);

const at = (code: string) => {
  const airport = airports.find((a) => a.code === code);
  assert.ok(airport, `${code} missing from the catalogue`);
  return airport;
};

test('distances match the known ones', () => {
  // Published great-circle distances, to within a percent - the model is a
  // sphere, so exactness is not on offer and is not needed.
  const cases: [string, string, number][] = [
    ['EDDF', 'EDDH', 412],
    ['EDDF', 'EGLL', 655],
    ['EDDF', 'KJFK', 6200],
    ['EDDF', 'RJTT', 9360],
  ];
  for (const [from, to, expected] of cases) {
    const actual = distanceKm(at(from), at(to));
    assert.ok(
      Math.abs(actual - expected) / expected < 0.02,
      `${from}-${to}: ${actual.toFixed(0)} km, expected about ${expected}`,
    );
  }
});

test('a distance is the same in both directions, and zero to itself', () => {
  assert.equal(distanceKm(at('EDDF'), at('EDDF')), 0);
  assert.ok(
    Math.abs(distanceKm(at('EDDF'), at('OMDB')) - distanceKm(at('OMDB'), at('EDDF'))) < 1e-6,
  );
});

/* The range boundary is built entirely out of `destination`. If it is off,
 * every ring in the market is off by the same amount and looks fine. */
test('flying a distance on a bearing lands that distance away', () => {
  const base = at('EDDF');
  for (const km of [500, 2400, 5600, 12000]) {
    for (let heading = 0; heading < 360; heading += 30) {
      const point = destination(base, heading, km);
      const back = distanceKm(base, point);
      assert.ok(
        Math.abs(back - km) < 0.5,
        `${km} km on ${heading}° came out as ${back.toFixed(1)} km`,
      );
      assert.ok(point.lon >= -180 && point.lon <= 180, `longitude ${point.lon} off the map`);
      assert.ok(point.lat >= -90 && point.lat <= 90, `latitude ${point.lat} off the globe`);
    }
  }
});

test('the bearing flown is the bearing asked for', () => {
  const base = at('EDDF');
  for (const heading of [0, 45, 90, 179, 270, 359]) {
    const point = destination(base, heading, 900);
    const measured = (bearing(base, point) + 360) % 360;
    assert.ok(
      Math.abs(measured - heading) < 0.5,
      `asked ${heading}°, flew ${measured.toFixed(1)}°`,
    );
  }
});

/* Why the range ring has a pole case at all: from Frankfurt, four of the five
 * aircraft in the catalogue reach the north pole, so a closed loop is the
 * exception rather than the rule. */
test('the pole is inside the range of most of the catalogue', () => {
  const base = at('EDDF');
  const toPole = distanceKm(base, { lat: 90, lon: base.lon });
  assert.ok(Math.abs(toPole - 4443) < 40, `pole is ${toPole.toFixed(0)} km away`);
  for (const range of [5600, 6500, 12000, 14500]) {
    assert.ok(range > toPole, `${range} km should contain the pole`);
  }
  assert.ok(2400 < toPole, 'the regional jet should not contain the pole');
});

test('a great circle starts and ends where it should', () => {
  const from = at('EDDF');
  const to = at('KJFK');
  const start = greatCirclePoint(from, to, 0);
  const end = greatCirclePoint(from, to, 1);
  assert.ok(distanceKm(start, from) < 1);
  assert.ok(distanceKm(end, to) < 1);
  // The midpoint is halfway along the route, not halfway between the numbers.
  const mid = greatCirclePoint(from, to, 0.5);
  const whole = distanceKm(from, to);
  assert.ok(Math.abs(distanceKm(from, mid) - whole / 2) < 1);
});
