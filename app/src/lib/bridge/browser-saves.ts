/*
 * Save storage in the browser.
 *
 * IndexedDB rather than localStorage: a save is binary, and localStorage would
 * mean base64 (a third larger) inside a quota measured in a few megabytes.
 * IndexedDB stores the `Uint8Array` as it is and has room to grow.
 *
 * The metadata beside each save is produced by the simulation
 * (`describeSave`), not assembled here — otherwise the browser and the desktop
 * would each have their own idea of what a save says about itself, and the two
 * listings would drift.
 */
import type { SaveSlotView } from './generated/SaveSlotView';

const DATABASE = 'airline-saves';
const STORE = 'slots';
const VERSION = 1;

interface StoredSlot {
  slot: string;
  bytes: Uint8Array;
  meta: SaveSlotView;
}

function open(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DATABASE, VERSION);
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(STORE)) {
        db.createObjectStore(STORE, { keyPath: 'slot' });
      }
    };
    request.onsuccess = () => resolve(request.result);
    // A browser in private mode, or one with site data blocked, refuses to
    // open the database at all. Surface that rather than hanging.
    request.onerror = () => reject(request.error ?? new Error('IndexedDB is unavailable'));
    request.onblocked = () => reject(new Error('another tab is holding the save database open'));
  });
}

function run<T>(
  mode: IDBTransactionMode,
  action: (store: IDBObjectStore) => IDBRequest<T>,
): Promise<T> {
  return open().then(
    (db) =>
      new Promise<T>((resolve, reject) => {
        const transaction = db.transaction(STORE, mode);
        const request = action(transaction.objectStore(STORE));
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error ?? new Error('save storage failed'));
        transaction.oncomplete = () => db.close();
      }),
  );
}

export async function putSlot(slot: string, bytes: Uint8Array, meta: SaveSlotView): Promise<void> {
  await run('readwrite', (store) => store.put({ slot, bytes, meta } satisfies StoredSlot));
}

export async function getSlot(slot: string): Promise<Uint8Array> {
  const stored = await run<StoredSlot | undefined>('readonly', (store) => store.get(slot));
  if (!stored) throw new Error(`no save in slot '${slot}'`);
  return stored.bytes;
}

export async function deleteSlot(slot: string): Promise<void> {
  await run('readwrite', (store) => store.delete(slot));
}

/** Every save, newest first. */
export async function listSlots(): Promise<SaveSlotView[]> {
  const stored = await run<StoredSlot[]>('readonly', (store) => store.getAll());
  return stored.map((entry) => entry.meta).sort((a, b) => b.savedAt - a.savedAt);
}
