<script lang="ts">
  /*
   * The landing screen: how the airline is doing today, and what needs a
   * decision. Everything here is a summary of state owned elsewhere — the hub
   * never introduces a number no other screen can explain.
   */
  import type { Game } from '../lib/game.svelte';
  import { money, incidentText } from '../lib/game.svelte';
  import MiniBar from '../lib/design/MiniBar.svelte';
  import StatChip from '../lib/design/StatChip.svelte';
  import Tooltip from '../lib/design/Tooltip.svelte';
  import Icon from '../lib/art/Icon.svelte';

  interface Props {
    game: Game;
  }

  let { game }: Props = $props();

  const snap = $derived(game.snapshot);
  const idleAircraft = $derived(
    snap?.aircraft.filter((a) => a.routeId === null).length ?? 0,
  );
  const wornAircraft = $derived(snap?.aircraft.filter((a) => a.condition < 40).length ?? 0);
  /* What the world is doing, the player's own problems first: a closure at an
     airport the network uses is a decision, one on the other side of the map
     is news. */
  const incidents = $derived(
    [...(snap?.incidents ?? [])].sort((a, b) => Number(b.affectsMe) - Number(a.affectsMe)),
  );
  const unstaffedRoutes = $derived(
    snap?.routes.filter((r) => r.assignedAircraft === 0).length ?? 0,
  );
</script>

{#if snap}
  <div class="hub">
    <section class="cards">
      <article class="card">
        <h3>Liquidität</h3>
        <p class="big num" class:negative={snap.cash < 0}>{money(snap.cash)}</p>
        <p class="sub">
          Ergebnis heute
          <span class="num" class:negative={snap.today.profit < 0}>{money(snap.today.profit)}</span>
        </p>
      </article>

      <article class="card">
        <h3>Auslastung heute</h3>
        <p class="big num">{(snap.today.loadFactor * 100).toFixed(1)} %</p>
        <MiniBar value={snap.today.loadFactor} />
        <p class="sub">{snap.today.passengers} Passagiere in {snap.today.seatsOffered} Sitzen</p>
      </article>

      <article class="card">
        <h3>Reputation</h3>
        <p class="big num">{snap.reputation.toFixed(1)}</p>
        <MiniBar value={snap.reputation / 100} />
        <p class="sub">Bewegt sich langsam mit der erreichten Auslastung.</p>
      </article>

      <article class="card">
        <h3>Betrieb heute</h3>
        <p class="big num">{snap.today.flightsCompleted}</p>
        <p class="sub">abgeschlossene Flüge · {snap.aircraft.length} Flugzeuge · {snap.routes.length} Strecken</p>
      </article>
    </section>

    <section class="split">
      <article class="panel">
        <h3>Offene Entscheidungen</h3>
        {#if idleAircraft === 0 && wornAircraft === 0 && unstaffedRoutes === 0}
          <p class="calm">Nichts liegen geblieben. Der Betrieb läuft.</p>
        {:else}
          <ul class="todo">
            {#if idleAircraft > 0}
              <li>
                <StatChip value={idleAircraft} tone="poor" />
                <span>Flugzeuge ohne Strecke — sie kosten Standgeld, ohne zu verdienen.</span>
              </li>
            {/if}
            {#if unstaffedRoutes > 0}
              <li>
                <StatChip value={unstaffedRoutes} tone="poor" />
                <span>Strecken ohne Flugzeug — sie werden nicht geflogen.</span>
              </li>
            {/if}
            {#if wornAircraft > 0}
              <li>
                <StatChip value={wornAircraft} tone="bad" />
                <span>Flugzeuge in schlechtem Zustand — unter 25 % dürfen sie nicht mehr starten.</span>
              </li>
            {/if}
          </ul>
        {/if}
      </article>

      <article class="panel">
        <h3>Lage</h3>
        {#if incidents.length === 0}
          <p class="calm">Ruhige Tage. Kein Wetter, kein Streik, kein Preissprung.</p>
        {:else}
          <ul class="todo">
            {#each incidents as incident, index (index)}
              <li class:dim={!incident.affectsMe}>
                <StatChip
                  value={incident.kind === 'FuelShock' ? 'Sprit' : `${incident.daysLeft} T`}
                  tone={incident.kind === 'DemandSurge'
                    ? 'good'
                    : incident.affectsMe
                      ? 'bad'
                      : 'ok'}
                />
                <span>
                  {incidentText(incident.kind, incident.place, incident.severity, incident.daysLeft)}
                </span>
              </li>
            {/each}
          </ul>
        {/if}
      </article>

      <article class="panel">
        <h3>
          Tagesabrechnung
          <Tooltip
            text="Erlöse werden bei der Landung gebucht, Kosten beim Abflug. Ein Flug, der nicht startet, verdient nichts und kostet nichts."
          >
            <span class="info"><Icon name="info" size={13} /></span>
          </Tooltip>
        </h3>
        <dl class="ledger">
          <dt>Erlöse</dt>
          <dd class="num positive">{money(snap.today.revenue)}</dd>
          <dt>Aufwendungen</dt>
          <dd class="num negative">{money(-snap.today.expenses)}</dd>
          <dt class="total">Ergebnis</dt>
          <dd class="num total" class:negative={snap.today.profit < 0}>{money(snap.today.profit)}</dd>
        </dl>
      </article>
    </section>
  </div>
{/if}

<style>
  .hub {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    padding: var(--space-5);
    overflow-y: auto;
    height: 100%;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
    gap: var(--space-4);
  }

  .card,
  .panel {
    background: var(--bg-panel);
    border: 1px solid var(--line);
    padding: var(--space-4) var(--space-5);
  }

  h3 {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin: 0 0 var(--space-3);
    font-size: var(--text-sm);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--fg-muted);
  }

  .big {
    margin: 0 0 var(--space-2);
    font-size: var(--text-xl);
    font-weight: 700;
    text-align: left;
  }

  .sub {
    margin: var(--space-2) 0 0;
    font-size: var(--text-sm);
    color: var(--fg-muted);
  }

  .split {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: var(--space-4);
  }

  .todo {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .todo li {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    font-size: var(--text-base);
  }

  .todo li.dim {
    color: var(--fg-muted);
  }

  .calm {
    margin: 0;
    color: var(--fg-muted);
  }

  .ledger {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: var(--space-2) var(--space-5);
    margin: 0;
  }

  .ledger dt {
    color: var(--fg-muted);
  }

  .ledger dd {
    margin: 0;
  }

  .ledger .total {
    border-top: 1px solid var(--line);
    padding-top: var(--space-2);
    font-weight: 700;
  }

  .positive {
    color: var(--money-positive);
  }

  .negative {
    color: var(--money-negative);
  }

  .info {
    display: inline-flex;
    vertical-align: -2px;
    color: var(--link);
    cursor: help;
  }
</style>
