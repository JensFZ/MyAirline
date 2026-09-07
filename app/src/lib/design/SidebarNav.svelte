<script module lang="ts">
  import type { IconName } from '../art/icons';

  export interface NavItem {
    id: string;
    label: string;
    /** A name from the icon set, not a character. Text glyphs render
        differently on every platform and belong to whichever font supplied
        them, so they can never be part of a deliberate look. */
    icon: IconName;
    badge?: number;
    /** Items sharing a group are drawn together, with a divider between groups. */
    group: string;
  }
</script>

<script lang="ts">
  /*
   * The left navigation from the reference UI, and its phone counterpart.
   *
   * On a wide viewport it is the dark rail with grouped sections and a pinned
   * resource block at the bottom. Below the touch breakpoint the same items
   * become a bottom tab bar plus an overflow sheet, because a 148 px rail eats
   * a third of a phone screen.
   */
  import type { Snippet } from 'svelte';
  import Icon from '../art/Icon.svelte';

  interface Props {
    items: NavItem[];
    active: string;
    onnavigate: (id: string) => void;
    /** The resource readout pinned under the rail. */
    footer?: Snippet;
    /** How many items fit in the phone tab bar before the rest go to "Mehr". */
    mobileVisible?: number;
  }

  let { items, active, onnavigate, footer, mobileVisible = 4 }: Props = $props();

  let sheetOpen = $state(false);

  const groups = $derived.by(() => {
    const out: { name: string; items: NavItem[] }[] = [];
    for (const item of items) {
      const last = out[out.length - 1];
      if (last && last.name === item.group) last.items.push(item);
      else out.push({ name: item.group, items: [item] });
    }
    return out;
  });

  const primary = $derived(items.slice(0, mobileVisible));
  const overflow = $derived(items.slice(mobileVisible));

  function go(id: string) {
    onnavigate(id);
    sheetOpen = false;
  }
</script>

<nav class="rail">
  {#each groups as group (group.name)}
    <div class="group">
      {#each group.items as item (item.id)}
        <button class="item" class:active={item.id === active} onclick={() => go(item.id)}>
          <span class="icon"><Icon name={item.icon} size={17} /></span>
          <span class="label">{item.label}</span>
          {#if item.badge}<span class="badge">{item.badge}</span>{/if}
        </button>
      {/each}
    </div>
  {/each}
  {#if footer}
    <div class="footer">{@render footer()}</div>
  {/if}
</nav>

<nav class="tabs">
  {#each primary as item (item.id)}
    <button class="tab" class:active={item.id === active} onclick={() => go(item.id)}>
      <span class="icon"><Icon name={item.icon} size={19} /></span>
      <span class="tab-label">{item.label}</span>
      {#if item.badge}<span class="badge">{item.badge}</span>{/if}
    </button>
  {/each}
  {#if overflow.length > 0}
    <button class="tab" class:active={sheetOpen} onclick={() => (sheetOpen = !sheetOpen)}>
      <span class="icon"><Icon name="menu" size={19} /></span>
      <span class="tab-label">Mehr</span>
    </button>
  {/if}
</nav>

{#if sheetOpen}
  <button class="scrim" aria-label="Menü schließen" onclick={() => (sheetOpen = false)}></button>
  <div class="sheet">
    {#each overflow as item (item.id)}
      <button class="sheet-item" class:active={item.id === active} onclick={() => go(item.id)}>
        <span class="icon"><Icon name={item.icon} size={19} /></span>
        {item.label}
        {#if item.badge}<span class="badge">{item.badge}</span>{/if}
      </button>
    {/each}
  </div>
{/if}

<style>
  .rail {
    display: flex;
    flex-direction: column;
    width: var(--sidebar-width);
    flex: none;
    background: var(--bg-chrome);
    color: var(--fg-chrome);
    overflow-y: auto;
  }

  .group {
    border-bottom: 1px solid var(--line-chrome);
    padding: var(--space-1) 0;
  }

  .item {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    width: 100%;
    min-height: var(--hit-target);
    padding: 0 var(--space-4);
    background: none;
    border: none;
    border-left: 3px solid transparent;
    text-align: left;
    font-size: var(--text-sm);
    color: var(--fg-chrome-dim);
    cursor: pointer;
  }
  .item:hover {
    background: var(--bg-chrome-hover);
    color: var(--fg-chrome);
  }
  .item.active {
    background: var(--accent);
    border-left-color: var(--highlight);
    color: #fff;
    font-weight: 600;
  }

  .icon {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 17px;
    flex: none;
  }

  .label {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 15px;
    height: 15px;
    padding: 0 3px;
    border-radius: 8px;
    background: var(--highlight);
    color: #24221a;
    font-size: var(--text-xs);
    font-weight: 700;
  }

  .footer {
    margin-top: auto;
    padding: var(--space-3);
    border-top: 1px solid var(--line-chrome);
    font-size: var(--text-sm);
  }

  .tabs {
    display: none;
  }

  @media (pointer: coarse), (max-width: 900px) {
    .rail {
      display: none;
    }

    .tabs {
      display: flex;
      position: fixed;
      left: 0;
      right: 0;
      bottom: 0;
      z-index: 30;
      background: var(--bg-chrome);
      border-top: 1px solid var(--line-chrome);
      padding-bottom: env(safe-area-inset-bottom, 0px);
    }

    .tab {
      flex: 1;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 2px;
      min-height: var(--hit-target);
      padding: var(--space-2) 0;
      background: none;
      border: none;
      border-top: 2px solid transparent;
      color: var(--fg-chrome-dim);
      font-size: var(--text-xs);
      cursor: pointer;
    }
    .tab.active {
      color: #fff;
      border-top-color: var(--accent);
    }

    .tab-label {
      font-size: var(--text-xs);
    }

    .scrim {
      position: fixed;
      inset: 0;
      z-index: 31;
      background: rgba(0, 0, 0, 0.45);
      border: none;
    }

    .sheet {
      position: fixed;
      left: 0;
      right: 0;
      bottom: calc(var(--hit-target) + env(safe-area-inset-bottom, 0px) + 8px);
      z-index: 32;
      max-height: 60vh;
      overflow-y: auto;
      background: var(--bg-chrome);
      border-top: 1px solid var(--line-chrome);
    }

    .sheet-item {
      display: flex;
      align-items: center;
      gap: var(--space-4);
      width: 100%;
      min-height: var(--hit-target);
      padding: 0 var(--space-6);
      background: none;
      border: none;
      border-bottom: 1px solid var(--line-chrome);
      color: var(--fg-chrome);
      font-size: var(--text-md);
      text-align: left;
      cursor: pointer;
    }
    .sheet-item.active {
      background: var(--accent);
      color: #fff;
    }
  }
</style>
