/*
 * The typed client for the simulation.
 *
 * Screens never import a worker, the wasm module or the Tauri API; they talk to
 * this. Which transport is underneath is decided once, at construction, from
 * whether the page is running inside the shell.
 *
 * Every type crossing this boundary is generated from the Rust definitions by
 * ts-rs, so a field renamed in the core is a compile error here rather than an
 * `undefined` discovered by a player.
 */
import type { Command } from './generated/Command';
import type { Event } from './generated/Event';
import type { Snapshot } from './generated/Snapshot';
import type { Catalog } from './generated/Catalog';
import type { FinanceReport } from './generated/FinanceReport';
import type { SaveSlotView } from './generated/SaveSlotView';
import {
  createTransport,
  type ApplyResult,
  type CampaignOptions,
  type CampaignStart,
  type SimTransport,
} from './transport';

export type { Command, Event, Snapshot, Catalog, FinanceReport, SaveSlotView, ApplyResult };

export class SimClient {
  #transport: SimTransport;

  constructor(transport: SimTransport = createTransport()) {
    this.#transport = transport;
  }

  /** 'worker' in a browser, 'tauri' inside the shell. Shown in diagnostics. */
  get backend(): 'worker' | 'tauri' {
    return this.#transport.kind;
  }

  newCampaign(options: CampaignOptions): Promise<CampaignStart> {
    return this.#transport.newCampaign(options);
  }

  loadSave(bytes: Uint8Array): Promise<CampaignStart> {
    return this.#transport.loadSave(bytes);
  }

  /** Sends one or more commands and returns the events plus the new world. */
  apply(...commands: Command[]): Promise<ApplyResult> {
    return this.#transport.apply(commands);
  }

  snapshot(): Promise<Snapshot> {
    return this.#transport.snapshot();
  }

  finance(): Promise<FinanceReport> {
    return this.#transport.finance();
  }

  save(): Promise<Uint8Array> {
    return this.#transport.save();
  }

  listSaves(): Promise<SaveSlotView[]> {
    return this.#transport.listSaves();
  }

  writeSlot(slot: string): Promise<SaveSlotView> {
    return this.#transport.writeSlot(slot);
  }

  readSlot(slot: string): Promise<CampaignStart> {
    return this.#transport.readSlot(slot);
  }

  deleteSlot(slot: string): Promise<void> {
    return this.#transport.deleteSlot(slot);
  }

  dispose() {
    this.#transport.dispose();
  }
}
