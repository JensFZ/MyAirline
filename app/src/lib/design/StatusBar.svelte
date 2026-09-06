<script lang="ts">
  /*
   * The keyboard-hint strip along the bottom of every management screen.
   *
   * Hidden on touch, where the hints would be lies: every action it names has
   * a visible control in those layouts instead.
   */
  interface Props {
    hints: { keys: string; action: string }[];
  }

  let { hints }: Props = $props();
</script>

<div class="status">
  {#each hints as hint, index (hint.keys)}
    {#if index > 0}<span class="sep">|</span>{/if}
    <span class="hint"><b>{hint.keys}</b>: {hint.action}</span>
  {/each}
</div>

<style>
  .status {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    height: var(--statusbar-height);
    flex: none;
    padding: 0 var(--space-5);
    background: var(--bg-chrome-dark);
    color: var(--fg-chrome-dim);
    font-size: var(--text-sm);
    white-space: nowrap;
    overflow: hidden;
  }

  .hint b {
    color: var(--fg-chrome);
    font-weight: 600;
  }

  .sep {
    opacity: 0.4;
  }

  @media (pointer: coarse), (max-width: 900px) {
    .status {
      display: none;
    }
  }
</style>
