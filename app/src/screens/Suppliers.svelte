<script lang="ts">
  /*
   * The fuel market.
   *
   * Fuel is the largest variable cost an airline has, and for most of this
   * game's life it was a constant. Now it moves, and the screen has to answer
   * three questions before the player can decide anything: what it costs
   * today, what it has been doing, and what a supplier wants for taking the
   * price risk away.
   *
   * The one thing the screen must not let the player miss is take-or-pay. A
   * contract is a forward, not an option: the volume is bought whether it is
   * burned or not, so the volume field sits directly beside what the airline
   * actually burns, and contracting past it is called what it is.
   */
  import type { Game } from '../lib/game.svelte';
  import { money } from '../lib/game.svelte';
  import DataTable, { type Column } from '../lib/design/DataTable.svelte';
  import StatChip from '../lib/design/StatChip.svelte';
  import Tooltip from '../lib/design/Tooltip.svelte';
  import Icon from '../lib/art/Icon.svelte';

  interface Props {
    game: Game;
  }

  let { game }: Props = $props();

  const snap = $derived(game.snapshot);
  const spot = $derived(snap?.fuelSpot ?? 0);
  const history = $derived(snap?.fuelHistory ?? []);
  const burn = $derived(snap?.fuelBurnRecent ?? 0);
  const planned = $derived(snap?.fuelBurnPlanned ?? 0);
  const quotes = $derived(snap?.fuelQuotes ?? []);
  const contracts = $derived(snap?.fuelContracts ?? []);

  const hedged = $derived(contracts.reduce((sum, c) => sum + c.litresPerDay, 0));
  /* Null rather than zero when nothing is flying: an airline with contracts
     and no traffic is not "0 % hedged", it is hedged against nothing at all,
     and a percentage there would be a number that lies. */
  const hedgedShare = $derived(burn <= 0 ? null : hedged / burn);
  const hedgedPrice = $derived(
    hedged <= 0 ? 0 : contracts.reduce((s, c) => s + c.litresPerDay * c.pricePerLitre, 0) / hedged,
  );

  /* Where today's price sits in the range the market has actually traded in.
     A price means nothing on its own; "cheap against its own history" is the
     only reading that helps. */
  const band = $derived.by(() => {
    if (history.length < 2) return null;
    const low = Math.min(...history);
    const high = Math.max(...history);
    if (high <= low) return null;
    return { low, high, at: (spot - low) / (high - low) };
  });

  /* The series as a polyline, oldest left. Same treatment as the profit trend
     on the finance screen: no axes, no grid - the shape and the two ends. */
  const line = $derived.by(() => {
    if (history.length < 2) return null;
    const low = Math.min(...history);
    const high = Math.max(...history);
    const span = high - low || 1;
    const points = history
      .map((price, index) => {
        const x = (index / (history.length - 1)) * 100;
        const y = 30 - ((price - low) / span) * 28;
        return `${x.toFixed(2)},${y.toFixed(2)}`;
      })
      .join(' ');
    return { points, low, high };
  });

  let volume = $state<number | null>(null);
  const wanted = $derived(volume ?? Math.round(burn));

  function buy(days: number) {
    game.send({ kind: 'buyFuelContract', litresPerDay: wanted, days });
  }

  const columns: Column<(typeof rows)[number]>[] = [
    { key: 'volume', label: 'Menge', width: 'minmax(120px, 1fr)', align: 'right', priority: 'primary' },
    { key: 'price', label: 'Preis/Liter', width: '120px', align: 'right', priority: 'primary' },
    { key: 'cost', label: 'Kosten/Tag', width: '120px', align: 'right', priority: 'secondary' },
    { key: 'left', label: 'Restlaufzeit', width: '120px', align: 'right', priority: 'primary' },
  ];

  const rows = $derived(
    contracts.map((c, index) => ({ ...c, id: `${index}` })),
  );
</script>

<div class="screen">
  <div class="panel">
    <div class="market">
      <div class="head">
        <Icon name="market" size={16} />
        <span>Spotpreis</span>
        <b class="num big">{spot.toFixed(3)}</b>
        <span class="dim">pro Liter</span>
        {#if band}
          <StatChip
            value={band.at < 0.33 ? 'günstig' : band.at > 0.66 ? 'teuer' : 'mittel'}
            tone={band.at < 0.33 ? 'good' : band.at > 0.66 ? 'bad' : 'ok'}
          />
        {/if}
      </div>
      {#if line}
        <svg class="trend" viewBox="0 0 100 30" preserveAspectRatio="none" aria-hidden="true">
          <polyline points={line.points} />
        </svg>
        <p class="note">
          Halbes Jahr · {line.low.toFixed(3)} bis {line.high.toFixed(3)}
        </p>
      {:else}
        <p class="note">Noch keine Kurshistorie.</p>
      {/if}
    </div>

    <div class="hedge">
      <div class="head">
        <span>Abgesichert</span>
        <b class="num big">
          {hedgedShare === null ? '—' : `${(hedgedShare * 100).toFixed(0)} %`}
        </b>
        {#if hedged > 0}
          <span class="dim">zu {hedgedPrice.toFixed(3)} pro Liter</span>
        {/if}
      </div>
      <dl class="facts">
        <dt>
          <Tooltip
            text="Was zuletzt tatsächlich verbrannt wurde — nicht was der Flugplan vorsieht. Ein Kontrakt über mehr als das kauft jeden Tag Kerosin, das niemand fliegt."
          >
            <span>Verbrauch <span class="info"><Icon name="info" size={12} /></span></span>
          </Tooltip>
        </dt>
        <dd class="num">{Math.round(burn).toLocaleString('de-DE')} l/Tag</dd>
        <dt class="dim">laut Flugplan</dt>
        <dd class="num dim">{Math.round(planned).toLocaleString('de-DE')} l/Tag</dd>
      </dl>

      <div class="buy">
        <label>
          Menge
          <input
            type="number"
            min="0"
            step="100"
            value={wanted}
            oninput={(e) => (volume = Math.max(0, Number(e.currentTarget.value)))}
          />
          <span class="dim">l/Tag</span>
        </label>
        <div class="terms">
          {#each quotes as quote (quote.days)}
            <button onclick={() => buy(quote.days)} disabled={wanted <= 0}>
              {quote.days} Tage
              <span class="num">{quote.pricePerLitre.toFixed(3)}</span>
            </button>
          {/each}
        </div>
      </div>

      {#if wanted > 0 && wanted > burn * 1.05}
        <p class="warn">
          <Icon name="warning" size={13} />
          <span>
            {Math.round(wanted - burn).toLocaleString('de-DE')} l/Tag über dem,
            was zuletzt geflogen wurde. Take-or-pay: was nicht verbrannt wird,
            wird trotzdem bezahlt.
          </span>
        </p>
      {/if}
    </div>
  </div>

  <div class="table-wrap">
    <DataTable {rows} {columns} empty="Keine Kontrakte. Der volle Verbrauch läuft zum Tagespreis.">
      {#snippet cell(row, column)}
        {#if column.key === 'volume'}
          <span class="num">{Math.round(row.litresPerDay).toLocaleString('de-DE')} l/Tag</span>
        {:else if column.key === 'price'}
          <StatChip
            value={row.pricePerLitre.toFixed(3)}
            tone={row.pricePerLitre < spot ? 'good' : 'poor'}
          />
        {:else if column.key === 'cost'}
          <span class="num">{money(row.litresPerDay * row.pricePerLitre)}</span>
        {:else if column.key === 'left'}
          <span class="num">{row.daysRemaining} Tage</span>
        {/if}
      {/snippet}
    </DataTable>
  </div>

  <p class="footnote">
    Ein Kontrakt ist ein Termingeschäft, keine Option: Die Menge wird gekauft,
    ob sie geflogen wird oder nicht. Absichern heißt nicht sparen — der
    Aufschlag ist der Preis dafür, dass jemand anderes das Risiko trägt. Wer
    dagegen kauft, wenn Kerosin gegen seine eigene Geschichte billig ist, kauft
    keinen Schutz, sondern einen guten Preis.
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

  .panel {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: var(--space-5);
    flex: none;
    padding: var(--space-4);
    background: var(--bg-panel);
    border: 1px solid var(--line);
  }

  .head {
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
    margin-bottom: var(--space-3);
    font-size: var(--text-sm);
  }

  .big {
    font-size: var(--text-xl);
  }

  .trend {
    display: block;
    width: 100%;
    height: 52px;
  }

  .trend polyline {
    fill: none;
    stroke: var(--link);
    stroke-width: 0.8;
    vector-effect: non-scaling-stroke;
  }

  .facts {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--space-1) var(--space-4);
    margin: 0 0 var(--space-3);
    font-size: var(--text-sm);
  }

  .facts dd {
    margin: 0;
    text-align: right;
  }

  .buy {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .buy label {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-sm);
  }

  .buy input {
    width: 110px;
    min-height: var(--hit-target);
    padding: 0 var(--space-2);
    background: var(--bg-row);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    color: var(--fg);
    font-family: var(--font-num);
    text-align: right;
  }

  .terms {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .terms button {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-2);
    min-height: var(--hit-target);
    padding: 0 var(--space-3);
    background: var(--bg-panel-alt);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    color: var(--fg);
    font-size: var(--text-sm);
    cursor: pointer;
  }

  .terms button:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .note {
    margin: var(--space-2) 0 0;
    font-size: var(--text-xs);
    color: var(--fg-muted);
  }

  .warn {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin: var(--space-3) 0 0;
    padding: var(--space-2) var(--space-3);
    background: var(--value-poor-bg, #fbe6cc);
    border-left: 3px solid var(--value-poor);
    color: var(--value-poor);
    font-size: var(--text-xs);
  }

  .table-wrap {
    flex: 1;
    min-height: 0;
  }

  .dim {
    color: var(--fg-muted);
  }

  .info {
    color: var(--fg-faint);
  }

  .footnote {
    flex: none;
    margin: 0;
    font-size: var(--text-xs);
    color: var(--fg-muted);
  }
</style>
