<script lang="ts">
  /*
   * The cabin, from above.
   *
   * Generated from the seat count rather than drawn per type, for the same
   * reason the side views are: five hand-made cabin plans would be five
   * drawings that happen to sit near each other, and a sixth aircraft would
   * arrive without one.
   *
   * The layout rule itself lives in aircraft-art.ts, where it can be tested.
   */
  import { cabinLayout } from './aircraft-art';

  interface Props {
    seats: number;
    /** Width in px that a cabin of `fullWidthSeats` fills. */
    width?: number;
    /** The capacity that fills `width`. Pass the largest type in the
        catalogue and every cabin is drawn to one scale, so a 70-seater looks
        shorter than a 380-seater instead of merely denser - the same reason
        the side views share a drawing box. Defaults to this aircraft, which
        fills the width. */
    fullWidthSeats?: number;
    /** Livery colour for the cabin trim. */
    accent?: string;
  }

  let { seats, width = 240, fullWidthSeats, accent = '#4a5560' }: Props = $props();

  const layout = $derived(cabinLayout(seats));

  // Geometry in cabin units; the whole thing is scaled to `width` at the end.
  const SEAT = 9;
  const GAP = 1.6;
  const PITCH = 11;
  const AISLE = 7;
  const NOSE = 26;
  const TAIL = 22;

  const cabin = $derived.by(() => {
    const { abreast, rows, aisles } = layout;
    // Seat x positions, with the aisle (or two) opened up in the block.
    const xs: number[] = [];
    let x = 0;
    for (let i = 0; i < abreast; i++) {
      xs.push(x);
      x += SEAT + GAP;
      if (aisles.includes(i + 1)) x += AISLE;
    }
    const cabinWidth = x - GAP;
    const length = NOSE + rows * PITCH + TAIL;
    return { xs, cabinWidth, length, rows };
  });

  const boxWidth = $derived(cabin.cabinWidth + 14);

  /* The reference length: how long the cabin of `fullWidthSeats` would be, at
   * this aircraft's own abreast count. Close enough - the point is that the
   * scale is shared, not that it is exact for a cabin nobody is looking at. */
  const referenceLength = $derived.by(() => {
    if (!fullWidthSeats || fullWidthSeats <= seats) return cabin.length;
    const abreast = layout.abreast;
    return NOSE + Math.ceil(fullWidthSeats / abreast) * PITCH + TAIL;
  });

  const scale = $derived(width / referenceLength);
  const drawnWidth = $derived(cabin.length * scale);
  const height = $derived(boxWidth * scale);

  const body = '#f2f0ea';
  const shade = '#cfccc3';
  const ink = '#22222a';
</script>

<svg
  class="seatmap"
  viewBox={`0 0 ${cabin.length} ${boxWidth}`}
  width={drawnWidth}
  {height}
  role="img"
  aria-label={`Kabinenplan, ${seats} Sitze, ${layout.abreast} nebeneinander`}
>
  <!-- Fuselage from above: a rounded tube with a pointed nose on the right. -->
  <path
    d={`M${cabin.length - 2} ${boxWidth / 2}
        C${cabin.length - 10} ${3} ${cabin.length - NOSE} ${3} ${cabin.length - NOSE - 4} ${3}
        L${TAIL * 0.5} ${5}
        C${2} ${6.5} ${2} ${boxWidth - 6.5} ${TAIL * 0.5} ${boxWidth - 5}
        L${cabin.length - NOSE - 4} ${boxWidth - 3}
        C${cabin.length - NOSE} ${boxWidth - 3} ${cabin.length - 10} ${boxWidth - 3} ${cabin.length - 2} ${boxWidth / 2}
        Z`}
    fill={body}
    stroke={ink}
    stroke-width="1.1"
    stroke-linejoin="round"
  />

  <!-- Cabin trim: the band that separates flight deck from cabin. -->
  <path
    d={`M${cabin.length - NOSE - 2} 4 V${boxWidth - 4}`}
    stroke={accent}
    stroke-width="2"
    stroke-linecap="round"
  />

  <!-- Seats. Rows run tail to nose, so row 1 is at the front like a real
       plan; the last row is short when the count does not divide evenly. -->
  {#each Array(cabin.rows) as _, row (row)}
    {@const remaining = seats - row * layout.abreast}
    {#each cabin.xs as sx, seat (seat)}
      {#if seat < remaining}
        <rect
          x={cabin.length - NOSE - 4 - (row + 1) * PITCH}
          y={7 + sx}
          width={PITCH - 2.4}
          height={SEAT}
          rx="1.8"
          fill={shade}
        />
      {/if}
    {/each}
  {/each}

  <!-- Doors, at the ends of the cabin. -->
  <g fill={accent}>
    <rect x={cabin.length - NOSE - 8} y="2.4" width="2.6" height="4" rx="1" />
    <rect x={cabin.length - NOSE - 8} y={boxWidth - 6.4} width="2.6" height="4" rx="1" />
    <rect x={TAIL + 4} y="3.6" width="2.6" height="4" rx="1" />
    <rect x={TAIL + 4} y={boxWidth - 7.6} width="2.6" height="4" rx="1" />
  </g>
</svg>

<style>
  .seatmap {
    display: block;
    flex: none;
  }
</style>
