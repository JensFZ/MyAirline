<script lang="ts">
  /*
   * The thin bar above every screen: who you are and when it is on the left,
   * the screen name in the middle, context actions on the right.
   */
  import type { Snippet } from 'svelte';
  import Crest from '../art/Crest.svelte';

  interface Props {
    airline: string;
    phase: string;
    screen: string;
    actions?: Snippet;
  }

  let { airline, phase, screen, actions }: Props = $props();
</script>

<header class="title">
  <span class="identity">
    <Crest name={airline} size={18} outlined={false} />
    <b>{airline}</b>
    <span class="phase">{phase}</span>
  </span>
  <span class="screen">{screen}</span>
  <span class="actions">
    {#if actions}{@render actions()}{/if}
  </span>
</header>

<style>
  .title {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    height: var(--titlebar-height);
    flex: none;
    padding: 0 var(--space-5);
    /* Clears the notch when the app runs full-bleed on a phone. */
    padding-top: env(safe-area-inset-top, 0px);
    box-sizing: content-box;
    background: var(--bg-chrome-dark);
    color: var(--fg-chrome);
    font-size: var(--text-sm);
  }

  .identity {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
  }

  .identity b {
    color: #fff;
    letter-spacing: 0.03em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .phase {
    color: var(--fg-chrome-dim);
    white-space: nowrap;
  }

  .screen {
    flex: 1;
    font-size: var(--text-md);
    font-weight: 600;
    color: #fff;
    text-align: center;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    justify-content: flex-end;
    min-width: 0;
  }

  @media (max-width: 900px) {
    /* On a phone the bar carries the clock and its controls and nothing else;
       the airline name and screen title are already visible elsewhere. */
    .phase,
    .screen {
      display: none;
    }

    .identity {
      flex: none;
      max-width: 96px;
    }

    .actions {
      flex: 1;
      overflow-x: auto;
      scrollbar-width: none;
    }

    .actions::-webkit-scrollbar {
      display: none;
    }
  }
</style>
