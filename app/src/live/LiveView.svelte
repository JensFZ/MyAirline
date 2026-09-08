<script lang="ts">
  /*
   * The live operations view — the second UI mode from the reference game.
   *
   * Where the management screens are a light, dense information surface, this
   * is a dark full-bleed map with a floating HUD: clock and speed on top, the
   * network ranked down the right, the event ticker and the selected
   * aircraft's telemetry along the bottom.
   *
   * It owns no state. Aircraft positions are interpolated from the snapshot's
   * `legProgress` along the great circle between the leg's endpoints, so what
   * the map shows is exactly where the simulation says the aircraft is.
   */
  import type { Game } from '../lib/game.svelte';
  import { money, SPEEDS, type Speed } from '../lib/game.svelte';
  import WorldMap, {
    type MapAircraft,
    type MapAirport,
    type MapRoute,
  } from '../lib/map/WorldMap.svelte';
  import { bearing, greatCirclePoint } from '../lib/map/projection';
  import Icon from '../lib/art/Icon.svelte';
  import Crest from '../lib/art/Crest.svelte';

  interface Props {
    game: Game;
    onclose: () => void;
  }

  let { game, onclose }: Props = $props();

  let selectedId = $state<string | null>(null);
  let panel = $state<'market' | 'network' | 'events'>('market');

  const snap = $derived(game.snapshot);

  /** Airport code to coordinates, built once from the catalog. */
  const coords = $derived.by(() => {
    const map = new Map<string, { lat: number; lon: number }>();
    for (const airport of game.catalog?.airports ?? []) {
      map.set(airport.code, { lat: airport.lat, lon: airport.lon });
    }
    return map;
  });

  const served = $derived.by(() => {
    const codes = new Set<string>();
    for (const route of snap?.routes ?? []) {
      codes.add(route.origin);
      codes.add(route.destination);
    }
    return codes;
  });

  const airports = $derived.by<MapAirport[]>(() =>
    (game.catalog?.airports ?? []).map((airport) => ({
      code: airport.code,
      lat: airport.lat,
      lon: airport.lon,
      catchment: airport.catchment,
      rank:
        airport.code === snap?.homeBase
          ? 'base'
          : served.has(airport.code)
            ? 'served'
            : 'other',
    })),
  );

  const routes = $derived.by<MapRoute[]>(() => {
    const load = snap?.today.loadFactor ?? 0;
    return (snap?.routes ?? []).flatMap((route) => {
      const from = coords.get(route.origin);
      const to = coords.get(route.destination);
      if (!from || !to) return [];
      return [
        {
          id: route.id,
          from,
          to,
          load,
          active: route.active && route.assignedAircraft > 0,
        },
      ];
    });
  });

  const aircraft = $derived.by<MapAircraft[]>(() =>
    (snap?.aircraft ?? []).flatMap((plane) => {
      if (plane.status !== 'inFlight' || !plane.legOrigin || !plane.legDestination) return [];
      const from = coords.get(plane.legOrigin);
      const to = coords.get(plane.legDestination);
      if (!from || !to) return [];

      const at = greatCirclePoint(from, to, plane.legProgress);
      // Bearing toward a point slightly further along, so the icon points the
      // way the aircraft is going rather than at the far-away destination.
      const ahead = greatCirclePoint(from, to, Math.min(1, plane.legProgress + 0.01));
      return [
        {
          id: plane.id,
          registration: plane.registration,
          lat: at.lat,
          lon: at.lon,
          heading: bearing(at, ahead),
          progress: plane.legProgress,
          origin: plane.legOrigin,
          destination: plane.legDestination,
          typeId: plane.typeId,
          // Only the player's aircraft are individually simulated, so every
          // marker currently wears the player's livery. The map is ready for
          // rival machines the day the snapshot carries them.
          airline: snap?.airlineName,
        },
      ];
    }),
  );

  const selected = $derived(snap?.aircraft.find((a) => a.id === selectedId) ?? null);
  const airborne = $derived(aircraft.length);

  const standings = $derived.by(() =>
    [...(snap?.routes ?? [])]
      .sort((a, b) => b.assignedAircraft - a.assignedAircraft || b.price - a.price)
      .slice(0, 12),
  );

  /** Every airline by yesterday's passengers, the player among them. This is
   *  the standings table the reference UI puts down the right-hand side. */
  const market = $derived.by(() => {
    const yesterdayPlayer = snap?.today.passengers ?? 0;
    const rivals = (snap?.competitors ?? []).map((c) => ({
      name: c.name,
      detail: c.bankrupt ? 'insolvent' : `${c.personality} · ${c.routes} Strecken`,
      passengers: c.passengersYesterday,
      share: c.marketShare,
      player: false,
      bankrupt: c.bankrupt,
    }));
    const total = rivals.reduce((sum, r) => sum + r.passengers, 0) + yesterdayPlayer;
    return [
      {
        name: snap?.airlineName ?? '',
        detail: `${snap?.routes.length ?? 0} Strecken`,
        passengers: yesterdayPlayer,
        share: total === 0 ? 0 : yesterdayPlayer / total,
        player: true,
        bankrupt: false,
      },
      ...rivals,
    ].sort((a, b) => b.passengers - a.passengers);
  });
</script>

<div class="live theme-live">
  <header class="hud top">
    <span class="date">{snap?.date ?? ''}</span>
    <span class="clock num">{game.clock}</span>
    <div class="speeds">
      <button
        class="ctrl"
        class:on={!game.paused}
        onclick={() => game.toggle()}
        aria-label={game.paused ? 'Fortsetzen' : 'Pause'}
      >
        <Icon name={game.paused ? 'play' : 'pause'} size={13} />
      </button>
      {#each SPEEDS as speed (speed)}
        <button
          class="ctrl"
          class:on={game.speed === speed && !game.paused}
          onclick={() => game.setSpeed(speed as Speed)}>×{speed}</button
        >
      {/each}
    </div>
    <span class="airborne">{airborne} in der Luft</span>
    <span class="spacer"></span>
    <button class="ctrl back" onclick={onclose} aria-label="Zurück zur Verwaltung">
      <Icon name="back" size={14} /><span class="back-label">Verwaltung</span>
    </button>
  </header>

  <div class="stage">
    <WorldMap {aircraft} {routes} {airports} {selectedId} onselect={(id) => (selectedId = id)} />

    <aside class="hud side">
      <div class="tabs">
        <button class:on={panel === 'market'} onclick={() => (panel = 'market')}>Markt</button>
        <button class:on={panel === 'network'} onclick={() => (panel = 'network')}>Netz</button>
        <button class:on={panel === 'events'} onclick={() => (panel = 'events')}>Ereignisse</button>
      </div>

      {#if panel === 'market'}
        <ol class="standings market">
          {#each market as airline, index (airline.name)}
            <li class:you={airline.player} class:gone={airline.bankrupt}>
              <span class="rank num">{index + 1}</span>
              <Crest name={airline.name} size={20} />
              <span class="pair">
                {airline.name}
                <span class="detail">{airline.detail}</span>
              </span>
              <span class="num">{(airline.share * 100).toFixed(1)} %</span>
            </li>
          {:else}
            <li class="empty">Noch keine Marktdaten.</li>
          {/each}
        </ol>
      {:else if panel === 'network'}
        <ol class="standings">
          {#each standings as route, index (route.id)}
            <li>
              <span class="rank num">{index + 1}</span>
              <span class="pair">{route.origin}–{route.destination}</span>
              <span class="num dim">{route.distanceKm.toFixed(0)} km</span>
              <span class="num">{route.assignedAircraft}×</span>
            </li>
          {:else}
            <li class="empty">Kein Streckennetz.</li>
          {/each}
        </ol>
      {:else}
        <ul class="events">
          {#each game.feed.slice(0, 40) as entry (entry.id)}
            <li class={entry.tone}>{entry.text}</li>
          {:else}
            <li class="empty">Noch nichts passiert.</li>
          {/each}
        </ul>
      {/if}
    </aside>

    <footer class="hud ticker">
      {game.feed[0]?.text ?? 'Bereit.'}
    </footer>

    {#if selected}
      <section class="hud telemetry">
        <div class="cell">
          <span class="key">Maschine</span>
          <b>{selected.registration}</b>
          <span class="dim">{selected.typeId}</span>
        </div>
        <div class="cell">
          <span class="key">Leg</span>
          <b>{selected.legOrigin} → {selected.legDestination}</b>
        </div>
        <div class="cell grow">
          <span class="key">Fortschritt</span>
          <div class="progress"><span style:width="{selected.legProgress * 100}%"></span></div>
          <span class="num">{(selected.legProgress * 100).toFixed(0)} %</span>
        </div>
        <div class="cell">
          <span class="key">Ankunft in</span>
          <b class="num">{selected.statusMinutes} min</b>
        </div>
        <div class="cell">
          <span class="key">Zustand</span>
          <b class="num">{selected.condition.toFixed(0)} %</b>
        </div>
        <div class="cell">
          <span class="key">Sitze</span>
          <b class="num">{selected.seats}</b>
        </div>
        <button class="close" onclick={() => (selectedId = null)} aria-label="Auswahl aufheben"
          >×</button
        >
      </section>
    {:else}
      <section class="hud telemetry hint">
        <span class="dim">
          {airborne > 0
            ? 'Ein Flugzeug auf der Karte antippen, um seine Telemetrie zu sehen.'
            : 'Gerade fliegt nichts. Zeit vorspulen oder Flugzeuge zuweisen.'}
        </span>
        <span class="spacer"></span>
        <span class="dim num">
          Ergebnis heute {money(snap?.today.profit ?? 0)} · Auslastung
          {((snap?.today.loadFactor ?? 0) * 100).toFixed(0)} %
        </span>
      </section>
    {/if}
  </div>
</div>

<style>
  .live {
    display: flex;
    flex-direction: column;
    position: fixed;
    inset: 0;
    z-index: 40;
    background: #0b1017;
    color: var(--fg);
  }

  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
  }

  /* Every HUD panel floats over the map with the same treatment. */
  .hud {
    background: rgba(13, 17, 23, 0.86);
    backdrop-filter: blur(6px);
    border: 1px solid rgba(120, 140, 165, 0.18);
    color: #e6e3dc;
    font-size: var(--text-sm);
  }

  .top {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    flex: none;
    height: calc(var(--titlebar-height) + 8px);
    padding: 0 var(--space-5);
    padding-top: env(safe-area-inset-top, 0px);
    box-sizing: content-box;
    border-width: 0 0 1px;
    border-radius: 0;
  }

  .date {
    color: #9aa4b0;
  }

  .clock {
    font-size: var(--text-md);
    color: #fff;
    min-width: 46px;
  }

  .speeds {
    display: flex;
    gap: 2px;
  }

  .airborne {
    color: var(--highlight);
  }

  .spacer {
    flex: 1;
  }

  .ctrl {
    min-width: var(--hit-target);
    min-height: calc(var(--hit-target) - 6px);
    padding: 0 var(--space-3);
    background: rgba(255, 255, 255, 0.05);
    color: #9aa4b0;
    border: 1px solid rgba(120, 140, 165, 0.2);
    border-radius: var(--radius);
    cursor: pointer;
    font-size: var(--text-sm);
  }
  .ctrl:hover {
    color: #fff;
  }
  .ctrl.on {
    background: var(--accent);
    border-color: var(--accent);
    color: #fff;
    font-weight: 700;
  }
  .ctrl.back {
    white-space: nowrap;
    padding: 0 var(--space-5);
  }

  .side {
    position: absolute;
    top: var(--space-4);
    right: var(--space-4);
    bottom: 96px;
    width: 240px;
    display: flex;
    flex-direction: column;
    border-radius: var(--radius);
    overflow: hidden;
  }

  .tabs {
    display: flex;
    flex: none;
    border-bottom: 1px solid rgba(120, 140, 165, 0.18);
  }
  .tabs button {
    flex: 1;
    min-height: var(--hit-target);
    background: none;
    border: none;
    color: #9aa4b0;
    cursor: pointer;
    font-size: var(--text-sm);
  }
  .tabs button.on {
    color: #fff;
    background: rgba(255, 255, 255, 0.06);
    font-weight: 600;
  }

  .standings,
  .events {
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-y: auto;
    flex: 1;
  }

  .standings li {
    display: grid;
    grid-template-columns: 20px 1fr auto auto;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-4);
    border-bottom: 1px solid rgba(120, 140, 165, 0.1);
  }

  /* The market panel carries a crest column; the network panel does not. */
  .standings.market li {
    grid-template-columns: 18px 20px 1fr auto;
    gap: var(--space-2);
  }

  /* The share must not wrap - it is the number the eye scans down. */
  .standings .num {
    white-space: nowrap;
  }

  .standings li.you {
    background: rgba(242, 183, 5, 0.14);
    border-left: 3px solid var(--highlight);
  }

  .standings li.gone {
    opacity: 0.45;
  }

  .detail {
    display: block;
    color: #6b7482;
    font-size: var(--text-xs);
    font-weight: 400;
  }

  .rank {
    color: #6b7482;
  }

  .pair {
    font-weight: 600;
    white-space: nowrap;
  }

  .events li {
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid rgba(120, 140, 165, 0.1);
    border-left: 3px solid transparent;
    line-height: 1.35;
  }
  .events li.good {
    border-left-color: var(--value-good);
  }
  .events li.warn {
    border-left-color: var(--highlight);
  }
  .events li.bad {
    border-left-color: var(--accent);
  }

  .empty {
    color: #6b7482;
    padding: var(--space-5);
  }

  .ticker {
    position: absolute;
    left: var(--space-4);
    right: 296px;
    bottom: 76px;
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .telemetry {
    position: absolute;
    left: var(--space-4);
    right: var(--space-4);
    bottom: var(--space-4);
    display: flex;
    align-items: center;
    gap: var(--space-6);
    padding: var(--space-3) var(--space-5);
    padding-bottom: calc(var(--space-3) + env(safe-area-inset-bottom, 0px));
    border-radius: var(--radius);
    min-height: 46px;
  }

  .cell {
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
    white-space: nowrap;
  }
  .cell.grow {
    flex: 1;
    min-width: 120px;
  }

  .key {
    color: #6b7482;
    font-size: var(--text-xs);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }

  .dim {
    color: #9aa4b0;
  }

  .progress {
    flex: 1;
    height: 6px;
    background: rgba(255, 255, 255, 0.1);
    border-radius: 3px;
    overflow: hidden;
  }
  .progress span {
    display: block;
    height: 100%;
    background: var(--highlight);
  }

  .close {
    background: none;
    border: none;
    color: #9aa4b0;
    font-size: var(--text-lg);
    cursor: pointer;
    min-width: var(--hit-target);
  }

  @media (max-width: 900px) {
    /* The top bar cannot overflow on a phone: the way back to the management
       screens lives in it, and a clipped exit is a dead end. The button moves
       to the front and only the speed buttons scroll. */
    .ctrl.back {
      order: -1;
      padding: 0 var(--space-3);
    }
    .back-label,
    .date,
    .airborne,
    .spacer {
      display: none;
    }
    .speeds {
      overflow-x: auto;
      scrollbar-width: none;
    }
    .speeds::-webkit-scrollbar {
      display: none;
    }

    /* On a phone the side panel would cover the map, so it becomes a strip
       under the top bar and the ticker takes the full width. */
    .side {
      top: auto;
      bottom: 118px;
      left: var(--space-3);
      right: var(--space-3);
      width: auto;
      max-height: 160px;
    }
    .ticker {
      right: var(--space-3);
      left: var(--space-3);
      bottom: 96px;
    }
    .telemetry {
      overflow-x: auto;
      gap: var(--space-5);
    }
  }
</style>
