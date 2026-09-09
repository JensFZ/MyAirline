<script lang="ts">
  /*
   * Airport capacity, and the one thing an airline can do about it.
   *
   * Every airport has a finite number of movements a day, and a round trip
   * takes two at each end. Until this screen existed the player could see the
   * consequence — a refused route — without ever seeing the cause.
   *
   * A gate reserves movements the airport already has so a rival cannot take
   * them first. It creates no capacity, and it cannot be leased out from under
   * an airline that is already flying, so it only helps ahead of time. That is
   * the honest shape of the lever and the screen says so rather than implying
   * a full airport can be bought into.
   */
  import type { Game } from '../lib/game.svelte';
  import { money } from '../lib/game.svelte';
  import DataTable, { type Column } from '../lib/design/DataTable.svelte';
  import MiniBar from '../lib/design/MiniBar.svelte';
  import StatChip from '../lib/design/StatChip.svelte';
  import Icon from '../lib/art/Icon.svelte';

  interface Props {
    game: Game;
  }

  let { game }: Props = $props();

  const snap = $derived(game.snapshot);
  const catalog = $derived(new Map((game.catalog?.airports ?? []).map((a) => [a.code, a])));

  const rows = $derived(
    (snap?.airports ?? []).map((airport) => {
      const def = catalog.get(airport.code);
      return {
        ...airport,
        id: airport.code,
        city: def?.city ?? airport.code,
        catchment: def?.catchment ?? 0,
        load: airport.capacity === 0 ? 0 : airport.used / airport.capacity,
        base: airport.code === snap?.homeBase,
      };
    }),
  );

  const held = $derived(rows.filter((a) => a.gates > 0));
  const dailyGateCost = $derived(held.reduce((sum, a) => sum + a.gates * a.gateDailyCost, 0));
  const cash = $derived(snap?.cash ?? 0);

  function lease(airport: string, count: number) {
    game.send({ kind: 'leaseGates', airport, count });
  }

  function release(airport: string, count: number) {
    game.send({ kind: 'releaseGates', airport, count });
  }

  const columns: Column<(typeof rows)[number]>[] = [
    { key: 'airport', label: 'Flughafen', width: 'minmax(160px, 1.3fr)', priority: 'primary', compare: (a, b) => a.code.localeCompare(b.code) },
    { key: 'load', label: 'Auslastung', width: '190px', priority: 'primary', compare: (a, b) => a.load - b.load, tooltip: 'Bewegungen aller Airlines gegen die Kapazität des Flughafens. Ein Umlauf sind zwei Bewegungen an jedem Ende.' },
    { key: 'mine', label: 'davon du', width: '100px', align: 'right', priority: 'secondary', compare: (a, b) => a.mine - b.mine },
    { key: 'gates', label: 'Gates', width: '90px', align: 'right', priority: 'primary', compare: (a, b) => a.gates - b.gates, tooltip: 'Reservierte Bewegungen. Ein Gate schafft keine Kapazität, es hält vorhandene für dich frei.' },
    { key: 'cost', label: 'Miete/Tag', width: '110px', align: 'right', priority: 'detail', compare: (a, b) => a.gates * a.gateDailyCost - b.gates * b.gateDailyCost },
    { key: 'actions', label: '', width: '190px', align: 'right', priority: 'primary' },
  ];
</script>

<div class="screen">
  <div class="bar">
    <span>
      {held.length} Flughäfen mit Gates ·
      <b class="num">{money(dailyGateCost)}</b> Miete pro Tag
    </span>
    <span class="dim">
      Ein Gate reserviert Bewegungen — es schafft keine.
    </span>
  </div>

  <div class="table-wrap">
    <DataTable {rows} {columns} empty="Kein Flughafenkatalog geladen.">
      {#snippet cell(row, column)}
        {#if column.key === 'airport'}
          <span class="who">
            {#if row.base}<Icon name="airport" size={14} />{/if}
            <b>{row.code}</b>
            <span class="dim">{row.city}</span>
          </span>
        {:else if column.key === 'load'}
          <!-- The bar stays neutral and the chip carries the judgement, with
               `invert` because a full airport is bad news: MiniBar's automatic
               colouring reads high as good, which is right for a load factor
               and exactly wrong for an apron. -->
          <span class="load">
            <MiniBar value={row.load} label={`${row.used}/${row.capacity}`} tone="neutral" />
            <StatChip value={`${Math.round(row.load * 100)}%`} score={row.load} invert />
          </span>
        {:else if column.key === 'mine'}
          <span class="num" class:dim={row.mine === 0}>{row.mine}</span>
        {:else if column.key === 'gates'}
          {#if row.gates > 0}
            <StatChip value={`${row.gates} · ${row.reserved}`} tone="good" />
          {:else}
            <span class="num dim">—</span>
          {/if}
        {:else if column.key === 'cost'}
          <span class="num" class:dim={row.gates === 0}>
            {row.gates === 0 ? '—' : money(row.gates * row.gateDailyCost)}
          </span>
        {:else if column.key === 'actions'}
          <span class="actions">
            {#if row.leasable > 0}
              <button
                onclick={() => lease(row.code, 1)}
                disabled={row.gateSetupCost > cash}
                title={`Einmalig ${money(row.gateSetupCost)}, danach ${money(row.gateDailyCost)} pro Tag · ${row.leasable} verfügbar`}
              >
                <Icon name="plus" size={13} /> Gate
              </button>
            {:else}
              <span class="dim none">kein Platz</span>
            {/if}
            <button
              onclick={() => release(row.code, 1)}
              disabled={row.gates === 0}
              title="Gate zurückgeben. Die Einrichtungskosten werden nicht erstattet."
            >
              <Icon name="minus" size={13} />
            </button>
          </span>
        {/if}
      {/snippet}
    </DataTable>
  </div>

  <p class="footnote">
    Ein Gate kann keiner Airline weggenommen werden, die schon fliegt — an einem
    vollen Flughafen ist nichts mehr zu holen. Der Hebel wirkt vorher, nicht
    danach.
  </p>
</div>

<style>
  .screen {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4);
    height: 100%;
    min-height: 0;
  }

  .bar {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-4);
    flex: none;
    padding: var(--space-3) var(--space-4);
    background: var(--bg-panel);
    border: 1px solid var(--line);
    font-size: var(--text-sm);
  }

  .table-wrap {
    flex: 1;
    min-height: 0;
  }

  .load {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .who {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .who .dim {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dim {
    color: var(--fg-muted);
  }

  .actions {
    display: inline-flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-2);
  }

  .actions button {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: calc(var(--hit-target) - 6px);
    padding: 0 var(--space-3);
    background: var(--bg-panel-alt);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    cursor: pointer;
    color: var(--fg);
    font-size: var(--text-sm);
  }

  .actions button:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .none {
    font-size: var(--text-xs);
  }

  .footnote {
    flex: none;
    margin: 0;
    font-size: var(--text-xs);
    color: var(--fg-muted);
  }
</style>
