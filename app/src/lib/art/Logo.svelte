<script lang="ts">
  /*
   * The game's mark, and the mark with its wordmark.
   *
   * `mark` alone is the app icon and the title-bar badge; `full` is the boot
   * screen and the loading screen. Both are the same drawing at every size, so
   * there is one identity rather than a family of near-misses.
   */
  import {
    wordmark,
    MARK_PLATE,
    MARK_WEDGE,
    MARK_CRAFT,
    MARK_CRAFT_TRANSFORM,
    MARK_COLORS,
  } from './logo';

  interface Props {
    variant?: 'mark' | 'full';
    /** Height in px. Everything else scales from it. */
    height?: number;
    /** Wordmark colour. The mark keeps its own palette - it is an identity,
        not a themed element. */
    color?: string;
  }

  let { variant = 'full', height = 48, color = 'currentColor' }: Props = $props();

  const word = wordmark('AIRLINE');

  // Layout on a 32-unit grid so the plate's geometry is the unit of measure.
  const PLATE = 32;
  const GAP = 9;
  // The wordmark is set at 60 % of the plate height and sits on its centre.
  const WORD_SCALE = (PLATE * 0.6) / word.height;
  const wordWidth = $derived(word.width * WORD_SCALE);
  const totalWidth = $derived(variant === 'mark' ? PLATE : PLATE + GAP + wordWidth);
  const scale = $derived(height / PLATE);
  const wordY = (PLATE - PLATE * 0.6) / 2;
</script>

<svg
  class="logo"
  viewBox={`0 0 ${totalWidth} ${PLATE}`}
  width={totalWidth * scale}
  {height}
  role="img"
  aria-label="Airline"
>
  <defs>
    <clipPath id="logo-plate">
      <path d={MARK_PLATE} />
    </clipPath>
  </defs>

  <path d={MARK_PLATE} fill={MARK_COLORS.plate} />
  <g clip-path="url(#logo-plate)">
    <path d={MARK_WEDGE} fill={MARK_COLORS.wedge} />
  </g>
  <g transform={MARK_CRAFT_TRANSFORM} fill={MARK_COLORS.craft}>
    {#each MARK_CRAFT as d}<path {d} />{/each}
  </g>

  {#if variant === 'full'}
    <g
      transform={`translate(${PLATE + GAP} ${wordY}) scale(${WORD_SCALE})`}
      fill="none"
      stroke={color}
      stroke-width="15"
      stroke-linecap="round"
      stroke-linejoin="round"
    >
      {#each word.groups as glyph}
        <path d={glyph.d} transform={`translate(${glyph.x} 0)`} />
      {/each}
    </g>
  {/if}
</svg>

<style>
  .logo {
    display: block;
    flex: none;
  }
</style>
