<script lang="ts">
  /*
   * The aircraft market. Rows are content, not world state, so they never
   * change during a campaign — but affordability does, which is why the buy
   * button reads the current balance rather than trusting the player to.
   */
  import type { Game } from '../lib/game.svelte';
  import { money } from '../lib/game.svelte';
  import type { AircraftTypeView } from '../lib/bridge/generated/AircraftTypeView';
  import DataTable, { type Column } from '../lib/design/DataTable.svelte';
  import StatChip from '../lib/design/StatChip.svelte';
  import Aircraft from '../lib/art/Aircraft.svelte';

  interface Props {
    game: Game;
  }

  let { game }: Props = $props();

  const types = $derived(game.catalog?.aircraftTypes ?? []);
  const cash = $derived(game.snapshot?.cash ?? 0);

  const columns: Column<AircraftTypeView & { id: string }>[] = [
    // The drawing carries the one comparison the numbers make hardest: how
    // big this aircraft actually is. All five share a drawing box, so the
    // column is a size chart as much as decoration.
    { key: 'art', label: '', width: '68px', priority: 'primary' },
    { key: 'name', label: 'Muster', width: 'minmax(160px, 1.4fr)', priority: 'primary', compare: (a, b) => a.name.localeCompare(b.name) },
    { key: 'seats', label: 'Sitze', width: '80px', align: 'right', priority: 'primary', compare: (a, b) => a.seats - b.seats },
    { key: 'range', label: 'Reichweite', width: '110px', align: 'right', priority: 'secondary', compare: (a, b) => a.rangeKm - b.rangeKm },
    { key: 'mtow', label: 'Gewicht', width: '100px', align: 'right', priority: 'detail', compare: (a, b) => a.mtowT - b.mtowT, tooltip: 'Maximales Startgewicht. Flughafengebühren werden je Tonne berechnet, ein schwereres Muster kostet also mehr pro Start.' },
    { key: 'cruise', label: 'Geschw.', width: '100px', align: 'right', priority: 'detail', compare: (a, b) => a.cruiseKmh - b.cruiseKmh },
    { key: 'runway', label: 'Piste', width: '90px', align: 'right', priority: 'detail', compare: (a, b) => a.minRunwayM - b.minRunwayM, tooltip: 'Mindestens benötigte Pistenlänge. Kürzere Flughäfen kann das Muster nicht anfliegen.' },
    { key: 'turnaround', label: 'Abfertigung', width: '110px', align: 'right', priority: 'detail', compare: (a, b) => a.turnaroundMin - b.turnaroundMin },
    { key: 'price', label: 'Listenpreis', width: '130px', align: 'right', priority: 'primary', compare: (a, b) => a.price - b.price },
    { key: 'buy', label: '', width: '110px', align: 'right', priority: 'primary' },
  ];
</script>

<div class="screen">
  <div class="bar">
    <span>Verfügbares Kapital</span>
    <b class="num" class:negative={cash < 0}>{money(cash)}</b>
  </div>

  <div class="table-wrap">
    <DataTable rows={types} {columns} empty="Kein Katalog geladen.">
      {#snippet cell(row, column)}
        {#if column.key === 'art'}
          <Aircraft typeId={row.id} seats={row.seats} width={64} detail="inline" />
        {:else if column.key === 'name'}
          <b>{row.name}</b>
        {:else if column.key === 'seats'}
          <span class="num">{row.seats}</span>
        {:else if column.key === 'range'}
          <span class="num">{row.rangeKm.toFixed(0)} km</span>
        {:else if column.key === 'mtow'}
          <span class="num">{row.mtowT.toFixed(0)} t</span>
        {:else if column.key === 'cruise'}
          <span class="num">{row.cruiseKmh.toFixed(0)} km/h</span>
        {:else if column.key === 'runway'}
          <span class="num">{row.minRunwayM} m</span>
        {:else if column.key === 'turnaround'}
          <span class="num">{row.turnaroundMin} min</span>
        {:else if column.key === 'price'}
          <StatChip value={money(row.price)} tone={row.price <= cash ? 'good' : 'bad'} />
        {:else if column.key === 'buy'}
          <button
            class="buy"
            disabled={row.price > cash}
            onclick={() => game.send({ kind: 'buyAircraft', typeId: row.id })}
          >
            Kaufen
          </button>
        {/if}
      {/snippet}
    </DataTable>
  </div>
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
    gap: var(--space-4);
    flex: none;
    padding: var(--space-3) var(--space-4);
    background: var(--bg-panel);
    border: 1px solid var(--line);
    font-size: var(--text-sm);
    color: var(--fg-muted);
  }

  .bar b {
    font-size: var(--text-lg);
    color: var(--fg);
  }

  .table-wrap {
    flex: 1;
    min-height: 0;
  }

  .buy {
    min-height: calc(var(--hit-target) - 4px);
    padding: 0 var(--space-4);
    background: var(--bg-chrome);
    color: #fff;
    border: none;
    border-radius: var(--radius);
    cursor: pointer;
    font-size: var(--text-sm);
    font-weight: 600;
  }

  .buy:disabled {
    background: var(--line);
    color: var(--fg-faint);
    cursor: not-allowed;
  }

  .negative {
    color: var(--money-negative);
  }
</style>
