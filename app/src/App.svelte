<script lang="ts">
  /*
   * The application shell.
   *
   * Layout mirrors the reference UI: a thin title bar on top, the navigation
   * rail on the left with a pinned resource readout, the active screen in the
   * middle, the live event feed on the right, and the keyboard-hint strip
   * along the bottom. Below the touch breakpoint the rail becomes a bottom tab
   * bar and the feed collapses into a single ticker line.
   */
  import './lib/design/tokens.css';
  import { Game, money, SPEEDS, type Speed } from './lib/game.svelte';
  import TitleBar from './lib/design/TitleBar.svelte';
  import SidebarNav, { type NavItem } from './lib/design/SidebarNav.svelte';
  import StatusBar from './lib/design/StatusBar.svelte';
  import Hub from './screens/Hub.svelte';
  import Fleet from './screens/Fleet.svelte';
  import Network from './screens/Network.svelte';
  import Market from './screens/Market.svelte';
  import Finance from './screens/Finance.svelte';
  import Competition from './screens/Competition.svelte';
  import Staff from './screens/Staff.svelte';
  import Airports from './screens/Airports.svelte';
  import Marketing from './screens/Marketing.svelte';
  import Suppliers from './screens/Suppliers.svelte';
  import Charter from './screens/Charter.svelte';
  import SaveDialog from './screens/SaveDialog.svelte';
  import LiveView from './live/LiveView.svelte';
  import Icon from './lib/art/Icon.svelte';
  import Logo from './lib/art/Logo.svelte';
  import KeyArt from './lib/art/KeyArt.svelte';

  const game = new Game();

  let airlineName = $state('Condor Air');
  let homeBase = $state('EDDF');

  /** The live map is a mode, not a screen: it takes the whole window and the
   *  management chrome steps out of the way entirely, as in the reference UI. */
  let liveOpen = $state(false);
  let savesOpen = $state(false);

  const NAV: NavItem[] = [
    { id: 'hub', label: 'Übersicht', icon: 'hub', group: 'betrieb' },
    { id: 'network', label: 'Streckennetz', icon: 'network', group: 'betrieb' },
    { id: 'fleet', label: 'Flotte', icon: 'fleet', group: 'betrieb' },
    { id: 'staff', label: 'Personal', icon: 'passengers', group: 'betrieb' },
    { id: 'airports', label: 'Flughäfen', icon: 'airport', group: 'betrieb' },
    { id: 'market', label: 'Flugzeugmarkt', icon: 'market', group: 'wirtschaft' },
    { id: 'marketing', label: 'Marketing', icon: 'marketing', group: 'wirtschaft' },
    { id: 'suppliers', label: 'Lieferanten', icon: 'suppliers', group: 'wirtschaft' },
    { id: 'charter', label: 'Charter', icon: 'charter', group: 'wirtschaft' },
    { id: 'competition', label: 'Konkurrenz', icon: 'credit', group: 'wirtschaft' },
    { id: 'finance', label: 'Finanzen', icon: 'finance', group: 'wirtschaft' },
  ];

  const HINTS = [
    { keys: 'Leertaste', action: 'Pause' },
    { keys: '1–5', action: 'Geschwindigkeit' },
    { keys: 'N', action: 'Tag überspringen' },
    { keys: 'Esc', action: 'Auswahl aufheben' },
    { keys: 'L', action: 'Live-Karte' },
    { keys: 'S', action: 'Spielstände' },
    { keys: 'Simulation', action: game.backend === 'tauri' ? 'nativ (Shell)' : 'WebAssembly (Worker)' },
  ];

  const snap = $derived(game.snapshot);
  const started = $derived(snap !== null);

  function onKeydown(event: KeyboardEvent) {
    // Never steal keys while the player is typing into a form field.
    const target = event.target as HTMLElement | null;
    if (target && ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName)) return;
    if (!started) return;

    if (event.key === 'Escape') {
      if (savesOpen) {
        savesOpen = false;
        return;
      }
      if (liveOpen) {
        liveOpen = false;
        return;
      }
    }
    // The dialog owns the keyboard while it is open, or typing a save name
    // would also drive the clock.
    if (savesOpen) return;
    if (event.code === 'Space') {
      event.preventDefault();
      game.toggle();
    } else if (event.key.toLowerCase() === 'n') {
      void game.skipDay();
    } else if (event.key.toLowerCase() === 'l') {
      liveOpen = !liveOpen;
    } else if (event.key.toLowerCase() === 's') {
      savesOpen = true;
    } else {
      const index = Number(event.key) - 1;
      if (index >= 0 && index < SPEEDS.length) game.setSpeed(SPEEDS[index] as Speed);
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if !started}
  <div class="boot">
    <div class="boot-art" aria-hidden="true"><KeyArt /></div>
    <form
      class="boot-card"
      onsubmit={(e) => {
        e.preventDefault();
        void game.start({ airline: airlineName, base: homeBase.toUpperCase() });
      }}
    >
      <Logo height={44} />
      <p class="lead">Eine Fluggesellschaft aufbauen — Strecken, Flotte, Bilanz.</p>
      <label>
        Name der Gesellschaft
        <input bind:value={airlineName} required />
      </label>
      <label>
        Heimatbasis (ICAO)
        <input bind:value={homeBase} maxlength="4" required />
      </label>
      <button type="submit" disabled={game.busy}>
        {game.busy ? 'Startet …' : 'Kampagne starten'}
      </button>
      {#if game.error}<p class="error">{game.error}</p>{/if}
    </form>
  </div>
{:else if snap}
  <div class="app">
    <TitleBar
      airline={snap.airlineName}
      phase={`${snap.date} · Tag ${snap.day}`}
      screen={NAV.find((n) => n.id === game.screen)?.label ?? ''}
    >
      {#snippet actions()}
        <div class="clock-group">
          <span class="clock num">{game.clock}</span>
          <button
            class="ctrl"
            class:on={!game.paused}
            onclick={() => game.toggle()}
            aria-label={game.paused ? 'Fortsetzen' : 'Pause'}
          >
            <Icon name={game.paused ? 'play' : 'pause'} size={14} />
          </button>
          {#each SPEEDS as speed (speed)}
            <button
              class="ctrl speed"
              class:on={game.speed === speed && !game.paused}
              onclick={() => game.setSpeed(speed)}
            >
              ×{speed}
            </button>
          {/each}
          <button class="ctrl wide" disabled={game.busy} onclick={() => void game.skipDay()}>
            <Icon name="skipDay" size={13} />Tag überspringen
          </button>
          <button class="ctrl wide live" onclick={() => (liveOpen = true)}>
            <Icon name="airport" size={13} />Live-Karte
          </button>
          <button class="ctrl wide" onclick={() => (savesOpen = true)}>
            <Icon name="save" size={13} />Spielstände
          </button>
        </div>
      {/snippet}
    </TitleBar>

    <div class="body">
      <SidebarNav items={NAV} active={game.screen} onnavigate={(id) => (game.screen = id)}>
        {#snippet footer()}
          <dl class="resources">
            <dt>Kapital</dt>
            <dd class="num" class:negative={snap.cash < 0}>{money(snap.cash)}</dd>
            <dt>Heute</dt>
            <dd class="num" class:negative={snap.today.profit < 0}>{money(snap.today.profit)}</dd>
            <dt>Flotte</dt>
            <dd class="num">{snap.aircraft.length}</dd>
            <dt>Strecken</dt>
            <dd class="num">{snap.routes.length}</dd>
            <dt>Auslastung</dt>
            <dd class="num">{(snap.today.loadFactor * 100).toFixed(0)} %</dd>
          </dl>
        {/snippet}
      </SidebarNav>

      <main class="content">
        {#if game.screen === 'hub'}
          <Hub {game} />
        {:else if game.screen === 'fleet'}
          <Fleet {game} />
        {:else if game.screen === 'network'}
          <Network {game} />
        {:else if game.screen === 'market'}
          <Market {game} />
        {:else if game.screen === 'airports'}
          <Airports {game} />
        {:else if game.screen === 'staff'}
          <Staff {game} />
        {:else if game.screen === 'marketing'}
          <Marketing {game} />
        {:else if game.screen === 'suppliers'}
          <Suppliers {game} />
        {:else if game.screen === 'charter'}
          <Charter {game} />
        {:else if game.screen === 'competition'}
          <Competition {game} />
        {:else if game.screen === 'finance'}
          <Finance {game} />
        {/if}
      </main>

      <aside class="feed">
        <h2>Ereignisse</h2>
        <ul>
          {#each game.feed as entry (entry.id)}
            <li class={entry.tone}>{entry.text}</li>
          {/each}
        </ul>
      </aside>
    </div>

    <div class="ticker">
      {game.feed[0]?.text ?? 'Bereit.'}
    </div>

    <StatusBar hints={HINTS} />
  </div>

  {#if liveOpen}
    <LiveView {game} onclose={() => (liveOpen = false)} />
  {/if}

  {#if savesOpen}
    <SaveDialog {game} onclose={() => (savesOpen = false)} />
  {/if}
{/if}

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: hidden;
  }

  .body {
    display: flex;
    flex: 1;
    min-height: 0;
  }

  .content {
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }

  .feed {
    display: flex;
    flex-direction: column;
    width: 260px;
    flex: none;
    background: var(--bg-panel-alt);
    border-left: 1px solid var(--line);
    min-height: 0;
  }

  .feed h2 {
    margin: 0;
    padding: var(--space-3) var(--space-4);
    font-size: var(--text-sm);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--fg-chrome);
    background: var(--bg-chrome);
    flex: none;
  }

  .feed ul {
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-y: auto;
    flex: 1;
  }

  .feed li {
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--line);
    font-size: var(--text-sm);
    line-height: 1.35;
    border-left: 3px solid transparent;
  }
  .feed li.good {
    border-left-color: var(--value-good);
  }
  .feed li.warn {
    border-left-color: var(--highlight);
  }
  .feed li.bad {
    border-left-color: var(--accent);
    background: var(--value-bad-bg);
  }

  .ticker {
    display: none;
  }

  .clock-group {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }

  .clock {
    font-size: var(--text-md);
    color: #fff;
    margin-right: var(--space-3);
    min-width: 44px;
  }

  .ctrl {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    min-width: var(--hit-target);
    min-height: calc(var(--hit-target) - 4px);
    padding: 0 var(--space-3);
    background: var(--bg-chrome);
    color: var(--fg-chrome-dim);
    border: 1px solid var(--line-chrome);
    border-radius: var(--radius);
    cursor: pointer;
    font-size: var(--text-sm);
  }
  .ctrl:hover:not(:disabled) {
    color: #fff;
  }
  .ctrl.on {
    background: var(--accent);
    color: #fff;
    border-color: var(--accent);
    font-weight: 700;
  }
  .ctrl:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
  .ctrl.wide {
    margin-left: var(--space-3);
    white-space: nowrap;
  }

  .ctrl.live {
    margin-left: var(--space-2);
    border-color: var(--highlight);
    color: var(--highlight);
  }

  .resources {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: var(--space-1) var(--space-3);
    margin: 0;
  }
  .resources dt {
    color: var(--fg-chrome-dim);
  }
  .resources dd {
    margin: 0;
    color: var(--fg-chrome);
  }
  .negative {
    color: var(--accent-soft);
  }

  /* --- boot screen --- */
  .boot {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: flex-start;
    height: 100%;
    padding: var(--space-6);
    background: var(--bg-chrome-dark);
    overflow: hidden;
  }

  .boot-art {
    position: absolute;
    inset: 0;
  }

  /* The form sits on the left because the picture's composition leaves that
     third quiet - see the prompt in docs/art-prompts.md, which asks for it.
     The scrim is what makes the inputs legible over either version. */
  .boot-card {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    width: min(380px, 100%);
    margin-left: min(6vw, 72px);
    padding: var(--space-7);
    background: color-mix(in srgb, var(--bg-panel) 94%, transparent);
    backdrop-filter: blur(3px);
    border: 1px solid var(--line);
    box-shadow: var(--shadow-float);
  }

  .lead {
    margin: 0;
    color: var(--fg-muted);
  }

  .boot-card label {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    font-size: var(--text-sm);
    color: var(--fg-muted);
  }

  .boot-card input {
    min-height: var(--hit-target);
    padding: 0 var(--space-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    background: #fff;
    font: inherit;
    font-size: var(--text-md);
    color: var(--fg);
  }

  .boot-card button {
    min-height: calc(var(--hit-target) + 8px);
    background: var(--accent);
    color: #fff;
    border: none;
    border-radius: var(--radius);
    font-weight: 700;
    font-size: var(--text-md);
    cursor: pointer;
  }

  .error {
    margin: 0;
    color: var(--accent);
    font-size: var(--text-sm);
  }

  @media (max-width: 900px) {
    .boot {
      justify-content: center;
    }

    .boot-card {
      margin-left: 0;
    }
  }

  @media (pointer: coarse), (max-width: 900px) {
    .feed {
      display: none;
    }

    .ticker {
      display: block;
      flex: none;
      padding: var(--space-3) var(--space-4);
      /* Sits above the bottom tab bar. */
      margin-bottom: calc(var(--hit-target) + env(safe-area-inset-bottom, 0px));
      background: var(--bg-chrome-dark);
      color: var(--fg-chrome);
      font-size: var(--text-sm);
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
  }
</style>
