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
| `sim-ai` | Competitor airlines: what to open, close and charge. Pure functions. |
| `sim-content` | Loads and validates the content pack. |
| `sim-wasm` | WebAssembly facade for the browser. Conversion only, no logic. |
| `sim-ffi` | Tauri command facade for desktop and mobile. Same operations, native transport. Its `tests/ipc.rs` drives them through a headless Tauri app. |
| `airline-shell` (`src-tauri/`) | The window. Six lines of wiring on top of `sim-ffi`. |
| `sim-testbench` | Headless runner: simulates years, guards balance and the per-day time budget. |

### Competition

Rivals are not a penalty applied to the player's numbers. Every airline's offer
on a city pair — the player's route and each rival's — goes into **one**
`allocate_passengers` call, so losing share to a competitor is the same
mechanism as winning it back by undercutting them.

They are simulated at the route level, once a day: a rival's fleet is seats a
day, not aircraft moving on the map. They pay the same fuel, crew and airport
charges the player does, through the same functions. What they skip is flying
each aircraft minute by minute, which would spend most of the tick budget
producing numbers nobody sees.

Two constraints keep them honest rather than magical:

- **Aircraft physics.** A rival's frequency is capped by what one aircraft can
  actually fly in a day, block time and turnaround included. Without it a rival
  would run two round trips on a 4500 km sector — 18 000 km in a day — and
  long-haul would look several times more profitable than it is.
- **Money.** Opening a route buys the aircraft that route needs, from the same
  catalogue the player buys from. An airline that cannot pay does not expand,
  and one that runs out of cash stops flying.

Personalities differ by what they charge, what return they demand before
opening a route, how long they give a bad one, and how strongly they favour
their own hub — not by following different scripts.

**Ranking candidates.** A rival scores every city pair it could open as a
return on the daily cost and the aircraft the route would need, then takes the
best one it can pay for. The score is a ratio, so it should not care about
distance in itself — but it quietly did, through the fare curve. Measured at
the start of a campaign, best score per distance band:

| band | <700 km | 700–1500 | 1500–3000 | 3000–6000 | >6000 |
|---|---|---|---|---|---|
| best score | 1.55 | 1.49 | 1.40 | 1.49 | 1.17 |

`the_candidate_ranking_does_not_favour_distance` holds the spread inside a
factor of two, and `a_players_route_ranks_among_a_rivals_best_options` checks
that a well-priced pair on a rival's doorstep lands in its top third rather
than being buried.

Routes already held are scored the same way as candidates, so a full airline
can trade its weakest route for a clearly better one. Without that, networks
freeze the moment they fill up, and a market that has stopped moving is not
competition.

### The demand model

Three steps, the way real traffic forecasting works.

1. A gravity model gives the daily travel demand between two cities from their
   catchments and the distance between them.
2. That market then **responds to the fares on offer** — `market_elasticity`,
   capped at doubling on the upside because two cities hold what they hold.
3. A multinomial logit splits whoever travels across the offers available, plus
   an outside option for not flying.

Steps 2 and 3 are separate effects and the model needs both. With only the
logit it saturates: a lone airline that doubled its fare kept two thirds of its
passengers — an effective elasticity of −0.67 — so revenue climbed for as long
as the price did and overcharging was never a mistake. With both, the effective
elasticity is −1.5, inside the range measured for air travel, and revenue peaks
near the reference fare.

Measured with capacity comfortably above demand (`--sweep` in the test bench):

| fare vs reference | 0.6 | 0.8 | 1.0 | 1.2 | 1.5 | 2.0 |
|---|---|---|---|---|---|---|
| load factor | 98 % | 94 % | 85 % | 73 % | 53 % | 30 % |
| operating margin | −36 % | −5 % | +9 % | **+15 %** | +11 % | −9 % |

Both directions cost money, and the numbers live in `content/economy.json`, so
rebalancing needs no recompile.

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
pnpm --dir app test                              # art layer: crest determinism, registries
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

## Graphics

The rule is set out in `docs/art-direction.md`: the data surfaces stay sober and
the comic character lives in a few deliberate slots. Tables, chips and numbers
carry no illustration; identity and illustration go in panels of their own.

Everything drawn so far is vector, in `app/src/lib/art/`, and inline rather than
loaded as images — inline SVG inherits `currentColor` and the CSS variables, so
one definition serves the light management chrome and the dark live theme at
both densities.

- **`icons.ts` / `Icon.svelte`** — the icon set on a 24 px grid. These replaced
  the Unicode glyphs the UI used to draw (`⌂ ⇄ ✈ ⊕ €`); a text glyph renders
  differently on every platform and belongs to whichever font supplied it, so it
  could never be part of a deliberate look.
- **`crest.ts` / `Crest.svelte`** — an airline's mark, derived from its name by
  hash: shape, division, charge and colour pair. Generated rather than drawn
  because the player names their airline freely, and a player without a mark
  standing beside eight rivals with one reads as the odd one out. Nothing is
  stored: the same name yields the same crest in every session, on every
  platform, in every save format. A test freezes the output for the eight rivals
  in `content/competitors.json`, because a change to the hash or the palette
  would silently give every rival in every save a new identity.

- **`aircraft-art.ts` / `Aircraft.svelte`** — the five types in side view. Not
  five drawings but five sets of numbers through one constructor, which is what
  makes them a family and what makes the scale honest: every type is drawn into
  the same box with its nose at the same place, so a 70-seat regional jet fills
  less of it than a 380-seat widebody by construction rather than by my
  judgement. Three detail levels — `micro` for a map marker (its own tight box,
  one solid shape in the owner's colour), `inline` for a table row, `hero` for a
  detail panel. The livery is not part of the drawing: the fin, the winglets and
  the cheatline take the owning airline's crest colour, so in a mixed list you
  can see whose machine it is without reading the registration.

- **`logo.ts` / `Logo.svelte`** — the game's mark and wordmark. The seven
  letters are drawn, not set: a logo in `system-ui` is a different logo on
  Windows, macOS and Android, which is the same objection that removed the
  Unicode glyphs from the navigation. Only six shapes are needed. The mark is a
  dark plate, a red corner wedge and the fleet's own aircraft silhouette — the
  plate's structure is inherited from the icon the project already shipped,
  because an icon sitting in a taskbar should not change shape.
- **`SeatMap.svelte`** — the cabin from above, generated from the seat count.
  The layout rule lives in `aircraft-art.ts` as `cabinLayout` so it can be
  tested; the first version gave an eight-abreast widebody one aisle instead of
  two, because it opened the first aisle at half the row and the mirrored
  second one landed in the same place. Cabins share a scale across the
  catalogue, for the same reason the side views share a drawing box.
- **`RangeRing.svelte`** — where an aircraft can actually fly from home. "6500
  km range" answers a question nobody asks; the one the player is holding is
  "where does this get me?". Airports are marked reachable, out of range, or in
  range with too short a runway — which is how a 232 M widebody turns out not
  to be able to land at three of the catalogue's airports.
- **`portraits.ts` / `Portrait.svelte`** — where a rival's painted portrait
  lives, and what its personality means. The path is derived from the airline
  name, so dropping `nordwind-express.webp` into `app/public/art/portraits/`
  makes it appear: no registry, no list to keep in step with
  `content/competitors.json`. Without a file it shows the airline's crest,
  which is a real mark rather than a placeholder.
- **`KeyArt.svelte`** — the boot screen's picture. A painted version can be
  dropped in (see below); until then it draws an apron scene from the same
  aircraft geometry, in flat poster bands. That is not a placeholder: a broken
  image on the first screen a player sees would be the worst place for one.

Five artboards render the real registries — no second copy of the path data to
drift — at every size and against every ground the UI actually uses:

```
http://localhost:5173/artboards/icons.html
http://localhost:5173/artboards/crests.html
http://localhost:5173/artboards/aircraft.html
http://localhost:5173/artboards/map.html
http://localhost:5173/artboards/brand.html
```

The aircraft board also carries the condition ramp, the cabin plans and the
range rings, because none of those can be seen in a fresh campaign: aircraft
start at 100 % condition, and the market shows one type at a time.

They are working tools, not documentation. The map board exists because the
live view on day 0 has nothing in the air, and because "the richer marker cost
no frame time" should be a measurement. The brand board shows the key art at
three window shapes, because it is drawn with `slice` and a composition that
only works at 16:9 is no good on a phone. The aircraft board caught four things
the code looked fine for: the fin ran off the top of the box, the
horizontal stabiliser read as an arm sticking out of the tail, the fin was
swept forwards rather than aft, and the four-engine type's nacelles overlapped
into one blob. None of that is visible in the numbers.

Raster assets (competitor portraits, key art, event images) are not in the
repository. `docs/art-prompts.md` holds the prompts to generate them and
`app/public/art/README.md` the paths to drop them at; every one of those slots
has a vector fallback, so the game is complete without a single image file and
better with them. Both load paths were checked end to end by putting a file in
and taking it out again — the fallback is replaced with no code change, which
is the whole point of the arrangement.

### The range boundary is not a circle

On a Mercator map the set of points a fixed distance from somewhere is not a
circle, and past a certain range it is not even a loop. Frankfurt is 4443 km
from the north pole, so four of the five aircraft in the catalogue reach it —
and once the pole is inside, the reachable area is *everything above a curve*,
not a closed shape. Drawing the bearing-ordered samples as a loop produced a
streak across the map that looked like a bug and read like a lie.

When a pole is inside, the boundary is single-valued in longitude — from the
pole, every meridian crosses it exactly once — so the same samples sorted by
longitude are the curve, and the region closes against the map edge behind it.
`app/src/lib/map/map.test.ts` holds the geometry: flying a distance on a
bearing has to land that distance away, or every ring in the market is wrong by
the same amount and all of them look plausible.

### The mark, and the things generated from it

The favicon and the application icon are generated, never hand-copied — a
favicon traced out of the mark is a second mark, and nothing keeps a copy in
step:

```bash
pnpm brand   # favicon.svg, icon-source.png, and every platform icon
```

`tools/build-favicon.mjs` writes `app/public/favicon.svg` straight from
`logo.ts`. `tools/build_icon.py` rasterises the same mark at 1024 px: Python
has the image library but cannot import TypeScript, so it asks Node for the
path data through `tools/mark-paths.mjs`. The first version of that script read
`logo.ts` with regular expressions and broke the moment the mark stopped being
a literal string.

## Competition

The AI has been running since M4 — four personalities that price, expand and
retreat differently — and for a long time the player met it as one number in
the route list. The **Konkurrenz** screen is where it becomes answerable: who
the rivals are, what their strategy actually does in words the player can act
on, and how many of the player's routes each one is sitting on.

That last number, `contestedRoutes`, is counted in the core rather than sent as
a route list. Eight airlines with twenty routes each would put a hundred and
sixty entries into every snapshot, at up to sixteen snapshots a second, to
answer a question that is one integer wide. Direction does not count: a rival
flying EDDH–EDDF is on the player's EDDF–EDDH route, and two tests hold that.

The screen's per-rival numbers do not sum to the header's "umkämpft" count, on
purpose: two rivals on one route is one contested route, not two.

## Saves

Named slots, plus five rotating autosaves written at the end of each simulated
day. The two platforms store them differently but answer the same four
operations behind `SimTransport`:

- **Desktop and mobile** write files under the app data directory. The webview
  gets no filesystem permission at all (the capability grants only
  `core:default`) — saving works because the shell process does it on request,
  which keeps a compromised page limited to writing its own save files. Slot
  names are validated in `sim_core::slot`, which is what stops `../` from ever
  becoming a path.
- **The browser** uses IndexedDB, because a save is binary and localStorage
  would mean base64 inside a few megabytes of quota.

Save listings show the airline, in-game date, fleet and cash. That metadata is
produced by the simulation (`SaveSlotView::describe`) on both platforms rather
than assembled by each storage layer, so a listing can never disagree with what
loading the slot actually produces.

`SAVE_VERSION` guards the format. Postcard is positional, so a save from an
older shape does not fail to parse — it parses into nonsense. Versions below
`MIN_SUPPORTED_VERSION` are therefore refused outright.

## Finance

The screen is built around one identity the player can check:

```
starting cash + operating result - fleet investment
              - interest - principal repaid + borrowed = cash on hand
```

`cash_reconciles_with_the_ledger` and
`cash_reconciles_once_the_airline_carries_debt` assert exactly that, to the
cent. Aircraft purchases are capex and kept out of the operating result, and
interest sits below it as a financing cost — buying and funding a fleet are not
costs of flying.

Holding that identity to a cent found a real leak: a departure deducted the
rounded *sum* of its fee, fuel and crew from cash while booking each line
rounded separately. One cent per departure, a few euros a month — the kind of
drift a finance screen exists to make impossible.

### Credit

An airline pledges its fleet, a lender advances a share of what it is worth,
and the rate rises with how much of it is already mortgaged. Every loan takes a
fixed daily annuity, part interest and part principal, so debt retires instead
of sitting there.

Rivals use the same rules, and they had to: an airline turns its cash into
aircraft, so without financing a small one can never buy its second. The
aircraft being bought counts toward its own security — that is the basis of
asset finance, and leaving it out is what kept the rivals nearest the player
frozen at two routes for a decade.

The report is a separate query, not part of the snapshot: the snapshot crosses
the bridge several times a second while the clock runs, and two years of daily
ledgers have no business riding along for a screen nobody is looking at.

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

### Markers

Airports are sized by **catchment**, the population an airport draws on, which
is also what the demand model is built from. Runway length was the field
already on the bridge and it is the wrong one: Athens and Dubai share a 4000 m
runway and eight times the difference in traffic. `catchment` was added to
`AirportView` for this. The size runs on a square root so Dubai is not
seventeen times Hamburg, and the home base wears a ring so it is findable among
two dozen dots without reading a label.

Aircraft are the `micro` silhouette from `lib/art/aircraft-art.ts`, rotated to
the current heading and filled with the owning airline's crest colour. The
geometry is the same module the fleet list draws from — `Path2D` takes SVG path
data directly — so there is no second aircraft shape to keep in step. Parsing
is per type, once, not per aircraft per frame. Below a zoom threshold the map
falls back to the old arrowhead: at that scale it is showing most of a
hemisphere and a 14 px aircraft over Europe is a smear.

Only the player's aircraft are individually simulated, so every marker
currently wears the player's livery. The colouring is there for the day the
snapshot carries rival machines.

The map exports `frameStats` and `markerOptions` for the artboard at
`/artboards/map.html`, which mounts the real map over the real airport list
with a seeded synthetic fleet and reads the draw timings. Measured at the same
camera and the same scene, arrowhead against silhouette:

| Aircraft | Arrowhead | Silhouette |
|---:|---:|---:|
| 0 | 3.2 ms | 3.2 ms |
| 60 | 3.5 ms | 3.6 ms |
| 200 | 4.4 ms | 4.5 ms |
| 400 | 5.6 ms | 5.6 ms |

Median draw time, 210 frames each. The cached `Path2D` is why the richer marker
is free.

Not done: weather and disruption symbols. There is no disruption in the
simulation yet, and a marker for a state that does not exist is a decoration.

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

M2 is complete: hub, network, fleet, aircraft market, finance, the live map,
and saves that survive closing the game.

**M5 is complete**: payroll, slots, gates, hangars, marketing, the fuel market,
the charter board and incidents. Rivals lease gates on the same terms the player does; they still do
not build hangars, and the reason is measured rather than assumed — see
*Hangars for rivals: what stopped it* below.

**M4 is met.** Rivals enter the player's markets and hold ground there — in the
reference ten-year run the player shares one of its own pairs with a competitor
on 173 of 3650 days. All eight rivals now survive a decade, seven of them at
the route cap, and the low-cost profiles are the strongest of them: the
personality that undercuts wins volume, which is what it is supposed to do.

Getting there took financing. The ranking had rated the player's routes highly
for a while — Frankfurt–Hamburg was the single best opportunity Hanseatic Air
could see, out of 81 — but it could not act on it. It held 26.8 M in cash and
the aircraft that route needs costs 64 M, and an airline with no way to borrow
against the aircraft it is buying can never make that jump.

`a_rival_enters_the_players_market_in_the_measured_scenario` pins this. It is
tied to one seeded campaign, and honestly so: entry is not guaranteed in every
world. A rival has to be based near the player, be solvent enough to buy, and
rank the pair top of a list of eighty.

## Payroll

The first of M5's systems, and the one that was missing from the cost model
rather than merely absent from the screens.

Every cost the game had stopped when the aircraft did: fuel, crew block hours,
airport charges, aircraft upkeep. Nothing was owed on a day nothing flew, so an
airline with a scarce trunk route collected a scarcity rent against almost no
fixed cost. Salaries are the counterweight — owed daily, scaling with the fleet
and the network rather than with departures, and expensive to change in either
direction (twenty days' salary to recruit, forty-five to let go).

Four roles, each with a consequence rather than only a bill:

| Role | What it does |
|---|---|
| Pilots, cabin crew | A hard constraint. An aircraft without a rostered crew does not depart. |
| Technicians | A full roster keeps part of each flight's wear off the airframe. |
| Ground | Understaffing costs reputation, and reputation feeds demand. |

Nothing is stored but four headcounts. What is required, what it costs and what
is short are derived from the fleet and the network every time they are asked
for — `crates/sim-core/src/staff.rs`, over the pure functions in
`sim_econ::staff`.

Rivals pay wages on the same terms, and their route scoring includes the crew
an aircraft needs. Both matter: without the first the player would be the only
airline in the market paying salaries, and without the second a rival opens
routes that cannot earn their crew — which is exactly how the weakest of them
went under on the first measured run.

**Wages come to 19.5 % of operating cost** in the reference campaign. A real
airline runs somewhere around a quarter to a third, so the numbers are on the
conservative side of defensible; that is the anchor the salaries were checked
against rather than a feel for what seemed right.

### What payroll did, and what it did not

The player's operating margin on a monopoly trunk route fell from about 50 % to
**39 %**. That is a real structural change, and it is as far as a cost line can
take it.

It also exposed something sharper. Adding a fixed cost took away the spare cash
that used to let a small rival trade one route for another, and route trading
turned out to be built on selling the aircraft at 60 % of list and buying the
replacement at 100 % — destroying 40 % of an airframe's value to move it across
the map. No airline does that, and the ones that could least afford it were
exactly the regionals that make a market contested. Rivals now redeploy the
aircraft they already own.

That single correctness fix moved the reference run from **173 to 1736 of 3650
days** on which a rival flew one of the player's own pairs.

The player's result did not move at all, and that is not a measurement error:
on Frankfurt–Hamburg the player is capacity-constrained, not demand-constrained
— about 1150 travellers a day against 560 seats. A rival entering absorbs
demand the player could never have carried. **Competition cannot discipline a
monopolist who cannot serve the market anyway.** That is a sharper statement of
the missing campaign arc than the previous one, and it points at capacity and
slots rather than at the fare model.

## Airport capacity

The other half of the same problem, and the thing the payroll measurement
pointed at: an airport was an infinite hole. Any number of airlines could pour
any amount of frequency into it, so nothing on the map was scarce except
passengers, and a hub was worth no more than the demand around it.

Every airport now has a daily movement count. A round trip takes two movements
at each end — the aircraft leaves and it comes back — and every airline draws
on the same pool. Nothing is stored: usage is counted from the active network
whenever it is asked for, the way the roster is.

Opening a route or raising a frequency into a full airport is **refused, not
quietly capped**. A player who asked for four round trips and got two would
find out from the revenue, which is the wrong way to learn about an apron, so
the refusal names the airport and the shortfall and the route form says whether
the schedule fits before the button is pressed.

Rivals plan against the same limit rather than discovering it: a candidate is
scored on the frequency the two aprons will actually take.

### Setting the numbers

`daily_slots` is `20 + catchment × 2.1` — a floor plus a slope, so a small
airport still handles a working day's movements and a large one has more room
but not proportionally more, which is why big hubs are the ones that run out
first in reality.

The first attempt used a steeper slope and bound in the wrong places: Vienna
and Hamburg full while Dubai and Frankfurt sat at 42 %. The testbench prints
the ten busiest airports with their load, which is how that was caught and how
the figures were set against something rather than guessed. In the reference
ten-year run:

| Airport | Used | Capacity | Load |
|---|---:|---:|---:|
| LOWW | 78 | 83 | 94 % |
| LEBL | 68 | 129 | 53 % |
| LGAV | 36 | 79 | 46 % |
| … | | | |
| EDDH | 20 | 56 | 36 % |

One hub genuinely full, a plausible spread below it, and room at the player's
own destinations.

Contested days went from 1736 to **747 of 3650** when capacity arrived, and
that is the mechanic rather than a regression: an airport has finite room, so
not every airline that wants a pair can have it. It is still four times the 173
the campaign started from.

### Gates: the one thing an airline can do about it

A gate reserves movements the airport already has, so a rival cannot take them
first. It **creates no capacity** — nobody builds a runway by leasing a stand —
and it cannot be leased out from under an airline that is already flying. At a
full airport there is nothing on offer.

That is the honest shape of the lever, and the **Flughäfen** screen says so
rather than implying a full airport can be bought into: it rewards securing
room before it runs out and does nothing once it has.

It costs money twice — once to take on, scaled by the airport's catchment, and
every day thereafter whether the gate carried anyone or not. Together with
wages that is now two operating lines that survive an idle fleet.

Adding gates does not move the reference run at all: without a lease,
`free_for_rivals` reduces to exactly the previous arithmetic, and the ten-year
figures are unchanged to the digit. The mechanic is covered by tests instead —
that a gate takes exactly the reserved movements away from the rivals, that it
invents no capacity, that using reserved room does not take a second bite, that
a full airport offers none, and that giving one back stops the lease without
refunding the setup. The reference player never congests its own hub, so there
is nothing to measure there and the README does not pretend otherwise.

### Incidents

Every other system is something the player decides; this one is what the world
decides. The rule for adding it was that each kind of incident has to give a
lever that already exists a reason to have been pulled — noise that nothing can
answer is not an event, it is a tax.

- **Airport disruption** — weather, ash, a strike on the ramp. A share of the
  movements at one airport is lost to everybody for one to five days. It goes
  through `slots::capacity_today`, so a closure is felt by the player, the
  rivals and the gate market alike, and dispatch draws which departures do not
  happen from the weather stream. It is the case for not running everything
  through one hub, and the day a gate lease and a charter deadline stop being
  abstract.
- **Fuel shock** — the spot price jumps 10–35 % in a day, up more often than
  down, and the market's own mean reversion pulls it back over the weeks after.
- **Demand surge** — a fair, a final, a festival: up to double the traffic on a
  city pair for a few days. Traffic only an airline with a spare aircraft can
  carry.

Nothing in the core writes prose: an incident is data, and the front end says
it in German, in one function.

**What shocks did to hedging** — the reason the fuel shock exists. Measured
without them, fixing a price was insurance that priced like insurance and
bought nothing a player could see. The same `--fuel` run, with shocks:

| Policy | Worst year, no shocks | Worst year, with shocks |
|---|---:|---:|
| never | 8 064 875 | 7 923 542 |
| always 60 % | 8 052 940 | **8 050 129** |
| cheap 100 % | 8 071 954 | 7 974 364 |

Shocks cost the unhedged airline 141 k in its worst year; the always-hedged one
loses almost nothing. Always hedging now costs 28 k a year on average and buys
127 k of protection in the bad year — a real trade for a player who cannot
afford the bad year. Buying when fuel is cheap still has the best average
(+86 k a year over never), so there are now two defensible policies, a
risk-averse one and a shrewd one, instead of one right answer.

### The charter board

Every standing cost in the game punishes an idle aircraft — upkeep, wages,
gates, hangars, advertising — and until now the only answer was a scheduled
route, which needs slots at both ends and a market that wants the seats every
day. A charter is the other answer: one job, one aeroplane, paid on delivery.

Three rules keep it from being free money. **The aeroplane has to be there** —
a job is flown by an idle, crewed, route-less aircraft standing at the origin,
because there is no ferry command and inventing one would hide the decision the
mechanic is about. **It is a round trip**, so the aircraft ends where it
started rather than stranded somewhere it has no route home from. And
**accepting is a commitment**: miss the deadline and the penalty is owed.

Charter flying uses the same machinery as the schedule — the same leg checks,
the same fuel at the same hedged price, the same airport charges, the same
movements on the apron at both ends. A charter that is on the books occupies
its two movements at each end for as long as it is live, which overstates the
duration and is the safe direction to overstate in.

**What it took to stop it being scenery.** The first board posted jobs drawn
out of thin air — any size, anywhere — and over ten years exactly **91** of
them could be flown, because the rest were offers for aeroplanes the player did
not own or destinations it could not reach. Jobs are now sized to an aircraft
the airline actually has and sent somewhere that aircraft can go. That was not
enough on its own: with offers starting anywhere on the network and the spare
aircraft parked at one airport, two thirds of the board was still out of reach,
and raising the number of offers changed nothing at all. Offers now start where
the aeroplanes are.

**Is the board worth an aeroplane?** (`--charter`, ten years, one scripted
airline; the middle row is the mistake the board exists to soften.)

| Fleet | Charters flown | Charter/yr | Result/yr |
|---|---:|---:|---:|
| as scripted | 0 | 0 | 9 149 991 |
| + an idle aircraft | 0 | 0 | 6 473 994 |
| + that aircraft on the board | 3 567 | 5 441 236 | **8 397 687** |

A spare aircraft costs 2.68 M a year in wages and upkeep. Worked on the board
it earns back 1.92 M of that — about three quarters — so it stays a worse
investment than not buying it, which is the right ordering: a charter is one
round trip a day against a route's three. What the board changes is that an
aircraft between routes, or waiting on a slot, is no longer dead weight.

**The rivals bid for the same work.** They have no aircraft to position, so a
rival takes a job when it already serves the origin — the same question the
player answers by having something standing there, asked in the only terms a
rival has. The fee lands in its cash net of what the two legs cost it, priced
with the functions that price the player's.

### The fuel market

Fuel is the largest variable cost an airline has, and for most of this game's
life it was a constant — which made it the one cost nobody ever had to think
about. It walks now: mean-reverting, banded, drawn from a stream of its own so
adding it did not shift any other random sequence in the game. Over a reference
decade it trades between 0.56 and 0.96, and the player's annual result moves
between 8.4 M and 9.4 M on that alone, where it used to be flat to four
figures.

A **contract** fixes a price for a volume a day over a term. It is a forward,
not an option — **take or pay**. Fuel bought and not burned is still bought,
and that single property is what shapes every decision on the screen.

**What it cost to find that out.** The first measurement had hedging 29 % more
expensive than paying spot, which is not a premium, it is a bug. It was not:
the sweep was sizing the hedge on *planned* burn, and a fleet never flies its
plan. Fixed by hedging against what the airline actually burned lately — and
then a second, subtler version of the same thing appeared. Even sized on the
*average* day, a take-or-pay contract wastes fuel on every below-average day
and buys nothing back on the days above it. A hedge for 100 % of average burn
is not the safe end of the range; it is its own mistake. Both traps are now in
front of the player: the screen shows what was flown and what was planned side
by side, and warns in as many words when the volume goes past it.

**What hedging is worth** (`--fuel`, six different markets, ten years each,
layered quarterly contracts so the price paid is an average of four entry days
rather than a bet on one morning):

| Policy | Contracts | Fuel/yr | Result/yr | Worst year | Best − worst |
|---|---:|---:|---:|---:|---:|
| never | 0 | 2 486 183 | 8 887 429 | 8 064 875 | 1 215 588 |
| always 60 % | 41 | 2 531 009 | 8 856 922 | 8 052 940 | **1 169 655** |
| cheap 60 % | 15 | 2 472 815 | 8 917 414 | 8 069 122 | 1 220 489 |
| cheap 100 % | 15 | 2 464 269 | **8 937 006** | **8 071 954** | 1 243 162 |

Hedging *always* is insurance and prices like insurance: it narrows the
year-to-year spread by about what the premium costs, and leaves the airline
slightly poorer. Hedging *when fuel is cheap against its own history* is the
thing a player can be good at — worth +50 k a year against never hedging, and
+80 k against doing it on a timer. That is the same rule the rivals follow, so
it is not a lever the player has and nobody else does.

Two earlier metrics were thrown away before that table was believable. The
spread *across* markets was flat for every policy — a layered hedge tracks a
decade almost exactly and only smooths what happens inside it — and a single
annual contract made the spread *wider*, because paying spot every day already
averages 365 prices and replacing that with one morning's price is not a hedge.

**The rivals hedge too**, by the same rule and with a share set by profile:
RegionalIncumbent 70 %, LowCost 50 %, Premium 40 %, Expansionist 20 % — the
ones with nowhere to run buy the most certainty. Their route ranking prices
fuel at today's market rather than a constant, so an expensive year makes them
plan more conservatively, as it should.

**What it cost the ecosystem.** Baltic Wings, the smallest low-cost carrier,
no longer survives the decade — and it dies at every volatility setting tried,
including the mildest, so it is the moving price itself and not its size. A
thin-margin airline that cannot absorb a fuel spike is a realistic casualty,
and the market is otherwise healthier than before: 16 city pairs flown by more
than one airline against 15, and 32 of 138 services facing a competitor.

### Marketing

Reputation is what flying with an airline is actually like. It is earned out of
full aircraft and enough ground staff, it moves at 2 % a day, and no amount of
money touches it. A **brand** is the other half — whether anybody thinks of the
airline when they book — and that is exactly what money buys.

Three properties keep the budget a decision rather than a slider that prints
passengers:

- **It decays.** Brand is a stock. The budget does not buy a level, it pulls
  the stock toward the level it sustains, at the same rate in both directions.
  Stop paying and it drains away over the same weeks it took to build.
- **It saturates.** `spend / (spend + reach)`, so the first currency unit is
  worth far more than the thousandth.
- **The reach it has to buy grows with the airline.** `reach` scales with the
  seats on sale, because an airline selling ten times as many is talking to ten
  times as many people. Without that, a large airline would buy a national
  brand at regional prices.

And a full brand is worth about a third of what the span of reputation is
worth: money buys being known, not being good.

The size it advertises against is the seats it has **on sale**, not the seats
it managed to fly. Measuring the day's traffic would have made parking the
fleet the cheapest way to build a brand, which is the sort of hole a player
finds long before a designer does; `grounding_the_fleet_does_not_make_advertising_cheaper`
holds it shut.

**What a budget buys** (`--ads`, budgets quoted as multiples of the reach cost,
which is the only way the figure means the same thing for a regional and a
network):

| × reach | Budget/day | Brand | Pax/yr | Load | Result/yr | vs no ads |
|---:|---:|---:|---:|---:|---:|---:|
| 0 | 0 | 0 | 189 795 | 93.1 % | 9 005 901 | — |
| 0.5 | 536 | 33 | 193 141 | 94.8 % | 9 154 925 | **+149 025** |
| 1 | 1 072 | 50 | 194 436 | 95.4 % | 9 092 545 | +86 644 |
| 2 | 2 144 | 67 | 195 550 | 95.9 % | 8 815 971 | −189 930 |
| 4 | 4 288 | 80 | 196 304 | 96.3 % | 8 111 049 | −894 852 |

An interior optimum at about half the reach cost, and real money burned past
it. That is the shape a lever should have — it punishes neglect and excess in
the same table.

**And where it does not pay.** Run the same curve with a second crewed aircraft
and every row is negative, because the airline is at 96.6 % load before it
spends anything: advertising into a full aeroplane can only win back the last
few rows. The scripted player is capacity-constrained on both its pairs, which
is the same structural finding the payroll and slot work ran into from the
other side. Advertising pays where there are empty seats, and this scenario
barely has any.

**The rivals advertise too**, from the start, as a share of turnover set by
what they are — and it gives the four personalities a visible signature they
did not have before:

| Profile | Share of turnover | Brand after ten years |
|---|---:|---:|
| Premium | 3.0 % | 79, 79 |
| Expansionist | 2.0 % | 75, 77 |
| RegionalIncumbent | 1.5 % | 66, 58 |
| LowCost | 0.5 % | 46, 25 |

A share of revenue is self-limiting in a way a fixed cost is not, so it cannot
bankrupt an airline and does not have to enter the route ranking — which is why
this one did not repeat the bankruptcy the payroll work caused. Eight of eight
rivals still trading, 128 city pairs served against 124 before.

### The rivals hold gates too

For one release the player was the only airline that could reserve capacity.
That is not a challenge, it is a handicap on everybody else, and it made the
one genuinely competitive lever in the game a private one.

Every capacity question now asks **who wants to know**. Room an airline has
reserved is room it can still use; the same reservation is room nobody else can
touch. While only the player could hold gates the two readings were the same
and the distinction could stay implicit — `slots::Holder` makes it explicit,
and one function replaced the two that used to answer for "the player" and "the
rivals" separately.

Two things about the mechanic only became clear once an airline other than the
player had to act on it, and both were wrong in the shipped version:

**A reservation is a total, not an increment.** It only keeps anybody out to
the extent that it exceeds what the holder already flies. A player holding one
gate at a hub it fills is paying for nothing — and the screen said `1 · 6`,
which looks exactly like a holding that works. It now says `1 · +0`, and the
tooltip says why.

**An incumbent could not reserve its own hub.** The room an airline is flying
was counted as blocking its own holding, so an airline that already filled half
its base could never buy the headroom on top of it. The only airlines able to
protect a hub were the ones that had not built one yet. Fixed: a holding covers
what the airline flies plus what nobody else has claimed.

The rule the rivals follow is the one a player works out. At an airport that is
filling up (half taken) and is genuinely a hub of the network (a quarter of the
airline's own movements), take the whole position plus one round trip of
headroom — or none of it, because half a position protects nothing. Give it
back when the airport stops being a hub, at half the share it was bought at, so
an airline on the line does not buy and sell the same gates every week. And
never commit more than 5 % of turnover to standing rent.

Every clause there is a measurement, not a preference. The first attempt used a
0.7 threshold and no hub test: rivals bought gates across the map, eleven of
Danube Air's twelve Vienna gates reserved room its own aircraft were standing
on, and Baltic Wings went bankrupt paying for it. Raising the bar to 0.85
turned the rule off completely — by the time an airport is that full there is
nothing left to reserve.

| | Pairs flown | Flown by more than one airline | Services facing a competitor | Rivals trading |
|---|---:|---:|---:|---:|
| Before | 113 | 13 | 26 of 126 | 8 of 8 |
| Rivals hold gates | 124 | 13 | 26 of 137 | 8 of 8 |

Eleven more city pairs served, nobody bankrupt, and the Hamburg incumbent turns
from a one-route rump into an airline that defends Hamburg.

**On "days the player faced a rival":** it went from 747 to 1365, and that
number should be read with care. The scripted player flies two pairs, so the
figure is close to a coin toss on whether one particular airline happened to
open one of them; across the rule variants above it swung between 145 and 1540
without anything touching the player. The four columns in the table are there
because they do not do that. The player's own ten-year figures are identical to
the digit in every variant — on a capacity-constrained pair a rival takes
demand the player could never have carried, which is the same finding the
payroll work ran into.

### Hangars for rivals: what stopped it

The other half of the asymmetry is still open, and not for want of trying. A
rival has no airframes and no shop visits: its maintenance is a standing daily
rate and nothing else, so a hangar has nothing to make cheaper. Giving rivals a
base means first charging them for wear, which is the deeper asymmetry — **the
player pays for wear and the rivals do not**.

That change was built and measured. It works: `sim_ops::wear_cost` prices a leg
of wear from the same function that prices the player's shop visit, rivals
build bases where the sum pays for itself, and the Hamburg incumbent — which
the wear charge otherwise bankrupts — survives by building one.

It was reverted, because of what it does to the ranking rivals plan by. Wear is
cycle-dominated (0.09 of condition per landing against 0.00002 per kilometre),
so charging it hurts short routes far more than long ones:

| Best candidate score | <700 km | 700–1500 | 1500–3000 | 3000–6000 |
|---|---:|---:|---:|---:|
| Before | 1.58 | 3.06 | 2.65 | 3.03 |
| Rivals pay for wear | 1.29 | 2.72 | 2.36 | 2.79 |

`the_candidate_ranking_does_not_favour_distance` exists to stop every airline
flying nothing but long-haul, and asks that the best short route stay within a
factor of two of the best long one. That ratio was already 1.94 — the design
was sitting on the line — and the wear charge pushes it to 2.15.

So the prerequisite is not the hangar. It is that short-haul cannot currently
carry another cycle cost, and airport charges already take about half of what a
short regional route earns. Rebalancing that means the wear curve or the fare
curve, both of which are the player's economy too, and both of which need their
own measurement. Loosening the guard to fit the change would have been the one
thing not to do.

### Hangars: maintenance the airline does itself

A shop visit was always available anywhere, at the going rate — somebody will
always sell one. A hangar buys **no new ability**, only a better price on the
work the airline already had done: an aircraft standing at an airport where the
airline has a bay free is looked after in-house, for 45 % of the bought-in cost
and in half the downtime. Anywhere else nothing changes, which is why every
existing balance figure is untouched.

Two things stop it being free money. The building is owed for every day it
stands, whether anything was wheeled into it or not — the third such line after
wages and gate leases — and **bays are finite in two ways**: an airport allows
only so many, scaled by its catchment (one at Hamburg, four at Frankfurt, five
at Heathrow), and a bay with an aircraft in it is not available to the next
one. A base with one bay serves one aircraft at a time.

What a base is actually for is the part the player never clicks: an idle
aircraft standing at one, worn below 45 %, goes in by itself. That is the same
45 % at which the fleet list already puts a wrench on the row, so the badge and
the hangar agree about when something is due.

The arithmetic is measured rather than asserted — `--base` runs the scripted
campaign twice, with and without one bay at Frankfurt:

| Bays | Maintenance | Base cost | Flights | Operating result |
|---:|---:|---:|---:|---:|
| 0 | 2 976 141 | 0 | 5 822 | 17 756 743 |
| 1 | 1 847 760 | 897 900 | 5 840 | 18 077 104 |

(the retained two-year window; the ledger keeps no more than that)

So one bay saves about 1.13 M of maintenance against 0.90 M of upkeep and
hands back eighteen flights — **+320 k on the operating result, against a
3.02 M building**. For the reference airline, which bases two aircraft at
Frankfurt, a bay does not pay for itself, and that is the intended shape: the
upkeep is fixed and the saving is per aircraft, so a base rewards concentrating
a fleet at a hub and punishes building one for a fleet that is not there.
Carrying those two rows forward — 282 k saved per aircraft per year against
449 k of upkeep and 302 k of building written off over ten — it turns positive
at about three aircraft based at the same airport. That is an extrapolation
from the two measured rows, not a third measurement.

The reference ten-year run is unchanged to the digit — 747 contested days, the
same airport loads, the same player figures — because the scripted player
builds nothing. The mechanic is carried by tests: that a bought-in visit is
priced exactly as before, that a bay makes the same visit cheaper and quicker,
that a bay in use is not available to the next aircraft, that a base ignores an
aircraft standing somewhere else, that an airport cannot be built on past its
room, that a bay with an aircraft in it cannot be closed, and that closing one
refunds nothing.

### What the economy still does

A campaign now opens with one aircraft and 60 M rather than two and 120 M, so
the second aircraft is a decision — pay for it, borrow against the first, or
run one route properly.

A passive player on a single trunk route still earns a **50 % operating
margin**, and that is not a calibration error: Frankfurt–Hamburg carries about
1150 travellers a day and one regional jet offers 560 seats. A monopolist whose
capacity is scarce earns a scarcity rent, and the model is right to pay it.

The counterweight is supposed to be competition, and it is still too rare. The
demand model, the fare curve and the cost model can now be checked against
something; what cannot yet be checked is a market where the player is
routinely challenged. That is where the next work belongs — not in the
economy's numbers.

### Airport charges

Charges are modelled the way real airport tariffs work, in two parts:

```
movement fee  = MTOW in tonnes x the airport's rate per tonne   (on departure)
passenger fee = passengers x the airport's rate per passenger   (on arrival)
```

They used to be one flat amount per departure, which meant a 70-seat regional
jet paid exactly what a 380-seat wide-body paid — 5.4 times as much per seat —
and short routes were structurally unprofitable for reasons that had nothing to
do with the game. `the_charge_per_seat_no_longer_punishes_small_aircraft`
guards against that returning.

Airport charges are still the largest single operating line on short regional
routes, at around half of cost. That is not a bug: it is what short-haul
economics look like, and the model has no ownership or overhead lines yet to
sit beside it.

The passenger fee is billed on arrival because that is when this model knows
the load. Real passenger charges are levied on departure; over a round trip
both airports collect from both directions, so the airline pays the same.

The plan that covers the rest is in `docs/plan.md`.
