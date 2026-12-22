# Decision log

- **D1. One Rust core, zero crates.** Desktop CLI/GUI and the browser (WASM,
  hand-written exports, no wasm-bindgen) compile the same `src/lib.rs`.
  No parallel JavaScript model. The GUI serves the same `ui.html` and
  answers `/api/sim` with the native core; the web build embeds the WASM
  core in that same page.
- **D2. Settlements, not just cohorts.** A national Leslie matrix cannot
  produce village extinction or school closure. The population therefore
  lives in 5,256 synthetic settlements (NSI count: 257 towns, 4,999
  villages) with sizes drawn from NSI bins and rescaled to the exact
  urban/rural anchor totals, bin-preserving so the 192 empty and ~1,280
  settlements with 1–49 residents hold by construction.
- **D3. Archetypes, not geocoding.** Settlements are assigned to statistical
  regions with depopulation-weighted probabilities and placed schematically.
  The map shows pattern, not named villages. (Real settlement-level NSI
  data would be the upgrade path; it changes D3, not the engine.)
- **D4. Calibration anchors before scenarios.** 14 anchors (NSI end-2025,
  schools 2024, life expectancy, UN-medium 2050 ratio as a soft anchor,
  conservation) printed by `bg-depop validate`; 14/14 pass at v0.1.0.
  The ~10% first-year births bias is recorded in MODEL.md, not hidden.
- **D5. Baseline net migration ≈ 0.** 2025 net migration was about +35k,
  offsetting most of the −49k natural decrease; treating that as a trend
  would flatter every scenario. Baseline uses −2k/yr; return/emigration
  presets span the plausible range.
- **D6. Feedback elasticities are levers, including 0.** Closure effects
  (family out-migration +55%, old-age out-migration +30% without a clinic,
  fertility −7% without a school, old-age mortality +4.5% without a
  clinic, in-migration bonuses for services) are assumptions scaled by one
  user lever. Zero gives the no-feedback counterfactual in one click.
- **D7. Hysteresis on services.** Schools/clinics/hospitals close below
  0.7–0.75× threshold and reopen only above 1.35–1.5×, so a settlement
  hovering at the threshold does not flicker, and reopening is harder than
  keeping — as in reality.
- **D8. Lumpy migration.** Destination weight for villages under 50 is
  discounted by (pop/50)^1.5. Without this, deterministic fractional
  in-migration trickles into every hamlet and nothing ever goes extinct —
  a modelling artefact, not a finding.
- **D9. Extinction snap at 0.6 expected residents**, absorbing except for
  remote-work revival weight (strongest near cities). The snap is the only
  conservation leak and is measured and reported.
- **D10. Deterministic, seeded.** Settlement generation is seeded; a run is
  a pure function of the nine levers. No demographic stochasticity in v1 —
  recorded as a limitation, with small-number stochasticity the natural
  v2 for extinction timing.

- **D11. Real roster replaces archetypes (v0.2.0).** Boyko chose real NSI
  settlement-level data. Population by EKATTE at 31.12.2025 and 31.12.2024
  comes from the NSI National Register of Populated Places report export
  (the register's Excel export endpoint; no public bulk file exists, and
  the credentialed API was not needed). Coordinates are OpenStreetMap-derived
  via the Bulgaria-geocoding dataset, joined on EKATTE (5,252/5,256 matched;
  4 new/renamed settlements centroid-placed and listed by the build script).
  District out-migration multipliers are derived from each district's real
  2024→2025 change, damped for the exceptional 2025 immigration. Distance
  to a city is now real haversine distance to the nearest 50k+ settlement.
  Age structure per settlement remains modelled — NSI does not publish
  single-year age by village — and that caveat is stated wherever a named
  place is shown. Anchors for population, empty, 1–49, Sofia and the
  Gabrovo+Veliko Tarnovo empty count are now exact by construction; the
  remaining anchors still test the modelled age structure and dynamics.
  The real roster empties much more slowly than the archetypes did, and
  that slower pace matches the observed 2024→2025 empty-settlement change.

- **D12. Hybrid stochastic extinction (v0.3.0).** Boyko chose stochastic
  small-village extinction. Settlements under 200 people become
  integer-valued (largest-remainder rounding of the modelled age
  structure) with binomial deaths and out-migration per cohort, Poisson
  births, and Poisson whole-person in-migration sampled from the migrant
  pool; larger settlements stay deterministic because their relative
  demographic noise is negligible and full stochasticity would cost an
  order of magnitude more compute for no signal. A settlement crossing
  below 200 mid-run is integerized then. Empty settlements get a small
  base revival weight in stochastic mode, calibrated to the observed
  10 revivals in 2025. Extinction is then a random event: the ensemble
  (CLI `ensemble`, UI button, 24 runs) reports empty-count bands and
  per-settlement P(empty by 2050/2100) with an extinction-risk map.
  Individual runs do not conserve population exactly (migration is
  lumpy); the ensemble mean does, approximately. Deterministic mode is
  unchanged and remains the validation surface.

- **D13. Pension/fiscal module (v0.4.0).** Boyko chose the fiscal module.
  Computed in the Rust core from the simulated national age structure, not
  per settlement: insured-person rates by age group scaled to NOI's 2.845M
  insured (2025), pension receipt = coverage above the statutory retirement
  age (sex-averaged 63.6 in 2025 rising to 65 by 2037, plus lever) plus
  disability/survivor/early rates below it, calibrated to 2.06M pensioners.
  Average pension starts at 53.4% of average insurable income (EUR 499 /
  934 per month, NOI 2025) and drifts under indexation (Swiss rule = 50% of
  real wage growth by default) with new pensioners entering at the 2025
  replacement rate. GDP (EUR 110B in 2025) grows with contributor numbers
  times productivity growth, so spending/deficit shares are demographic
  ratios, not nominal forecasts. Outputs: pensioners, insured, support
  ratio, spending and deficit % GDP, replacement rate, the contribution
  rate that would balance, and accumulated debt if deficits were
  debt-financed at 3% real (illustrative). Headline: spending stays near
  10.5% of GDP because pensioner numbers fall with population and Swiss
  indexation erodes replacement — but the deficit stays near 5% of GDP
  forever at a 19.8% contribution rate; balancing needs ~37%. The system
  does not demographically self-heal; it is permanently half tax-financed.

- **D14. Second pillar + reform bundles (v0.5.0).** Boyko chose it.
  Universal pension funds anchored to FSC end-2025: assets EUR 13.85B
  (12.6% of GDP), 4.13M accounts, 5% contribution, inflow 1.33% of GDP/yr.
  Full-career second-pension replacement from the accumulation formula
  (40 years, annuitised over 18): ~12% of insurable income at 2.5% real
  return, matching FSC's estimate for the current model; ~18% at 4.5%
  (multifund). NOI spending is calibrated net of the current pillar; a
  bigger pillar lowers NOI pensions later via the statutory reduction
  (85% offset), abolition unwinds it and transfers assets to NOI once.
  Reform bundles in UI: status quo, multifund returns, pillar 2 to 8%
  (diverted from NOI), abolish pillar 2, retire +3 with 25% indexation.
  Headline: assets peak near 44% of GDP around 2050, then deplete — at
  2.5% real return the fund is exhausted before 2100, because promised
  payouts (~12% replacement) exceed what 5% contributions from a support
  ratio falling to 1.17 can fund when returns barely beat wage growth.
  Payouts are capped at available assets, so late-century second pensions
  scale down in-model rather than the fund going negative.

- **D15. Municipality targeting (v0.6.0).** Boyko chose it. Baseline vs
  two intervention ladders (L1 jobs 50/remote 40/protection 90; L2 all
  100), aggregated over 265 municipalities, classified safe / savable /
  declining / critical. Extinction response is post-2050, so
  classification uses 2100 empty counts plus 2050 population gain.
  Intervention is a national lever, so ranking measures response
  elasticity, not a per-municipality budget. Baseline result: safe 22,
  savable 153, declining 87, critical 3 (Трявна, Елена, Златарица — the
  Gabrovo/Veliko Tarnovo hamlet municipalities empty regardless). Most
  savable by extinctions avoided: Габрово (91→32 empty by 2100 under L2),
  Трън (41→8), Смолян (54→26), Дряново (47→20). Intervention also
  redistributes: Велико Търново city municipality loses population under
  L1 while its villages survive — saving villages costs the regional
  centre some growth.

- **D16. Real district age margins; births bias fixed (v0.7.0,
  2026-12-21).** Boyko chose it. NSI table "Population by district, age,
  place of residence and sex" at 31.12.2025 extracted from the search
  cache (live site rate-limited at their Cloudflare plan) into
  `data/district_age_2025.csv` (1,232 rows), checksum-verified exact
  against all district and national totals. Settlement cohorts raked
  (IPF) to district × urban/rural × sex × 5-year-group margins while
  restoring exact settlement populations. Results: births 52,742 →
  49,704 (−1.1% vs 50,241), 65+ share 24.25%, under-15 13.88%.
  Two compensating errors exposed and fixed: mortality amplitudes
  raised (men 6.8→8.0e-5, women 3.2→3.4e-5; deaths 89.0k → 98.7k vs
  99.5k, LE 71.4/78.5 vs 71.6/78.6) and fertility differentials
  normalised to births-weighted mean 1 (they had double-counted
  against the TFR anchor). Anchor tolerances tightened. Downstream:
  baseline 5.33M → 5.10M (2050), 3.79M → 3.51M (2100), empty
  275/1,123; targeting safe 18 / savable 155 / declining 89 /
  critical 3; pension spending 2050 ~12.2% GDP, deficit ~6.5%
  (insured 1.98M — real working-age cohorts are smaller than modelled).
  Feedback loop still empties ~344 extra settlements by 2100 at
  near-identical national population.

- **D17. Interface regroup + guided tour (v0.8.0, 2026-12-22).** Boyko
  chose it (item 4). Sidebar controls grouped into numbered sections
  (1 presets, 2 demography, 3 places & services, 4 pensions & fiscal
  incl. reform bundles, 5 second pillar, 6 experiments); main panels
  under section heads (trajectory / pensions / places / targeting /
  breakdown); hover help on every control, preset, reform bundle and
  panel heading. Guided tour: 11 steps applying presets/years and
  highlighting panels, quoting v0.7.0 measured values (baseline 5.10M
  2050, empty 275/1,123, feedback-off 779, family 5.39M, return
  342 empty 2100, pension 12.2% GDP 2050, targeting 18/155/89/3,
  ensemble 546); pre-tour state restored on exit. UI-only change:
  model, anchors and numbers unchanged.

- **D18. Scenario save/load + share link + report (v0.9.0, 2026-12-22).**
  Boyko chose it. One versioned scenario code format v1
  (`v1:tfr=1.72,mort=0.8,net=-2,...,year=2050`, UI slider units) shared
  by browser share links (URL hash, applied on load), named saves in
  localStorage, the desktop GUI (same ui.html) and the CLI
  (`bg-depop scenario '<code>'`, `parse_scenario_code` in lib, clamped
  to slider ranges, unknown keys ignored). Copy share link copies the
  full URL only on the public Pages page / localhost / file; inside the
  hosted space shell it copies the `#v1:...` code and says so, since the
  shell address is internal. Report button downloads a Markdown report:
  levers, headline 2025/2050/2075/2100 vs baseline, fiscal summary,
  caveats, restore code. UI/CLI only; model and anchors unchanged.

- **D19. Health & education workforce (v0.10.0, 2026-12-22).** Boyko
  chose it. Doctors/nurses/teachers as age cohorts 22-85 with training
  pipelines, retirement hazards (doctors latest, mid 69), attrition/
  emigration lever, training-intake lever. Anchors NSI 31.12.2025:
  physicians 30,409 (54.5% aged 55+), nurses 28,357 (0.93/physician,
  4.4/1,000 vs EU 8.5), teachers 69,200 (2024/25, 1/3 aged 55+);
  graduate output OECD 2023 medical 31.0/100k, nursing 7.6/100k vs
  OECD 45.7; retention doctors 0.55, nurses 0.80, teacher entrants
  2,200/yr assumed. Demand starts at 2025 stock, evolves with
  age-weighted population (health) / pupils 7-18 (teachers); gap =
  drift from 2025 need, nurse level shortfall stated separately.
  Baseline: nurses 19,375 by 2030 (gap -30%), 11,343 by 2050 (-54%),
  nurses/doctor 0.37; doctors dip to 25,916 (2030, -13%) then surplus
  as demand falls; teachers dip then surplus as pupils shrink.
  7 new anchors (29 total), CLI `workforce`, workforce block appended
  to flatten layout (header[7]=12), scenario keys training/wfemig.

- **D20. Diaspora stock & return pool (v0.11.0, 2026-12-22).** Boyko
  chose it. Two age-structured pools from UN DESA International
  Migrant Stock 2024: Türkiye 348,052 (mostly 1989 expulsion, older,
  return capacity 0.2%/yr) and EU/rest 904,182 (Germany 338,439,
  Spain 103,587, Greece 78,992; capacity 3.5%/yr). Gross decomposition:
  emigration churn 13k/yr (NSI 2024: 13,002 emigrants, 18,205 BG
  returnees of 52,189 immigrants), returnees = half of gross
  immigration. Toggleable cap, default OFF (Boyko's toggle rule):
  off = net lever exact as before, pool shadow-tracked; on = gross
  flows both happen, return shortfall cuts effective net. Return
  preset capped: +22k/yr sustained to ~2060s, then capacity binds,
  net +13.6k by 2100, pop 5.36M vs 5.68M uncapped; Türkiye pool
  348k -> 11k by 2100. 2 new anchors (31 total), CLI `diaspora
  [scenario] [cap]`, scenario key diaspora=0/1, flatten header[8]=6.
