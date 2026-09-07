<script lang="ts">
  /*
   * Saving and loading.
   *
   * One dialog for both directions, because they share the same list and the
   * player is choosing between the same things either way. Loading and
   * overwriting both ask first: they are the two actions here that destroy
   * something.
   */
  import type { Game } from '../lib/game.svelte';
  import { money } from '../lib/game.svelte';

  interface Props {
    game: Game;
    onclose: () => void;
  }

  let { game, onclose }: Props = $props();

  let name = $state('');
  let confirming = $state<{ kind: 'load' | 'overwrite' | 'delete'; slot: string } | null>(null);
  let nameError = $state<string | null>(null);

  const saves = $derived(game.saves);
  const manual = $derived(saves.filter((s) => !s.autosave));
  const autos = $derived(saves.filter((s) => s.autosave));

  /** Mirrors `sim_core::slot::validate_slot`, so the player is told before the
   *  round trip rather than after it. The core still has the final say. */
  function checkName(value: string): string | null {
    if (value.length === 0) return 'Bitte einen Namen eingeben.';
    if (value.length > 48) return 'Höchstens 48 Zeichen.';
    if (!/^[A-Za-z0-9_-]+$/.test(value)) return 'Erlaubt sind Buchstaben, Ziffern, - und _.';
    return null;
  }

  async function saveNew() {
    const error = checkName(name);
    nameError = error;
    if (error) return;
    if (saves.some((s) => s.slot === name)) {
      confirming = { kind: 'overwrite', slot: name };
      return;
    }
    if (await game.saveTo(name)) name = '';
  }

  async function confirm() {
    if (!confirming) return;
    const { kind, slot } = confirming;
    confirming = null;
    if (kind === 'load') {
      if (await game.loadFrom(slot)) onclose();
    } else if (kind === 'overwrite') {
      if (await game.saveTo(slot)) name = '';
    } else {
      await game.deleteSave(slot);
    }
  }

  function formatWhen(millis: number): string {
    if (!millis) return '—';
    return new Date(millis).toLocaleString('de-DE', {
      dateStyle: 'short',
      timeStyle: 'short',
    });
  }
</script>

<div class="scrim" role="presentation" onclick={onclose}></div>

<div class="dialog" role="dialog" aria-modal="true" aria-label="Spielstände">
  <header>
    <b>Spielstände</b>
    <button class="icon" onclick={onclose} aria-label="Schließen">×</button>
  </header>

  <div class="body">
    <section class="new">
      <label>
        Neuer Spielstand
        <input
          bind:value={name}
          placeholder="z. B. vor-dem-Umbau"
          maxlength="48"
          oninput={() => (nameError = null)}
          onkeydown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              void saveNew();
            }
          }}
        />
      </label>
      <button class="primary" disabled={game.saving} onclick={() => void saveNew()}>
        Speichern
      </button>
    </section>
    {#if nameError}<p class="error">{nameError}</p>{/if}

    {#snippet slotList(entries: typeof saves, empty: string)}
      {#if entries.length === 0}
        <p class="dim">{empty}</p>
      {:else}
        <ul class="slots">
          {#each entries as slot (slot.slot)}
            <li>
              <div class="what">
                <b>{slot.slot}</b>
                <span class="dim">
                  {slot.airline} · {slot.date} · Tag {slot.day} ·
                  {slot.aircraft} Flugzeuge · {slot.routes} Strecken
                </span>
                <span class="when">{formatWhen(slot.savedAt)} · {money(slot.cash)}</span>
              </div>
              <div class="actions">
                <button
                  disabled={game.saving}
                  onclick={() => (confirming = { kind: 'load', slot: slot.slot })}>Laden</button
                >
                <button
                  class="danger"
                  disabled={game.saving}
                  onclick={() => (confirming = { kind: 'delete', slot: slot.slot })}
                  aria-label="{slot.slot} löschen">Löschen</button
                >
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    {/snippet}

    <h4>Eigene Spielstände</h4>
    {@render slotList(manual, 'Noch nichts gespeichert.')}

    <h4>
      Automatisch
      <label class="toggle">
        <input type="checkbox" bind:checked={game.autosaveEnabled} />
        aktiv
      </label>
    </h4>
    <p class="hint">Am Ende jedes Spieltags, rotierend über fünf Plätze.</p>
    {@render slotList(autos, 'Noch kein Tag abgeschlossen.')}
  </div>

  {#if confirming}
    <div class="confirm">
      <p>
        {#if confirming.kind === 'load'}
          <b>{confirming.slot}</b> laden? Der aktuelle Spielstand geht verloren, falls er nicht
          gespeichert ist.
        {:else if confirming.kind === 'overwrite'}
          <b>{confirming.slot}</b> überschreiben?
        {:else}
          <b>{confirming.slot}</b> endgültig löschen?
        {/if}
      </p>
      <div class="confirm-actions">
        <button onclick={() => (confirming = null)}>Abbrechen</button>
        <button class="primary" onclick={() => void confirm()}>
          {confirming.kind === 'load' ? 'Laden' : confirming.kind === 'overwrite' ? 'Überschreiben' : 'Löschen'}
        </button>
      </div>
    </div>
  {/if}
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    background: rgba(0, 0, 0, 0.45);
  }

  .dialog {
    position: fixed;
    z-index: 51;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: min(560px, calc(100vw - 24px));
    max-height: min(80vh, 700px);
    display: flex;
    flex-direction: column;
    background: var(--bg-panel);
    border: 1px solid var(--line-strong);
    box-shadow: var(--shadow-float);
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex: none;
    padding: 0 var(--space-3) 0 var(--space-5);
    height: calc(var(--header-height) + 6px);
    background: var(--bg-chrome);
    color: #fff;
  }

  .icon {
    background: none;
    border: none;
    color: var(--fg-chrome);
    font-size: var(--text-xl);
    line-height: 1;
    cursor: pointer;
    min-width: var(--hit-target);
    min-height: var(--hit-target);
  }

  .body {
    padding: var(--space-5);
    overflow-y: auto;
  }

  .new {
    display: flex;
    align-items: flex-end;
    gap: var(--space-4);
  }

  label {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    flex: 1;
    font-size: var(--text-sm);
    color: var(--fg-muted);
  }

  .new input {
    min-height: var(--hit-target);
    padding: 0 var(--space-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    background: #fff;
    font: inherit;
    font-size: var(--text-base);
    color: var(--fg);
  }

  h4 {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-3);
    margin: var(--space-6) 0 var(--space-2);
    padding-bottom: var(--space-2);
    border-bottom: 1px solid var(--line);
    font-size: var(--text-sm);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--fg-muted);
  }

  .toggle {
    flex-direction: row;
    align-items: center;
    gap: var(--space-2);
    flex: none;
    text-transform: none;
    letter-spacing: 0;
  }

  .hint {
    margin: 0 0 var(--space-3);
    font-size: var(--text-sm);
    color: var(--fg-faint);
  }

  .slots {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .slots li {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-3) var(--space-4);
    background: var(--bg-row);
    border: 1px solid var(--line);
  }

  .what {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-width: 0;
  }

  .when {
    font-size: var(--text-sm);
    color: var(--fg-faint);
  }

  .actions {
    display: flex;
    gap: var(--space-2);
    flex: none;
  }

  button {
    min-height: var(--hit-target);
    padding: 0 var(--space-4);
    background: #fff;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    cursor: pointer;
    font-size: var(--text-base);
  }

  button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  button.primary {
    background: var(--bg-chrome);
    border-color: var(--bg-chrome-dark);
    color: #fff;
    font-weight: 600;
  }

  button.danger {
    color: var(--accent);
    border-color: var(--accent);
  }

  .confirm {
    position: absolute;
    inset: auto 0 0 0;
    padding: var(--space-5);
    background: var(--bg-panel-alt);
    border-top: 1px solid var(--line-strong);
  }

  .confirm p {
    margin: 0 0 var(--space-4);
  }

  .confirm-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-3);
  }

  .error {
    margin: var(--space-2) 0 0;
    color: var(--accent);
    font-size: var(--text-sm);
  }

  .dim {
    margin: 0;
    color: var(--fg-faint);
    font-size: var(--text-sm);
  }

  @media (max-width: 900px) {
    .dialog {
      inset: 0;
      width: auto;
      max-height: none;
      transform: none;
      top: 0;
      left: 0;
    }
    .slots li {
      flex-direction: column;
      align-items: stretch;
      gap: var(--space-3);
    }
    .actions button {
      flex: 1;
    }
  }
</style>
