<script module lang="ts">
  export interface MapAircraft {
    id: string;
    registration: string;
    lat: number;
    lon: number;
    heading: number;
    /** 0..1 along the leg; drives the flown/remaining split of the track. */
    progress: number;
    origin: string;
    destination: string;
  }

  export interface MapRoute {
    id: string;
    from: { lat: number; lon: number };
    to: { lat: number; lon: number };
    /** 0..1, tints the route by how full its flights are. */
    load: number;
    active: boolean;
  }

  export interface MapAirport {
    code: string;
    lat: number;
    lon: number;
    /** Home base and served airports are drawn larger than the rest. */
    rank: 'base' | 'served' | 'other';
  }
</script>

<script lang="ts">
  /*
   * The live world map.
   *
   * Canvas2D rather than the PixiJS the plan named. The scene is a few hundred
   * static line segments plus one sprite per airborne aircraft — a scale where
   * WebGL buys nothing and a 400 kB dependency costs real first-load time on a
   * phone. Everything that touches the canvas lives in this file, so if the
   * fleet ever reaches the thousands, swapping the renderer is a local change.
   *
   * Positions come from the simulation (`legProgress`), never from a local
   * animation clock. The map is a view of the world, not a second one.
   */
  import land from './land.json';
  import { greatCircleSegments, projectX, projectY, type Camera } from './projection';

  interface Props {
    aircraft: MapAircraft[];
    routes: MapRoute[];
    airports: MapAirport[];
    selectedId?: string | null;
    onselect?: (id: string | null) => void;
  }

  let { aircraft, routes, airports, selectedId = null, onselect }: Props = $props();

  let canvas = $state<HTMLCanvasElement | null>(null);
  let width = $state(0);
  let height = $state(0);

  // Camera in world pixels. The initial scale is replaced on first layout with
  // one that fits the viewport.
  let camera = $state<Camera>({ scale: 1200, x: 0, y: 0 });
  let fitted = false;

  const COLORS = {
    ocean: '#0b1017',
    land: '#1b2430',
    landEdge: '#2b3746',
    graticule: 'rgba(120, 140, 165, 0.10)',
    routeIdle: 'rgba(150, 170, 195, 0.22)',
    routeFlown: '#f2b705',
    airport: '#7d8ea3',
    airportServed: '#cfd8e3',
    airportBase: '#f2b705',
    aircraft: '#ffffff',
    aircraftSelected: '#c1272d',
    label: 'rgba(214, 222, 232, 0.85)',
  };

  const rings = land.rings as number[][];

  /** Latitudes shown by default. Beyond this Mercator wastes most of the
   *  canvas on ice, and no airport in the world sits there. */
  const DEFAULT_BAND = 74;

  function fitToWorld() {
    if (width === 0 || height === 0) return;
    // A full Mercator world is exactly as tall as it is wide. The visible band
    // is a fraction of that, computed at scale 1 and then solved for the scale
    // that makes it fill the viewport.
    const unit: Camera = { scale: 1, x: 0, y: 0 };
    const bandHeight = projectY(-DEFAULT_BAND, unit) - projectY(DEFAULT_BAND, unit);
    const scale = Math.min(width, height / bandHeight);
    // camera.x/y are the world coordinates of the viewport's top-left corner,
    // so centring means putting the world's centre (scale/2) in the middle.
    camera = { scale, x: scale / 2 - width / 2, y: scale / 2 - height / 2 };
    fitted = true;
  }

  function toScreen(lat: number, lon: number) {
    return { x: projectX(lon, camera) - camera.x, y: projectY(lat, camera) - camera.y };
  }

  function draw() {
    const context = canvas?.getContext('2d');
    if (!context || width === 0 || height === 0) return;

    const dpr = window.devicePixelRatio || 1;
    if (canvas!.width !== width * dpr || canvas!.height !== height * dpr) {
      canvas!.width = width * dpr;
      canvas!.height = height * dpr;
    }
    context.setTransform(dpr, 0, 0, dpr, 0, 0);

    context.fillStyle = COLORS.ocean;
    context.fillRect(0, 0, width, height);

    drawGraticule(context);
    drawLand(context);
    drawRoutes(context);
    drawAirports(context);
    drawAircraft(context);
  }

  function drawGraticule(context: CanvasRenderingContext2D) {
    context.strokeStyle = COLORS.graticule;
    context.lineWidth = 1;
    context.beginPath();
    for (let lon = -180; lon <= 180; lon += 30) {
      const x = projectX(lon, camera) - camera.x;
      context.moveTo(x, 0);
      context.lineTo(x, height);
    }
    for (let lat = -60; lat <= 75; lat += 15) {
      const y = projectY(lat, camera) - camera.y;
      context.moveTo(0, y);
      context.lineTo(width, y);
    }
    context.stroke();
  }

  function drawLand(context: CanvasRenderingContext2D) {
    context.fillStyle = COLORS.land;
    context.strokeStyle = COLORS.landEdge;
    context.lineWidth = 1;
    for (const ring of rings) {
      context.beginPath();
      for (let i = 0; i < ring.length; i += 2) {
        const x = projectX(ring[i], camera) - camera.x;
        const y = projectY(ring[i + 1], camera) - camera.y;
        if (i === 0) context.moveTo(x, y);
        else context.lineTo(x, y);
      }
      context.closePath();
      context.fill();
      context.stroke();
    }
  }

  function drawRoutes(context: CanvasRenderingContext2D) {
    for (const route of routes) {
      const segments = greatCircleSegments(route.from, route.to, camera);
      context.strokeStyle = route.active
        ? `rgba(242, 183, 5, ${0.25 + route.load * 0.55})`
        : COLORS.routeIdle;
      context.lineWidth = route.active ? 1.4 : 1;
      context.beginPath();
      for (const segment of segments) {
        segment.forEach((point, index) => {
          const x = point.x - camera.x;
          const y = point.y - camera.y;
          if (index === 0) context.moveTo(x, y);
          else context.lineTo(x, y);
        });
      }
      context.stroke();
    }
  }

  function drawAirports(context: CanvasRenderingContext2D) {
    for (const airport of airports) {
      const { x, y } = toScreen(airport.lat, airport.lon);
      if (x < -20 || x > width + 20 || y < -20 || y > height + 20) continue;

      const radius = airport.rank === 'base' ? 4 : airport.rank === 'served' ? 3 : 1.6;
      context.fillStyle =
        airport.rank === 'base'
          ? COLORS.airportBase
          : airport.rank === 'served'
            ? COLORS.airportServed
            : COLORS.airport;
      context.beginPath();
      context.arc(x, y, radius, 0, Math.PI * 2);
      context.fill();

      // Codes only for airports the player actually uses; the rest would turn
      // the map into a wall of text.
      if (airport.rank !== 'other' && camera.scale > 700) {
        context.fillStyle = COLORS.label;
        context.font = '10px ui-monospace, monospace';
        context.fillText(airport.code, x + 6, y + 3);
      }
    }
  }

  function drawAircraft(context: CanvasRenderingContext2D) {
    for (const plane of aircraft) {
      const { x, y } = toScreen(plane.lat, plane.lon);
      if (x < -20 || x > width + 20 || y < -20 || y > height + 20) continue;

      const selected = plane.id === selectedId;
      context.save();
      context.translate(x, y);
      context.rotate(((plane.heading - 90) * Math.PI) / 180);
      context.fillStyle = selected ? COLORS.aircraftSelected : COLORS.aircraft;
      // A small arrowhead: at this scale an aircraft silhouette is mush.
      context.beginPath();
      context.moveTo(7, 0);
      context.lineTo(-4, 4);
      context.lineTo(-2, 0);
      context.lineTo(-4, -4);
      context.closePath();
      context.fill();
      context.restore();

      if (selected) {
        context.strokeStyle = COLORS.aircraftSelected;
        context.lineWidth = 1.5;
        context.beginPath();
        context.arc(x, y, 11, 0, Math.PI * 2);
        context.stroke();
      }
    }
  }

  /** Picks the aircraft nearest a click, within a forgiving radius. */
  function pick(clientX: number, clientY: number): string | null {
    const rect = canvas?.getBoundingClientRect();
    if (!rect) return null;
    const px = clientX - rect.left;
    const py = clientY - rect.top;

    let best: string | null = null;
    let bestDistance = 18;
    for (const plane of aircraft) {
      const { x, y } = toScreen(plane.lat, plane.lon);
      const distance = Math.hypot(x - px, y - py);
      if (distance < bestDistance) {
        bestDistance = distance;
        best = plane.id;
      }
    }
    return best;
  }

  // --- interaction ---------------------------------------------------------

  let dragging = false;
  let dragMoved = false;
  let lastPointer = { x: 0, y: 0 };
  /** Active touches, for pinch zoom. */
  const pointers = new Map<number, { x: number; y: number }>();
  let pinchDistance = 0;

  function zoomAt(factor: number, screenX: number, screenY: number) {
    // Capped at the point where Natural Earth 110m runs out of detail and the
    // coastline starts showing its facets.
    const next = Math.max(280, Math.min(9000, camera.scale * factor));
    const ratio = next / camera.scale;
    // Keep the point under the cursor fixed while the world grows around it.
    camera = {
      scale: next,
      x: (camera.x + screenX) * ratio - screenX,
      y: (camera.y + screenY) * ratio - screenY,
    };
  }

  function onPointerDown(event: PointerEvent) {
    (event.currentTarget as HTMLCanvasElement).setPointerCapture(event.pointerId);
    pointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
    if (pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      pinchDistance = Math.hypot(a.x - b.x, a.y - b.y);
      dragging = false;
      return;
    }
    dragging = true;
    dragMoved = false;
    lastPointer = { x: event.clientX, y: event.clientY };
  }

  function onPointerMove(event: PointerEvent) {
    if (!pointers.has(event.pointerId)) return;
    pointers.set(event.pointerId, { x: event.clientX, y: event.clientY });

    if (pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      const distance = Math.hypot(a.x - b.x, a.y - b.y);
      if (pinchDistance > 0) {
        const rect = canvas!.getBoundingClientRect();
        zoomAt(
          distance / pinchDistance,
          (a.x + b.x) / 2 - rect.left,
          (a.y + b.y) / 2 - rect.top,
        );
      }
      pinchDistance = distance;
      return;
    }

    if (!dragging) return;
    const dx = event.clientX - lastPointer.x;
    const dy = event.clientY - lastPointer.y;
    if (Math.abs(dx) + Math.abs(dy) > 3) dragMoved = true;
    camera = { ...camera, x: camera.x - dx, y: camera.y - dy };
    lastPointer = { x: event.clientX, y: event.clientY };
  }

  function onPointerUp(event: PointerEvent) {
    pointers.delete(event.pointerId);
    if (pointers.size < 2) pinchDistance = 0;
    if (dragging && !dragMoved) onselect?.(pick(event.clientX, event.clientY));
    dragging = false;
  }

  function onWheel(event: WheelEvent) {
    event.preventDefault();
    const rect = canvas!.getBoundingClientRect();
    zoomAt(
      Math.exp(-event.deltaY * 0.0015),
      event.clientX - rect.left,
      event.clientY - rect.top,
    );
  }

  function measure(node: HTMLElement) {
    const read = () => {
      width = node.clientWidth;
      height = node.clientHeight;
      if (!fitted) fitToWorld();
    };
    read();
    const observer = new ResizeObserver(read);
    observer.observe(node);
    return { destroy: () => observer.disconnect() };
  }

  // Redraws whenever the world or the camera changes. Aircraft positions come
  // from the snapshot, so this fires at the tick rate rather than every frame.
  $effect(() => {
    void aircraft;
    void routes;
    void airports;
    void selectedId;
    void camera;
    void width;
    void height;
    draw();
  });

  export function resetView() {
    fitToWorld();
  }

  export function focusOn(lat: number, lon: number) {
    camera = {
      ...camera,
      x: projectX(lon, camera) - width / 2,
      y: projectY(lat, camera) - height / 2,
    };
  }
</script>

<div class="map" use:measure>
  <canvas
    bind:this={canvas}
    style:width="{width}px"
    style:height="{height}px"
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={onPointerUp}
    onpointercancel={onPointerUp}
    onwheel={onWheel}
  ></canvas>
</div>

<style>
  .map {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: #0b1017;
  }

  canvas {
    display: block;
    /* The map handles its own panning and pinching; the browser must not also
       scroll the page under the finger. */
    touch-action: none;
    cursor: grab;
  }

  canvas:active {
    cursor: grabbing;
  }
</style>
