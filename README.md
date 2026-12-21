# Bulgarian Depopulation Simulator v0.6.0

Cohort-component projection of Bulgaria 2025–2100 over the real 5,256
settlements, with village extinction, aging, and school / clinic / hospital
closure feedback loops. One zero-crate Rust core powers every surface, so
desktop and browser can never drift apart.

- **▶ Live demo:** https://boykoneov.github.io/bulgarian-depopulation-simulator/
- **Source:** https://github.com/BoykoNeov/bulgarian-depopulation-simulator

## Run it

- **Browser:** open the live demo above, or `index.html` / `web/index.html`
  locally — a single file with the Rust core compiled to WASM and embedded.
  No server, no network.
- **Windows (offline):** build with `build-windows.bat`, then double-click
  `bg-depop-gui.exe` — it serves the interactive UI on 127.0.0.1 and opens
  your browser. Close the console window to stop. (Prebuilt executables are
  not in this repository.)
- **Command line:** `bg-depop validate | scenarios | run <scenario> |
  csv <scenario> | place <name|EKATTE> [scenario] |
  ensemble [scenario] [runs] | fiscal [scenario] | targeting [scenario]`
  e.g. `bg-depop place Габрово`, `bg-depop place Ablanitsa return`

Scenarios: `baseline`, `emigration`, `family`, `return`, `managed`,
`austerity`.

## What it models

- Deterministic cohort-component projection (single years of age 0–100, two
  sexes) stepped yearly from end-2025 to 2100 over all 5,256 real
  settlements (257 towns, 4,999 villages), so extinction and service
  closure are emergent per-settlement events, not national averages.
- Village extinction and aging; school / clinic / hospital closure feedback
  with hysteresis.
- Stochastic extinction ensembles for small settlements.
- NOI pension/fiscal module and a second-pillar (UPF) module.
- Municipality targeting across all 265 municipalities
  (safe / savable / declining / critical).
- Baseline: 5.33M people in 2050, 3.79M in 2100.
- Validation: 22/22 anchors against NSI reference values
  (`bg-depop validate` prints them with tolerances).

## Data sources and attribution

- **Population:** National Statistical Institute (NSI), National Register of
  Populated Places (NRNM) report export — population by settlement (EKATTE
  code) at 31.12.2025 and 31.12.2024
  (`data/raw/nrnm_settlements_2025.csv`,
  `data/raw/nrnm_settlements_2024.csv`). National anchors calibrated to
  NSI *Population and demographic processes 2025* (final data); pension
  anchors to NOI 2025.
- **Coordinates:** OpenStreetMap contributors, via the Bulgaria-geocoding
  dataset (`data/raw/settlements_loc.csv`, EKATTE-keyed). Four new/renamed
  settlements are placed at their municipality centroid. OpenStreetMap data
  is available under the Open Database License (ODbL); see
  https://www.openstreetmap.org/copyright
- `data/settlements.csv` is the derived roster embedded in the core;
  `data/build_dataset.py` rebuilds it from the raw sources above
  (needs Python 3; the NSI Excel exports are included converted losslessly to CSV). The MIT licence in this repository covers the
  code and documentation; the underlying data remains under its sources'
  terms as noted here.

## Caveats — read before quoting a village

- **Age structure inside each settlement is modelled, not observed**
  (national cohort profile tilted by settlement kind/size/region). A named
  village's trajectory is scenario exploration under stated assumptions,
  not a forecast for that village.
- **Births run ~5% high** in the first model year (known bias; reproductive-
  age female cohorts slightly too large), so early decline is slightly too
  slow.
- Closure thresholds and feedback elasticities are stated assumptions
  exposed as levers, not econometrically estimated effects.
- No second-home / seasonal population; international migration is a net
  flow with a fixed age profile.
- Full equations, parameters, anchors and limitations: `docs/MODEL.md`;
  numbered decision log: `docs/DECISIONS.md`.

## Build from source

Requires Rust (https://rustup.rs). Zero external crates, so builds work
offline after that one install.

- Windows: `build-windows.bat`
- WASM single-file web app: `./build-wasm.sh` (needs the
  `wasm32-unknown-unknown` target: `rustup target add wasm32-unknown-unknown`)
- Tests: `cargo test --release`
- Validation anchors: `cargo run --release -- validate`

## Layout

- `index.html` — the single-file web app served by GitHub Pages
  (identical copy in `web/index.html`).
- `data/settlements.csv` — the real roster (embedded in the core);
  `data/build_dataset.py` rebuilds it from `data/raw/`.
- `src/lib.rs` — the whole model: roster loading, cohort stepper,
  migration pool, service feedback, validation anchors, flattening.
- `src/main.rs` — CLI. `src/bin/bg-depop-gui.rs` — desktop GUI server.
- `src/wasm.rs` — hand-written WASM exports (no wasm-bindgen).
- `src/ui.html` — the interactive UI shared by desktop and browser.
- `docs/MODEL.md` — equations, parameters, anchors, caveats.
- `docs/DECISIONS.md` — numbered decision log.

## Licence

MIT — see `LICENSE`. Data attribution as above.
