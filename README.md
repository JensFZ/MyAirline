# Airline

An airline management game in the spirit of *Airline Tycoon*, wearing the dense
manager interface of *The Undercut: Racing Manager*.

Targets: Windows, macOS, Linux, web, iOS and Android.

## How it is put together

The simulation and the interface are separate programs that talk through a
narrow, typed channel.

```
Shell:  Tauri 2 (desktop + mobile)  │  browser (web)
UI:     TypeScript + Svelte 5 — DOM tables, Canvas2D world map
Bridge: generated types; Web Worker in the browser, IPC natively
Core:   Rust — headless, deterministic, no engine, no I/O
Content: JSON — airports, aircraft types, economy parameters
```

The simulation runs natively in the shell on desktop and mobile, and as
WebAssembly in a worker in the browser. Which one is active is decided once, in
`app/src/lib/bridge/transport.ts`, and shown in the status bar — a silent
fallback from IPC to wasm looks identical from the outside and would otherwise
surface months later as an unexplained slowdown.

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
| `sim-wasm` | WebAssembly facade for the browser. Conversion only, no logic. |
| `sim-ffi` | Tauri command facade for desktop and mobile. Same operations, native transport. Its `tests/ipc.rs` drives them through a headless Tauri app. |
| `airline-shell` (`src-tauri/`) | The window. Six lines of wiring on top of `sim-ffi`. |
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

# 2. Dependencies: the Tauri CLI at the root, the frontend under app/
pnpm install
pnpm --dir app install

# 3. Build the simulation for the browser (types + wasm)
pnpm --dir app sim

# 4a. In a browser
pnpm --dir app dev

# 4b. As a desktop app
pnpm shell:dev
```

The desktop shell does not need the wasm build — it runs the simulation
natively — but the browser one does.

### Useful commands

```bash
cargo test --workspace --exclude airline-shell   # every rule, plus determinism and IPC
cargo run --release -p sim-testbench -- 10       # ten simulated years, with metrics
pnpm --dir app check                             # type-check the frontend
pnpm --dir app sim                               # regenerate bridge types and wasm
pnpm shell:dev                                   # run the desktop app
pnpm shell:build                                 # package the desktop app
pnpm android:init && pnpm android:dev            # Android (needs the SDK and NDK)
pnpm ios:init && pnpm ios:dev                    # iOS (needs macOS and Xcode)
```

`airline-shell` is excluded from the test run on purpose: a release build of it
embeds the frontend, so building it needs `app/dist`. It holds no logic — the
commands it wires up are covered by `sim-ffi`'s IPC tests.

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

## The live map

The second UI mode: a dark full-bleed world map with the management chrome out
of the way entirely. Reached with the **Live-Karte** button or the **L** key.

Aircraft are placed by interpolating the snapshot's `legProgress` along the
great circle between the leg's endpoints. The simulation decides where an
aircraft is; the map only draws it. Nothing on this screen runs on its own
clock, so pausing the game freezes the map exactly where the world is.

Two deliberate departures from the plan, both contained:

- **Canvas2D, not PixiJS.** The scene is a few hundred static line segments and
  one sprite per airborne aircraft — a scale where WebGL buys nothing and a
  400 kB dependency costs real first-load time on a phone. All canvas code is
  in `app/src/lib/map/WorldMap.svelte`, so swapping renderers stays local if the
  fleet ever reaches the thousands.
- **Web Mercator with great-circle routes.** Mercator distorts area but
  preserves local shape, so countries look like themselves; routes drawn as
  great circles come out as the curves aircraft actually fly.

### Map data

`app/src/lib/map/land.json` is Natural Earth 110m land (public domain),
simplified to 32 kB. It is committed because it is a build input, not a build
output. To regenerate it after changing the simplification:

```bash
curl -L -o ne_110m_land.geojson   https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/ne_110m_land.geojson
node tools/build-map.mjs ne_110m_land.geojson
```

The zoom cap in `WorldMap.svelte` is set to where 110m data runs out of detail.
Zooming closer than that needs the 50m or 10m dataset, not a different
tolerance.

## Where this is

Milestone M0–M1 of the plan plus most of M2: the skeleton, the design system,
the shell and the live map. A campaign can be started, routes opened, aircraft
bought and assigned, and days simulated in real time or skipped — watched on the
map or skipped to a report — in a browser, in a desktop window, and at a
phone-sized viewport, from one codebase.

The Android and iOS projects are generated on demand (`pnpm android:init`,
`pnpm ios:init`) and are not committed; they need the Android SDK/NDK and Xcode
respectively, so neither has been run on a device yet.

Still open in M2: a finance screen, and save/load in the UI — the save format
works and is tested on both transports, but no button calls it yet, so a
campaign cannot be kept.

Not yet built: competitors, staff, infrastructure, marketing, suppliers, and the
deeper financial model. The economy is also not balanced — a ten-year run holds
97 % load factor because nothing competes for the passengers. The plan that
covers all of it is in `docs/plan.md`.
