/*
 * The typed client for the simulation.
 *
 * Screens never import the worker or the wasm module; they talk to this. When
 * the desktop and mobile builds move the sim behind Tauri IPC, only this file
 * changes — which is the point of having it.
 *
 * Every type crossing this boundary is generated from the Rust definitions by
 * ts-rs, so a field renamed in the core is a compile error here rather than an
 * `undefined` discovered by a player.
 */
import type { Command } from './generated/Command';
import type { Event } from './generated/Event';
import type { Snapshot } from './generated/Snapshot';
import type { Catalog } from './generated/Catalog';
import type { WorkerRequest, WorkerResponse } from './worker';

/** A successful reply. Narrowing here once saves every call site from it. */
type Ok = Extract<WorkerResponse, { ok: true }>;

/**
 * `Omit` collapses a union into a single object type, which would let a caller
 * mix fields from different operations. Distributing over the union keeps each
 * request shape intact.
 */
type Unsent<T> = T extends { id: number } ? Omit<T, 'id'> : never;

export type { Command, Event, Snapshot, Catalog };

export interface ApplyResult {
  events: Event[];
  snapshot: Snapshot;
}

export class SimClient {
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

  async newCampaign(options: {
    airline: string;
    base: string;
    year: number;
    month: number;
    day: number;
    seed: number;
  }): Promise<{ snapshot: Snapshot; catalog: Catalog }> {
    const response = await this.#send({ op: 'newCampaign', ...options });
    return { snapshot: response.snapshot!, catalog: response.catalog! };
  }

  async loadSave(bytes: Uint8Array): Promise<{ snapshot: Snapshot; catalog: Catalog }> {
    const response = await this.#send({ op: 'load', bytes });
    return { snapshot: response.snapshot!, catalog: response.catalog! };
  }

  /** Sends one or more commands and returns the events plus the new world. */
  async apply(...commands: Command[]): Promise<ApplyResult> {
    const response = await this.#send({ op: 'apply', commands });
    return { events: response.events ?? [], snapshot: response.snapshot! };
  }

  async snapshot(): Promise<Snapshot> {
    return (await this.#send({ op: 'snapshot' })).snapshot!;
  }

  async save(): Promise<Uint8Array> {
    return (await this.#send({ op: 'save' })).bytes!;
  }

  dispose() {
    this.#worker.terminate();
  }
}
