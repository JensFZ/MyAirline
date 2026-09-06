<script lang="ts">
  /*
   * A bar that shows a ratio inside a table row. Used for condition, load
   * factor, progress toward a target — anything where the shape matters more
   * than the exact digits.
   */
  interface Props {
    /** 0..1. Values above 1 render full and are flagged with an overflow tint. */
    value: number;
    /** Optional second, lighter segment drawn on top: a planned or pending part. */
    pending?: number;
    label?: string;
    tone?: 'auto' | 'neutral' | 'accent';
  }

  let { value, pending = 0, label, tone = 'auto' }: Props = $props();

  const clamped = $derived(Math.max(0, Math.min(1, value)));
  const over = $derived(value > 1.001);

  const color = $derived.by(() => {
    if (tone === 'accent') return 'var(--accent)';
    if (tone === 'neutral') return 'var(--line-strong)';
    if (clamped >= 0.85) return 'var(--value-great)';
    if (clamped >= 0.65) return 'var(--value-good)';
    if (clamped >= 0.45) return 'var(--value-ok)';
    if (clamped >= 0.25) return 'var(--value-poor)';
    return 'var(--value-bad)';
  });
</script>

<span class="wrap" title={label}>
  <span class="track" class:over>
    <span class="fill" style:width="{clamped * 100}%" style:background={color}></span>
    {#if pending > 0}
      <span class="pending" style:left="{clamped * 100}%" style:width="{Math.min(1 - clamped, pending) * 100}%"></span>
    {/if}
  </span>
  {#if label}<span class="label num">{label}</span>{/if}
</span>

<style>
  .wrap {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
    width: 100%;
    min-width: 0;
  }
  .track {
    position: relative;
    flex: 1;
    min-width: 32px;
    height: 9px;
    background: #ffffff;
    border: 1px solid var(--line-strong);
    border-radius: 1px;
    overflow: hidden;
  }
  .track.over {
    border-color: var(--value-bad);
  }
  .fill {
    position: absolute;
    inset: 0 auto 0 0;
    transition: width 120ms linear;
  }
  .pending {
    position: absolute;
    top: 0;
    bottom: 0;
    background: repeating-linear-gradient(
      45deg,
      rgba(47, 111, 176, 0.55) 0 3px,
      rgba(47, 111, 176, 0.2) 3px 6px
    );
  }
  .label {
    font-size: var(--text-sm);
    color: var(--fg-muted);
    min-width: 34px;
  }
</style>
