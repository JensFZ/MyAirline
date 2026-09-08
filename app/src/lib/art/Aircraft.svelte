<script lang="ts">
  /*
   * One aircraft, side on, nose right.
   *
   * The livery is not part of the drawing: the fin and the cheatline take the
   * owning airline's crest colour, so on the map and in a mixed list you can
   * see whose machine it is without reading the registration. Pass no airline
   * and it wears a neutral house livery, which is what the market catalogue
   * wants - those aircraft belong to nobody yet.
   */
  import { drawingFor, BOX, type Detail } from './aircraft-art';
  import { crestFor } from './crest';

  interface Props {
    typeId: string;
    /** Only used to pick a fallback shape for a type this module has no
        drawing for; the drawn types ignore it. */
    seats?: number;
    /** Rendered width in px. The height follows the shared box. */
    width?: number;
    detail?: Detail;
    /** Whose livery. Omit for the catalogue's house colours. */
    airline?: string;
    /** 0..100. Below ~40 the paint goes dull and the aircraft looks used. */
    condition?: number;
    title?: string;
  }

  let {
    typeId,
    seats = 0,
    width = 96,
    detail = 'inline',
    airline,
    condition = 100,
    title,
  }: Props = $props();

  const art = $derived(drawingFor(typeId, seats));
  const livery = $derived(airline ? crestFor(airline) : null);

  // The crest's dark field is right for a fin on a light screen, but a map
  // marker sits on a near-black map: there it takes the crest's light half.
  const accent = $derived(
    detail === 'micro'
      ? (livery?.secondary ?? '#9fb0c4')
      : (livery?.primary ?? '#4a5560'),
  );
  // Two values per surface and no gradients - see docs/art-direction.md.
  const body = '#f2f0ea';
  const shade = '#cfccc3';
  const ink = '#22222a';
  const glass = '#7d8794';

  // In a list every type shares the box, so a widebody looks bigger than a
  // regional jet. A lone marker gets its own tight box instead - see
  // `bounds` in aircraft-art.ts.
  const viewBox = $derived(detail === 'micro' ? art.bounds : `0 0 ${BOX.width} ${BOX.height}`);
  const aspect = $derived(detail === 'micro' ? art.aspect : BOX.width / BOX.height);
  const height = $derived(width / aspect);
  // Condition shows as paint that has gone flat, not as a badge. It only
  // reads at hero size, so smaller drawings ignore it.
  const wear = $derived(detail === 'hero' ? Math.min(1, Math.max(0, (100 - condition) / 70)) : 0);
</script>

<svg
  class="aircraft"
  {viewBox}
  {width}
  {height}
  role={title ? 'img' : 'presentation'}
  aria-label={title}
  style:opacity={1 - wear * 0.3}
>
  {#if title}<title>{title}</title>{/if}

  {#if detail === 'micro'}
    <!-- One solid shape in the owner's colour. A marker on a map has to be
         legible at a glance and from any angle; a cream body with grey wings
         reads as a smudge at 26 px. -->
    <g fill={accent}>
      <path d={art.wing} />
      {#if art.winglet}<path d={art.winglet} />{/if}
      <path d={art.stab} />
      <path d={art.fin} />
      <path d={art.fuselage} />
    </g>
  {:else}
    <!-- Wings and stabiliser sit behind the tube. -->
    <path d={art.wing} fill={shade} />
    {#if art.winglet}<path d={art.winglet} fill={accent} />{/if}
    <path d={art.stab} fill={shade} />
    <path d={art.fin} fill={accent} />
    <path d={art.fuselage} fill={body} />
  {/if}

  {#if detail !== 'micro'}
    <path d={art.cheatline} fill={accent} />
    {#each art.engines as d}<path {d} fill={shade} />{/each}
  {/if}

  {#if detail === 'hero'}
    {#each art.windows as d}<path {d} fill={glass} />{/each}
    <path d={art.cockpit} fill={glass} />
    {#each art.doors as d}<path {d} fill="none" stroke={shade} stroke-width="0.7" />{/each}
    {#each art.gear as d}<path {d} fill={ink} />{/each}
    {#if livery}
      <!-- The crest on the fin, the way a real tail carries one. -->
      <g
        transform={`translate(${art.crest.x} ${art.crest.y}) scale(${art.crest.size / 32})`}
        opacity="0.92"
      >
        <text
          x="16"
          y="16"
          text-anchor="middle"
          dominant-baseline="central"
          fill="#f7f5ef"
          font-size="20"
          font-weight="700"
          font-family="system-ui, sans-serif">{livery.monogram}</text
        >
      </g>
    {/if}
  {/if}

  <!-- The ink outline last, so it sits over every fill. Dropped at micro
       size, where a 0.8 unit line closes the shape into a blob. -->
  {#if detail !== 'micro'}
    <g fill="none" stroke={ink} stroke-width="1" stroke-linejoin="round">
      <path d={art.fuselage} />
      <path d={art.fin} />
      <path d={art.wing} />
      <path d={art.stab} />
      {#each art.engines as d}<path {d} />{/each}
    </g>
  {/if}
</svg>

<style>
  .aircraft {
    display: block;
    flex: none;
    overflow: visible;
  }
</style>
