/*
 * The game session: the UI's single source of truth.
 *
 * It holds no world state of its own — only the latest snapshot the core sent
 * back, plus presentation concerns the core has no business knowing about:
 * which screen is open, what is selected, how fast the clock is running.
 *
 * The clock lives here rather than in the core on purpose. The core advances
 * only when told to, so pause, time acceleration and "skip the day" are all
 * just different call patterns against the same `tick` command — no special
 * cases inside the simulation, and replays stay exact.
 */
import {
  SimClient,
  type Catalog,
  type Command,
  type Event,
  type FinanceReport,
  type SaveSlotView,
  type Snapshot,
} from './bridge/sim';

/** The acceleration steps from the reference UI. */
export const SPEEDS = [1, 2, 4, 8, 16] as const;
export type Speed = (typeof SPEEDS)[number];

/** Simulated minutes advanced per real second at x1. A full day then takes
 *  two real minutes at x1 and about eight seconds at x16. */
const MINUTES_PER_SECOND = 12;

/** The ticker keeps only this many entries; it is a live feed, not an archive. */
const MAX_FEED = 200;

/** Autosave slots, matching `sim_core::slot::AUTOSAVE_SLOTS`. The game rotates
 *  through them so a bad decision stays a few days recoverable. */
const AUTOSAVE_SLOTS = 5;

export interface FeedEntry {
  id: number;
  text: string;
  tone: 'info' | 'good' | 'warn' | 'bad';
}

/* The core keeps prose out of the simulation and reports incidents as data.
   This is where they become German - one place, so a new kind of incident is
   one sentence to write and not a search through the screens. */
export function incidentText(kind: string, place: string, severity: number, days: number): string {
  switch (kind) {
    case 'AirportDisrupted':
      return severity >= 0.95
        ? `${place} ist gesperrt — ${days} Tage`
        : `${place} eingeschränkt: ${(severity * 100).toFixed(0)} % der Bewegungen fallen aus, ${days} Tage`;
    case 'FuelShock':
      return severity >= 0
        ? `Kerosinpreis springt um ${(severity * 100).toFixed(0)} %`
        : `Kerosinpreis fällt um ${(-severity * 100).toFixed(0)} %`;
    case 'DemandSurge':
      return `Andrang auf ${place}: ${(severity * 100).toFixed(0)} % mehr Nachfrage, ${days} Tage`;
    default:
      return `${kind} ${place}`;
  }
}

function incidentOverText(kind: string, place: string): string {
  switch (kind) {
    case 'AirportDisrupted':
      return `${place} wieder frei`;
    case 'DemandSurge':
      return `Andrang auf ${place} ist vorbei`;
    default:
      return `${kind} ${place} vorbei`;
  }
}

export class Game {
  #client = new SimClient();
  #timer: number | null = null;
  #feedId = 0;
  /** Guards against issuing a new tick while the previous one is still in the
   *  worker, which would otherwise queue up and make the clock run away. */
  #ticking = false;

  snapshot = $state<Snapshot | null>(null);
  catalog = $state<Catalog | null>(null);
  feed = $state<FeedEntry[]>([]);
  error = $state<string | null>(null);
  busy = $state(false);

  screen = $state('hub');
  paused = $state(true);
  speed = $state<Speed>(1);

  saves = $state<SaveSlotView[]>([]);
  /** Set while a save or load is in flight, so the UI can disable both. */
  saving = $state(false);
  autosaveEnabled = $state(true);

  /** Which transport the simulation is running on. Surfaced in the status bar
   *  because a silent fallback from native IPC to the wasm worker looks
   *  identical from the outside, and would only show up as a performance
   *  mystery months later. */
  readonly backend = this.#client.backend;

  readonly clock = $derived.by(() => {
    const snap = this.snapshot;
    if (!snap) return '--:--';
    const hours = Math.floor(snap.minuteOfDay / 60);
    const minutes = snap.minuteOfDay % 60;
    return `${String(hours).padStart(2, '0')}:${String(minutes).padStart(2, '0')}`;
  });

  async start(options: { airline: string; base: string; seed?: number }) {
    this.busy = true;
    try {
      const { snapshot, catalog } = await this.#client.newCampaign({
        airline: options.airline,
        base: options.base,
        year: 2000,
        month: 1,
        day: 1,
        seed: options.seed ?? Math.floor(Math.random() * 2 ** 32),
      });
      this.snapshot = snapshot;
      this.catalog = catalog;
      this.push('Willkommen an Bord. Zeit, ein Streckennetz zu bauen.', 'info');
      void this.refreshSaves();
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }

  async send(...commands: Command[]) {
    try {
      const { events, snapshot } = await this.#client.apply(...commands);
      this.snapshot = snapshot;
      this.ingest(events);
      return events;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      return [];
    }
  }

  async skipDay() {
    this.pause();
    this.busy = true;
    try {
      await this.send({ kind: 'skipDay' });
    } finally {
      this.busy = false;
    }
  }

  play(speed: Speed = this.speed) {
    this.speed = speed;
    this.paused = false;
    if (this.#timer !== null) return;
    // A 250 ms cadence is frequent enough to look continuous and coarse enough
    // that the worker is never the bottleneck, even at x16.
    this.#timer = window.setInterval(() => void this.#advance(), 250);
  }

  pause() {
    this.paused = true;
    if (this.#timer !== null) {
      window.clearInterval(this.#timer);
      this.#timer = null;
    }
  }

  toggle() {
    if (this.paused) this.play();
    else this.pause();
  }

  /** Picking a speed also starts the clock — a highlighted x16 next to a
   *  frozen clock reads as a bug, not as a preselection. */
  setSpeed(speed: Speed) {
    this.pause();
    this.play(speed);
  }

  async #advance() {
    if (this.#ticking) return;
    this.#ticking = true;
    try {
      const minutes = Math.max(1, Math.round((MINUTES_PER_SECOND * this.speed) / 4));
      await this.send({ kind: 'tick', minutes });
    } finally {
      this.#ticking = false;
    }
  }

  finance(): Promise<FinanceReport> {
    return this.#client.finance();
  }

  // --- saves ---------------------------------------------------------------

  async refreshSaves() {
    try {
      this.saves = await this.#client.listSaves();
    } catch (error) {
      // A browser with site data blocked cannot list saves at all. Say so once
      // rather than leaving an empty list that looks like "no saves yet".
      this.error = error instanceof Error ? error.message : String(error);
    }
  }

  async saveTo(slot: string): Promise<boolean> {
    this.saving = true;
    try {
      const meta = await this.#client.writeSlot(slot);
      await this.refreshSaves();
      if (!meta.autosave) this.push(`Gespeichert: ${slot}`, 'info');
      return true;
    } catch (error) {
      this.push(`Speichern fehlgeschlagen: ${error instanceof Error ? error.message : error}`, 'bad');
      return false;
    } finally {
      this.saving = false;
    }
  }

  async loadFrom(slot: string): Promise<boolean> {
    this.pause();
    this.saving = true;
    try {
      const { snapshot, catalog } = await this.#client.readSlot(slot);
      this.snapshot = snapshot;
      this.catalog = catalog;
      this.feed = [];
      this.push(`Spielstand '${slot}' geladen — ${snapshot.date}.`, 'info');
      return true;
    } catch (error) {
      this.push(`Laden fehlgeschlagen: ${error instanceof Error ? error.message : error}`, 'bad');
      return false;
    } finally {
      this.saving = false;
    }
  }

  async deleteSave(slot: string) {
    try {
      await this.#client.deleteSlot(slot);
      await this.refreshSaves();
    } catch (error) {
      this.push(`Löschen fehlgeschlagen: ${error instanceof Error ? error.message : error}`, 'bad');
    }
  }

  ingest(events: Event[]) {
    for (const event of events) {
      switch (event.kind) {
        case 'flightArrived':
          this.push(
            `${event.registration} in ${event.destination} gelandet — ${money(event.revenue)}`,
            'good',
          );
          break;
        case 'aircraftGrounded':
          this.push(`${event.registration} am Boden: ${event.reason}`, 'bad');
          break;
        case 'dayEnded':
          this.push(
            `Tag ${event.day}: ${event.flights} Flüge, ${event.passengers} Passagiere, ` +
              `Auslastung ${(event.loadFactor * 100).toFixed(0)} %, Ergebnis ${money(event.profit)}`,
            event.profit >= 0 ? 'good' : 'warn',
          );
          // Fire and forget: the autosave must never make the clock wait, and
          // a failed one is reported through the feed like any other problem.
          if (this.autosaveEnabled) {
            void this.saveTo(`auto-${event.day % AUTOSAVE_SLOTS}`);
          }
          break;
        case 'incidentBegan':
          this.push(incidentText(event.incident, event.where, event.severity, event.days), 'warn');
          break;
        case 'incidentEnded':
          this.push(incidentOverText(event.incident, event.where), 'good');
          break;
        case 'cashCritical':
          this.push(`Liquidität negativ: ${money(event.cash)}`, 'bad');
          break;
        case 'commandRejected':
          this.push(rejectionText(event.reason), 'warn');
          break;
        // Departures are frequent and low-information on their own; the
        // arrival carries the result, so only that one reaches the feed.
        case 'flightDeparted':
          break;
      }
    }
  }

  push(text: string, tone: FeedEntry['tone']) {
    this.feed = [{ id: this.#feedId++, text, tone }, ...this.feed].slice(0, MAX_FEED);
  }

  dispose() {
    this.pause();
    this.#client.dispose();
  }
}

export function money(value: number): string {
  const abs = Math.abs(value);
  const sign = value < 0 ? '-' : '';
  if (abs >= 1_000_000_000) return `${sign}${(abs / 1_000_000_000).toFixed(2)} Mrd.`;
  if (abs >= 1_000_000) return `${sign}${(abs / 1_000_000).toFixed(2)} Mio.`;
  if (abs >= 1_000) return `${sign}${(abs / 1_000).toFixed(1)} Tsd.`;
  return `${sign}${abs.toFixed(0)}`;
}

function rejectionText(reason: { kind: string } & Record<string, unknown>): string {
  switch (reason.kind) {
    case 'insufficientFunds':
      return `Nicht genug Kapital: ${money(Number(reason.needed))} nötig, ${money(Number(reason.available))} verfügbar.`;
    case 'unknownAirport':
      return `Unbekannter Flughafen: ${reason.code}`;
    case 'unknownAircraftType':
      return `Unbekannter Flugzeugtyp: ${reason.typeId}`;
    case 'aircraftBusy':
      return 'Das Flugzeug ist gerade im Einsatz.';
    case 'degenerateRoute':
      return 'Start- und Zielflughafen müssen verschieden sein.';
    case 'outOfRange':
      return `Wert außerhalb des zulässigen Bereichs: ${reason.what}`;
    default:
      return 'Aktion nicht möglich.';
  }
}
