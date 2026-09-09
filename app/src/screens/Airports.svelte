<script lang="ts">
  /*
   * Airport capacity, and the one thing an airline can do about it.
   *
   * Every airport has a finite number of movements a day, and a round trip
   * takes two at each end. Until this screen existed the player could see the
   * consequence — a refused route — without ever seeing the cause.
   *
   * A gate reserves movements the airport already has so a rival cannot take
   * them first - and the rivals hold gates of their own, so the room on offer
   * here is what nobody else has claimed. It creates no capacity, and it cannot be leased out from under
   * an airline that is already flying, so it only helps ahead of time. That is
   * the honest shape of the lever and the screen says so rather than implying
   * a full airport can be bought into.
   *
   * A maintenance bay is the other half of what an airline builds on the
   * ground, and it belongs on the same screen for the same reason: both are
   * standing costs bought at a place, both are capped by how much room the
   * airport has, and the decision is always about one airport at a time.
   */
  import type { Game } from '../lib/game.svelte';
  import { money } from '../lib/game.svelte';
  import DataTable, { type Column } from '../lib/design/DataTable.svelte';
  import MiniBar from '../lib/design/MiniBar.svelte';
  import StatChip from '../lib/design/StatChip.svelte';
  import Tooltip from '../lib/design/Tooltip.svelte';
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

  /* What a holding actually keeps free. A reservation is a total, not an
     addition: the part the airline is already flying was never available to
     anyone else, so only what exceeds it protects anything. Worth showing,
     because a lease that protects nothing looks exactly like one that does. */
  const protectedAt = (row: { reserved: number; mine: number }) =>
    Math.max(0, row.reserved - row.mine);

  const held = $derived(rows.filter((a) => a.gates > 0));
  const based = $derived(rows.filter((a) => a.hangarBays > 0));
  const dailyGateCost = $derived(held.reduce((sum, a) => sum + a.gates * a.gateDailyCost, 0));
  const dailyBayCost = $derived(
    based.reduce((sum, a) => sum + a.hangarBays * a.bayDailyCost, 0),
  );
  const cash = $derived(snap?.cash ?? 0);

  function lease(airport: string, count: number) {
    game.send({ kind: 'leaseGates', airport, count });
  }

  function release(airport: string, count: number) {
    game.send({ kind: 'releaseGates', airport, count });
  }

  function build(airport: string, bays: number) {
    game.send({ kind: 'buildHangar', airport, bays });
  }

  function close(airport: string, bays: number) {
    game.send({ kind: 'closeHangar', airport, bays });
  }

  const columns: Column<(typeof rows)[number]>[] = [
    { key: 'airport', label: 'Flughafen', width: 'minmax(150px, 1.2fr)', priority: 'primary', compare: (a, b) => a.code.localeCompare(b.code) },
    { key: 'load', label: 'Auslastung', width: '180px', priority: 'primary', compare: (a, b) => a.load - b.load, tooltip: 'Bewegungen aller Airlines gegen die Kapazität des Flughafens. Ein Umlauf sind zwei Bewegungen an jedem Ende.' },
    { key: 'mine', label: 'davon du', width: '90px', align: 'right', priority: 'secondary', compare: (a, b) => a.mine - b.mine },
    { key: 'gates', label: 'Gates', width: '180px', align: 'right', priority: 'secondary', compare: (a, b) => a.gates - b.gates, tooltip: 'Gates und die Bewegungen, die sie dir zusätzlich freihalten. Ein Gate schafft keine Kapazität — und was du ohnehin fliegst, hält es für niemanden frei.' },
    { key: 'bays', label: 'Werft', width: '180px', align: 'right', priority: 'secondary', compare: (a, b) => a.hangarBays - b.hangarBays, tooltip: 'Eigene Wartungsplätze. Sie erlauben nichts Neues — sie machen dieselbe Wartung billiger und kürzer, und nur für Maschinen, die hier stehen.' },
    { key: 'cost', label: 'Kosten/Tag', width: '110px', align: 'right', priority: 'detail', compare: (a, b) => dailyCost(a) - dailyCost(b) },
  ];

  const dailyCost = (row: (typeof rows)[number]) =>
    row.gates * row.gateDailyCost + row.hangarBays * row.bayDailyCost;
</script>

<div class="screen">
  <div class="bar">
    <span>
      {held.length} Flughäfen mit Gates ·
      <b class="num">{money(dailyGateCost)}</b> Miete pro Tag
      <span class="dim">
        · {based.length} mit eigener Werft · <b class="num">{money(dailyBayCost)}</b> Unterhalt
      </span>
    </span>
    <span class="dim">
      Beides ist jeden Tag fällig, ob genutzt oder nicht.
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
            {#if row.reservedByRivals > 0}
              <Tooltip
                text={`${row.reservedByRivals} Bewegungen sind von anderen Airlines reserviert. Sie fliegen dort noch nicht — aber die Plätze sind vergeben.`}
              >
                <span class="reserved">+{row.reservedByRivals}</span>
              </Tooltip>
            {/if}
          </span>
        {:else if column.key === 'mine'}
          <span class="num" class:dim={row.mine === 0}>{row.mine}</span>
        {:else if column.key === 'gates'}
          <span class="holding">
            {#if row.gates > 0}
              <Tooltip
                text={protectedAt(row) > 0
                  ? `${row.gates} Gates reservieren ${row.reserved} Bewegungen; ${row.mine} davon fliegst du bereits, ${protectedAt(row)} bleiben für dich frei.`
                  : `${row.gates} Gates reservieren ${row.reserved} Bewegungen — genau die, die du ohnehin fliegst. Sie halten niemanden ab, bis du mehr reservierst als du nutzt.`}
              >
                <StatChip
                  value={`${row.gates} · +${protectedAt(row)}`}
                  tone={protectedAt(row) > 0 ? 'good' : 'poor'}
                />
              </Tooltip>
            {:else}
              <span class="num dim">—</span>
            {/if}
            <span class="actions">
              <button
                onclick={() => lease(row.code, 1)}
                disabled={row.leasable === 0 || row.gateSetupCost > cash}
                title={row.leasable === 0
                  ? 'Kein freier Platz mehr — ein Gate kann keiner Airline weggenommen werden, die schon fliegt.'
                  : `Einmalig ${money(row.gateSetupCost)}, danach ${money(row.gateDailyCost)} pro Tag · ${row.leasable} verfügbar`}
              >
                <Icon name="plus" size={13} />
              </button>
              <button
                onclick={() => release(row.code, 1)}
                disabled={row.gates === 0}
                title="Gate zurückgeben. Die Einrichtungskosten werden nicht erstattet."
              >
                <Icon name="minus" size={13} />
              </button>
            </span>
          </span>
        {:else if column.key === 'bays'}
          <span class="holding">
            {#if row.hangarBays > 0}
              <StatChip
                value={`${row.hangarBays} · ${row.baysInUse} belegt`}
                tone={row.baysInUse >= row.hangarBays ? 'poor' : 'good'}
              />
            {:else}
              <span class="num dim">—</span>
            {/if}
            <span class="actions">
              <button
                onclick={() => build(row.code, 1)}
                disabled={row.buildableBays === 0 || row.bayBuildCost > cash}
                title={row.buildableBays === 0
                  ? 'Der Flughafen hat keinen Platz mehr für weitere Wartungsplätze.'
                  : `Bau ${money(row.bayBuildCost)}, danach ${money(row.bayDailyCost)} Unterhalt pro Tag · noch ${row.buildableBays} möglich`}
              >
                <Icon name="plus" size={13} />
              </button>
              <button
                onclick={() => close(row.code, 1)}
                disabled={row.hangarBays === 0 || row.hangarBays === row.baysInUse}
                title="Wartungsplatz aufgeben. Der Bau wird nicht erstattet, und ein belegter Platz lässt sich nicht schließen."
              >
                <Icon name="minus" size={13} />
              </button>
            </span>
          </span>
        {:else if column.key === 'cost'}
          <span class="num" class:dim={dailyCost(row) === 0}>
            {dailyCost(row) === 0 ? '—' : money(dailyCost(row))}
          </span>
        {/if}
      {/snippet}
    </DataTable>
  </div>

  <p class="footnote">
    Ein Gate kann keiner Airline weggenommen werden, die schon fliegt — an einem
    vollen Flughafen ist nichts mehr zu holen. Der Hebel wirkt vorher, nicht
    danach. Eine eigene Werft nimmt Maschinen, die hier stehen und unter 45 %
    Zustand gefallen sind, von selbst herein; ein belegter Platz steht der
    nächsten Maschine nicht zur Verfügung. Die Konkurrenz mietet ebenfalls
    Gates: <b>+N</b> in der Auslastung sind Bewegungen, die vergeben sind,
    obwohl dort noch niemand fliegt.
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

  .reserved {
    font-family: var(--font-num);
    font-size: var(--text-xs);
    color: var(--value-poor);
  }

  .holding {
    display: inline-flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-3);
    min-width: 0;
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

  .footnote {
    flex: none;
    margin: 0;
    font-size: var(--text-xs);
    color: var(--fg-muted);
  }
</style>
