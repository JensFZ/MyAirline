<script lang="ts">
  /*
   * The rivals.
   *
   * The competition AI has been running since M4 - four personalities that
   * price, expand and retreat differently - and until now the player met it as
   * a number in the route list and eight rows in the live view's standings.
   * This is where it becomes something to answer: who they are, what their
   * strategy actually does, and how many of your routes they are sitting on.
   */
  import type { Game } from '../lib/game.svelte';
  import type { CompetitorView } from '../lib/bridge/generated/CompetitorView';
  import DataTable, { type Column } from '../lib/design/DataTable.svelte';
  import InspectorPanel from '../lib/design/InspectorPanel.svelte';
  import StatChip from '../lib/design/StatChip.svelte';
  import MiniBar from '../lib/design/MiniBar.svelte';
  import Crest from '../lib/art/Crest.svelte';
  import Portrait from '../lib/art/Portrait.svelte';
  import { profileFor } from '../lib/art/portraits';

  interface Props {
    game: Game;
  }

  let { game }: Props = $props();

  let selectedName = $state<string | null>(null);

  const snap = $derived(game.snapshot);

  /** The rivals plus the player, so a share is read against the whole market
   *  rather than against the rivals alone. The player's row is marked and is
   *  not selectable - there is nothing to learn about yourself here. */
  const rows = $derived.by(() => {
    const rivals = snap?.competitors ?? [];
    const total =
      rivals.reduce((sum, c) => sum + c.passengersYesterday, 0) + (snap?.today.passengers ?? 0);
    const you: CompetitorView & { id: string; you: boolean } = {
      id: '__you',
      you: true,
      name: snap?.airlineName ?? '',
      personality: 'You',
      base: snap?.homeBase ?? '',
      reputation: snap?.reputation ?? 0,
      brand: snap?.brand ?? 0,
      routes: snap?.routes.filter((r) => r.active).length ?? 0,
      passengersYesterday: snap?.today.passengers ?? 0,
      marketShare: total === 0 ? 0 : (snap?.today.passengers ?? 0) / total,
      bankrupt: false,
      contestedRoutes: 0,
    };
    return [you, ...rivals.map((c) => ({ ...c, id: c.name, you: false }))].sort(
      (a, b) => b.marketShare - a.marketShare,
    );
  });

  const selected = $derived(rows.find((r) => r.id === selectedName && !r.you) ?? null);
  const profile = $derived(selected ? profileFor(selected.personality) : null);

  /** How many of the player's routes have any rival on them at all. Not the
   *  sum of the per-rival numbers: two rivals on one route is one contested
   *  route, and adding them would double-count. */
  const contestedTotal = $derived(
    (snap?.routes ?? []).filter((r) => r.active && r.competingOffers > 0).length,
  );
  const activeRoutes = $derived((snap?.routes ?? []).filter((r) => r.active).length);

  const columns: Column<(typeof rows)[number]>[] = [
    { key: 'name', label: 'Gesellschaft', width: 'minmax(170px, 1.4fr)', priority: 'primary', compare: (a, b) => a.name.localeCompare(b.name) },
    { key: 'personality', label: 'Strategie', width: '130px', priority: 'primary' },
    { key: 'base', label: 'Basis', width: '80px', priority: 'detail', compare: (a, b) => a.base.localeCompare(b.base) },
    { key: 'routes', label: 'Strecken', width: '90px', align: 'right', priority: 'secondary', compare: (a, b) => a.routes - b.routes },
    { key: 'contested', label: 'gegen dich', width: '110px', align: 'right', priority: 'primary', compare: (a, b) => a.contestedRoutes - b.contestedRoutes, tooltip: 'Auf so vielen deiner aktiven Strecken fliegt diese Gesellschaft ebenfalls. Die Richtung zählt nicht: EDDH–EDDF ist dieselbe Strecke wie EDDF–EDDH.' },
    { key: 'reputation', label: 'Ruf', width: '120px', priority: 'detail', compare: (a, b) => a.reputation - b.reputation },
    { key: 'share', label: 'Marktanteil', width: '120px', align: 'right', priority: 'primary', compare: (a, b) => a.marketShare - b.marketShare },
  ];
</script>

<div class="screen">
  <div class="list">
    <div class="bar">
      <span>
        {activeRoutes} eigene Strecken · <b class:warn={contestedTotal > 0}>{contestedTotal}</b>
        umkämpft
      </span>
      <span class="dim">Marktanteile nach den Passagieren von gestern</span>
    </div>

    <DataTable
      {rows}
      {columns}
      selectedId={selectedName}
      onselect={(row) => (selectedName = row.you ? null : row.id)}
      empty="Noch keine Konkurrenz im Markt."
    >
      {#snippet cell(row, column)}
        {#if column.key === 'name'}
          <span class="who" class:gone={row.bankrupt}>
            <Crest name={row.name} size={18} />
            <b>{row.name}</b>
            {#if row.you}<span class="badge">du</span>{/if}
          </span>
        {:else if column.key === 'personality'}
          {#if row.you}
            <span class="dim">—</span>
          {:else}
            <span class="dim">{profileFor(row.personality).label}</span>
          {/if}
        {:else if column.key === 'base'}
          <span class="num">{row.base}</span>
        {:else if column.key === 'routes'}
          <span class="num">{row.bankrupt ? '—' : row.routes}</span>
        {:else if column.key === 'contested'}
          {#if row.you}
            <span class="dim">—</span>
          {:else if row.contestedRoutes > 0}
            <StatChip value={String(row.contestedRoutes)} tone="bad" />
          {:else}
            <span class="dim num">0</span>
          {/if}
        {:else if column.key === 'reputation'}
          <MiniBar value={row.reputation / 100} label={row.reputation.toFixed(0)} />
        {:else if column.key === 'share'}
          <span class="num">{(row.marketShare * 100).toFixed(1)} %</span>
        {/if}
      {/snippet}
    </DataTable>
  </div>

  {#if selected && profile}
    <InspectorPanel
      title={selected.name}
      subtitle={profile.label}
      open={true}
      onclose={() => (selectedName = null)}
    >
      <div class="head">
        <Portrait name={selected.name} size={104} faded={selected.bankrupt} />
        <div class="identity">
          <Crest name={selected.name} size={40} />
          <p class="summary">{profile.summary}</p>
        </div>
      </div>

      {#if selected.bankrupt}
        <p class="gone-note">Diese Gesellschaft ist insolvent und fliegt nicht mehr.</p>
      {/if}

      <dl class="facts">
        <dt>Preislage</dt>
        <dd>{profile.pricing}</dd>
        <dt>Heimatbasis</dt>
        <dd class="num">{selected.base}</dd>
        <dt>Strecken</dt>
        <dd class="num">{selected.routes}</dd>
        <dt>Gegen dich</dt>
        <dd>
          {#if selected.contestedRoutes > 0}
            <StatChip value={`${selected.contestedRoutes} Strecken`} tone="bad" />
          {:else}
            <span class="dim">Keine gemeinsame Strecke</span>
          {/if}
        </dd>
        <dt>Ruf</dt>
        <dd><MiniBar value={selected.reputation / 100} label={selected.reputation.toFixed(1)} /></dd>
        <dt>Passagiere gestern</dt>
        <dd class="num">{selected.passengersYesterday.toLocaleString('de-DE')}</dd>
        <dt>Marktanteil</dt>
        <dd class="num">{(selected.marketShare * 100).toFixed(1)} %</dd>
      </dl>
    </InspectorPanel>
  {/if}
</div>

<style>
  .screen {
    display: flex;
    height: 100%;
    min-height: 0;
  }

  .list {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
  }

  .bar {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-4);
    flex: none;
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--line);
    background: var(--bg-panel);
    font-size: var(--text-sm);
  }

  .warn {
    color: var(--value-bad);
  }

  .who {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
  }

  .who.gone {
    opacity: 0.5;
  }

  .who b {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .badge {
    padding: 0 var(--space-2);
    border-radius: 8px;
    background: var(--highlight);
    color: #24221a;
    font-size: var(--text-xs);
    font-weight: 700;
  }

  .dim {
    color: var(--fg-muted);
  }

  .head {
    display: flex;
    gap: var(--space-4);
    margin-bottom: var(--space-5);
  }

  .identity {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .summary {
    margin: 0;
    font-size: var(--text-sm);
    line-height: 1.45;
    color: var(--fg-muted);
  }

  .gone-note {
    margin: 0 0 var(--space-4);
    padding: var(--space-3);
    background: var(--value-bad-bg, #fbe4e2);
    border-left: 3px solid var(--value-bad);
    font-size: var(--text-sm);
  }

  .facts {
    display: grid;
    grid-template-columns: 118px 1fr;
    gap: var(--space-3) var(--space-4);
    margin: 0;
    align-items: center;
  }

  .facts dt {
    font-size: var(--text-sm);
    color: var(--fg-muted);
  }

  .facts dd {
    margin: 0;
  }
</style>
