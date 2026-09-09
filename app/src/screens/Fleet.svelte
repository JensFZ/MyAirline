<script lang="ts">
  /*
   * The fleet list: the densest screen in the game so far, and the one the
   * DataTable was shaped for. Master-detail on wide viewports, list plus
   * pushed detail screen on narrow ones.
   */
  import type { Game } from '../lib/game.svelte';
  import { money } from '../lib/game.svelte';
  import type { AircraftView } from '../lib/bridge/generated/AircraftView';
  import DataTable, { type Column } from '../lib/design/DataTable.svelte';
  import StatChip from '../lib/design/StatChip.svelte';
  import MiniBar from '../lib/design/MiniBar.svelte';
  import InspectorPanel from '../lib/design/InspectorPanel.svelte';
  import Aircraft from '../lib/art/Aircraft.svelte';
  import Icon from '../lib/art/Icon.svelte';

  interface Props {
    game: Game;
  }

  let { game }: Props = $props();

  let selectedId = $state<string | null>(null);

  const snap = $derived(game.snapshot);
  const aircraft = $derived(snap?.aircraft ?? []);
  const selected = $derived(aircraft.find((a) => a.id === selectedId) ?? null);
  const routes = $derived(snap?.routes ?? []);

  function routeLabel(routeId: string | null): string {
    if (!routeId) return '—';
    const route = routes.find((r) => r.id === routeId);
    return route ? `${route.origin} – ${route.destination}` : '—';
  }

  /* Whether the selected aircraft would be looked after in-house: it is
     standing where the airline built bays and one of them is free. Worked out
     here from the airport list rather than sent per aircraft - the snapshot
     already carries every airport, and the answer is two subtractions. */
  const inHouse = $derived.by(() => {
    if (!selected) return false;
    const airport = (snap?.airports ?? []).find((a) => a.code === selected.location);
    return !!airport && airport.hangarBays > airport.baysInUse;
  });

  const STATUS_LABELS: Record<string, string> = {
    idle: 'Am Boden',
    inFlight: 'Im Flug',
    turnaround: 'Abfertigung',
    maintenance: 'Wartung',
  };

  /* Where the drawing starts warning rather than just fading. Well above the
   * 25 % floor at which the simulation refuses to let an aircraft depart, so
   * the badge is a prompt to act and not a report that it is already too
   * late. The same 45 % at which a base takes an aircraft in by itself, so the
   * badge and the hangar agree about when something is due. */
  const WARN_CONDITION = 45;

  const columns: Column<AircraftView>[] = [
    { key: 'art', label: '', width: '60px', priority: 'primary' },
    { key: 'registration', label: 'Kennung', width: '110px', priority: 'primary', compare: (a, b) => a.registration.localeCompare(b.registration) },
    { key: 'type', label: 'Typ', width: '90px', priority: 'primary', compare: (a, b) => a.typeId.localeCompare(b.typeId) },
    { key: 'seats', label: 'Sitze', width: '70px', align: 'right', priority: 'secondary', compare: (a, b) => a.seats - b.seats, tooltip: 'Sitzplätze in der aktuellen Kabinenkonfiguration.' },
    { key: 'condition', label: 'Zustand', width: '140px', priority: 'primary', compare: (a, b) => a.condition - b.condition, tooltip: 'Fällt mit jedem Flug. Unter 25 % darf die Maschine nicht mehr starten.' },
    { key: 'status', label: 'Status', width: '130px', priority: 'secondary' },
    { key: 'location', label: 'Standort', width: '90px', priority: 'secondary', compare: (a, b) => a.location.localeCompare(b.location) },
    { key: 'route', label: 'Strecke', width: 'minmax(120px, 1fr)', priority: 'detail' },
  ];
</script>

<div class="screen">
  <div class="list">
    <DataTable
      rows={aircraft}
      {columns}
      {selectedId}
      onselect={(row) => (selectedId = row.id)}
      empty="Noch keine Flugzeuge. Im Flugzeugmarkt lässt sich das ändern."
    >
      {#snippet cell(row, column)}
        {#if column.key === 'art'}
          <span class="art">
            <Aircraft
              typeId={row.typeId}
              seats={row.seats}
              width={56}
              detail="inline"
              airline={snap?.airlineName}
              condition={row.condition}
            />
            {#if row.condition < WARN_CONDITION}
              <span class="wrench" title="Wartung fällig"><Icon name="maintenance" size={11} /></span>
            {/if}
          </span>
        {:else if column.key === 'registration'}
          <b>{row.registration}</b>
        {:else if column.key === 'type'}
          {row.typeId}
        {:else if column.key === 'seats'}
          <span class="num">{row.seats}</span>
        {:else if column.key === 'condition'}
          <MiniBar value={row.condition / 100} label={`${row.condition.toFixed(0)}%`} />
        {:else if column.key === 'status'}
          <StatChip
            value={STATUS_LABELS[row.status] ?? row.status}
            tone={row.status === 'maintenance' ? 'poor' : row.status === 'idle' ? 'ok' : 'good'}
          />
        {:else if column.key === 'location'}
          {row.location}
        {:else if column.key === 'route'}
          {routeLabel(row.routeId)}
        {/if}
      {/snippet}
    </DataTable>
  </div>

  {#if selected}
    <InspectorPanel
      title={selected.registration}
      subtitle={selected.typeId}
      open={true}
      onclose={() => (selectedId = null)}
    >
      <div class="portrait">
        <Aircraft
          typeId={selected.typeId}
          seats={selected.seats}
          width={240}
          detail="hero"
          airline={snap?.airlineName}
          condition={selected.condition}
          title={`${selected.registration}, ${selected.typeId}`}
        />
        {#if selected.condition < WARN_CONDITION}
          <span class="wear-note">
            <Icon name="maintenance" size={13} />
            Wartung fällig — unter 25 % darf die Maschine nicht mehr starten.
          </span>
        {/if}
      </div>

      <dl class="facts">
        <dt>Sitze</dt>
        <dd class="num">{selected.seats}</dd>
        <dt>Zustand</dt>
        <dd><MiniBar value={selected.condition / 100} label={`${selected.condition.toFixed(1)}%`} /></dd>
        <dt>Standort</dt>
        <dd>{selected.location}</dd>
        <dt>Status</dt>
        <dd>
          {STATUS_LABELS[selected.status] ?? selected.status}
          {#if selected.statusMinutes > 0}<span class="dim"> · noch {selected.statusMinutes} min</span>{/if}
        </dd>
        <dt>Strecke</dt>
        <dd>{routeLabel(selected.routeId)}</dd>
      </dl>

      <h4>Streckenzuweisung</h4>
      {#if routes.length === 0}
        <p class="dim">Erst eine Strecke eröffnen.</p>
      {:else}
        <div class="assign">
          {#each routes as route (route.id)}
            <button
              class="assign-btn"
              class:current={selected.routeId === route.id}
              disabled={selected.status !== 'idle'}
              onclick={() =>
                game.send({ kind: 'assignAircraft', aircraftId: selected.id, routeId: route.id })}
            >
              {route.origin} – {route.destination}
              <span class="dim num">{money(route.price)}</span>
            </button>
          {/each}
          {#if selected.routeId}
            <button
              class="assign-btn clear"
              onclick={() => game.send({ kind: 'unassignAircraft', aircraftId: selected.id })}
            >
              Zuweisung aufheben
            </button>
          {/if}
        </div>
        {#if selected.status !== 'idle'}
          <p class="dim">Zuweisung ist nur möglich, solange die Maschine am Boden steht.</p>
        {/if}
      {/if}

      <h4>Aktionen</h4>
      <div class="actions">
        <button
          class="action"
          disabled={selected.status !== 'idle'}
          title={inHouse
            ? 'Eigene Werft am Standort: billiger und schneller als eingekauft.'
            : 'Wird eingekauft — am Standort steht kein freier eigener Wartungsplatz.'}
          onclick={() => game.send({ kind: 'sendToMaintenance', aircraftId: selected.id })}
        >
          In die Wartung{inHouse ? ' (eigene Werft)' : ''}
        </button>
        <button
          class="action danger"
          disabled={selected.status !== 'idle'}
          onclick={() => {
            game.send({ kind: 'sellAircraft', aircraftId: selected.id });
            selectedId = null;
          }}
        >
          Verkaufen
        </button>
      </div>
    </InspectorPanel>
  {/if}
</div>

<style>
  .screen {
    display: flex;
    gap: var(--space-4);
    padding: var(--space-4);
    height: 100%;
    min-height: 0;
  }

  .list {
    flex: 1;
    min-width: 0;
    min-height: 0;
  }

  /* A worn aircraft's paint goes flat; below a threshold it also gets a
     wrench, because fading alone is easy to miss in a list. */
  .art {
    position: relative;
    display: inline-flex;
  }

  .wrench {
    position: absolute;
    right: -3px;
    bottom: -2px;
    display: flex;
    padding: 1px;
    border-radius: 50%;
    background: var(--value-poor-bg);
    color: var(--value-poor);
  }

  .wear-note {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-top: var(--space-2);
    padding: 0 var(--space-3);
    font-size: var(--text-xs);
    color: var(--value-poor);
    text-align: center;
  }

  /* The aircraft sits on its own ground rather than on the panel, so the
     cream fuselage does not disappear into the panel's cream. */
  .portrait {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: var(--space-3) 0;
    margin-bottom: var(--space-4);
    background: var(--bg-panel-alt);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }

  .facts {
    display: grid;
    grid-template-columns: 84px 1fr;
    gap: var(--space-3) var(--space-4);
    margin: 0 0 var(--space-5);
    align-items: center;
  }

  .facts dt {
    color: var(--fg-muted);
    font-size: var(--text-sm);
  }

  .facts dd {
    margin: 0;
  }

  h4 {
    margin: var(--space-5) 0 var(--space-3);
    font-size: var(--text-sm);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--fg-muted);
    border-bottom: 1px solid var(--line);
    padding-bottom: var(--space-2);
  }

  .assign,
  .actions {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .assign-btn,
  .action {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    min-height: var(--hit-target);
    padding: var(--space-2) var(--space-4);
    background: #fff;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    text-align: left;
    cursor: pointer;
    font-size: var(--text-base);
  }

  .assign-btn:hover:not(:disabled),
  .action:hover:not(:disabled) {
    background: var(--bg-row-hover);
  }

  .assign-btn.current {
    background: var(--bg-row-selected);
    font-weight: 600;
  }

  .assign-btn.clear {
    color: var(--fg-muted);
  }

  .action {
    justify-content: center;
  }

  .action.danger {
    color: var(--accent);
    border-color: var(--accent);
  }

  button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .dim {
    color: var(--fg-faint);
    font-size: var(--text-sm);
  }
</style>
