<script lang="ts">
  /*
   * The charter board.
   *
   * Every standing cost in the game punishes an idle aircraft, and a route is
   * not always the answer: it needs slots at both ends and a market that wants
   * the seats every day. A charter is one job for one aeroplane, paid on
   * delivery — and the two things the screen has to make unmissable are that
   * the aircraft must already be standing at the origin, and that accepting is
   * a commitment with a penalty attached.
   *
   * Which aircraft could fly a job is worked out in the core, not here: the
   * answer needs range, runway, condition, crew and the apron at both ends,
   * and a second copy of those rules in the front end would be one that could
   * disagree with the command.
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
  const fleet = $derived(new Map((snap?.aircraft ?? []).map((a) => [a.id, a])));

  /* Which aircraft the player has picked for each job. Keyed by charter id and
     defaulted to the first one the core says is ready. */
  let chosen = $state<Record<string, string>>({});

  const rows = $derived(
    (snap?.charters ?? []).map((charter) => ({
      ...charter,
      id: charter.id,
      taken: charter.aircraftId !== null,
      ready: charter.readyAircraft.length,
    })),
  );

  const open = $derived(rows.filter((r) => !r.taken));
  const working = $derived(rows.filter((r) => r.taken));
  const takeable = $derived(open.filter((r) => r.ready > 0).length);

  function accept(charterId: string, aircraftId: string) {
    game.send({ kind: 'acceptCharter', charterId, aircraftId });
  }

  const registration = (id: string) => fleet.get(id)?.registration ?? id;

  const columns: Column<(typeof rows)[number]>[] = [
    { key: 'route', label: 'Auftrag', width: 'minmax(150px, 1.1fr)', priority: 'primary', compare: (a, b) => a.origin.localeCompare(b.origin) },
    { key: 'pax', label: 'Passagiere', width: '110px', align: 'right', priority: 'primary', compare: (a, b) => a.passengers - b.passengers },
    { key: 'distance', label: 'Distanz', width: '100px', align: 'right', priority: 'detail', compare: (a, b) => a.distanceKm - b.distanceKm },
    { key: 'fee', label: 'Honorar', width: '120px', align: 'right', priority: 'primary', compare: (a, b) => a.fee - b.fee },
    { key: 'penalty', label: 'Vertragsstrafe', width: '120px', align: 'right', priority: 'detail', compare: (a, b) => a.penalty - b.penalty },
    { key: 'days', label: 'Frist', width: '90px', align: 'right', priority: 'primary', compare: (a, b) => a.daysLeft - b.daysLeft },
    { key: 'action', label: '', width: 'minmax(200px, 240px)', align: 'right', priority: 'primary' },
  ];
</script>

<div class="screen">
  <div class="bar">
    <span>
      <Icon name="charter" size={15} />
      {open.length} Aufträge ·
      <b class="num">{takeable}</b> davon jetzt fliegbar
      {#if working.length > 0}
        <span class="dim">· {working.length} in Arbeit</span>
      {/if}
    </span>
    <span class="dim">
      Nur mit einer freien Maschine, die am Startflughafen steht.
    </span>
  </div>

  <div class="table-wrap">
    <DataTable {rows} {columns} empty="Nichts am Brett. Es kommt neue Arbeit herein.">
      {#snippet cell(row, column)}
        {#if column.key === 'route'}
          <span class="who">
            <b>{row.origin}</b>
            <span class="dim">→</span>
            <b>{row.destination}</b>
          </span>
        {:else if column.key === 'pax'}
          <span class="num">{row.passengers}</span>
        {:else if column.key === 'distance'}
          <span class="num dim">{Math.round(row.distanceKm)} km</span>
        {:else if column.key === 'fee'}
          <span class="num">{money(row.fee)}</span>
        {:else if column.key === 'penalty'}
          <span class="num dim">{money(row.penalty)}</span>
        {:else if column.key === 'days'}
          <StatChip
            value={`${row.daysLeft} T`}
            tone={row.daysLeft <= 1 ? 'bad' : row.daysLeft <= 3 ? 'poor' : 'ok'}
          />
        {:else if column.key === 'action'}
          {#if row.taken}
            <span class="who">
              <Icon name="fleet" size={13} />
              <b>{registration(row.aircraftId ?? '')}</b>
              <StatChip
                value={row.delivered ? 'auf dem Rückweg' : 'unterwegs'}
                tone={row.delivered ? 'good' : 'ok'}
              />
            </span>
          {:else if row.ready === 0}
            <Tooltip
              text="Keine passende Maschine: Sie muss frei sein, eine Crew haben, am Startflughafen stehen, groß genug sein und die Strecke schaffen."
            >
              <span class="dim none">keine Maschine frei</span>
            </Tooltip>
          {:else}
            <span class="take">
              {#if row.ready > 1}
                <select
                  value={chosen[row.id] ?? row.readyAircraft[0]}
                  onchange={(e) => (chosen[row.id] = e.currentTarget.value)}
                >
                  {#each row.readyAircraft as id (id)}
                    <option value={id}>{registration(id)}</option>
                  {/each}
                </select>
              {:else}
                <span class="dim">{registration(row.readyAircraft[0])}</span>
              {/if}
              <button onclick={() => accept(row.id, chosen[row.id] ?? row.readyAircraft[0])}>
                Annehmen
              </button>
            </span>
          {/if}
        {/if}
      {/snippet}
    </DataTable>
  </div>

  <p class="footnote">
    Ein angenommener Auftrag ist eine Zusage: Wird er nicht rechtzeitig
    geflogen, ist die Vertragsstrafe fällig. Geflogen wird hin und zurück, die
    Maschine steht danach wieder am Ausgangsflughafen — und sie belegt
    währenddessen Bewegungen an beiden Enden wie jeder andere Flug auch.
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

  .who {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .take {
    display: inline-flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-2);
  }

  .take select {
    min-height: calc(var(--hit-target) - 4px);
    background: var(--bg-row);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    color: var(--fg);
    font-family: var(--font-num);
    font-size: var(--text-sm);
  }

  .take button {
    min-height: calc(var(--hit-target) - 4px);
    padding: 0 var(--space-4);
    background: var(--bg-chrome);
    border: 1px solid var(--bg-chrome);
    border-radius: var(--radius);
    color: #fff;
    font-size: var(--text-sm);
    cursor: pointer;
  }

  .dim {
    color: var(--fg-muted);
  }

  .none {
    font-size: var(--text-xs);
  }

  .footnote {
    flex: none;
    margin: 0;
    font-size: var(--text-xs);
    color: var(--fg-muted);
  }
</style>
