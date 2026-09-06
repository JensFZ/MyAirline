<script lang="ts">
  /*
   * A number that carries a judgement.
   *
   * The trailer's tables are readable at a glance because almost every value
   * is colour-coded against a scale rather than printed as plain text. This
   * component owns that mapping so no screen invents its own thresholds.
   */
  import Tooltip from './Tooltip.svelte';

  type Tone = 'great' | 'good' | 'ok' | 'poor' | 'bad' | 'neutral';

  interface Props {
    value: string | number;
    /** Give either an explicit tone or a 0..1 score to have one picked. */
    tone?: Tone;
    score?: number;
    /** Reverses the score scale, for values where low is good (e.g. cost). */
    invert?: boolean;
    tooltip?: string;
    strong?: boolean;
  }

  let { value, tone, score, invert = false, tooltip, strong = false }: Props = $props();

  function toneForScore(raw: number, inverted: boolean): Tone {
    const s = inverted ? 1 - raw : raw;
    if (s >= 0.85) return 'great';
    if (s >= 0.65) return 'good';
    if (s >= 0.45) return 'ok';
    if (s >= 0.25) return 'poor';
    return 'bad';
  }

  const resolved = $derived(
    tone ?? (score === undefined ? 'neutral' : toneForScore(score, invert)),
  );
</script>

{#snippet chip()}
  <span class="chip {resolved}" class:strong>{value}</span>
{/snippet}

{#if tooltip}
  <Tooltip text={tooltip}>{@render chip()}</Tooltip>
{:else}
  {@render chip()}
{/if}

<style>
  .chip {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 34px;
    padding: 0 var(--space-3);
    height: calc(var(--row-height) - 8px);
    min-height: 16px;
    border-radius: var(--radius);
    font-family: var(--font-num);
    font-variant-numeric: tabular-nums;
    font-size: var(--text-sm);
    line-height: 1;
    white-space: nowrap;
  }
  .strong {
    font-weight: 700;
  }
  .great {
    background: var(--value-great-bg);
    color: var(--value-great);
  }
  .good {
    background: var(--value-good-bg);
    color: var(--value-good);
  }
  .ok {
    background: var(--value-ok-bg);
    color: #8a6d0b;
  }
  .poor {
    background: var(--value-poor-bg);
    color: #9a5208;
  }
  .bad {
    background: var(--value-bad-bg);
    color: var(--value-bad);
  }
  .neutral {
    background: transparent;
    color: var(--fg);
  }
</style>
