/*
 * Regenerates the TypeScript types for the sim bridge from the Rust
 * definitions.
 *
 * ts-rs emits its files from a test run, so this wraps the incantation and
 * pins the output directory. Run it whenever a Command, Event, Snapshot or
 * Catalog type changes in the core — the frontend will then fail to compile
 * rather than silently reading a field that no longer exists.
 */
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';
import { rmSync, mkdirSync } from 'node:fs';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const outDir = resolve(root, 'app/src/lib/bridge/generated');

// Start clean so a type deleted in Rust does not linger as a stale .ts file
// that still type-checks.
rmSync(outDir, { recursive: true, force: true });
mkdirSync(outDir, { recursive: true });

const result = spawnSync(
  'cargo',
  ['test', '-p', 'sim-core', '--features', 'ts', 'export_bindings'],
  {
    cwd: root,
    stdio: 'inherit',
    env: { ...process.env, TS_RS_EXPORT_DIR: outDir },
    shell: process.platform === 'win32',
  },
);

if (result.status !== 0) {
  console.error('\nbinding generation failed');
  process.exit(result.status ?? 1);
}

console.log(`\nbindings written to ${outDir}`);
