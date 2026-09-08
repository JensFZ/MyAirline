<script lang="ts">
  /*
   * The payroll.
   *
   * Until now every cost in the game stopped when the aircraft did — fuel,
   * block hours, airport charges, aircraft upkeep. Salaries are the first line
   * that is owed on a day nothing flies, which is what turns an operating
   * margin into a result the airline has to earn.
   *
   * Two of the four roles are a hard constraint rather than a bill: without
   * flight and cabin crew an aircraft does not depart, and the screen says so
   * in the one place it matters, at the top.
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
  const rows = $derived((snap?.staff ?? []).map((role) => ({ ...role, id: role.role })));
  const uncrewed = $derived(snap?.uncrewedAircraft ?? 0);
  const fleet = $derived(snap?.aircraft.length ?? 0);

  const dailyTotal = $derived(rows.reduce((sum, role) => sum + role.dailyCost, 0));
  const shortTotal = $derived(
    rows.reduce((sum, role) => sum + Math.max(0, role.required - role.employed), 0),
  );

  /* German labels and what each role actually does. The core speaks in enum
     labels; the player should not have to. */
  const ROLES: Record<string, { label: string; effect: string }> = {
    Pilot: {
      label: 'Piloten',
      effect: 'Ohne vollständige Cockpit-Crew bleibt eine Maschine am Boden.',
    },
    Cabin: {
      label: 'Kabinenpersonal',
      effect: 'Wie bei den Piloten: fehlt die Kabinenbesetzung, startet das Flugzeug nicht.',
    },
    Technician: {
      label: 'Technik',
      effect: 'Hält den Verschleiß auf. Eine volle Besetzung verlangsamt den Zustandsverfall spürbar.',
    },
    Ground: {
      label: 'Bodenpersonal',
      effect:
        'Abfertigung an jedem angeflogenen Flughafen. Unterbesetzung stoppt keinen Flug, kostet aber Ruf — und damit Nachfrage.',
    },
  };

  const label = (role: string) => ROLES[role]?.label ?? role;

  function hire(role: string, count: number) {
    game.send({ kind: 'hireStaff', role, count });
  }

  function fire(role: string, count: number) {
    game.send({ kind: 'fireStaff', role, count });
  }

  const columns: Column<(typeof rows)[number]>[] = [
    { key: 'role', label: 'Bereich', width: 'minmax(160px, 1.2fr)', priority: 'primary' },
    { key: 'employed', label: 'Beschäftigt', width: '110px', align: 'right', priority: 'primary', compare: (a, b) => a.employed - b.employed },
    { key: 'required', label: 'Benötigt', width: '100px', align: 'right', priority: 'primary', compare: (a, b) => a.required - b.required, tooltip: 'Aus Flotte und Streckennetz abgeleitet, nie gespeichert. Ein weiteres Flugzeug oder ein neuer Zielflughafen ändert diese Zahl sofort.' },
    { key: 'salary', label: 'Tagesgehalt', width: '120px', align: 'right', priority: 'detail', compare: (a, b) => a.dailySalary - b.dailySalary },
    { key: 'cost', label: 'Kosten/Tag', width: '130px', align: 'right', priority: 'secondary', compare: (a, b) => a.dailyCost - b.dailyCost },
    { key: 'actions', label: '', width: '210px', align: 'right', priority: 'primary' },
  ];
</script>

<div class="screen">
  <div class="bar">
    <span>
      Lohnkosten <b class="num">{money(dailyTotal)}</b> pro Tag
      <span class="dim">· {money(dailyTotal * 30)} im Monat</span>
    </span>
    <span class="dim">
      Gehälter werden jeden Tag fällig, auch wenn nichts fliegt.
    </span>
  </div>

  {#if uncrewed > 0}
    <p class="alarm">
      <Icon name="warning" size={15} />
      <span>
        <b>{uncrewed} von {fleet} Flugzeugen ohne Crew.</b>
        Sie bleiben am Boden, bis genug Piloten und Kabinenpersonal da sind.
      </span>
    </p>
  {:else if shortTotal > 0}
    <p class="note">
      <Icon name="info" size={14} />
      <span>{shortTotal} Stellen unbesetzt. Fliegen kann die Flotte, aber es kostet Ruf oder Substanz.</span>
    </p>
  {/if}

  <div class="table-wrap">
    <DataTable rows={rows} {columns} empty="Keine Personaldaten.">
      {#snippet cell(row, column)}
        {#if column.key === 'role'}
          <Tooltip text={ROLES[row.role]?.effect ?? ''}>
            <b>{label(row.role)}</b>
          </Tooltip>
        {:else if column.key === 'employed'}
          <span class="num">{row.employed}</span>
        {:else if column.key === 'required'}
          {#if row.employed < row.required}
            <StatChip value={`${row.required}`} tone="bad" />
          {:else}
            <span class="num dim">{row.required}</span>
          {/if}
        {:else if column.key === 'salary'}
          <span class="num">{money(row.dailySalary)}</span>
        {:else if column.key === 'cost'}
          <span class="num">{money(row.dailyCost)}</span>
        {:else if column.key === 'actions'}
          <span class="actions">
            {#if row.employed < row.required}
              <button
                class="fill"
                onclick={() => hire(row.role, row.required - row.employed)}
                title={`Einstellungskosten ${money(row.hireCost * (row.required - row.employed))}`}
              >
                Lücke füllen (+{row.required - row.employed})
              </button>
            {/if}
            <button onclick={() => hire(row.role, 1)} title={`Einstellungskosten ${money(row.hireCost)}`}>
              <Icon name="plus" size={13} />
            </button>
            <button
              onclick={() => fire(row.role, 1)}
              disabled={row.employed === 0}
              title={`Abfindung ${money(row.fireCost)}`}
            >
              <Icon name="minus" size={13} />
            </button>
          </span>
        {/if}
      {/snippet}
    </DataTable>
  </div>

  <p class="footnote">
    Einstellen kostet einmalig 20 Tagesgehälter, Entlassen 45 — deshalb ist die
    Belegschaft eine Entscheidung und kein Regler, den man jeden Morgen neu
    stellt.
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

  .bar b {
    font-size: var(--text-lg);
  }

  .alarm,
  .note {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    flex: none;
    margin: 0;
    padding: var(--space-3) var(--space-4);
    font-size: var(--text-sm);
  }

  .alarm {
    background: var(--value-bad-bg, #fbe4e2);
    border-left: 3px solid var(--value-bad);
    color: var(--value-bad);
  }

  .note {
    background: var(--value-poor-bg, #fbe6cc);
    border-left: 3px solid var(--value-poor);
    color: var(--value-poor);
  }

  .table-wrap {
    flex: 1;
    min-height: 0;
  }

  .dim {
    color: var(--fg-muted);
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
    justify-content: center;
    min-height: calc(var(--hit-target) - 6px);
    min-width: calc(var(--hit-target) - 6px);
    padding: 0 var(--space-2);
    background: var(--bg-panel-alt);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    cursor: pointer;
    color: var(--fg);
  }

  .actions button:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .actions .fill {
    padding: 0 var(--space-3);
    background: var(--bg-chrome);
    border-color: var(--bg-chrome);
    color: #fff;
    font-size: var(--text-sm);
    white-space: nowrap;
  }

  .footnote {
    flex: none;
    margin: 0;
    font-size: var(--text-xs);
    color: var(--fg-muted);
  }
</style>
