<script lang="ts">
  /*
   * The route network: what the airline sells. Opening a route is the single
   * most consequential decision in the game, so the form states its cost
   * drivers (distance, fee, competition) before the player commits.
   */
  import type { Game } from '../lib/game.svelte';
  import { money } from '../lib/game.svelte';
  import type { RouteView } from '../lib/bridge/generated/RouteView';
  import DataTable, { type Column } from '../lib/design/DataTable.svelte';
  import StatChip from '../lib/design/StatChip.svelte';
  import InspectorPanel from '../lib/design/InspectorPanel.svelte';
  import Tooltip from '../lib/design/Tooltip.svelte';

  interface Props {
    game: Game;
  }

  let { game }: Props = $props();

  let selectedId = $state<string | null>(null);
  let showForm = $state(false);
  let origin = $state('');
  let destination = $state('');
  let price = $state(120);
  let frequency = $state(2);

  const snap = $derived(game.snapshot);
  const routes = $derived(snap?.routes ?? []);
  const airports = $derived(game.catalog?.airports ?? []);
  const selected = $derived(routes.find((r) => r.id === selectedId) ?? null);

  /* Airport capacity. A round trip takes two movements at each end - one
   * departure and one arrival - so the form can say whether the schedule fits
   * before the player commits to it, rather than after the core refuses it. */
  const slots = $derived(new Map((snap?.airports ?? []).map((a) => [a.code, a])));

  function room(code: string): number {
    const airport = slots.get(code.toUpperCase());
    return airport ? airport.capacity - airport.used : 0;
  }

  const needed = $derived(frequency * 2);
  const blocked = $derived.by(() => {
    for (const code of [origin, destination]) {
      const airport = slots.get(code.toUpperCase());
      if (!airport) continue;
      if (needed > airport.capacity - airport.used) {
        return { code: airport.code, free: airport.capacity - airport.used };
      }
    }
    return null;
  });

  $effect(() => {
    // Default the origin to the home base the first time the catalog arrives.
    if (!origin && snap?.homeBase) origin = snap.homeBase;
  });

  const columns: Column<RouteView>[] = [
    { key: 'pair', label: 'Strecke', width: '150px', priority: 'primary', compare: (a, b) => (a.origin + a.destination).localeCompare(b.origin + b.destination) },
    { key: 'distance', label: 'Distanz', width: '100px', align: 'right', priority: 'secondary', compare: (a, b) => a.distanceKm - b.distanceKm },
    { key: 'price', label: 'Preis', width: '100px', align: 'right', priority: 'primary', compare: (a, b) => a.price - b.price, tooltip: 'Economy-Tarif. Der Nachfragemodell-Referenzpreis liegt bei rund 118 pro 1000 km.' },
    { key: 'frequency', label: 'Frequenz', width: '100px', align: 'right', priority: 'secondary', compare: (a, b) => a.dailyFrequency - b.dailyFrequency, tooltip: 'Umläufe pro Tag und Flugzeug. Höhere Frequenz zieht besonders Geschäftsreisende an.' },
    { key: 'aircraft', label: 'Flugzeuge', width: '110px', align: 'right', priority: 'primary', compare: (a, b) => a.assignedAircraft - b.assignedAircraft },
    { key: 'rivals', label: 'Konkurrenz', width: '150px', priority: 'primary', compare: (a, b) => a.competingOffers - b.competingOffers, tooltip: 'Andere Airlines auf derselben Städteverbindung und ihr Durchschnittspreis. Sie teilen sich dieselbe Nachfrage mit dir.' },
    { key: 'state', label: 'Status', width: 'minmax(90px, 1fr)', priority: 'detail' },
  ];

  function openRoute() {
    game.send({
      kind: 'openRoute',
      origin: origin.toUpperCase(),
      destination: destination.toUpperCase(),
      price,
      dailyFrequency: frequency,
    });
    showForm = false;
    destination = '';
  }
</script>

<div class="screen">
  <div class="list">
    <div class="toolbar">
      <button class="primary" onclick={() => (showForm = !showForm)}>
        {showForm ? 'Abbrechen' : '+ Strecke eröffnen'}
      </button>
      <span class="dim">{routes.length} Strecken · {airports.length} Flughäfen verfügbar</span>
    </div>

    {#if showForm}
      <form class="form" onsubmit={(e) => { e.preventDefault(); openRoute(); }}>
        <label>
          Von
          <input list="airports" bind:value={origin} placeholder="EDDF" maxlength="4" />
        </label>
        <label>
          Nach
          <input list="airports" bind:value={destination} placeholder="EDDH" maxlength="4" />
        </label>
        <label>
          Preis
          <input type="number" bind:value={price} min="1" max="100000" step="1" />
        </label>
        <label>
          <Tooltip text="Umläufe pro Tag je zugewiesenem Flugzeug. Ein Umlauf sind zwei Flüge, und jeder Flughafen zählt beide.">
            <span>Frequenz</span>
          </Tooltip>
          <input type="number" bind:value={frequency} min="1" max="24" />
        </label>
        <button class="primary" type="submit" disabled={blocked !== null}>Eröffnen</button>
        <p class="slots" class:full={blocked !== null}>
          {#if blocked}
            <b>{blocked.code} ist voll.</b>
            {needed} Bewegungen nötig, {blocked.free} frei.
          {:else if origin && destination}
            Slots: {origin.toUpperCase()} {room(origin)} frei · {destination.toUpperCase()}
            {room(destination)} frei · {needed} nötig
          {:else}
            Jeder Umlauf belegt zwei Bewegungen an beiden Flughäfen.
          {/if}
        </p>
        <datalist id="airports">
          {#each airports as airport (airport.code)}
            <option value={airport.code}>{airport.city} — {airport.name}</option>
          {/each}
        </datalist>
      </form>
    {/if}

    <div class="table-wrap">
      <DataTable
        rows={routes}
        {columns}
        {selectedId}
        onselect={(row) => (selectedId = row.id)}
        empty="Noch kein Streckennetz. Ohne Strecken fliegt nichts."
      >
        {#snippet cell(row, column)}
          {#if column.key === 'pair'}
            <b>{row.origin} – {row.destination}</b>
          {:else if column.key === 'distance'}
            <span class="num">{row.distanceKm.toFixed(0)} km</span>
          {:else if column.key === 'price'}
            <span class="num">{money(row.price)}</span>
          {:else if column.key === 'frequency'}
            <span class="num">{row.dailyFrequency}×</span>
          {:else if column.key === 'aircraft'}
            <StatChip value={row.assignedAircraft} tone={row.assignedAircraft === 0 ? 'bad' : 'good'} />
          {:else if column.key === 'rivals'}
            {#if row.competingOffers === 0}
              <span class="dim">allein</span>
            {:else}
              <StatChip
                value={row.competingOffers}
                tone={row.competingOffers >= 2 ? 'bad' : 'poor'}
              />
              {#if row.competingPrice !== null}
                <span class="num dim" class:undercut={row.competingPrice < row.price}>
                  ø {money(row.competingPrice)}
                </span>
              {/if}
            {/if}
          {:else if column.key === 'state'}
            {row.active ? 'Aktiv' : 'Ruht'}
          {/if}
        {/snippet}
      </DataTable>
    </div>
  </div>

  {#if selected}
    <InspectorPanel
      title={`${selected.origin} – ${selected.destination}`}
      subtitle={`${selected.distanceKm.toFixed(0)} km`}
      open={true}
      onclose={() => (selectedId = null)}
    >
      <label class="field">
        Preis
        <input
          type="number"
          value={selected.price}
          min="1"
          step="1"
          onchange={(e) =>
            game.send({
              kind: 'setRoutePrice',
              routeId: selected.id,
              price: Number(e.currentTarget.value),
            })}
        />
      </label>

      <label class="field">
        Frequenz pro Tag
        <input
          type="number"
          value={selected.dailyFrequency}
          min="1"
          max="24"
          onchange={(e) =>
            game.send({
              kind: 'setRouteFrequency',
              routeId: selected.id,
              dailyFrequency: Number(e.currentTarget.value),
            })}
        />
      </label>

      <p class="dim">
        {selected.assignedAircraft} Flugzeug(e) zugewiesen — geplant sind
        {selected.dailyFrequency * 2 * selected.assignedAircraft} Flüge pro Tag.
      </p>

      <h4>Wettbewerb</h4>
      {#if selected.competingOffers === 0}
        <p class="dim">Kein anderer Anbieter auf dieser Verbindung.</p>
      {:else}
        <p>
          {selected.competingOffers} weitere Airline(s) auf dieser Städteverbindung.
          {#if selected.competingPrice !== null}
            Durchschnittspreis <b class="num">{money(selected.competingPrice)}</b> —
            {#if selected.competingPrice < selected.price}
              du bist teurer.
            {:else}
              du bist günstiger.
            {/if}
          {/if}
        </p>
      {/if}

      <button
        class="danger"
        onclick={() => {
          game.send({ kind: 'closeRoute', routeId: selected.id });
          selectedId = null;
        }}
      >
        Strecke schließen
      </button>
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
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    flex: 1;
    min-width: 0;
    min-height: 0;
  }

  /* Capacity is a hard refusal in the core, so the form has to say so before
     the button is pressed rather than let the player find out from a toast. */
  .slots {
    grid-column: 1 / -1;
    margin: 0;
    font-size: var(--text-xs);
    color: var(--fg-muted);
  }

  .slots.full {
    color: var(--value-bad);
  }

  .table-wrap {
    flex: 1;
    min-height: 0;
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    flex: none;
  }

  .form {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-4);
    padding: var(--space-4);
    background: var(--bg-panel);
    border: 1px solid var(--line);
    flex: none;
  }

  label,
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    font-size: var(--text-sm);
    color: var(--fg-muted);
  }

  .field {
    margin-bottom: var(--space-4);
  }

  input {
    min-height: var(--hit-target);
    padding: 0 var(--space-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    background: #fff;
    font: inherit;
    font-size: var(--text-base);
    color: var(--fg);
    width: 110px;
  }

  .field input {
    width: 100%;
  }

  button {
    min-height: var(--hit-target);
    padding: 0 var(--space-5);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    background: #fff;
    cursor: pointer;
    font-size: var(--text-base);
  }

  button.primary {
    background: var(--bg-chrome);
    border-color: var(--bg-chrome-dark);
    color: #fff;
    font-weight: 600;
  }

  button.danger {
    width: 100%;
    color: var(--accent);
    border-color: var(--accent);
  }

  .dim {
    color: var(--fg-muted);
    font-size: var(--text-sm);
  }

  .undercut {
    color: var(--money-negative);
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
</style>
