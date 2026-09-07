<script lang="ts">
  /*
   * An airline's mark. Everything about it comes from the name - see crest.ts
   * for why it is generated rather than drawn.
   *
   * Rendered as inline SVG with its own colours rather than `currentColor`,
   * because a crest is an identity: it must look the same in the light
   * management chrome and on the dark live HUD, not adopt whichever one it
   * happens to sit in.
   */
  import { crestFor, SHAPE_PATH, DIVISION_PATH, CHARGE_ART, CREST_INK, CREST_OUTLINE } from './crest';

  interface Props {
    name: string;
    size?: number;
    /** Draw the ink outline. Off below ~20 px, where the outline eats the
        shape and the crest turns into a dark blob. */
    outlined?: boolean;
  }

  let { name, size = 24, outlined = true }: Props = $props();

  const crest = $derived(crestFor(name));
  const art = $derived(crest.charge === 'monogram' ? null : CHARGE_ART[crest.charge]);
  const clipId = $derived(`crest-${crest.shape}-${crest.primary.slice(1)}-${crest.division}`);
  // The charge carries a thin dark keyline so it stays legible where it
  // crosses from the dark field onto the light division.
  const keyline = $derived(size >= 28 ? 0.9 : 0);
</script>

<svg
  class="crest"
  viewBox="0 0 32 32"
  width={size}
  height={size}
  role="img"
  aria-label={`Wappen ${name}`}
>
  <defs>
    <clipPath id={clipId}>
      <path d={SHAPE_PATH[crest.shape]} />
    </clipPath>
  </defs>

  <path d={SHAPE_PATH[crest.shape]} fill={crest.primary} />

  <g clip-path={`url(#${clipId})`}>
    {#if crest.division === 'annulet'}
      <circle cx="16" cy="16" r="10.4" fill="none" stroke={crest.secondary} stroke-width="3.6" />
    {:else if DIVISION_PATH[crest.division]}
      <path d={DIVISION_PATH[crest.division]} fill={crest.secondary} />
    {/if}

    {#if art}
      <g
        fill={CREST_INK}
        stroke={CREST_OUTLINE}
        stroke-width={keyline}
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        {#each art.f ?? [] as d}<path {d} />{/each}
      </g>
      <g
        fill="none"
        stroke={CREST_INK}
        stroke-width="2.1"
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        {#each art.s ?? [] as d}<path {d} />{/each}
        {#each art.c ?? [] as [cx, cy, r]}<circle {cx} {cy} {r} />{/each}
      </g>
    {:else}
      <text
        x="16"
        y="16"
        text-anchor="middle"
        dominant-baseline="central"
        fill={CREST_INK}
        font-size="13.5"
        font-weight="700"
        font-family="var(--font-ui, system-ui), sans-serif"
        letter-spacing="-0.5">{crest.monogram}</text
      >
    {/if}
  </g>

  {#if outlined && size >= 20}
    <path
      d={SHAPE_PATH[crest.shape]}
      fill="none"
      stroke={CREST_OUTLINE}
      stroke-width="1.6"
      stroke-linejoin="round"
    />
  {/if}
</svg>

<style>
  .crest {
    display: block;
    flex: none;
  }
</style>
