# Airline

An airline management game in the spirit of *Airline Tycoon*, wearing the dense
manager interface of *The Undercut: Racing Manager*.

Targets: Windows, macOS, Linux, web, iOS and Android.

## How it is put together

The simulation and the interface are separate programs that talk through a
narrow, typed channel.

```
Shell:  Tauri 2 (desktop + mobile)  │  browser (web)
UI:     TypeScript + Svelte 5 — DOM tables, PixiJS map (planned)
Bridge: generated types; Web Worker in the browser, IPC natively
Core:   Rust — headless, deterministic, no engine, no I/O
Content: JSON — airports, aircraft types, economy parameters
```

Two rules hold this together, and everything else follows from them:

**The core owns all state and never sees a clock.** It advances only when told
to, by an explicit number of simulated minutes. Pause, x1–x16 acceleration and
"skip the day" are therefore not features of the simulation — they are just
different call patterns from the UI. The core is a plain library: no engine, no
frameworks, no file or network access.

**Every random draw comes from a seeded stream.** Same seed plus same commands
produces a byte-identical world, which is what makes replays, resumed saves and
reproducible bug reports possible. `cargo test -p sim-core` enforces it.

### Crates

| Crate | Role |
|---|---|
| `sim-core` | World state, the tick loop, commands, events, snapshots, saves. The only place anything mutates. |
| `sim-econ` | Demand and cost model. Pure functions. |
| `sim-ops` | Flight operations rules — range, runways, block times, maintenance. Pure functions. |
| `sim-ai` | Competitor airlines. Personality model in place; decision logic pending. |
| `sim-content` | Loads and validates the content pack. |
| `sim-wasm` | WebAssembly facade. Conversion only, no logic. |
| `sim-testbench` | Headless runner: simulates years, guards balance and the per-day time budget. |

### The demand model

Two steps, the way real traffic forecasting works. A gravity model gives the
daily travel demand between two cities from their catchments and the distance
between them. A multinomial logit then splits that demand across the offers
available, plus an outside option for not flying at all. Each of the four travel
segments has its own price elasticity; the numbers live in
`content/economy.json`, so rebalancing needs no recompile.

## Running it

```bash
# 1. Rust toolchain plus the wasm target and wasm-pack
rustup target add wasm32-unknown-unknown
cargo install wasm-pack

# 2. Build the simulation for the browser (types + wasm)
cd app && pnpm install && pnpm sim

# 3. Dev server
pnpm dev
```

### Useful commands

```bash
cargo test --workspace                   # every rule, plus the determinism guard
cargo run --release -p sim-testbench -- 10   # ten simulated years, with metrics
pnpm --dir app check                     # type-check the frontend
pnpm --dir app sim                       # regenerate bridge types and wasm
```

Run `pnpm sim` after **any** change to a `Command`, `Event`, `Snapshot` or
`Catalog` type in the core. The generated types under
`app/src/lib/bridge/generated/` are the contract; CI fails if they have drifted.

## Interface conventions

The reference UI is dense on purpose, and staying readable on a phone is a
design constraint rather than a later port. Two rules make that work:

- **Column priorities.** Every `DataTable` column declares itself `primary`,
  `secondary` or `detail`. Wide viewports show all three as columns; narrow ones
  render cards where primary columns form the headline, secondary ones sit
  underneath, and detail columns move into the inspector. Screens never write
  their own breakpoints.
- **Every hover has a tap.** `Tooltip` opens on tap as well as hover, and every
  keyboard shortcut in the status bar has a visible control in the touch layout.

Densities (row heights, hit targets, type sizes) come from tokens in
`app/src/lib/design/tokens.css` and switch at the touch breakpoint. A component
that hard-codes a height is a bug.

## Where this is

Milestone M0–M1 of the plan: the skeleton and the design system, with enough of
a vertical slice to prove the architecture end to end. A campaign can be
started, routes opened, aircraft bought and assigned, and days simulated in real
time or skipped — on desktop and on a phone-sized viewport, from the same code.

Not yet built: the Tauri shell, the live map view, competitors, staff,
infrastructure, marketing, suppliers, and the deeper financial model. The plan
that covers them is in `docs/`.
