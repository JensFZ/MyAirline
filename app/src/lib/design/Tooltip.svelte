<script lang="ts">
  /*
   * Explanatory hover text — and, crucially, its touch equivalent.
   *
   * In the reference UI almost every number has a tooltip explaining what it
   * means and what changing it costs. A pointer-only tooltip would take that
   * entire explanatory layer away from phone players, so this component opens
   * on tap as well and closes on the next tap anywhere.
   */
  import type { Snippet } from 'svelte';

  interface Props {
    text: string;
    children: Snippet;
    placement?: 'top' | 'bottom';
  }

  let { text, children, placement = 'bottom' }: Props = $props();

  let open = $state(false);
  let pinned = $state(false);

  function pin(event: MouseEvent | KeyboardEvent) {
    event.stopPropagation();
    pinned = !pinned;
    open = pinned;
  }

  $effect(() => {
    if (!pinned) return;
    const dismiss = () => {
      pinned = false;
      open = false;
    };
    // Capture phase so a tap on another tooltip closes this one first.
    document.addEventListener('pointerdown', dismiss, { capture: true });
    return () => document.removeEventListener('pointerdown', dismiss, { capture: true });
  });
</script>

<span
  class="anchor"
  role="button"
  tabindex="0"
  aria-describedby={open ? 'tooltip' : undefined}
  onmouseenter={() => (open = true)}
  onmouseleave={() => (open = pinned)}
  onfocus={() => (open = true)}
  onblur={() => (open = pinned)}
  onclick={pin}
  onkeydown={(e) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      pin(e);
    }
    if (e.key === 'Escape') {
      pinned = false;
      open = false;
    }
  }}
>
  {@render children()}
  {#if open}
    <span class="bubble {placement}" id="tooltip" role="tooltip">{text}</span>
  {/if}
</span>

<style>
  .anchor {
    position: relative;
    display: inline-flex;
    align-items: center;
    cursor: help;
  }

  .bubble {
    position: absolute;
    left: 0;
    z-index: 50;
    max-width: 280px;
    width: max-content;
    padding: var(--space-3) var(--space-4);
    background: #fffbe6;
    color: #2b2a26;
    border: 1px solid #d8c98a;
    border-radius: var(--radius);
    box-shadow: var(--shadow-float);
    font-size: var(--text-sm);
    font-style: italic;
    line-height: 1.4;
    white-space: normal;
    text-align: left;
    pointer-events: none;
  }
  .bubble.bottom {
    top: calc(100% + 4px);
  }
  .bubble.top {
    bottom: calc(100% + 4px);
  }
</style>
