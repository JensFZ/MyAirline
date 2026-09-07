/*
 * Turns the Natural Earth land polygons into the compact outline the live map
 * draws.
 *
 * The raw GeoJSON is 138 kB of prose-heavy JSON with 7 decimal places — about
 * a centimetre of precision, for a map where one pixel is tens of kilometres.
 * This strips it to flat coordinate arrays at 2 decimals, drops islands too
 * small to render, and simplifies the rest. The result ships in the bundle, so
 * every kilobyte is paid for on a phone's first load.
 *
 * Source: Natural Earth 110m land (public domain).
 * Usage: node tools/build-map.mjs <input.geojson> [output.json]
 */
import { readFileSync, writeFileSync } from 'node:fs';

const input = process.argv[2];
const output = process.argv[3] ?? 'app/src/lib/map/land.json';
if (!input) {
  console.error('usage: node tools/build-map.mjs <ne_110m_land.geojson> [output.json]');
  process.exit(1);
}

/**
 * Degrees of allowed deviation. The source is Natural Earth 110m, whose own
 * detail runs out around a quarter of a degree — simplifying harder than this
 * shows as visible facets when zoomed to a continent, and simplifying less
 * just stores points the data never really had.
 */
const SIMPLIFY_TOLERANCE = 0.25;
/** Rings whose bounding box is smaller than this in square degrees are dropped. */
const MIN_EXTENT = 1.5;
const PRECISION = 2;

/** Perpendicular distance from p to the line ab, in degrees. */
function pointLineDistance(p, a, b) {
  const dx = b[0] - a[0];
  const dy = b[1] - a[1];
  if (dx === 0 && dy === 0) return Math.hypot(p[0] - a[0], p[1] - a[1]);
  const t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy);
  const clamped = Math.max(0, Math.min(1, t));
  return Math.hypot(p[0] - (a[0] + clamped * dx), p[1] - (a[1] + clamped * dy));
}

/** Douglas–Peucker: keeps the points that carry the shape, drops the rest. */
function simplify(points, tolerance) {
  if (points.length < 3) return points;
  let maxDistance = 0;
  let index = 0;
  for (let i = 1; i < points.length - 1; i++) {
    const distance = pointLineDistance(points[i], points[0], points[points.length - 1]);
    if (distance > maxDistance) {
      maxDistance = distance;
      index = i;
    }
  }
  if (maxDistance <= tolerance) return [points[0], points[points.length - 1]];
  return [
    ...simplify(points.slice(0, index + 1), tolerance).slice(0, -1),
    ...simplify(points.slice(index), tolerance),
  ];
}

function extent(ring) {
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const [x, y] of ring) {
    if (x < minX) minX = x;
    if (y < minY) minY = y;
    if (x > maxX) maxX = x;
    if (y > maxY) maxY = y;
  }
  return (maxX - minX) * (maxY - minY);
}

const geo = JSON.parse(readFileSync(input, 'utf8'));
const rings = [];
let sourcePoints = 0;

for (const feature of geo.features) {
  const polygons =
    feature.geometry.type === 'Polygon'
      ? [feature.geometry.coordinates]
      : feature.geometry.coordinates;

  for (const polygon of polygons) {
    // Only the outer ring: holes (inland seas) are invisible at this scale.
    const outer = polygon[0];
    sourcePoints += outer.length;
    if (extent(outer) < MIN_EXTENT) continue;

    const simplified = simplify(outer, SIMPLIFY_TOLERANCE);
    if (simplified.length < 4) continue;

    const flat = [];
    for (const [lon, lat] of simplified) {
      flat.push(Number(lon.toFixed(PRECISION)), Number(lat.toFixed(PRECISION)));
    }
    rings.push(flat);
  }
}

rings.sort((a, b) => b.length - a.length);

const payload = {
  attribution: 'Natural Earth (public domain), 110m land, simplified',
  rings,
};
writeFileSync(output, JSON.stringify(payload));

const keptPoints = rings.reduce((sum, ring) => sum + ring.length / 2, 0);
const bytes = readFileSync(output).length;
console.log(
  `${rings.length} rings, ${keptPoints} points (from ${sourcePoints}) -> ${(bytes / 1024).toFixed(1)} kB at ${output}`,
);
