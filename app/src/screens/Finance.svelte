<script lang="ts">
  /*
   * The finance screen.
   *
   * Built around one identity the player can check: starting cash, plus every
   * day's operating result, minus what was spent on aircraft, is the cash on
   * hand. Everything else — the cost split, the per-passenger yield, the
   * trend — exists to explain which side of that identity is moving.
   *
   * The report is fetched when the screen opens and after each closed day,
   * never on every tick: it carries the whole history.
   */
  import type { Game } from '../lib/game.svelte';
  import { money } from '../lib/game.svelte';
  import type { FinanceReport } from '../lib/bridge/generated/FinanceReport';
  import type { PeriodView } from '../lib/bridge/generated/PeriodView';
  import TabBar from '../lib/design/TabBar.svelte';
  import MiniBar from '../lib/design/MiniBar.svelte';
  import Tooltip from '../lib/design/Tooltip.svelte';
  import Icon from '../lib/art/Icon.svelte';

  interface Props {
    game: Game;
  }

  let { game }: Props = $props();

  let report = $state<FinanceReport | null>(null);
  let period = $state<'week' | 'month' | 'quarter' | 'year' | 'lifetime'>('month');
  let loading = $state(true);
  let borrowAmount = $state(0);
  let repayAmount = $state(0);
  let creditError = $state<string | null>(null);

  async function borrow() {
    creditError = null;
    const events = await game.send({ kind: 'takeLoan', amount: borrowAmount });
    const rejected = events.find((e) => e.kind === 'commandRejected');
    if (rejected) creditError = 'Der Kreditrahmen reicht dafür nicht.';
    else borrowAmount = 0;
    report = await game.finance();
  }

  async function repay() {
    creditError = null;
    // Clamp rather than refuse. Debt is never a round number, so a player
    // typing "20 million" to clear 19,986,432 of it means "all of it" - and a
    // silently disabled button explains nothing.
    const amount = Math.min(repayAmount, report?.debt.outstanding ?? 0);
    const events = await game.send({ kind: 'repayLoan', amount });
    const rejected = events.find((e) => e.kind === 'commandRejected');
    if (rejected) creditError = 'Dafür fehlt das Geld auf dem Konto.';
    else repayAmount = 0;
    report = await game.finance();
  }

  const PERIODS = [
    { id: 'week', label: '7 Tage' },
    { id: 'month', label: '30 Tage' },
    { id: 'quarter', label: '90 Tage' },
    { id: 'year', label: '1 Jahr' },
    { id: 'lifetime', label: 'Gesamt' },
  ];

  const snap = $derived(game.snapshot);
  const closedDays = $derived(snap?.day ?? 0);

  // Refetch whenever a day closes; the day counter is the cheapest signal for
  // "the history changed".
  $effect(() => {
    void closedDays;
    loading = true;
    game
      .finance()
      .then((r) => (report = r))
      .finally(() => (loading = false));
  });

  const current = $derived<PeriodView | null>(report ? report[period] : null);

  const costs = $derived.by(() => {
    if (!current || current.expenses <= 0) return [];
    return [
      { key: 'Treibstoff', value: current.fuel, color: 'var(--value-poor)' },
      { key: 'Crew (Flugstunden)', value: current.crew, color: 'var(--link)' },
      { key: 'Gehälter', value: current.staff, color: 'var(--value-great)' },
      { key: 'Gates', value: current.gates, color: 'var(--highlight)' },
      { key: 'Werft', value: current.hangars, color: 'var(--fg-muted)' },
      { key: 'Marketing', value: current.marketing, color: 'var(--value-good)' },
      { key: 'Vertragsstrafen', value: current.charterPenalty, color: 'var(--value-bad)' },
      { key: 'Flughafengebühren', value: current.fees, color: 'var(--value-ok)' },
      { key: 'Wartung', value: current.maintenance, color: 'var(--value-bad)' },
    ].map((part) => ({ ...part, share: part.value / current.expenses }));
  });

  /** Last 90 closed days as an SVG polyline of daily profit. */
  const trend = $derived.by(() => {
    const days = report?.days.slice(-90) ?? [];
    if (days.length < 2) return null;
    const values = days.map((d) => d.profit);
    // The chart's scale always includes zero so the line reads against the
    // break-even mark, but the labels must report the actual best and worst
    // days - saying "best: 0" when every day lost money is just wrong.
    const best = Math.max(...values);
    const worst = Math.min(...values);
    const min = Math.min(0, worst);
    const max = Math.max(0, best);
    const span = max - min || 1;
    const width = 100;
    const height = 32;
    const points = values
      .map((value, index) => {
        const x = (index / (values.length - 1)) * width;
        const y = height - ((value - min) / span) * height;
        return `${x.toFixed(2)},${y.toFixed(2)}`;
      })
      .join(' ');
    // Where zero sits, so the chart shows profit above and losses below.
    const zero = height - ((0 - min) / span) * height;
    return { points, zero, width, height, best, worst, count: values.length };
  });
</script>

<div class="screen">
  <TabBar
    tabs={PERIODS}
    active={period}
    variant="filter"
    onchange={(id) => (period = id as typeof period)}
  />

  {#if report}
    <!-- Financing does not wait for a closed day: an airline can borrow on the
         morning it is founded, and gating this behind history meant the panel
         simply was not there when a player most needed it. -->
    <div class="grid">
      <article class="panel">
        <h3>Finanzierung</h3>
        <dl class="kpi">
          <dt>Schulden</dt>
          <dd class="num" class:negative={report.debt.outstanding > 0}>
            {money(report.debt.outstanding)}
          </dd>
          <dt>Laufende Kredite</dt>
          <dd class="num">{report.debt.loans}</dd>
          <dt>Tagesrate</dt>
          <dd class="num">{money(report.debt.dailyPayment)}</dd>
          <dt>Zinssatz</dt>
          <dd class="num">
            {report.debt.outstanding > 0 ? `${(report.debt.averageRate * 100).toFixed(2)} %` : '—'}
          </dd>
          <dt>
            <Tooltip
              text="Die Flotte ist die Sicherheit. Was ein Kreditgeber darauf noch vorstreckt, hängt vom Zustand der Flugzeuge und von den bereits laufenden Krediten ab."
            >
              <span>Freier Rahmen <span class="info"><Icon name="info" size={13} /></span></span>
            </Tooltip>
          </dt>
          <dd class="num">{money(report.debt.headroom)}</dd>
        </dl>

        <div class="credit">
          <label>
            Aufnehmen
            <input type="number" bind:value={borrowAmount} min="0" step="1000000" />
          </label>
          <button
            disabled={borrowAmount <= 0 || borrowAmount > report.debt.headroom}
            onclick={() => void borrow()}>Kredit aufnehmen</button
          >
        </div>
        <div class="credit">
          <label>
            Tilgen
            <input type="number" bind:value={repayAmount} min="0" step="1000000" />
          </label>
          <button
            disabled={repayAmount <= 0 ||
              report.debt.outstanding <= 0 ||
              Math.min(repayAmount, report.debt.outstanding) > report.cash}
            onclick={() => void repay()}>Vorzeitig tilgen</button
          >
        </div>
        {#if creditError}<p class="error">{creditError}</p>{/if}
      </article>
    </div>
  {/if}

  {#if !report && loading}
    <p class="note">Bericht wird geladen …</p>
  {:else if report && closedDays === 0}
    <p class="note">
      Noch kein abgeschlossener Tag. Der Bericht füllt sich, sobald der erste Tag vorbei ist.
    </p>
  {:else if report && current}
    <div class="grid">
      <article class="panel wide">
        <h3>Gewinn- und Verlustrechnung <span class="days">({current.days} Tage)</span></h3>
        <dl class="pl">
          <dt>Erlöse</dt>
          <dd class="num positive">{money(current.revenue)}</dd>
          {#if current.charterRevenue > 0}
            <dt class="indent dim">davon Charter</dt>
            <dd class="num dim">{money(current.charterRevenue)}</dd>
          {/if}

          <dt class="indent">Treibstoff</dt>
          <dd class="num negative">{money(-current.fuel)}</dd>
          <dt class="indent">Crew (Flugstunden)</dt>
          <dd class="num negative">{money(-current.crew)}</dd>
          <dt class="indent">Gehälter</dt>
          <dd class="num negative">{money(-current.staff)}</dd>
          <dt class="indent">Gates</dt>
          <dd class="num negative">{money(-current.gates)}</dd>
          <dt class="indent">Werft</dt>
          <dd class="num negative">{money(-current.hangars)}</dd>
          <dt class="indent">Marketing</dt>
          <dd class="num negative">{money(-current.marketing)}</dd>
          <dt class="indent">Vertragsstrafen</dt>
          <dd class="num negative">{money(-current.charterPenalty)}</dd>
          <dt class="indent">Flughafengebühren</dt>
          <dd class="num negative">{money(-current.fees)}</dd>
          <dt class="indent">Wartung</dt>
          <dd class="num negative">{money(-current.maintenance)}</dd>

          <dt class="sum">Betriebsergebnis</dt>
          <dd class="num sum" class:negative={current.profit < 0}>{money(current.profit)}</dd>

          <dt>
            <Tooltip
              text="Zinsen auf laufende Kredite. Eine Finanzierungs-, keine Betriebskosten — deshalb unterhalb des Betriebsergebnisses."
            >
              <span>Zinsaufwand <span class="info"><Icon name="info" size={13} /></span></span>
            </Tooltip>
          </dt>
          <dd class="num" class:negative={current.interest > 0}>{money(-current.interest)}</dd>

          <dt>
            <Tooltip
              text="Käufe minus Verkäufe von Flugzeugen. Zählt nicht zum Betriebsergebnis, verändert aber den Kassenstand."
            >
              <span>Flotteninvestition <span class="info"><Icon name="info" size={13} /></span></span>
            </Tooltip>
          </dt>
          <dd class="num" class:negative={current.capex > 0}>{money(-current.capex)}</dd>

          <dt class="sum">Kassenwirksam</dt>
          <dd
            class="num sum"
            class:negative={current.profit - current.capex - current.interest < 0}
          >
            {money(current.profit - current.capex - current.interest)}
          </dd>
        </dl>
      </article>

      <article class="panel">
        <h3>Kostenstruktur</h3>
        {#if costs.length === 0}
          <p class="dim">Noch keine Kosten in diesem Zeitraum.</p>
        {:else}
          <div class="stack">
            {#each costs as part (part.key)}
              <span
                class="stack-part"
                style:width="{part.share * 100}%"
                style:background={part.color}
                title="{part.key}: {(part.share * 100).toFixed(1)} %"
              ></span>
            {/each}
          </div>
          <ul class="legend">
            {#each costs as part (part.key)}
              <li>
                <span class="swatch" style:background={part.color}></span>
                <span class="legend-key">{part.key}</span>
                <span class="num">{money(part.value)}</span>
                <span class="num dim">{(part.share * 100).toFixed(0)} %</span>
              </li>
            {/each}
          </ul>
        {/if}
      </article>

      <article class="panel">
        <h3>Kennzahlen</h3>
        <dl class="kpi">
          <dt>Kassenstand</dt>
          <dd class="num" class:negative={report.cash < 0}>{money(report.cash)}</dd>
          <dt>Passagiere</dt>
          <dd class="num">{current.passengers.toLocaleString('de-DE')}</dd>
          <dt>Flüge</dt>
          <dd class="num">{current.flights.toLocaleString('de-DE')}</dd>
          <dt>Auslastung</dt>
          <dd><MiniBar value={current.loadFactor} label={`${(current.loadFactor * 100).toFixed(1)}%`} /></dd>
          <dt>
            <Tooltip text="Erlös je Passagier. Zeigt, ob die Preise tragen — unabhängig davon, wie viel geflogen wurde.">
              <span>Erlös/Passagier <span class="info"><Icon name="info" size={13} /></span></span>
            </Tooltip>
          </dt>
          <dd class="num">{money(current.yieldPerPassenger)}</dd>
          <dt>Kosten/Flug</dt>
          <dd class="num">{money(current.costPerFlight)}</dd>
        </dl>
      </article>

      <article class="panel wide">
        <h3>Tagesergebnis <span class="days">(letzte {trend?.count ?? 0} Tage)</span></h3>
        {#if trend}
          <svg
            class="chart"
            viewBox="0 0 {trend.width} {trend.height}"
            preserveAspectRatio="none"
            role="img"
            aria-label="Verlauf des Tagesergebnisses"
          >
            <line
              x1="0"
              x2={trend.width}
              y1={trend.zero}
              y2={trend.zero}
              stroke="var(--line-strong)"
              stroke-width="0.4"
              stroke-dasharray="2 2"
              vector-effect="non-scaling-stroke"
            />
            <polyline
              points={trend.points}
              fill="none"
              stroke="var(--link)"
              stroke-width="1.2"
              vector-effect="non-scaling-stroke"
            />
          </svg>
          <p class="sub num">
            Bester Tag: {money(trend.best)} · Schlechtester: {money(trend.worst)}
          </p>
        {:else}
          <p class="dim">Mindestens zwei abgeschlossene Tage nötig.</p>
        {/if}
      </article>
    </div>
  {/if}
</div>

<style>
  .screen {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding: var(--space-4);
    height: 100%;
    overflow-y: auto;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: var(--space-4);
    align-items: start;
  }

  .panel {
    background: var(--bg-panel);
    border: 1px solid var(--line);
    padding: var(--space-4) var(--space-5);
  }

  .panel.wide {
    grid-column: span 2;
  }

  @media (max-width: 900px) {
    .panel.wide {
      grid-column: span 1;
    }
  }

  h3 {
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
    margin: 0 0 var(--space-4);
    font-size: var(--text-sm);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--fg-muted);
  }

  .days {
    text-transform: none;
    letter-spacing: 0;
    color: var(--fg-faint);
    font-weight: 400;
  }

  .pl,
  .kpi {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: var(--space-2) var(--space-5);
    margin: 0;
    align-items: center;
  }

  .pl dt,
  .kpi dt {
    color: var(--fg-muted);
  }

  .pl dd,
  .kpi dd {
    margin: 0;
  }

  .indent {
    padding-left: var(--space-5);
    color: var(--fg-faint) !important;
  }

  .sum {
    border-top: 1px solid var(--line);
    padding-top: var(--space-3);
    margin-top: var(--space-2);
    font-weight: 700;
    color: var(--fg) !important;
  }

  .positive {
    color: var(--money-positive);
  }

  .negative {
    color: var(--money-negative);
  }

  .stack {
    display: flex;
    height: 14px;
    border: 1px solid var(--line-strong);
    border-radius: 2px;
    overflow: hidden;
    margin-bottom: var(--space-4);
  }

  .stack-part {
    display: block;
    height: 100%;
  }

  .legend {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .legend li {
    display: grid;
    grid-template-columns: 10px 1fr auto auto;
    align-items: center;
    gap: var(--space-3);
  }

  .swatch {
    width: 10px;
    height: 10px;
    border-radius: 2px;
  }

  .legend-key {
    color: var(--fg-muted);
  }

  .chart {
    width: 100%;
    height: 90px;
    display: block;
    background: var(--bg-row);
    border: 1px solid var(--line);
  }

  .sub {
    margin: var(--space-3) 0 0;
    font-size: var(--text-sm);
    color: var(--fg-muted);
  }

  .note {
    margin: 0;
    padding: var(--space-7);
    text-align: center;
    color: var(--fg-muted);
    background: var(--bg-panel);
    border: 1px solid var(--line);
  }

  .dim {
    margin: 0;
    color: var(--fg-faint);
  }

  .info {
    display: inline-flex;
    vertical-align: -2px;
    color: var(--link);
    cursor: help;
  }

  .credit {
    display: flex;
    align-items: flex-end;
    gap: var(--space-3);
    margin-top: var(--space-4);
  }

  .credit label {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    flex: 1;
    font-size: var(--text-sm);
    color: var(--fg-muted);
  }

  .credit input {
    min-height: var(--hit-target);
    padding: 0 var(--space-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    background: #fff;
    font: inherit;
    font-size: var(--text-base);
    color: var(--fg);
    width: 100%;
  }

  .credit button {
    min-height: var(--hit-target);
    padding: 0 var(--space-4);
    background: #fff;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    cursor: pointer;
    font-size: var(--text-base);
    white-space: nowrap;
  }

  .credit button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .error {
    margin: var(--space-3) 0 0;
    color: var(--accent);
    font-size: var(--text-sm);
  }
</style>
