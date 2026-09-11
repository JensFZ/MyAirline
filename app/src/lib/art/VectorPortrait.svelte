<script lang="ts">
  /*
   * A hand-drawn stand-in for a painted portrait. See portrait-art.ts for why
   * this exists and how it is built.
   */
  import { portraitFor, BOX } from './portrait-art';
  import { slug } from './portraits';

  interface Props {
    name: string;
    size?: number;
  }

  let { name, size = 96 }: Props = $props();

  const drawing = $derived(portraitFor(slug(name), name));
</script>

{#if drawing}
  <svg
    class="portrait-art"
    viewBox={`0 0 ${BOX.width} ${BOX.height}`}
    width={size}
    height={(size * BOX.height) / BOX.width}
    role="img"
    aria-label={`Porträt ${name}`}
  >
    <rect width={BOX.width} height={BOX.height} fill={drawing.field} />
    <g stroke="#22222a" stroke-linejoin="round" stroke-linecap="round">
      {#each drawing.base as shape}
        <path d={shape.d} fill={shape.fill} stroke="none" />
      {/each}
      {#each drawing.dots as dot}
        <circle cx={dot.cx} cy={dot.cy} r={dot.r} fill={dot.fill} stroke="none" />
      {/each}
      {#each drawing.lines as line}
        <path d={line.d} fill="none" stroke-width={line.width} />
      {/each}
    </g>
  </svg>
{/if}

<style>
  .portrait-art {
    display: block;
    flex: none;
  }
</style>
