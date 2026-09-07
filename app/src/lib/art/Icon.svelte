<script lang="ts">
  /*
   * One renderer for the whole icon set.
   *
   * The SVG is inlined rather than referenced as an image so it inherits
   * `currentColor` from whatever it sits in - the dark navigation rail, a
   * table cell, the live HUD - without a second copy per theme.
   *
   * Decorative by default: an icon that sits beside its own label is noise to
   * a screen reader. Pass `title` only where the icon carries meaning on its
   * own, such as an icon-only button.
   */
  import { icons, type IconName } from './icons';

  interface Props {
    name: IconName;
    /** Edge length in px. The stroke thickens slightly at small sizes so the
        line does not disappear. */
    size?: number;
    /** Accessible name. Omit for icons that only decorate a visible label. */
    title?: string;
  }

  let { name, size = 18, title }: Props = $props();

  const def = $derived(icons[name] as {
    s?: string[];
    f?: string[];
    c?: [number, number, number][];
    fc?: [number, number, number][];
    r?: [number, number, number, number, number][];
    fr?: [number, number, number, number, number][];
  });

  // A 1.9 stroke on a 24 grid is right at 18-24 px. Below that the line goes
  // thin and the icon turns grey against its own label, so it is scaled up.
  const stroke = $derived(size >= 20 ? 1.8 : size >= 15 ? 1.95 : 2.2);
</script>

<svg
  class="icon"
  viewBox="0 0 24 24"
  width={size}
  height={size}
  fill="none"
  stroke="currentColor"
  stroke-width={stroke}
  stroke-linecap="round"
  stroke-linejoin="round"
  role={title ? 'img' : 'presentation'}
  aria-hidden={title ? undefined : 'true'}
>
  {#if title}<title>{title}</title>{/if}
  {#each def.s ?? [] as d}<path {d} />{/each}
  {#each def.c ?? [] as [cx, cy, r]}<circle {cx} {cy} {r} />{/each}
  {#each def.r ?? [] as [x, y, width, height, rx]}<rect {x} {y} {width} {height} {rx} />{/each}
  {#each def.f ?? [] as d}<path {d} fill="currentColor" stroke="none" />{/each}
  {#each def.fc ?? [] as [cx, cy, r]}<circle {cx} {cy} {r} fill="currentColor" stroke="none" />{/each}
  {#each def.fr ?? [] as [x, y, width, height, rx]}
    <rect {x} {y} {width} {height} {rx} fill="currentColor" stroke="none" />
  {/each}
</svg>

<style>
  .icon {
    display: block;
    flex: none;
    overflow: visible;
  }
</style>
