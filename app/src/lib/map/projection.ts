/*
 * Map projection and great-circle geometry.
 *
 * Web Mercator, the projection every flight map uses. It distorts area badly
 * toward the poles but preserves local shape, so countries look like
 * themselves and a route drawn across it reads the way people expect. The
 * poles themselves run to infinity, so latitude is clamped to the usual
 * ±85.05° — no airport is anywhere near that.
 *
 * Routes are drawn as great circles because that is what aircraft actually
 * fly. On Mercator they come out as curves bending toward the nearer pole,
 * which is the single detail that makes a world map read as a world and not a
 * diagram.
 */

export const MAX_LATITUDE = 85.05112878;

export interface Camera {
  /** World pixels across the full 360° of longitude at scale 1. */
  scale: number;
  /** Top-left corner of the viewport, in world pixels. */
  x: number;
  y: number;
}

/** Size of the whole world in pixels at a given scale. */
export function worldSize(camera: Camera): number {
  return camera.scale;
}

/** Longitude to world x, in 0..scale. */
export function projectX(lon: number, camera: Camera): number {
  return ((lon + 180) / 360) * camera.scale;
}

/** Latitude to world y, in 0..scale/2-ish (Mercator is taller than wide only
 *  past the clamp). */
export function projectY(lat: number, camera: Camera): number {
  const clamped = Math.max(-MAX_LATITUDE, Math.min(MAX_LATITUDE, lat));
  const radians = (clamped * Math.PI) / 180;
  const mercator = Math.log(Math.tan(Math.PI / 4 + radians / 2));
  return (camera.scale / 2) * (1 - mercator / Math.PI);
}

/** Inverse of `projectX`, for turning a click back into a place. */
export function unprojectX(x: number, camera: Camera): number {
  return (x / camera.scale) * 360 - 180;
}

export function unprojectY(y: number, camera: Camera): number {
  const mercator = (1 - (2 * y) / camera.scale) * Math.PI;
  return ((2 * Math.atan(Math.exp(mercator)) - Math.PI / 2) * 180) / Math.PI;
}

export interface LatLon {
  lat: number;
  lon: number;
}

/**
 * A point `t` of the way along the great circle from `a` to `b`.
 *
 * Spherical linear interpolation: the two points become unit vectors, the
 * result is the rotation between them sampled at `t`. Interpolating latitude
 * and longitude directly instead would put an aircraft hundreds of kilometres
 * off its actual track on any long leg.
 */
export function greatCirclePoint(a: LatLon, b: LatLon, t: number): LatLon {
  const toRad = Math.PI / 180;
  const lat1 = a.lat * toRad;
  const lon1 = a.lon * toRad;
  const lat2 = b.lat * toRad;
  const lon2 = b.lon * toRad;

  const cosLat1 = Math.cos(lat1);
  const cosLat2 = Math.cos(lat2);
  const delta =
    2 *
    Math.asin(
      Math.min(
        1,
        Math.sqrt(
          Math.sin((lat2 - lat1) / 2) ** 2 +
            cosLat1 * cosLat2 * Math.sin((lon2 - lon1) / 2) ** 2,
        ),
      ),
    );

  // Coincident endpoints: the rotation is undefined, and any point will do.
  if (delta < 1e-9) return { lat: a.lat, lon: a.lon };

  const sinDelta = Math.sin(delta);
  const wa = Math.sin((1 - t) * delta) / sinDelta;
  const wb = Math.sin(t * delta) / sinDelta;

  const x = wa * cosLat1 * Math.cos(lon1) + wb * cosLat2 * Math.cos(lon2);
  const y = wa * cosLat1 * Math.sin(lon1) + wb * cosLat2 * Math.sin(lon2);
  const z = wa * Math.sin(lat1) + wb * Math.sin(lat2);

  return {
    lat: Math.atan2(z, Math.hypot(x, y)) / toRad,
    lon: Math.atan2(y, x) / toRad,
  };
}

/** Mean Earth radius. The simulation measures distances the same way. */
export const EARTH_RADIUS_KM = 6371;

/** Great-circle distance in kilometres. */
export function distanceKm(a: LatLon, b: LatLon): number {
  const toRad = Math.PI / 180;
  const lat1 = a.lat * toRad;
  const lat2 = b.lat * toRad;
  const h =
    Math.sin((lat2 - lat1) / 2) ** 2 +
    Math.cos(lat1) * Math.cos(lat2) * Math.sin(((b.lon - a.lon) * toRad) / 2) ** 2;
  return 2 * EARTH_RADIUS_KM * Math.asin(Math.min(1, Math.sqrt(h)));
}

/**
 * The point reached by flying `distance` km from `from` on a compass bearing.
 *
 * Needed to draw a range boundary. On a Mercator map the set of points a given
 * distance away is emphatically not a circle - it stretches toward the pole -
 * so the boundary has to be sampled on the sphere and then projected, not
 * drawn as an ellipse and hoped for.
 */
export function destination(from: LatLon, bearingDeg: number, distance: number): LatLon {
  const toRad = Math.PI / 180;
  const lat1 = from.lat * toRad;
  const lon1 = from.lon * toRad;
  const theta = bearingDeg * toRad;
  const delta = distance / EARTH_RADIUS_KM;

  const sinLat = Math.sin(lat1) * Math.cos(delta) + Math.cos(lat1) * Math.sin(delta) * Math.cos(theta);
  const lat2 = Math.asin(Math.min(1, Math.max(-1, sinLat)));
  const lon2 =
    lon1 +
    Math.atan2(
      Math.sin(theta) * Math.sin(delta) * Math.cos(lat1),
      Math.cos(delta) - Math.sin(lat1) * sinLat,
    );

  return {
    lat: lat2 / toRad,
    // Back into -180..180, or the projection puts it off the map.
    lon: (((lon2 / toRad + 540) % 360) - 180),
  };
}

/** Compass bearing from `a` to `b`, in degrees. Points the aircraft icon. */
export function bearing(a: LatLon, b: LatLon): number {
  const toRad = Math.PI / 180;
  const lat1 = a.lat * toRad;
  const lat2 = b.lat * toRad;
  const dLon = (b.lon - a.lon) * toRad;
  const y = Math.sin(dLon) * Math.cos(lat2);
  const x = Math.cos(lat1) * Math.sin(lat2) - Math.sin(lat1) * Math.cos(lat2) * Math.cos(dLon);
  return (Math.atan2(y, x) * 180) / Math.PI;
}

/**
 * Samples a great circle into screen points, splitting where it crosses the
 * antimeridian so the line does not streak back across the whole map.
 */
export function greatCircleSegments(
  a: LatLon,
  b: LatLon,
  camera: Camera,
  steps = 48,
): { x: number; y: number }[][] {
  const segments: { x: number; y: number }[][] = [];
  let current: { x: number; y: number }[] = [];
  let previousLon: number | null = null;

  for (let i = 0; i <= steps; i++) {
    const point = greatCirclePoint(a, b, i / steps);
    if (previousLon !== null && Math.abs(point.lon - previousLon) > 180) {
      // The path wrapped around the back of the globe; start a new stroke.
      if (current.length > 1) segments.push(current);
      current = [];
    }
    current.push({ x: projectX(point.lon, camera), y: projectY(point.lat, camera) });
    previousLon = point.lon;
  }
  if (current.length > 1) segments.push(current);
  return segments;
}
