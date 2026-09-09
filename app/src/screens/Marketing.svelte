<script lang="ts">
  /*
   * Advertising.
   *
   * The screen has one number on it that the player sets, so its job is to
   * make that number a decision rather than a guess. Three things do that:
   * what the budget currently sustains (a brand is a stock, and the budget
   * only ever moves it toward a level), what the same money buys at other
   * levels, and where the airline stands against everybody else - because
   * being known is only ever relative to the airlines being known instead.
   *
   * The reach cost is the anchor. It is what buying half of what money can buy
   * costs at this airline's size, so multiples of it mean the same thing for a
   * two-aircraft regional and a twenty-route network, which a flat figure
   * never would.
   */
  import type { Game } from '../lib/game.svelte';
  import { money } from '../lib/game.svelte';
  import DataTable, { type Column } from '../lib/design/DataTable.svelte';
  import MiniBar from '../lib/design/MiniBar.svelte';
  import StatChip from '../lib/design/StatChip.svelte';
  import Tooltip from '../lib/design/Tooltip.svelte';
  import Crest from '../lib/art/Crest.svelte';
  import Icon from '../lib/art/Icon.svelte';

  interface Props {
    game: Game;
  }

  let { game }: Props = $props();

  const snap = $derived(game.snapshot);
  const budget = $derived(snap?.marketingBudget ?? 0);
  const reach = $derived(snap?.marketingReachCost ?? 0);
  const brand = $derived(snap?.brand ?? 0);
  const target = $derived(snap?.brandTarget ?? 0);

  /* Where the brand is heading, in words. The gap is the whole reason the
     budget is not a switch: it takes weeks either way. */
  const drift = $derived(
    Math.abs(target - brand) < 0.5 ? 'gehalten' : target > brand ? 'steigend' : 'fallend',
  );

  function setBudget(daily: number) {
    game.send({ kind: 'setMarketingBudget', daily: Math.max(0, Math.round(daily)) });
  }

  const STEPS = [
    { label: 'Aus', multiple: 0 },
    { label: '½ Reichweite', multiple: 0.5 },
    { label: '1×', multiple: 1 },
    { label: '2×', multiple: 2 },
    { label: '4×', multiple: 4 },
  ];

  /* Everybody, the player included, so the table answers "who is better known
     than me" rather than "how well known am I". */
  const rows = $derived(
    [
      {
        id: '__player',
        name: snap?.airlineName ?? '',
        brand: brand,
        reputation: snap?.reputation ?? 0,
        mine: true,
        bankrupt: false,
      },
      ...(snap?.competitors ?? []).map((c) => ({
        id: c.name,
        name: c.name,
        brand: c.brand,
        reputation: c.reputation,
        mine: false,
        bankrupt: c.bankrupt,
      })),
    ].sort((a, b) => b.brand - a.brand),
  );

  const columns: Column<(typeof rows)[number]>[] = [
    { key: 'airline', label: 'Airline', width: 'minmax(180px, 1.4fr)', priority: 'primary' },
    { key: 'brand', label: 'Bekanntheit', width: '200px', priority: 'primary', compare: (a, b) => a.brand - b.brand, tooltip: 'Was Werbung gekauft hat. Sie verfällt, sobald das Budget wegfällt.' },
    { key: 'reputation', label: 'Ruf', width: '160px', priority: 'secondary', compare: (a, b) => a.reputation - b.reputation, tooltip: 'Was der Betrieb verdient hat: Auslastung und Bodenpersonal. Nicht käuflich.' },
  ];
</script>

<div class="screen">
  <div class="panel">
    <div class="meter">
      <div class="head">
        <Icon name="marketing" size={16} />
        <span>Bekanntheit</span>
        <b class="num big">{brand.toFixed(0)}</b>
        <StatChip value={drift} tone={drift === 'fallend' ? 'poor' : 'good'} />
      </div>
      <MiniBar value={brand / 100} label={`Ziel ${target.toFixed(0)}`} tone="neutral" />
      <p class="note">
        Das Budget kauft kein Niveau, sondern zieht die Bekanntheit dorthin —
        über Wochen, in beide Richtungen. Wer aufhört zu zahlen, verliert sie
        wieder.
      </p>
    </div>

    <div class="budget">
      <div class="head">
        <span>Budget</span>
        <b class="num big">{money(budget)}</b>
        <span class="dim">pro Tag · {money(budget * 30)} im Monat</span>
      </div>
      <div class="steps">
        {#each STEPS as step (step.label)}
          <button
            class:active={Math.abs(budget - reach * step.multiple) < 1}
            onclick={() => setBudget(reach * step.multiple)}
          >
            {step.label}
          </button>
        {/each}
      </div>
      <p class="note">
        <Tooltip
          text="Der Betrag, der bei dieser Größe die Hälfte des Erreichbaren kauft. Er wächst mit den angebotenen Sitzen — ein größeres Netz spricht zu mehr Leuten."
        >
          <span>Reichweite <span class="info"><Icon name="info" size={12} /></span></span>
        </Tooltip>
        <b class="num">{money(reach)}</b> pro Tag. Jede Verdopplung bringt
        weniger als die davor, und irgendwann kostet sie mehr, als die
        gewonnenen Passagiere einbringen.
      </p>
    </div>
  </div>

  <div class="table-wrap">
    <DataTable {rows} {columns} empty="Keine Airlines.">
      {#snippet cell(row, column)}
        {#if column.key === 'airline'}
          <span class="who" class:mine={row.mine}>
            <Crest name={row.name} size={16} />
            <b>{row.name}</b>
            {#if row.mine}<span class="tag">du</span>{/if}
            {#if row.bankrupt}<span class="dim">insolvent</span>{/if}
          </span>
        {:else if column.key === 'brand'}
          <MiniBar value={row.brand / 100} label={row.brand.toFixed(0)} tone="neutral" />
        {:else if column.key === 'reputation'}
          <MiniBar value={row.reputation / 100} label={row.reputation.toFixed(0)} tone="neutral" />
        {/if}
      {/snippet}
    </DataTable>
  </div>

  <p class="footnote">
    Bekanntheit und Ruf sind zwei verschiedene Dinge: das eine kauft man, das
    andere verdient man sich. Im Buchungsmodell zählt beides — aber eine volle
    Bekanntheit wiegt nur etwa ein Drittel dessen, was der Ruf ausmachen kann.
    Werbung macht keine gute Airline, sie macht eine bekannte.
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
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: var(--space-4);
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

  .note {
    margin: var(--space-3) 0 0;
    font-size: var(--text-xs);
    color: var(--fg-muted);
  }

  .steps {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .steps button {
    min-height: var(--hit-target);
    padding: 0 var(--space-4);
    background: var(--bg-panel-alt);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    color: var(--fg);
    font-size: var(--text-sm);
    cursor: pointer;
  }

  .steps button.active {
    background: var(--bg-chrome);
    border-color: var(--bg-chrome);
    color: #fff;
  }

  .table-wrap {
    flex: 1;
    min-height: 0;
  }

  .who {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .who.mine b {
    color: var(--link);
  }

  .tag {
    padding: 0 var(--space-2);
    background: var(--bg-row-selected);
    border-radius: var(--radius);
    font-size: var(--text-xs);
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
