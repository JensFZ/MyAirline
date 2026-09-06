<script lang="ts">
  /*
   * The two-level tab strip from the reference UI: a dark primary row for
   * sections, and an optional light row of filter chips beneath it.
   */
  interface Tab {
    id: string;
    label: string;
    /** Rendered as a small count badge, like the unread mail counter. */
    badge?: number;
  }

  interface Props {
    tabs: Tab[];
    active: string;
    onchange: (id: string) => void;
    variant?: 'primary' | 'filter';
  }

  let { tabs, active, onchange, variant = 'primary' }: Props = $props();
</script>

<div class="bar {variant}" role="tablist">
  {#each tabs as tab (tab.id)}
    <button
      class="tab"
      class:active={tab.id === active}
      role="tab"
      aria-selected={tab.id === active}
      onclick={() => onchange(tab.id)}
    >
      {tab.label}{#if tab.badge}<span class="badge">{tab.badge}</span>{/if}
    </button>
  {/each}
</div>

<style>
  .bar {
    display: flex;
    align-items: stretch;
    gap: var(--space-1);
    flex: none;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .bar::-webkit-scrollbar {
    display: none;
  }

  .primary {
    height: var(--tabbar-height);
    background: var(--bg-chrome-dark);
    padding: 0 var(--space-2);
  }
  .filter {
    height: calc(var(--tabbar-height) - 2px);
    background: var(--bg-panel-alt);
    border-bottom: 1px solid var(--line);
    padding: var(--space-2) var(--space-3);
    gap: var(--space-2);
  }

  .tab {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: 0 var(--space-5);
    min-height: var(--hit-target);
    background: none;
    border: none;
    white-space: nowrap;
    cursor: pointer;
    font-size: var(--text-sm);
  }

  .primary .tab {
    color: var(--fg-chrome-dim);
    border-bottom: 2px solid transparent;
  }
  .primary .tab:hover {
    color: var(--fg-chrome);
    background: var(--bg-chrome-hover);
  }
  .primary .tab.active {
    color: #fff;
    background: var(--bg-chrome);
    border-bottom-color: var(--highlight);
  }

  .filter .tab {
    color: var(--fg-muted);
    border: 1px solid var(--line);
    background: var(--bg-panel);
    border-radius: var(--radius);
    padding: 0 var(--space-4);
    min-height: calc(var(--hit-target) - 4px);
  }
  .filter .tab.active {
    color: var(--fg);
    background: #fff;
    border-color: var(--line-strong);
    font-weight: 600;
  }

  .badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 15px;
    height: 15px;
    padding: 0 3px;
    border-radius: 8px;
    background: var(--accent);
    color: #fff;
    font-size: var(--text-xs);
    font-weight: 700;
  }
</style>
