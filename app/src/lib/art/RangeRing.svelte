<script lang="ts">
  /*
   * How far this aircraft gets from home.
   *
   * The aircraft market is a table of numbers, and "6500 km range" answers a
   * question nobody asks. The one the player is actually holding is "where can
   * I fly it?", so this draws the answer: the range boundary around the home
   * base, with every airport in the catalogue marked reachable or not.
   *
   * The boundary is sampled on the sphere and then projected. On a Mercator
   * map the set of points a fixed distance away is not a circle - it stretches
   * hard toward the pole - and drawing an ellipse instead would be a confident
   * lie at exactly the range where the decision is close.
   *
   * Runway length is part of reachability, not a footnote: an airport inside
   * the range that cannot take the aircraft is not a destination.
   */
  import land from '../map/land.json';
  import {
    destination,
    distanceKm,
    projectX,
    projectY,
    type Camera,
    type LatLon,
  } from '../map/projection';

  interface Props {
    /** Home base coordinates. */
    base: LatLon;
    baseCode: string;
    rangeKm: number;
    /** Runway the aircraft needs, in metres. */
    minRunwayM: number;
    airports: { code: string; lat: number; lon: number; runwayM: number }[];
    width?: number;
    height?: number;
  }

  let { base, baseCode, rangeKm, minRunwayM, airports, width = 320, height = 190 }: Props = $props();

  const BOUNDARY_STEPS = 144;

  /* Whether the reachable area swallows a pole.
   *
   * This is the normal case, not an edge case: Frankfurt is 4443 km from the
   * north pole, so four of the five aircraft in the catalogue reach it. Once
   * the pole is inside, the set of reachable points is no longer a loop on a
   * Mercator map - it is everything above a curve - and drawing the
   * bearing-ordered samples as a closed path produces a streak that looks
   * like a bug and reads like a lie.
   *
   * When a pole is inside, the boundary is single-valued in longitude: from
   * the pole, every meridian crosses it exactly once. So the same samples,
   * sorted by longitude, are the curve; the region is closed off against the
   * map edge behind it. */
  const northPoleKm = $derived(distanceKm(base, { lat: 90, lon: base.lon }));
  const southPoleKm = $derived(distanceKm(base, { lat: -90, lon: base.lon }));
  const hasNorth = $derived(rangeKm >= northPoleKm);
  const hasSouth = $derived(rangeKm >= southPoleKm);
  const everywhere = $derived(hasNorth && hasSouth);

  /** Airports split by whether this aircraft can actually serve them. */
  const classified = $derived.by(() =>
    airports
      .filter((a) => a.code !== baseCode)
      .map((a) => {
        const km = distanceKm(base, a);
        return {
          ...a,
          km,
          inRange: km <= rangeKm,
          runwayOk: a.runwayM >= minRunwayM,
        };
      }),
  );

  const reachable = $derived(classified.filter((a) => a.inRange && a.runwayOk));
  const tooFar = $derived(classified.filter((a) => !a.inRange));
  const tooShort = $derived(classified.filter((a) => a.inRange && !a.runwayOk));

  /* The camera: fitted so the whole boundary is on screen, with the base
   * centred. A fixed world view would show a 2400 km ring as a dot. */
  const camera = $derived.by(() => {
    const unit: Camera = { scale: 1, x: 0, y: 0 };
    const points = boundaryPoints(rangeKm);
    let minX = projectX(base.lon, unit);
    let maxX = minX;
    let minY = projectY(base.lat, unit);
    let maxY = minY;
    for (const point of points) {
      minX = Math.min(minX, projectX(point.lon, unit));
      maxX = Math.max(maxX, projectX(point.lon, unit));
      minY = Math.min(minY, projectY(point.lat, unit));
      maxY = Math.max(maxY, projectY(point.lat, unit));
    }
    const spanX = Math.max(maxX - minX, 1e-6) * 1.16;
    const spanY = Math.max(maxY - minY, 1e-6) * 1.16;
    const scale = Math.min(width / spanX, height / spanY);
    const cx = projectX(base.lon, { scale, x: 0, y: 0 });
    const cy = projectY(base.lat, { scale, x: 0, y: 0 });
    return { scale, x: cx - width / 2, y: cy - height / 2 } satisfies Camera;
  });

  function boundaryPoints(km: number): LatLon[] {
    const points: LatLon[] = [];
    for (let i = 0; i <= BOUNDARY_STEPS; i++) {
      points.push(destination(base, (i / BOUNDARY_STEPS) * 360, km));
    }
    return points;
  }

  function toScreen(point: { lat: number; lon: number }) {
    return {
      x: projectX(point.lon, camera) - camera.x,
      y: projectY(point.lat, camera) - camera.y,
    };
  }

  /** The boundary as one or more strokes. */
  const boundary = $derived.by(() => {
    if (everywhere) return [];
    const points = boundaryPoints(rangeKm);

    if (hasNorth || hasSouth) {
      // Single-valued in longitude: sort, and let it run edge to edge.
      const sorted = [...points].sort((a, b) => a.lon - b.lon);
      const d = sorted
        .map((point, index) => {
          const { x, y } = toScreen(point);
          return `${index === 0 ? 'M' : 'L'}${x.toFixed(1)} ${y.toFixed(1)}`;
        })
        .join(' ');
      return [d];
    }

    const strokes: string[] = [];
    let current: string[] = [];
    let previousLon: number | null = null;
    for (const point of points) {
      if (previousLon !== null && Math.abs(point.lon - previousLon) > 180) {
        if (current.length > 1) strokes.push(current.join(' '));
        current = [];
      }
      const { x, y } = toScreen(point);
      current.push(`${current.length === 0 ? 'M' : 'L'}${x.toFixed(1)} ${y.toFixed(1)}`);
      previousLon = point.lon;
    }
    if (current.length > 1) strokes.push(current.join(' '));
    return strokes;
  });

  /** The reachable area, shaded. Closed against the top or bottom of the
   *  panel when a pole is inside, so it is obvious which side is reachable. */
  const region = $derived.by(() => {
    if (everywhere || boundary.length !== 1) return null;
    if (!hasNorth && !hasSouth) return `${boundary[0]} Z`;
    const edge = hasNorth ? -20 : height + 20;
    return `${boundary[0]} L${width + 20} ${edge} L${-20} ${edge} Z`;
  });

  const landPaths = $derived.by(() =>
    (land.rings as number[][]).flatMap((ring) => {
      const points: string[] = [];
      let minX = Infinity;
      let maxX = -Infinity;
      let minY = Infinity;
      let maxY = -Infinity;
      for (let i = 0; i < ring.length; i += 2) {
        const x = projectX(ring[i], camera) - camera.x;
        const y = projectY(ring[i + 1], camera) - camera.y;
        points.push(`${points.length === 0 ? 'M' : 'L'}${x.toFixed(1)} ${y.toFixed(1)}`);
        minX = Math.min(minX, x);
        maxX = Math.max(maxX, x);
        minY = Math.min(minY, y);
        maxY = Math.max(maxY, y);
      }
      // Rings entirely off-panel are the overwhelming majority at this zoom.
      if (maxX < -40 || minX > width + 40 || maxY < -40 || minY > height + 40) return [];
      return [`${points.join(' ')} Z`];
    }),
  );

  const homePoint = $derived(toScreen(base));
  const label = $derived(
    `Reichweite ab ${baseCode}: ${reachable.length} von ${classified.length} Flughäfen erreichbar`,
  );
</script>

<div class="ring" style:width={`${width}px`} style:height={`${height}px`}>
  <svg viewBox={`0 0 ${width} ${height}`} {width} {height} role="img" aria-label={label}>
    <rect x="0" y="0" {width} {height} fill="#0b1017" />
    <g fill="#1b2430" stroke="#2b3746" stroke-width="0.6">
      {#each landPaths as d}<path {d} />{/each}
    </g>

    <!-- Everything the aircraft cannot serve, then everything it can, so the
         reachable dots sit on top where they overlap. -->
    <g fill="#4a5560">
      {#each tooFar as airport}
        {@const p = toScreen(airport)}
        <circle cx={p.x} cy={p.y} r="1.6" />
      {/each}
    </g>
    <g fill="none" stroke="#b3261e" stroke-width="1.2">
      {#each tooShort as airport}
        {@const p = toScreen(airport)}
        <circle cx={p.x} cy={p.y} r="2.4" />
      {/each}
    </g>

    {#if region}
      <path d={region} fill="rgba(242, 183, 5, 0.10)" />
    {/if}
    {#each boundary as d}
      <path {d} fill="none" stroke="#f2b705" stroke-width="1.4" stroke-dasharray="5 4" />
    {/each}

    <g fill="#cfd8e3">
      {#each reachable as airport}
        {@const p = toScreen(airport)}
        <circle cx={p.x} cy={p.y} r="2.4" />
      {/each}
    </g>

    <circle cx={homePoint.x} cy={homePoint.y} r="3.4" fill="#f2b705" />
    <circle
      cx={homePoint.x}
      cy={homePoint.y}
      r="6.4"
      fill="none"
      stroke="#f2b705"
      stroke-width="1.2"
    />
    <text x={homePoint.x + 9} y={homePoint.y + 3.5} fill="rgba(214,222,232,0.85)" font-size="9"
      font-family="ui-monospace, monospace">{baseCode}</text>
  </svg>
</div>

<p class="legend">
  <b>{reachable.length}</b> von {classified.length} Flughäfen erreichbar
  {#if everywhere}
    <span>· Reichweite deckt die ganze Welt ab</span>
  {/if}
  {#if tooShort.length > 0}
    <span class="short">· {tooShort.length} in Reichweite, aber Piste zu kurz</span>
  {/if}
</p>

<style>
  .ring {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    overflow: hidden;
    background: #0b1017;
  }

  .legend {
    margin: var(--space-2) 0 0;
    font-size: var(--text-xs);
    color: var(--fg-muted);
  }

  .legend b {
    color: var(--fg);
  }

  .short {
    color: var(--value-bad);
  }
</style>
