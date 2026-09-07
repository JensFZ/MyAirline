/*
 * The simulation worker.
 *
 * The whole sim runs off the main thread. That is not an optimisation but a
 * requirement: at x16 acceleration the core advances 16 simulated minutes per
 * frame, and a "skip the day" runs 1440 at once. On the main thread either
 * would drop frames and freeze scrolling in the middle of a table.
 *
 * The protocol is deliberately dumb — request in, response out, one id each —
 * so it behaves identically over `postMessage` here and over Tauri IPC on the
 * desktop and mobile builds.
 */
import init, { SimHandle } from './wasm/sim.js';
import type { Command } from './generated/Command';
import type { Event } from './generated/Event';
import type { Snapshot } from './generated/Snapshot';
import type { Catalog } from './generated/Catalog';
import type { FinanceReport } from './generated/FinanceReport';
import type { SaveSlotView } from './generated/SaveSlotView';

export type WorkerRequest =
  | { id: number; op: 'newCampaign'; airline: string; base: string; year: number; month: number; day: number; seed: number }
  | { id: number; op: 'load'; bytes: Uint8Array }
  | { id: number; op: 'apply'; commands: Command[] }
  | { id: number; op: 'snapshot' }
  | { id: number; op: 'catalog' }
  | { id: number; op: 'save' }
  | { id: number; op: 'finance' }
  | { id: number; op: 'describeSave'; slot: string; savedAt: number };

export type WorkerResponse =
  | {
      id: number;
      ok: true;
      events?: Event[];
      snapshot?: Snapshot;
      catalog?: Catalog;
      bytes?: Uint8Array;
      finance?: FinanceReport;
      slot?: SaveSlotView;
    }
  | { id: number; ok: false; error: string };

let sim: SimHandle | null = null;
const ready = init();

function requireSim(): SimHandle {
  if (!sim) throw new Error('no campaign loaded');
  return sim;
}

self.onmessage = async (message: MessageEvent<WorkerRequest>) => {
  const request = message.data;
  try {
    await ready;
    let response: WorkerResponse;

    switch (request.op) {
      case 'newCampaign':
        sim = SimHandle.newCampaign(
          request.airline,
          request.base,
          request.year,
          request.month,
          request.day,
          request.seed,
        );
        // A new campaign always answers with the state the UI needs to draw
        // its first frame, saving an immediate follow-up round trip.
        response = {
          id: request.id,
          ok: true,
          snapshot: requireSim().snapshot() as Snapshot,
          catalog: requireSim().catalog() as Catalog,
        };
        break;

      case 'load':
        sim = SimHandle.fromSave(request.bytes);
        response = {
          id: request.id,
          ok: true,
          snapshot: requireSim().snapshot() as Snapshot,
          catalog: requireSim().catalog() as Catalog,
        };
        break;

      case 'apply': {
        const events = requireSim().applyAll(request.commands) as Event[];
        // The snapshot rides along with every command batch: the UI has no
        // state of its own, so it needs the new world in the same reply.
        response = {
          id: request.id,
          ok: true,
          events,
          snapshot: requireSim().snapshot() as Snapshot,
        };
        break;
      }

      case 'snapshot':
        response = { id: request.id, ok: true, snapshot: requireSim().snapshot() as Snapshot };
        break;

      case 'catalog':
        response = { id: request.id, ok: true, catalog: requireSim().catalog() as Catalog };
        break;

      case 'save':
        response = { id: request.id, ok: true, bytes: requireSim().save() };
        break;

      case 'finance':
        response = { id: request.id, ok: true, finance: requireSim().finance() as FinanceReport };
        break;

      case 'describeSave':
        response = {
          id: request.id,
          ok: true,
          slot: requireSim().describeSave(request.slot, request.savedAt) as SaveSlotView,
        };
        break;
    }

    self.postMessage(response);
  } catch (error) {
    self.postMessage({
      id: request.id,
      ok: false,
      error: error instanceof Error ? error.message : String(error),
    } satisfies WorkerResponse);
  }
};
