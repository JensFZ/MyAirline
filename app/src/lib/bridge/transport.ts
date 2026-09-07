/*
 * How the UI reaches the simulation.
 *
 * Two transports, one interface. In a browser the sim is WebAssembly in a Web
 * Worker; inside the Tauri shell it is native code in the host process reached
 * over IPC. The operations, arguments and return shapes are identical because
 * both sides are generated from the same Rust types — so no screen and nothing
 * in `SimClient` has to know which one it is talking to.
 *
 * The native path is not an optimisation. It is what lets the desktop and
 * mobile builds ship the same simulation binary the test bench exercises,
 * rather than a second copy compiled to a different target.
 */
import type { Command } from './generated/Command';
import type { Event } from './generated/Event';
import type { Snapshot } from './generated/Snapshot';
import type { Catalog } from './generated/Catalog';
import type { FinanceReport } from './generated/FinanceReport';
import type { SaveSlotView } from './generated/SaveSlotView';
import type { WorkerRequest, WorkerResponse } from './worker';
import * as browserSaves from './browser-saves';

export interface CampaignOptions {
  airline: string;
  base: string;
  year: number;
  month: number;
  day: number;
  seed: number;
}

export interface CampaignStart {
  snapshot: Snapshot;
  catalog: Catalog;
}

export interface ApplyResult {
  events: Event[];
  snapshot: Snapshot;
}

export interface SimTransport {
  readonly kind: 'worker' | 'tauri';
  newCampaign(options: CampaignOptions): Promise<CampaignStart>;
  loadSave(bytes: Uint8Array): Promise<CampaignStart>;
  apply(commands: Command[]): Promise<ApplyResult>;
  snapshot(): Promise<Snapshot>;
  finance(): Promise<FinanceReport>;
  save(): Promise<Uint8Array>;

  /* Named save slots. Files under the app data directory in the shell,
     IndexedDB in the browser — the same four operations either way. */
  listSaves(): Promise<SaveSlotView[]>;
  writeSlot(slot: string): Promise<SaveSlotView>;
  readSlot(slot: string): Promise<CampaignStart>;
  deleteSlot(slot: string): Promise<void>;

  dispose(): void;
}

/** True inside the Tauri shell on desktop, Android and iOS alike. */
export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

// --- browser: WebAssembly in a worker -------------------------------------

type Ok = Extract<WorkerResponse, { ok: true }>;
type Unsent<T> = T extends { id: number } ? Omit<T, 'id'> : never;

export class WorkerTransport implements SimTransport {
  readonly kind = 'worker' as const;

  #worker: Worker;
  #nextId = 1;
  #pending = new Map<number, { resolve: (r: WorkerResponse) => void; reject: (e: Error) => void }>();

  constructor() {
    this.#worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
    this.#worker.onmessage = (message: MessageEvent<WorkerResponse>) => {
      const response = message.data;
      const waiting = this.#pending.get(response.id);
      if (!waiting) return;
      this.#pending.delete(response.id);
      waiting.resolve(response);
    };
    this.#worker.onerror = (event) => {
      // A worker-level failure leaves every in-flight call unanswered, so fail
      // them all rather than hanging the UI on a promise that never settles.
      const error = new Error(event.message || 'simulation worker crashed');
      for (const waiting of this.#pending.values()) waiting.reject(error);
      this.#pending.clear();
    };
  }

  #send(request: Unsent<WorkerRequest>): Promise<Ok> {
    const id = this.#nextId++;
    return new Promise<Ok>((resolve, reject) => {
      this.#pending.set(id, {
        resolve: (response) => {
          if (response.ok) resolve(response);
          else reject(new Error(response.error));
        },
        reject,
      });
      this.#worker.postMessage({ ...request, id } as WorkerRequest);
    });
  }

  async newCampaign(options: CampaignOptions): Promise<CampaignStart> {
    const response = await this.#send({ op: 'newCampaign', ...options });
    return { snapshot: response.snapshot!, catalog: response.catalog! };
  }

  async loadSave(bytes: Uint8Array): Promise<CampaignStart> {
    const response = await this.#send({ op: 'load', bytes });
    return { snapshot: response.snapshot!, catalog: response.catalog! };
  }

  async apply(commands: Command[]): Promise<ApplyResult> {
    const response = await this.#send({ op: 'apply', commands });
    return { events: response.events ?? [], snapshot: response.snapshot! };
  }

  async snapshot(): Promise<Snapshot> {
    return (await this.#send({ op: 'snapshot' })).snapshot!;
  }

  async finance(): Promise<FinanceReport> {
    return (await this.#send({ op: 'finance' })).finance!;
  }

  async save(): Promise<Uint8Array> {
    return (await this.#send({ op: 'save' })).bytes!;
  }

  listSaves(): Promise<SaveSlotView[]> {
    return browserSaves.listSlots();
  }

  async writeSlot(slot: string): Promise<SaveSlotView> {
    // The simulation validates the slot name and describes the world; this
    // side only moves bytes. Describing first means an illegal name is
    // rejected before anything is written.
    const meta = (await this.#send({ op: 'describeSave', slot, savedAt: Date.now() })).slot!;
    const bytes = await this.save();
    await browserSaves.putSlot(slot, bytes, meta);
    return meta;
  }

  async readSlot(slot: string): Promise<CampaignStart> {
    return this.loadSave(await browserSaves.getSlot(slot));
  }

  deleteSlot(slot: string): Promise<void> {
    return browserSaves.deleteSlot(slot);
  }

  dispose() {
    this.#worker.terminate();
  }
}

// --- shell: native simulation over IPC ------------------------------------

type Invoke = <T>(command: string, args?: Record<string, unknown>) => Promise<T>;

export class TauriTransport implements SimTransport {
  readonly kind = 'tauri' as const;

  /** Loaded on first use so the browser build never pulls the Tauri API in. */
  #invoke: Promise<Invoke> | null = null;

  #core(): Promise<Invoke> {
    this.#invoke ??= import('@tauri-apps/api/core').then((m) => m.invoke as Invoke);
    return this.#invoke;
  }

  async newCampaign(options: CampaignOptions): Promise<CampaignStart> {
    const invoke = await this.#core();
    return invoke<CampaignStart>('new_campaign_cmd', {
      airlineName: options.airline,
      homeBase: options.base,
      year: options.year,
      month: options.month,
      day: options.day,
      seed: options.seed,
    });
  }

  async loadSave(bytes: Uint8Array): Promise<CampaignStart> {
    const invoke = await this.#core();
    // IPC carries JSON, so the byte array crosses as numbers.
    return invoke<CampaignStart>('load_save_cmd', { bytes: Array.from(bytes) });
  }

  async apply(commands: Command[]): Promise<ApplyResult> {
    const invoke = await this.#core();
    return invoke<ApplyResult>('apply_cmd', { commands });
  }

  async snapshot(): Promise<Snapshot> {
    const invoke = await this.#core();
    return invoke<Snapshot>('snapshot_cmd');
  }

  async finance(): Promise<FinanceReport> {
    const invoke = await this.#core();
    return invoke<FinanceReport>('finance_cmd');
  }

  async save(): Promise<Uint8Array> {
    const invoke = await this.#core();
    return Uint8Array.from(await invoke<number[]>('save_cmd'));
  }

  async listSaves(): Promise<SaveSlotView[]> {
    const invoke = await this.#core();
    return invoke<SaveSlotView[]>('list_saves_cmd');
  }

  async writeSlot(slot: string): Promise<SaveSlotView> {
    const invoke = await this.#core();
    return invoke<SaveSlotView>('write_slot_cmd', { slot });
  }

  async readSlot(slot: string): Promise<CampaignStart> {
    const invoke = await this.#core();
    return invoke<CampaignStart>('read_slot_cmd', { slot });
  }

  async deleteSlot(slot: string): Promise<void> {
    const invoke = await this.#core();
    await invoke<null>('delete_slot_cmd', { slot });
  }

  dispose() {
    // Nothing to tear down: the simulation lives in the shell process and is
    // released when the window closes.
  }
}

export function createTransport(): SimTransport {
  return isTauri() ? new TauriTransport() : new WorkerTransport();
}
