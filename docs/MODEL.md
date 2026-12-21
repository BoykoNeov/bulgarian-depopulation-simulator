# Model

## What it is

A deterministic cohort-component (Leslie-matrix) projection, single years of
age 0–100 (100 = open interval), two sexes, stepped yearly from end-2025 to
2100. The population lives in the **real 5,256 settlements** (257 towns,
4,999 villages including the Rila and Klisura monasteries) so that
extinction and service closure are emergent, per-settlement events rather
than national averages.

Settlement roster (v0.2.0): name (Bulgarian and English), EKATTE code,
municipality, district and population at 31.12.2025 (and 31.12.2024) from
the NSI National Register of Populated Places report export; coordinates
from OpenStreetMap via the Bulgaria-geocoding dataset (EKATTE-keyed; four
new/renamed settlements placed at their municipality centroid). The roster
is embedded as `data/settlements.csv`, rebuilt by `data/build_dataset.py`
from the raw sources in `data/raw/`. A named village's trajectory is a
scenario under stated assumptions, not a forecast for that village,
because age structure inside each settlement is modelled (below), not
observed.

## Initial state (end-2025)

Calibrated to NSI *Population and demographic processes 2025* (final data):

| Anchor | NSI | Model |
|---|---|---|
| Population | 6,423,207 | 6,423,207 (exact) |
| Urban share | 73.9% | 73.9% |
| Aged 65+ | 24.3% | 24.7% |
| Under 15 | 13.9% | 14.6% |
| Mean age | 45.4 | 45.3 |
| Births (first model year) | 50,241 | ~52,700 |
| Deaths (first model year) | 99,479 | ~106,800 |
| Empty settlements | 192 | 192 (exact) |
| Settlements with 1–49 people | 1,280 | 1,280 (exact) |
| Sofia city | 1,213,134 | 1,213,134 (exact) |
| Empty in Gabrovo + Veliko Tarnovo districts | 123 | 123 (exact) |
| Schools (2024) | 2,329 | ~2,610 (est.) |
| Life expectancy M / F | ~71.6 / 78.6 | 73.1 / 79.1 |

`bg-depop validate` prints all 22 anchors with tolerances; currently 22/22.
Known bias: births run ~5% high in the first year because reproductive-age
female cohorts are slightly too large. This makes early decline slightly too
slow; it does not drive the extinction results, which are dominated by the
age structure of small settlements.

Age structure per settlement: a national cohort profile built from historical
births by year (1970s bulge, 1990s collapse) × survival × a smooth
emigration-depletion factor, tilted by settlement class (small villages much
older, cities younger, with a student/young-worker bump in cities and a
missing-young-adults dip in villages) and by region (Northwest oldest).

## Yearly step

For each settlement, in order:

1. **Births.** Age-specific fertility shape (peak at 30) normalised to the
   scenario TFR, which ramps from the 2025 anchor 1.63 to the target by
   2040. Region multipliers (NE/SE/SC slightly higher, Sofia lower); a
   settlement without a school has fertility reduced by 7% × feedback.
   Sex ratio at birth 51.2% male; newborns face infant mortality.
2. **Deaths.** Gompertz–Makeham hazards by sex (plus infant term and a
   young-adult male accident hump), scaled by `(1 − improvement)^t`.
   Old-age mortality is raised 4.5% × feedback in settlements without a
   clinic and 3% × feedback in towns without a hospital.
3. **Internal migration.** Age-selective out-rates (peak 18–29, family
   secondary peak, low for the old) with amplitude by settlement class/size,
   district (multiplier derived from each district's real 2024→2025
   population change: Smolyan −1.9% and Vidin −1.5% push hardest,
   Kardzhali +1.7% and the Varna/Burgas/Sofia growth districts retain;
   the mapping is damped because 2025 net immigration was exceptional),
   real distance to the nearest city of 50k+, and
   service status (no school: +55% × feedback for children and 25–44;
   no clinic: +30% × feedback at 55+; town without hospital: +22%).
   Regional-jobs and remote-work levers cut out-rates. All out-migrants form
   a pool by age/sex and are redistributed to destinations weighted by
   class, size^0.55, services, suburban proximity, and the policy levers.
   Tiny villages (<50) have strongly discounted in-migration weight —
   real migration is lumpy, and fractional trickle in-migration to every
   hamlet would otherwise make extinction impossible. Internal migration
   conserves population exactly.
4. **International migration.** A net flow (persons/year). Immigration
   arrives with a working-age-heavy age profile and destination weights as
   above (villages boosted by remote work). Emigration is drawn from ages
   15–49, weighted toward towns and villages.
5. **Services.** With hysteresis (close below 0.7× threshold, reopen above
   1.4–1.5×): school if children 7–14 ≥ 30 × (1 − 0.75·school protection);
   clinic if population ≥ 420 × (1 − 0.65·health protection); hospital if a
   town's population ≥ 9,000 × (1 − 0.55·health protection). School
   *buildings* are estimated as max(1, pupils 7–18 / 450) in towns/cities,
   1 in villages with a school.
6. **Extinction / revival.** A settlement below 0.6 expected residents is
   snapped to zero and recorded empty (the 0.6 threshold compensates for
   deterministic fractional cohorts crossing 1.0 before the last real
   resident would die; this snap is the model's only conservation leak,
   ≤ ~30 persons/year nationally). Empty settlements receive no migrants
   except a small remote-work-driven revival weight, strongest near cities.

## Scenarios (presets)

- **Baseline** — TFR → 1.72, mortality −0.8%/yr, net migration −2k/yr
  (the +35k of 2025 treated as exceptional, not a trend).
- **Emigration** — TFR → 1.50, net −18k/yr, internal migration 1.25×.
- **Family policy** — TFR → 2.05, net +2k/yr, schools protected.
- **Return & remote** — TFR → 1.80, net +22k/yr, regional jobs 70%,
  remote work 80%.
- **Managed shrinkage** — TFR → 1.75, net +5k/yr, jobs 50%, remote 40%,
  schools/clinics/hospitals strongly protected.
- **Austerity** — TFR → 1.55, net −8k/yr, closure thresholds raised,
  feedback 1.3×.

Headline baseline: 5.33M in 2050, 3.79M in 2100; empty settlements
192 → 265 (2050) → 1,113 (2100); schools ~2,610 → ~1,150. Note the real
roster empties far more slowly than the v0.1 synthetic archetypes did
(462 by 2050): the observed 2024→2025 change was 199 → 192 empty
(3 emptied, 10 revived), and the baseline's ~3 net new empty settlements
per year matches that pace. Extinction accelerates after 2050 as the
large 1–49 cohort (1,280 places) ages out. The UN WPP2024
medium variant (5.40M in 2050 from a higher ~6.67M base, ratio 0.81) is a
soft anchor on the 2050/2025 ratio; the model ratio is ~0.83, i.e. decline
somewhat slower than UN medium, consistent with the births bias above and
the near-zero net-migration assumption.

## What the feedback loop does (and doesn't)

Switching feedback off (lever = 0) in the baseline leaves materially fewer
empty settlements by 2100 (792 vs 1,113 — the loop alone empties ~320
places) and a slightly larger population. By 2050 the empty count is
identical either way (265): near-term extinction is already baked into
the age structure of today's tiniest villages, and the closure loop
bites in the second half of the century.
Counter-intuitively, school counts barely move: feedback concentrates
survivors into larger settlements where a school stays viable, even as it
empties the small ones — the UI's "Compare: feedback
switched off" button runs that counterfactual live. Conversely, the
presets show the asymmetry the model was built to expose: family policy
rescues the *national* population far more than it rescues *villages*
(extinction is driven by who is already old in small places and by
migration, not by the birth rate), while service protection rescues
schools/clinics more than settlement counts. Return migration plus remote
work is the only preset that bends the extinction curve strongly.

## Stochastic mode (v0.3.0)

With `Input::stochastic` (UI ensemble button, CLI `ensemble`), settlements
under 200 people are integer-valued: binomial deaths and out-migration per
cohort, Poisson births, Poisson whole-person in-migration sampled from the
migrant pool, and a small base revival weight for empty settlements
(calibrated to the 10 revivals observed in 2025). Larger settlements stay
deterministic. An ensemble of runs gives empty-count bands and
per-settlement extinction probabilities.

Headline result (baseline, 16 runs): empty settlements mean **390 by 2050**
(80% band 383–399) and **1,761 by 2100**, against 265 / 1,113 in the
deterministic model. Fractional cohorts systematically *understate*
extinction: 0.4 of a person cannot die, and 0.03 fractional arrivals per
year always arrive, whereas a real village gets a whole person or nobody.
The deterministic empty count also plateaus at 192 until the late 2030s
(many villages crossing the 0.6 snap together); the stochastic count rises
smoothly from the start, closer to the observed pace. Population means are
nearly unchanged (5.32M in 2050 either way) — stochasticity moves the
extinction margin, not the national total.

## Pension/fiscal module (v0.4.0)

From the national age structure: insured persons by age-specific rates
scaled to NOI 2025 (2.845M), pensioners from retirement-age coverage plus
disability/survivor/early receipt (2.06M), average pension 53.4% of average
insurable income (EUR 499/934 monthly), indexation at a lever-set share of
real wage growth (Swiss rule 50% default), GDP EUR 110B growing with
contributors × productivity. Levers: retirement-age shift, contribution
rate, indexation, wage growth, employment scale. Baseline: pension spending
11.1% of GDP in 2025, ~10.7% in 2050, ~11% in 2100; deficit ~5% of GDP
throughout at the 19.8% contribution rate; balancing on contributions alone
needs ~37-38%; support ratio 1.39 → 1.26 (2050) → ~1.15 (2100); replacement
rate erodes 53% → 44% under Swiss indexation. Depopulation does not fix the
pension balance, because pensioners and contributors shrink together.

## Second pillar (v0.5.0)

UPF assets EUR 13.85B end-2025 (FSC), inflow 5% of insurable income for
92% coverage, real return lever (2.5% default, 4.5% multifund), payouts
from the accumulation-formula replacement rate (~12% full career at
default return, FSC-consistent) times the share of pensioners with a UPF
career. Baseline assets peak ~44% of GDP near 2050 then deplete to zero
before 2100 at default return; total replacement (NOI+UPF) rises to ~57%
mid-century before falling back. Reform bundles compare multifund,
8% pillar, abolition, and retirement/indexation packages.

## Limitations

- Deterministic mode still smooths extinction timing for individual tiny
  villages; stochastic mode fixes this below 200 people only.
- Age structure inside a settlement is modelled by kind/size/region, not
  observed; two same-size villages in one district differ only by a small
  deterministic jitter. Named-place output is scenario exploration.
- Closure thresholds and feedback elasticities are stated assumptions
  (exposed as levers), not econometrically estimated effects.
- No ethnic/regional fertility differentials beyond region multipliers;
  no housing, labour-market, pension or fiscal module; no second-home /
  seasonal population (a real phenomenon in depopulating villages).
- Mortality improvement is a uniform hazard scaling; no cause structure.
- International migration is a net flow with a fixed age profile; gross
  flows and diaspora age structure are not modelled.

## Extending

New mechanisms go in `simulate()` in `src/lib.rs` as a numbered decision in
`docs/DECISIONS.md`, with a validation anchor or a directional test in
`tests/model.rs`, and every surface rebuilt (`build-wasm.sh`, Windows exes)
so the cores stay identical. Keep history matching / anchor constraining
opt-in only, never a default.
