<script lang="ts">
  /*
   * The detail column beside a list. On narrow viewports it becomes a full
   * screen pushed on top, with its own back control — the master-detail split
   * turns into stack navigation rather than shrinking to unreadability.
   */
  import type { Snippet } from 'svelte';
  import Icon from '../art/Icon.svelte';

  interface Props {
    title: string;
    subtitle?: string;
    /** Only meaningful on narrow viewports; wide layouts show the panel inline. */
    open?: boolean;
    onclose?: () => void;
    children: Snippet;
  }

  let { title, subtitle, open = false, onclose, children }: Props = $props();
</script>

<aside class="inspector" class:open>
  <header class="head">
    <button class="back" onclick={() => onclose?.()} aria-label="Zurück">
      <Icon name="back" size={17} />
    </button>
    <div class="labels">
      <b>{title}</b>
      {#if subtitle}<span class="sub">{subtitle}</span>{/if}
    </div>
  </header>
  <div class="body">
    {@render children()}
  </div>
</aside>

<style>
  .inspector {
    display: flex;
    flex-direction: column;
    width: 300px;
    flex: none;
    min-height: 0;
    background: var(--bg-panel);
    border: 1px solid var(--line);
    border-left-width: 1px;
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    height: var(--header-height);
    flex: none;
    padding: 0 var(--space-4);
    background: var(--bg-chrome);
    color: var(--fg-chrome);
  }

  .labels {
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
    min-width: 0;
  }

  .labels b {
    color: #fff;
    font-size: var(--text-md);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .sub {
    color: var(--fg-chrome-dim);
    font-size: var(--text-sm);
  }

  .back {
    display: none;
    background: none;
    border: none;
    cursor: pointer;
    min-width: var(--hit-target);
  }

  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--space-4);
  }

  @media (pointer: coarse), (max-width: 900px) {
    .inspector {
      position: fixed;
      inset: 0;
      z-index: 25;
      width: auto;
      /* Stay clear of the bottom tab bar. */
      padding-bottom: calc(var(--hit-target) + env(safe-area-inset-bottom, 0px));
      transform: translateX(100%);
      transition: transform 160ms ease-out;
    }
    .inspector.open {
      transform: translateX(0);
    }
    .head {
      padding-top: env(safe-area-inset-top, 0px);
      box-sizing: content-box;
    }
    .back {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      color: var(--fg-chrome);
    }
  }
</style>
