<script module lang="ts">
  export type ColumnPriority = 'primary' | 'secondary' | 'detail';

  export interface Column<R> {
    key: string;
    label: string;
    /** Grid track size on wide viewports. */
    width?: string;
    align?: 'left' | 'right' | 'center';
    priority?: ColumnPriority;
    /** Omit to make the column unsortable. */
    compare?: (a: R, b: R) => number;
    /** Shown on hover, and on tap through the header's info affordance. */
    tooltip?: string;
  }
</script>

<script lang="ts" generics="Row extends { id: string }">
  import Icon from '../art/Icon.svelte';
  /*
   * The workhorse of the whole interface.
   *
   * Two things make it more than a styled <table>:
   *
   * 1. Column priorities. Every column declares whether it is `primary`,
   *    `secondary` or `detail`. On a wide viewport all three show as columns;
   *    on a narrow one the table becomes a card list where primary columns
   *    form the headline and the rest wrap underneath. This is decided here,
   *    once, instead of in every screen — retrofitting it later is exactly the
   *    trap that makes desktop-first management games unusable on a phone.
   *
   * 2. Windowing. Only the visible rows are in the DOM, so a fleet of 5000
   *    aircraft scrolls as smoothly as one of five.
   */
  import type { Snippet } from 'svelte';

  interface Props {
    rows: Row[];
    columns: Column<Row>[];
    cell: Snippet<[Row, Column<Row>]>;
    selectedId?: string | null;
    onselect?: (row: Row) => void;
    onactivate?: (row: Row) => void;
    /** Below this width the table switches to cards. */
    narrowBelow?: number;
    empty?: string;
  }

  let {
    rows,
    columns,
    cell,
    selectedId = null,
    onselect,
    onactivate,
    narrowBelow = 640,
    empty = 'Keine Einträge',
  }: Props = $props();

  let scrollTop = $state(0);
  let viewportHeight = $state(400);
  let viewportWidth = $state(1200);
  let rowHeight = $state(26);

  let sortKey = $state<string | null>(null);
  let sortDescending = $state(false);

  const narrow = $derived(viewportWidth > 0 && viewportWidth < narrowBelow);

  const visibleColumns = $derived(
    narrow ? columns.filter((c) => (c.priority ?? 'secondary') !== 'detail') : columns,
  );

  const sorted = $derived.by(() => {
    if (!sortKey) return rows;
    const column = columns.find((c) => c.key === sortKey);
    if (!column?.compare) return rows;
    const compare = column.compare;
    // Copy before sorting: `rows` is derived state upstream and must not be
    // mutated in place.
    const out = [...rows].sort(compare);
    return sortDescending ? out.reverse() : out;
  });

  /* Windowing. The overscan keeps a few rows above and below the viewport so
   * fast scrolling never shows a blank band. */
  const OVERSCAN = 6;
  const cardHeight = $derived(narrow ? rowHeight * 2.1 : rowHeight);
  const firstVisible = $derived(Math.max(0, Math.floor(scrollTop / cardHeight) - OVERSCAN));
  const visibleCount = $derived(Math.ceil(viewportHeight / cardHeight) + OVERSCAN * 2);
  const window_ = $derived(sorted.slice(firstVisible, firstVisible + visibleCount));
  const topPad = $derived(firstVisible * cardHeight);
  const totalHeight = $derived(sorted.length * cardHeight);

  const gridTemplate = $derived(
    visibleColumns.map((c) => c.width ?? 'minmax(80px, 1fr)').join(' '),
  );

  function toggleSort(column: Column<Row>) {
    if (!column.compare) return;
    if (sortKey === column.key) {
      sortDescending = !sortDescending;
    } else {
      sortKey = column.key;
      sortDescending = false;
    }
  }

  function alignToFlex(align: 'left' | 'right' | 'center' | undefined) {
    if (align === 'right') return 'flex-end';
    if (align === 'center') return 'center';
    return 'flex-start';
  }

  function measure(node: HTMLDivElement) {
    const read = () => {
      viewportHeight = node.clientHeight;
      viewportWidth = node.clientWidth;
      const declared = getComputedStyle(node).getPropertyValue('--row-height');
      const parsed = parseFloat(declared);
      if (!Number.isNaN(parsed) && parsed > 0) rowHeight = parsed;
    };
    read();
    const observer = new ResizeObserver(read);
    observer.observe(node);
    return { destroy: () => observer.disconnect() };
  }
</script>

<div class="table" class:narrow>
  {#if !narrow}
    <div class="head" style:grid-template-columns={gridTemplate}>
      {#each visibleColumns as column (column.key)}
        <button
          class="th"
          class:sortable={!!column.compare}
          class:sorted={sortKey === column.key}
          style:text-align={column.align ?? 'left'}
          title={column.tooltip}
          onclick={() => toggleSort(column)}
        >
          {column.label}{#if sortKey === column.key}<span
              class="caret"
              class:up={sortDescending}><Icon name="expand" size={11} /></span>{/if}
        </button>
      {/each}
    </div>
  {/if}

  <div
    class="viewport"
    use:measure
    onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}
  >
    {#if sorted.length === 0}
      <p class="empty">{empty}</p>
    {:else}
      <div class="spacer" style:height="{totalHeight}px">
        <div class="window" style:transform="translateY({topPad}px)">
          {#each window_ as row, index (row.id)}
            <div
              class="row"
              class:odd={(firstVisible + index) % 2 === 1}
              class:selected={row.id === selectedId}
              style:grid-template-columns={narrow ? '1fr' : gridTemplate}
              style:height="{cardHeight}px"
              role="button"
              tabindex="0"
              onclick={() => onselect?.(row)}
              ondblclick={() => onactivate?.(row)}
              onkeydown={(e) => {
                if (e.key === 'Enter') onactivate?.(row);
                if (e.key === ' ') {
                  e.preventDefault();
                  onselect?.(row);
                }
              }}
            >
              {#if narrow}
                <div class="card">
                  <div class="card-line primary">
                    {#each visibleColumns.filter((c) => (c.priority ?? 'secondary') === 'primary') as column (column.key)}
                      <span class="card-cell">{@render cell(row, column)}</span>
                    {/each}
                  </div>
                  <div class="card-line secondary">
                    {#each visibleColumns.filter((c) => (c.priority ?? 'secondary') !== 'primary') as column (column.key)}
                      <span class="card-cell"
                        ><span class="card-label">{column.label}</span>{@render cell(row, column)}</span
                      >
                    {/each}
                  </div>
                </div>
              {:else}
                {#each visibleColumns as column (column.key)}
                  <div class="td" style:justify-content={alignToFlex(column.align)}>
                    {@render cell(row, column)}
                  </div>
                {/each}
              {/if}
            </div>
          {/each}
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .table {
    display: flex;
    flex-direction: column;
    min-height: 0;
    height: 100%;
    background: var(--bg-panel);
    border: 1px solid var(--line);
  }

  .head {
    display: grid;
    height: var(--header-height);
    background: var(--bg-chrome);
    color: var(--fg-chrome);
    font-size: var(--text-sm);
    font-weight: 600;
    flex: none;
  }

  .th {
    display: flex;
    align-items: center;
    padding: 0 var(--space-4);
    background: none;
    border: none;
    border-right: 1px solid var(--line-chrome);
    cursor: default;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .th.sortable {
    cursor: pointer;
  }
  .th.sortable:hover {
    background: var(--bg-chrome-hover);
  }
  .th.sorted {
    color: #fff;
  }
  /* The sort caret points down for ascending and flips for descending, so
     the direction is legible without reading a label. */
  .caret {
    display: inline-flex;
    margin-left: var(--space-2);
    vertical-align: middle;
  }
  .caret.up {
    transform: rotate(180deg);
  }

  .viewport {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    /* Momentum scrolling matters a lot on a long fleet list. */
    -webkit-overflow-scrolling: touch;
  }

  .spacer {
    position: relative;
  }

  .window {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    will-change: transform;
  }

  .row {
    display: grid;
    align-items: center;
    background: var(--bg-row);
    border-bottom: 1px solid var(--line);
    font-size: var(--text-base);
    cursor: default;
  }
  .row.odd {
    background: var(--bg-row-alt);
  }
  .row:hover {
    background: var(--bg-row-hover);
  }
  .row.selected {
    background: var(--bg-row-selected);
  }

  .td {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: 0 var(--space-4);
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  /* --- card mode (narrow viewports) --- */
  .card {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: var(--space-1);
    padding: var(--space-2) var(--space-4);
    height: 100%;
    overflow: hidden;
  }
  .card-line {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    overflow: hidden;
    white-space: nowrap;
  }
  .card-line.primary {
    font-weight: 600;
    font-size: var(--text-md);
  }
  .card-line.secondary {
    color: var(--fg-muted);
    font-size: var(--text-sm);
    gap: var(--space-5);
  }
  .card-cell {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }
  .card-label {
    color: var(--fg-faint);
    font-size: var(--text-xs);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .empty {
    margin: 0;
    padding: var(--space-7);
    text-align: center;
    color: var(--fg-faint);
  }
</style>
