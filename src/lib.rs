//! Bulgarian depopulation simulator — one zero-crate Rust core for the
//! desktop CLI/GUI and the browser (WASM) view, so the surfaces cannot drift.
//!
//! Model (see docs/MODEL.md for equations, anchors and caveats):
//! - Cohort-component (Leslie) projection, single years of age 0..=100,
//!   two sexes, stepped yearly 2025 -> 2100.
//! - The population lives in the real 5,256 settlements (257 towns,
//!   4,999 villages incl. 2 monasteries) with NSI National Register of
//!   Populated Places population at 31.12.2025 by EKATTE code, real
//!   coordinates, municipality and district (data/settlements.csv).
//!   Age structure inside each settlement is still modelled (by kind,
//!   size and region), because NSI does not publish single-year age by
//!   village; national age anchors are validated instead.
//! - Fertility (age schedule scaled to a TFR path), Gompertz-Makeham
//!   mortality with yearly improvement, age-selective internal migration
//!   pooled and redistributed to attractive destinations, and a net
//!   international migration flow.
//! - Service feedback: a settlement keeps a school / clinic / hospital
//!   only while its relevant catchment stays above a threshold (with
//!   hysteresis). Losing a service raises family/young out-migration,
//!   lowers in-migration and fertility, and slightly raises old-age
//!   mortality — the closure -> exodus -> closure loop. The strength of
//!   every feedback elasticity is one user lever, including 0 (off),
//!   which gives the no-feedback counterfactual.
//! - Village extinction is an absorbing state (population < 1), except
//!   that strong remote-work in-migration can revive an empty village.
//! - Optional stochastic mode (Input::stochastic): settlements under 200
//!   people become integer-valued with binomial deaths/out-migration and
//!   Poisson births/in-migration, so extinction is a random event with a
//!   distribution over ensemble runs, not a fractional crossing. Large
//!   settlements stay deterministic (their relative noise is negligible).

#[cfg(target_arch = "wasm32")]
mod wasm;

pub const START_YEAR: i32 = 2025;
pub const END_YEAR: i32 = 2100;
pub const YEARS: usize = (END_YEAR - START_YEAR + 1) as usize; // 76 snapshots
pub const AGES: usize = 101; // 0..=100, 100 is the open interval
pub const N_SETTLEMENTS: usize = 5256;

// NSI end-2025 anchors (Population and demographic processes 2025, final).
pub const ANCHOR_POP: f64 = 6_423_207.0;
pub const ANCHOR_URBAN_SHARE: f64 = 0.739;
pub const ANCHOR_SHARE_65: f64 = 0.243;
pub const ANCHOR_SHARE_U15: f64 = 0.139;
pub const ANCHOR_MEAN_AGE: f64 = 45.4;
pub const ANCHOR_BIRTHS: f64 = 50_241.0;
pub const ANCHOR_DEATHS: f64 = 99_479.0;
pub const ANCHOR_TFR: f64 = 1.63;
pub const ANCHOR_EMPTY: f64 = 192.0;
pub const ANCHOR_1_TO_49: f64 = 1280.0;
pub const ANCHOR_SCHOOLS: f64 = 2329.0; // 2024, NSI

#[derive(Clone, Copy, Debug)]
pub struct Input {
    /// Total fertility rate the schedule ramps to by 2040 (from 1.63).
    pub tfr: f64,
    /// Mortality improvement, fraction per year (0.01 = hazards fall 1%/yr).
    pub mort_improvement: f64,
    /// Net international migration, persons/year (+ = net immigration).
    pub net_migration: f64,
    /// Internal (village/town -> city) migration intensity multiplier.
    pub internal_scale: f64,
    /// Regional jobs / investment 0..1: cuts small-settlement out-migration.
    pub regional_jobs: f64,
    /// Remote work / village revival 0..1: young in-migration to villages.
    pub remote_work: f64,
    /// School protection 0..1: lowers the pupil threshold for closure.
    pub school_protection: f64,
    /// Health protection 0..1: lowers clinic/hospital catchment thresholds.
    pub health_protection: f64,
    /// Strength of all service-closure feedback elasticities (0 = off).
    pub feedback: f64,
    /// Demographic stochasticity for settlements under 200 people.
    pub stochastic: bool,
    // Fiscal / pension levers (see fiscal_series).
    /// Shift of the statutory retirement age, years (-2..+5).
    pub retire_shift: f64,
    /// Effective pension contribution rate on insurable income.
    pub contrib_rate: f64,
    /// Pension indexation as a share of real wage growth (Swiss rule ~0.5).
    pub indexation: f64,
    /// Real wage / productivity growth per year.
    pub wage_growth: f64,
    /// Employment-rate scale (1.0 = 2025 age-specific rates).
    pub employment: f64,
    /// Second-pillar (UPF) contribution rate (statutory 5%).
    pub pillar2_rate: f64,
    /// Second-pillar real investment return per year.
    pub fund_return: f64,
    /// Share of members opting out to NOI (0 = status quo coverage).
    pub optout: f64,
    /// Training intake scale for doctors/nurses/teachers (1.0 = 2025).
    pub training: f64,
    /// Workforce attrition/emigration scale (1.0 = 2025 rates).
    pub wf_emigration: f64,
    /// Cap return migration by the diaspora pool (toggleable; off =
    /// net migration lever applies uncapped, pool tracked in shadow).
    pub diaspora_cap: bool,
    pub seed: u64,
}

impl Default for Input {
    fn default() -> Self {
        // Baseline: TFR recovers a little, mortality improves slowly,
        // net migration near zero (the +35k of 2025 is treated as the
        // exceptional inflow it was, not a trend).
        Input {
            tfr: 1.72,
            mort_improvement: 0.008,
            net_migration: -2_000.0,
            internal_scale: 1.0,
            regional_jobs: 0.0,
            remote_work: 0.0,
            school_protection: 0.0,
            health_protection: 0.0,
            feedback: 1.0,
            stochastic: false,
            retire_shift: 0.0,
            contrib_rate: 0.198,
            indexation: 0.5,
            wage_growth: 0.02,
            employment: 1.0,
            pillar2_rate: 0.05,
            fund_return: 0.025,
            optout: 0.0,
            training: 1.0,
            wf_emigration: 1.0,
            diaspora_cap: false,
            seed: 0xB61A_2025,
        }
    }
}

/// Scenario code format v1, shared by browser share links, the desktop
/// GUI and the CLI (`bg-depop scenario <code>`):
/// `v1:tfr=1.72,mort=0.8,net=-2,internal=1,jobs=0,remote=0,school=0,
/// health=0,feedback=100,retire=0,contrib=19.8,indexation=50,wage=2,
/// employment=100,pillar2=5,fundreturn=2.5,optout=0,year=2050`
/// Values are in UI slider units; unknown keys are ignored, known keys
/// are clamped to the slider ranges, missing keys keep baseline values.
/// Returns None only when the `v1:` prefix is absent.
pub fn parse_scenario_code(code: &str) -> Option<Input> {
    let body = code.trim().strip_prefix("v1:")?;
    let mut inp = Input::default();
    for pair in body.split(',') {
        let Some((k, v)) = pair.split_once('=') else { continue };
        let Ok(v) = v.trim().parse::<f64>() else { continue };
        if !v.is_finite() { continue; }
        match k.trim() {
            "tfr" => inp.tfr = v.clamp(1.2, 2.4),
            "mort" => inp.mort_improvement = v.clamp(0.0, 2.0) / 100.0,
            "net" => inp.net_migration = v.clamp(-30.0, 40.0) * 1000.0,
            "internal" => inp.internal_scale = v.clamp(0.4, 1.6),
            "jobs" => inp.regional_jobs = v.clamp(0.0, 100.0) / 100.0,
            "remote" => inp.remote_work = v.clamp(0.0, 100.0) / 100.0,
            "school" => inp.school_protection = v.clamp(-50.0, 100.0) / 100.0,
            "health" => inp.health_protection = v.clamp(-50.0, 100.0) / 100.0,
            "feedback" => inp.feedback = v.clamp(0.0, 200.0) / 100.0,
            "retire" => inp.retire_shift = v.clamp(-2.0, 5.0),
            "contrib" => inp.contrib_rate = v.clamp(10.0, 35.0) / 100.0,
            "indexation" => inp.indexation = v.clamp(0.0, 120.0) / 100.0,
            "wage" => inp.wage_growth = v.clamp(0.0, 4.0) / 100.0,
            "employment" => inp.employment = v.clamp(80.0, 120.0) / 100.0,
            "pillar2" => inp.pillar2_rate = v.clamp(0.0, 10.0) / 100.0,
            "fundreturn" => inp.fund_return = v.clamp(0.0, 6.0) / 100.0,
            "optout" => inp.optout = v.clamp(0.0, 100.0) / 100.0,
            "training" => inp.training = v.clamp(25.0, 300.0) / 100.0,
            "wfemig" => inp.wf_emigration = v.clamp(0.0, 300.0) / 100.0,
            "diaspora" => inp.diaspora_cap = v > 0.5,
            _ => {}
        }
    }
    Some(inp)
}

impl Input {
    pub fn preset(name: &str) -> Option<Input> {
        let b = Input::default();
        Some(match name {
            "baseline" => b,
            "emigration" => Input { tfr: 1.50, net_migration: -18_000.0, internal_scale: 1.25, mort_improvement: 0.004, ..b },
            "family" => Input { tfr: 2.05, net_migration: 2_000.0, school_protection: 0.6, ..b },
            "return" => Input { tfr: 1.80, net_migration: 22_000.0, regional_jobs: 0.7, remote_work: 0.8, internal_scale: 0.8, ..b },
            "managed" => Input { tfr: 1.75, net_migration: 5_000.0, regional_jobs: 0.5, remote_work: 0.4, school_protection: 0.9, health_protection: 0.9, ..b },
            "austerity" => Input { tfr: 1.55, net_migration: -8_000.0, internal_scale: 1.15, school_protection: -0.5, health_protection: -0.5, feedback: 1.3, ..b },
            _ => return None,
        })
    }
    pub const PRESETS: [&'static str; 6] =
        ["baseline", "emigration", "family", "return", "managed", "austerity"];
}

// ---------------------------------------------------------------- RNG
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self { Rng(seed ^ 0x9E37_79B9_7F4A_7C15) }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        self.0 = x; x
    }
    pub fn f64(&mut self) -> f64 { (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64 }
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 { lo + (hi - lo) * self.f64() }
    /// Poisson draw (Knuth for small means, normal approximation above 30).
    pub fn poisson(&mut self, mean: f64) -> f64 {
        if mean <= 0.0 { return 0.0; }
        if mean > 30.0 {
            let z = self.normal();
            return (mean + z * mean.sqrt()).round().max(0.0);
        }
        let l = (-mean).exp();
        let (mut k, mut prod) = (0.0f64, 1.0f64);
        loop {
            prod *= self.f64();
            if prod <= l { return k; }
            k += 1.0;
        }
    }
    pub fn normal(&mut self) -> f64 {
        // Box-Muller.
        let u = self.f64().max(1e-12);
        let v = self.f64();
        (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos()
    }
    /// Binomial draw: Bernoulli loop for small n (the small-village case),
    /// normal approximation for large n.
    pub fn binomial(&mut self, n: f64, p: f64) -> f64 {
        let n = n.round();
        if n <= 0.0 || p <= 0.0 { return 0.0; }
        if p >= 1.0 { return n; }
        if n > 60.0 {
            let mean = n * p;
            let sd = (n * p * (1.0 - p)).sqrt();
            return (mean + self.normal() * sd).round().clamp(0.0, n);
        }
        if p < 0.12 {
            // Geometric skipping: trials to the next success. Death and
            // out-migration probabilities are small, so this draws
            // O(successes) uniforms instead of O(n).
            let log_q = (1.0 - p).ln();
            let (mut hits, mut pos) = (0.0f64, 0.0f64);
            loop {
                let u = self.f64().max(1e-12);
                pos += (u.ln() / log_q).floor() + 1.0;
                if pos > n { return hits; }
                hits += 1.0;
            }
        }
        let mut hits = 0.0;
        for _ in 0..n as i64 {
            if self.f64() < p { hits += 1.0; }
        }
        hits
    }
}

/// Largest-remainder rounding of cohorts to integers summing to the
/// settlement's (integer) population.
fn integerize(st: &mut Settlement) {
    let target = st.cohorts.iter().sum::<f64>().round();
    let mut floors: Vec<f64> = st.cohorts.iter().map(|c| c.floor()).collect();
    let mut remainder = (target - floors.iter().sum::<f64>()).round() as i64;
    let mut order: Vec<usize> = (0..st.cohorts.len()).collect();
    order.sort_by(|&a, &b| {
        let fa = st.cohorts[a] - st.cohorts[a].floor();
        let fb = st.cohorts[b] - st.cohorts[b].floor();
        fb.partial_cmp(&fa).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut i = 0;
    while remainder > 0 && i < order.len() {
        floors[order[i]] += 1.0;
        remainder -= 1;
        i += 1;
    }
    st.cohorts = floors;
    st.integerized = true;
}

// ------------------------------------------------------- vital schedules
/// Annual death probability q(age, sex): 0 = male, 1 = female.
/// Gompertz-Makeham + infant term + young-adult male accident hump,
/// scaled by (1 - improvement)^(year-2025) in the stepper.
pub fn mortality_q(age: usize, sex: usize) -> f64 {
    let a = age as f64;
    if age == 0 { return if sex == 0 { 0.0050 } else { 0.0042 }; }
    // Amplitudes recalibrated 2026-12-21 against the real NSI age
    // margins: LE 71.6/78.6 and first-year deaths ~99.5k. The previous
    // amplitudes only matched deaths because modelled old cohorts were
    // inflated; with real margins they gave 89k deaths.
    let (amp, b) = if sex == 0 { (8.0e-5, 0.088) } else { (3.4e-5, 0.092) };
    let mut mu = 0.00045 + amp * (b * a).exp();
    if sex == 0 {
        mu += 0.0011 * (-((a - 26.0) / 9.0).powi(2)).exp(); // accidents / alcohol
        mu += 0.0006 * (-((a - 55.0) / 12.0).powi(2)).exp(); // cardiovascular bulge
    } else {
        mu += 0.00025 * (-((a - 30.0) / 10.0).powi(2)).exp();
    }
    if age < 15 { mu *= 0.35; }
    (1.0 - (-mu).exp()).min(0.92)
}

/// Life expectancy at birth implied by the mortality schedule.
pub fn life_expectancy(sex: usize) -> f64 {
    let (mut surv, mut e) = (1.0f64, 0.0f64);
    for age in 0..AGES {
        e += surv;
        surv *= 1.0 - mortality_q(age, sex);
    }
    e - 0.5
}

/// Age-specific fertility shape (unnormalised), peak near 29.
fn asfr_shape(age: usize) -> f64 {
    let a = age as f64;
    if !(15..=49).contains(&age) { return 0.0; }
    let sd = if a < 29.0 { 5.6 } else { 6.8 };
    (-((a - 29.0) / sd).powi(2)).exp()
}
fn asfr(age: usize, tfr: f64) -> f64 {
    // Normalise once per call set via a cached sum computed on the fly;
    // 35 ages, negligible.
    let norm: f64 = (15..=49).map(asfr_shape).sum();
    tfr * asfr_shape(age) / norm
}

// ------------------------------------------------------------ settlements
// kind: 0 capital, 1 large city, 2 town, 3 village
// region: 0 NW, 1 North-Central, 2 NE, 3 SE, 4 South-Central, 5 SW
pub const REGION_NAMES: [&str; 6] =
    ["Northwest", "North-Central", "Northeast", "Southeast", "South-Central", "Southwest"];
/// The 28 districts (oblasti) with their statistical region.
/// District out-migration multipliers are derived at load time from the
/// real 31.12.2024 -> 31.12.2025 population change of each district.
pub const DISTRICTS: [(&str, usize); 28] = [
    ("Видин", 0), ("Враца", 0), ("Монтана", 0), ("Плевен", 0), ("Ловеч", 0),
    ("Велико Търново", 1), ("Габрово", 1), ("Русе", 1), ("Разград", 1), ("Силистра", 1),
    ("Варна", 2), ("Добрич", 2), ("Шумен", 2), ("Търговище", 2),
    ("Бургас", 3), ("Сливен", 3), ("Ямбол", 3), ("Стара Загора", 3),
    ("Пловдив", 4), ("Хасково", 4), ("Пазарджик", 4), ("Смолян", 4), ("Кърджали", 4),
    ("София (столица)", 5), ("София", 5), ("Перник", 5), ("Кюстендил", 5), ("Благоевград", 5),
];
const REGION_AGE_SKEW: [f64; 6] = [0.20, 0.10, 0.02, 0.0, -0.03, -0.10];
const REGION_FERT_MULT: [f64; 6] = [0.94, 0.97, 1.04, 1.03, 1.02, 0.96];

pub struct Settlement {
    pub ekatte: u32,
    pub name_bg: String,
    pub name_en: String,
    pub municipality: String,
    pub district: usize, // index into DISTRICTS
    pub kind: usize,
    pub region: usize,
    pub lon: f64,
    pub lat: f64,
    pub x: f64, // map projection of lon
    pub y: f64, // map projection of lat
    pub dist_km: f64, // real distance to nearest city of 50k+
    pub out_mult: f64, // district out-migration multiplier (from 2024->2025 change)
    pub pop2024: f64,
    pub cohorts: Vec<f64>, // [sex * AGES + age]
    pub scratch: Vec<f64>,
    pub pop_cache: f64,
    pub school: bool,
    pub clinic: bool,
    pub hospital: bool,
    pub extinct_year: i32, // 0 = alive
    pub revived: bool,
    pub integerized: bool, // stochastic mode: cohorts are whole people
}
impl Settlement {
    pub fn pop(&self) -> f64 { self.cohorts.iter().sum() }
    pub fn age_band(&self, lo: usize, hi: usize) -> f64 {
        (0..2).map(|s| self.cohorts[s * AGES + lo..=s * AGES + hi.min(100)].iter().sum::<f64>()).sum()
    }
    pub fn mean_age(&self) -> f64 {
        let (mut n, mut d) = (0.0, 0.0);
        for s in 0..2 { for a in 0..AGES { let c = self.cohorts[s * AGES + a]; n += c * (a as f64 + 0.5); d += c; } }
        if d > 0.0 { n / d } else { 0.0 }
    }
}

/// Births by year (thousands, rounded historical series) used only to give
/// the 2025 pyramid its real cohort bulges (1970s peak, 1990s collapse).
fn births_in_year(year: i32) -> f64 {
    const PTS: [(i32, f64); 22] = [
        (1920, 172.0), (1930, 176.0), (1940, 152.0), (1945, 146.0), (1950, 150.0),
        (1955, 141.0), (1960, 134.0), (1965, 128.0), (1970, 139.0), (1975, 133.0),
        (1980, 128.0), (1985, 100.0), (1990, 105.0), (1995, 76.0), (2000, 74.0),
        (2005, 71.0), (2010, 76.0), (2015, 66.0), (2020, 59.0), (2023, 53.0),
        (2024, 53.4), (2025, 50.2),
    ];
    if year <= PTS[0].0 { return PTS[0].1; }
    for w in PTS.windows(2) {
        if year <= w[1].0 {
            let t = (year - w[0].0) as f64 / (w[1].0 - w[0].0) as f64;
            return w[0].1 + t * (w[1].1 - w[0].1);
        }
    }
    PTS[21].1
}

/// National 2025 cohort weight at `age` before settlement skew:
/// historical births x survival x emigration depletion of the cohort.
fn base_cohort(age: usize) -> f64 {
    let a = age as f64;
    let surv = (-0.0004 * a - (a / 84.0).powf(7.0)).exp();
    // Cohorts that were of emigrating age after 1989 are depleted;
    // smooth in age so a cohort does not jump as it crosses a band edge.
    let depletion = 0.97 - 0.27 / (1.0 + (-(a - 28.0) / 5.0).exp())
        - 0.10 * (-((a - 34.0) / 13.0).powi(2)).exp()
        - 0.12 / (1.0 + (-(a - 82.0) / 5.0).exp());
    births_in_year(START_YEAR - age as i32) * 1000.0 * surv * depletion
}

fn male_share(age: usize) -> f64 {
    // 0.512 at birth, crossing 0.5 near 55, ~0.36 at 90.
    0.512 - 0.17 / (1.0 + (-(age as f64 - 68.0) / 14.0).exp())
}

fn make_cohorts(size: f64, kind: usize, region: usize, rng: &mut Rng, base: &[f64; AGES], male: &[f64; AGES]) -> Vec<f64> {
    let skew = match kind {
        0 => -0.24,
        1 => -0.14,
        2 => if size > 20_000.0 { -0.04 } else { 0.12 },
        _ => {
            if size > 1500.0 { 0.18 } else if size > 500.0 { 0.34 }
            else if size > 100.0 { 0.50 } else if size > 0.0 { 0.68 } else { 0.0 }
        }
    } + REGION_AGE_SKEW[region] + rng.range(-0.06, 0.06);
    let mut w = [0.0f64; AGES];
    let mut tot = 0.0;
    for age in 0..AGES {
        let a = age as f64;
        let mut m = (skew * (a - 45.0) / 50.0).exp();
        if kind <= 1 {
            m *= 1.0 + 0.38 * (-((a - 27.0) / 9.0).powi(2)).exp(); // student/young-worker bump
        } else if kind == 3 {
            m *= 1.0 - 0.45 * (-((a - 26.0) / 8.0).powi(2)).exp(); // missing young adults
        }
        w[age] = base[age] * m;
        tot += w[age];
    }
    let mut cohorts = vec![0.0; 2 * AGES];
    if size > 0.0 && tot > 0.0 {
        for age in 0..AGES {
            let c = size * w[age] / tot;
            cohorts[age] = c * male[age];
            cohorts[AGES + age] = c * (1.0 - male[age]);
        }
    }
    cohorts
}


/// Age-group boundaries of the NSI district table (0, 1-4, 5-9, ..., 100+).
const AGE_GROUPS: [(usize, usize); 22] = [
    (0, 0), (1, 4), (5, 9), (10, 14), (15, 19), (20, 24), (25, 29),
    (30, 34), (35, 39), (40, 44), (45, 49), (50, 54), (55, 59), (60, 64),
    (65, 69), (70, 74), (75, 79), (80, 84), (85, 89), (90, 94), (95, 99),
    (100, 100),
];

/// Rake settlement cohorts to the real NSI age margins at 31.12.2025
/// (district x urban/rural x sex x 5-year age group, data/
/// district_age_2025.csv) by iterative proportional fitting, alternating
/// with rescaling each settlement to its exact roster population. Both
/// margins therefore hold at once: every settlement keeps its real
/// population, and every district's age/sex/residence structure is the
/// published one. The modelled kind/size/region skew survives only as
/// the within-district distribution across settlements and single years
/// of age inside each 5-year group. Returns the largest remaining
/// margin error in persons (for tests/diagnostics).
fn rake_to_district_age(settlements: &mut [Settlement]) -> f64 {
    const CSV: &str = include_str!("../data/district_age_2025.csv");
    // target[district][residence 0=urban,1=rural][sex][group]
    let mut target = [[[[0.0f64; 22]; 2]; 2]; 28];
    for line in CSV.lines().skip(1) {
        let f: Vec<&str> = line.split(';').collect();
        if f.len() < 6 { continue; }
        let d = DISTRICTS.iter().position(|(n, _)| *n == f[0])
            .unwrap_or_else(|| panic!("unknown district {}", f[0]));
        let res = if f[1] == "urban" { 0 } else { 1 };
        let lo: usize = f[2].parse().unwrap_or(0);
        let g = AGE_GROUPS.iter().position(|&(l, _)| l == lo).unwrap_or(0);
        target[d][res][0][g] = f[4].parse().unwrap_or(0.0);
        target[d][res][1][g] = f[5].parse().unwrap_or(0.0);
    }
    let mut group_of = [21usize; AGES];
    for (g, &(l, h)) in AGE_GROUPS.iter().enumerate() {
        for age in l..=h { group_of[age] = g; }
    }
    let mut max_err = f64::INFINITY;
    for _ in 0..600 {
        // Current margins.
        let mut cur = [[[[0.0f64; 22]; 2]; 2]; 28];
        for st in settlements.iter() {
            let res = if st.kind <= 2 { 0 } else { 1 };
            for sex in 0..2 {
                for age in 0..AGES {
                    cur[st.district][res][sex][group_of[age]] +=
                        st.cohorts[sex * AGES + age];
                }
            }
        }
        max_err = 0.0;
        let mut factor = [[[[1.0f64; 22]; 2]; 2]; 28];
        for d in 0..28 { for res in 0..2 { for sex in 0..2 { for g in 0..22 {
            let (t, c) = (target[d][res][sex][g], cur[d][res][sex][g]);
            max_err = max_err.max((t - c).abs());
            factor[d][res][sex][g] = if c > 0.0 { t / c } else { 0.0 };
        } } } }
        if max_err < 0.5 { break; }
        // Apply margin factors, then restore exact settlement totals.
        for st in settlements.iter_mut() {
            if st.pop_cache <= 0.0 { continue; }
            let res = if st.kind <= 2 { 0 } else { 1 };
            for sex in 0..2 {
                for age in 0..AGES {
                    st.cohorts[sex * AGES + age] *=
                        factor[st.district][res][sex][group_of[age]];
                }
            }
            let tot: f64 = st.cohorts.iter().sum();
            if tot > 0.0 {
                let k = st.pop_cache / tot;
                for c in st.cohorts.iter_mut() { *c *= k; }
            }
        }
    }
    max_err
}

/// Real settlement roster: NSI NRNM population at 31.12.2025 by EKATTE,
/// embedded from data/settlements.csv (see data/build_dataset.py).
/// Age structure per settlement is modelled by kind/size/region with a
/// deterministic per-settlement jitter seeded by EKATTE, so the roster
/// is identical on every surface and run. Cohorts are then raked to the
/// real NSI district x urban/rural x sex x age-group margins at
/// 31.12.2025 (see rake_to_district_age).
pub fn load_settlements(seed: u64) -> Vec<Settlement> {
    const CSV: &str = include_str!("../data/settlements.csv");
    struct Row { ekatte: u32, name_bg: String, name_en: String, municipality: String,
                 district: usize, town: bool, lon: f64, lat: f64, pop: f64, pop2024: f64 }
    let mut rows: Vec<Row> = Vec::with_capacity(N_SETTLEMENTS);
    for line in CSV.lines().skip(1) {
        let f: Vec<&str> = line.split(';').collect();
        if f.len() < 10 { continue; }
        let district = DISTRICTS.iter().position(|(n, _)| *n == f[4])
            .unwrap_or_else(|| panic!("unknown district {}", f[4]));
        rows.push(Row {
            ekatte: f[0].parse().unwrap_or(0),
            name_bg: f[1].to_string(), name_en: f[2].to_string(),
            municipality: f[3].to_string(), district,
            town: f[5] == "town",
            lon: f[6].parse().unwrap_or(25.0), lat: f[7].parse().unwrap_or(42.7),
            pop: f[8].parse().unwrap_or(0.0), pop2024: f[9].parse().unwrap_or(0.0),
        });
    }
    assert_eq!(rows.len(), N_SETTLEMENTS, "settlement roster size");

    // District out-migration multiplier from the real 2024->2025 change:
    // fast-shrinking districts (Smolyan -1.9%, Vidin -1.5%) push harder;
    // growing ones (Kardzhali +1.7%, Varna/Burgas/Sofia +0.6%) retain.
    // 2025 had exceptional net immigration, so the mapping is damped.
    let mut d24 = [0.0f64; 28];
    let mut d25 = [0.0f64; 28];
    for r in &rows { d24[r.district] += r.pop2024; d25[r.district] += r.pop; }
    let district_mult: [f64; 28] = std::array::from_fn(|d| {
        let change_pct = 100.0 * (d25[d] / d24[d].max(1.0) - 1.0);
        (1.0 - 0.28 * (change_pct + 0.22)).clamp(0.55, 1.45)
    });

    // Real distance to the nearest city of 50k+ (16 such settlements).
    let cities: Vec<(f64, f64)> = rows.iter().filter(|r| r.pop >= 50_000.0)
        .map(|r| (r.lon, r.lat)).collect();
    let haversine = |lon1: f64, lat1: f64, lon2: f64, lat2: f64| -> f64 {
        let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
        let dp = (lat2 - lat1).to_radians();
        let dl = (lon2 - lon1).to_radians();
        let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
        12742.0 * a.sqrt().asin()
    };

    let mut base = [0.0f64; AGES];
    let mut male = [0.0f64; AGES];
    for a in 0..AGES { base[a] = base_cohort(a); male[a] = male_share(a); }
    let mut out = Vec::with_capacity(N_SETTLEMENTS);
    for r in rows {
        let region = DISTRICTS[r.district].1;
        let kind = if r.ekatte == 68134 { 0 }
            else if r.town && r.pop >= 50_000.0 { 1 }
            else if r.town { 2 } else { 3 };
        let dist_km = if kind <= 1 { 0.0 } else {
            cities.iter().map(|&(clon, clat)| haversine(r.lon, r.lat, clon, clat))
                .fold(f64::INFINITY, f64::min)
        };
        // Per-settlement age jitter, deterministic in (seed, EKATTE).
        let mut rng = Rng::new(seed ^ (r.ekatte as u64).wrapping_mul(0x9E37_79B9));
        let cohorts = make_cohorts(r.pop, kind, region, &mut rng, &base, &male);
        let st = Settlement {
            ekatte: r.ekatte, name_bg: r.name_bg, name_en: r.name_en,
            municipality: r.municipality, district: r.district,
            kind, region, lon: r.lon, lat: r.lat,
            x: (r.lon - 22.30) / (28.70 - 22.30),
            y: 1.0 - (r.lat - 41.15) / (44.30 - 41.15),
            dist_km, out_mult: district_mult[r.district], pop2024: r.pop2024,
            cohorts, scratch: vec![0.0; 2 * AGES], pop_cache: r.pop,
            school: false, clinic: false, hospital: false,
            extinct_year: if r.pop <= 0.0 { START_YEAR } else { 0 },
            revived: false, integerized: false,
        };
        out.push(st);
    }
    rake_to_district_age(&mut out);
    for st in out.iter_mut() {
        let pop = st.pop_cache;
        st.school = st.age_band(7, 14) >= 30.0;
        st.clinic = pop >= 420.0;
        st.hospital = st.kind <= 2 && pop >= 9_000.0;
    }
    out
}

/// Settlement names as JSON, in roster order, for the UI search/map:
/// [[name_bg, name_en, municipality, district_bg], ...]
pub fn settlement_names_json() -> String {
    let settlements = load_settlements(0);
    let mut s = String::with_capacity(400_000);
    s.push('[');
    for (i, st) in settlements.iter().enumerate() {
        if i > 0 { s.push(','); }
        s.push_str(&format!("[\"{}\",\"{}\",\"{}\",\"{}\"]",
            st.name_bg, st.name_en, st.municipality, DISTRICTS[st.district].0));
    }
    s.push(']');
    s
}

// ---------------------------------------------------------------- output
#[derive(Clone, Debug, Default)]
pub struct YearRow {
    pub year: i32,
    pub pop: f64,
    pub urban: f64,
    pub rural: f64,
    pub births: f64,
    pub deaths: f64,
    pub net_mig: f64,
    pub mean_age: f64,
    pub share_65: f64,
    pub share_u15: f64,
    pub old_dep: f64, // 65+ per 100 aged 15-64
    pub working: f64, // 15-64
    pub empty: f64,
    pub under_50: f64,
    pub under_10: f64,
    pub schools: f64,        // estimated school buildings
    pub school_places: f64,  // settlements with a school
    pub clinics: f64,
    pub hospitals: f64,
    pub sofia: f64,
    pub nw_pop: f64,
    pub revived: f64,
}

pub struct Output {
    pub rows: Vec<YearRow>,
    /// National pyramid per snapshot: [year][group 0..21][sex], 5-yr groups.
    pub pyramid: Vec<f64>,
    /// Settlement population history [settlement][year].
    pub history: Vec<f64>,
    pub settlements: Vec<Settlement>,
    pub conservation_error: f64,
    /// Per year: [pool_eu, pool_tr, returnees, return_capacity,
    /// effective_net, requested_net].
    pub diaspora: Vec<[f64; 6]>,
}

/// One pass over all cohorts: year row + pyramid + settlement history,
/// and refreshes each settlement's cached population.
fn record(settlements: &mut [Settlement], yi: usize, births: f64, deaths: f64, net: f64,
          rows: &mut Vec<YearRow>, pyramid: &mut [f64], history: &mut [f64]) {
    let year = START_YEAR + yi as i32;
    let mut r = YearRow { year, births, deaths, net_mig: net, ..Default::default() };
    let (mut age_sum, mut u15, mut over65, mut working) = (0.0, 0.0, 0.0, 0.0);
    for (i, st) in settlements.iter_mut().enumerate() {
        let mut p = 0.0;
        let mut pupils = 0.0;
        for s in 0..2 {
            for a in 0..AGES {
                let c = st.cohorts[s * AGES + a];
                p += c;
                age_sum += c * (a as f64 + 0.5);
                if a < 15 { u15 += c; } else if a < 65 { working += c; } else { over65 += c; }
                if (7..=18).contains(&a) { pupils += c; }
                pyramid[(yi * 21 + (a / 5).min(20)) * 2 + s] += c;
            }
        }
        st.pop_cache = p;
        history[i * YEARS + yi] = p;
        r.pop += p;
        if st.kind <= 2 { r.urban += p; } else { r.rural += p; }
        if st.kind == 0 { r.sofia = p; }
        if st.region == 0 { r.nw_pop += p; }
        if p < 0.6 { r.empty += 1.0; }
        if (0.6..49.5).contains(&p) { r.under_50 += 1.0; } // 49.5: integer boundary
        if (0.6..9.5).contains(&p) { r.under_10 += 1.0; }
        if st.school {
            r.school_places += 1.0;
            r.schools += if st.kind <= 2 { (pupils / 450.0).max(1.0) } else { 1.0 };
        }
        if st.clinic { r.clinics += 1.0; }
        if st.hospital { r.hospitals += 1.0; }
        if st.revived { r.revived += 1.0; }
    }
    r.mean_age = age_sum / r.pop.max(1.0);
    r.share_65 = over65 / r.pop.max(1.0);
    r.share_u15 = u15 / r.pop.max(1.0);
    r.old_dep = 100.0 * over65 / working.max(1.0);
    r.working = working;
    rows.push(r);
}

fn age_migration_profile(age: usize) -> f64 {
    let a = age as f64;
    if age < 18 {
        0.38
    } else {
        (-((a - 23.0) / 7.5).powi(2)).exp() + 0.42 * (-((a - 33.0) / 8.0).powi(2)).exp()
            + 0.10 * (-((a - 52.0) / 12.0).powi(2)).exp() + 0.03
    }
}

/// Per-settlement scalar part of the out-migration rate; the age shape and
/// the service-feedback band multipliers are applied in the stepper.
fn out_scalar(st: &Settlement, pop: f64, inp: &Input) -> f64 {
    let amp = match st.kind {
        0 => 0.0055,
        1 => 0.0075,
        2 => if pop > 20_000.0 { 0.013 } else { 0.021 },
        _ => if pop > 1500.0 { 0.016 } else if pop > 500.0 { 0.024 }
             else if pop > 100.0 { 0.034 } else { 0.040 },
    };
    let mut rate = amp * st.out_mult
        * (1.0 + (st.dist_km / 260.0).min(0.35)) * inp.internal_scale;
    if st.kind == 2 && !st.hospital { rate *= 1.0 + 0.22 * inp.feedback; }
    if st.kind >= 2 {
        rate *= 1.0 - 0.45 * inp.regional_jobs.clamp(0.0, 1.0);
    }
    rate
}

fn destination_weight(st: &Settlement, pop: f64, inp: &Input) -> f64 {
    if pop < 0.6 {
        // Absorbing extinction, unless remote work is strong enough to
        // seed a revival. In stochastic mode there is also a small base
        // revival weight: reality revived 10 empty settlements in 2025
        // without any remote-work programme.
        let remote = inp.remote_work.clamp(0.0, 1.0).powi(3) * 0.008 * (-st.dist_km / 30.0).exp();
        let base = if inp.stochastic { 0.0015 * (-st.dist_km / 50.0).exp() } else { 0.0 };
        return remote + base;
    }
    let base = match st.kind {
        0 => 3.4,
        1 => 2.6,
        2 => 1.0,
        _ => if pop > 1000.0 { 0.34 } else if pop > 300.0 { 0.10 } else { 0.028 },
    };
    let mut w = base * (pop / 1000.0).powf(0.55);
    if st.kind == 3 && pop < 50.0 { w *= (pop / 50.0).powf(1.5); } // lumpy real migration
    if st.school { w *= 1.0 + 0.35 * inp.feedback; }
    if st.clinic { w *= 1.0 + 0.20 * inp.feedback; }
    if st.kind == 3 {
        w *= 1.0 + 3.2 * inp.remote_work.clamp(0.0, 1.0);
        w *= 1.0 + 1.4 * inp.regional_jobs.clamp(0.0, 1.0);
        w *= (-st.dist_km / 90.0).exp() * 0.7 + 0.3; // suburban villages win
    }
    if st.kind == 2 { w *= 1.0 + 0.9 * inp.regional_jobs.clamp(0.0, 1.0); }
    w
}

pub const STOCHASTIC_POP: f64 = 200.0;

fn diaspora_cohorts(stock: f64, bands: &[(usize, usize, f64)]) -> [f64; AGES] {
    let mut c = [0.0f64; AGES];
    for &(lo, hi, share) in bands {
        for a in lo..=hi { c[a] = stock * share / (hi - lo + 1) as f64; }
    }
    c
}

pub fn simulate(inp: &Input) -> Output {
    let mut settlements = load_settlements(inp.seed);
    let mut rng = Rng::new(inp.seed ^ 0x570C_2025);
    if inp.stochastic {
        for st in settlements.iter_mut() {
            if st.pop_cache < STOCHASTIC_POP { integerize(st); }
        }
    }
    let n = settlements.len();
    let mut rows = Vec::with_capacity(YEARS);
    let mut pyramid = vec![0.0; YEARS * 21 * 2];
    let mut history = vec![0.0; n * YEARS];
    let mut conservation_error = 0.0f64;

    record(&mut settlements, 0, 0.0, 0.0, 0.0, &mut rows, &mut pyramid, &mut history);

    // Diaspora pools (D20): UN DESA 2024 stock born in Bulgaria abroad
    // 1,252,234 = Türkiye 348,052 (mostly 1989 expulsion, older, low
    // return) + rest 904,182 (Germany 338k, Spain 104k, Greece 79k...).
    let mut pool_eu = diaspora_cohorts(904_182.0, &[(0,17,0.16),(18,29,0.20),
        (30,44,0.34),(45,59,0.20),(60,74,0.08),(75,100,0.02)]);
    let mut pool_tr = diaspora_cohorts(348_052.0, &[(0,17,0.06),(18,29,0.08),
        (30,44,0.22),(45,59,0.30),(60,74,0.24),(75,100,0.10)]);
    let mut diaspora: Vec<[f64; 6]> = vec![[904_182.0, 348_052.0, 0.0,
        0.035 * 904_182.0 + 0.002 * 348_052.0, 0.0, inp.net_migration]];

    // Fertility differentials (region, school, capital) are normalised so
    // their births-weighted mean at the 2025 structure is exactly 1: the
    // national TFR anchor already includes these effects in aggregate,
    // so unnormalised multipliers double-counted them as a level drag
    // (births -3.7% once age margins became real).
    let fert_norm = {
        let (mut with, mut without) = (0.0, 0.0);
        for st in settlements.iter() {
            let base: f64 = (15..=49).map(|a| asfr(a, ANCHOR_TFR) * st.cohorts[AGES + a]).sum();
            let mut m = REGION_FERT_MULT[st.region];
            if !st.school { m *= 1.0 - 0.07 * inp.feedback; }
            if st.kind == 0 { m *= 0.94; }
            with += base * m;
            without += base;
        }
        if without > 0.0 { with / without } else { 1.0 }
    };

    let mut qtab = [[0.0f64; AGES]; 2];
    for sex in 0..2 { for a in 0..AGES { qtab[sex][a] = mortality_q(a, sex); } }
    let mig_profile: [f64; AGES] = std::array::from_fn(age_migration_profile);
    let school_threshold = 30.0 * (1.0 - 0.75 * inp.school_protection.clamp(-0.6, 1.0));
    let clinic_threshold = 420.0 * (1.0 - 0.65 * inp.health_protection.clamp(-0.6, 1.0));
    let hospital_threshold = 9_000.0 * (1.0 - 0.55 * inp.health_protection.clamp(-0.6, 1.0));

    for yi in 1..YEARS {
        let year = START_YEAR + yi as i32;
        let pop_before: f64 = rows.last().unwrap().pop;
        // TFR ramps from the 2025 anchor to the scenario target by 2040.
        let ramp = ((year - START_YEAR) as f64 / 15.0).min(1.0);
        let tfr = ANCHOR_TFR + (inp.tfr - ANCHOR_TFR) * ramp;
        let mort_scale = (1.0 - inp.mort_improvement.clamp(-0.01, 0.03)).powi(year - START_YEAR);
        let mut qyear = [[0.0f64; AGES]; 2];
        for sex in 0..2 { for a in 0..AGES { qyear[sex][a] = qtab[sex][a] * mort_scale; } }
        let asfrs: Vec<f64> = (0..AGES).map(|a| asfr(a, tfr)).collect();

        let mut pool = vec![0.0f64; 2 * AGES]; // internal migrants by sex/age
        let (mut births_tot, mut deaths_tot) = (0.0, 0.0);

        for st in settlements.iter_mut() {
            let pop = st.pop_cache;
            if pop < 0.6 { continue; }
            let stoch = inp.stochastic && pop < STOCHASTIC_POP;
            if stoch && !st.integerized { integerize(st); }
            // Births (women 15-49), with service/region modifiers.
            let mut fert_mult = REGION_FERT_MULT[st.region];
            if !st.school { fert_mult *= 1.0 - 0.07 * inp.feedback; }
            if st.kind == 0 { fert_mult *= 0.94; }
            fert_mult /= fert_norm;
            let births_expected: f64 = (15..=49).map(|a| asfrs[a] * st.cohorts[AGES + a]).sum::<f64>() * fert_mult;
            let births = if stoch { rng.poisson(births_expected) } else { births_expected };
            births_tot += births;

            let scalar = out_scalar(st, pop, inp);
            let fb = inp.feedback;
            let school_mult = if st.school { 1.0 } else { 1.0 + 0.55 * fb };
            let clinic_mult = if st.clinic { 1.0 } else { 1.0 + 0.30 * fb };
            let remote_mult = if st.kind == 3 { 1.0 - 0.35 * inp.remote_work.clamp(0.0, 1.0) } else { 1.0 };
            let mut rates = [0.0f64; AGES];
            for a in 0..AGES {
                let mut rate = scalar * mig_profile[a];
                if a < 18 || (25..=44).contains(&a) { rate *= school_mult; }
                if a >= 55 { rate *= clinic_mult; }
                if a < 45 { rate *= remote_mult; }
                rates[a] = rate.min(0.30);
            }
            let old_q_mult = (if st.clinic { 1.0 } else { 1.0 + 0.045 * fb })
                * (if st.kind == 2 && !st.hospital { 1.0 + 0.03 * fb } else { 1.0 });
            let mut next = std::mem::take(&mut st.scratch);
            next.fill(0.0);
            if stoch {
                next[0] = rng.binomial(births, 0.512);
                next[AGES] = births - next[0];
            } else {
                next[0] = births * 0.512;
                next[AGES] = births * 0.488;
            }
            for s in 0..2 {
                for a in 0..AGES {
                    let c = st.cohorts[s * AGES + a];
                    if c <= 0.0 { continue; }
                    let mut q = qyear[s][a];
                    if a >= 65 { q *= old_q_mult; }
                    let (deaths, out) = if stoch {
                        let d = rng.binomial(c, q.min(0.95));
                        let o = rng.binomial(c - d, rates[a]);
                        (d, o)
                    } else {
                        let d = c * q.min(0.95);
                        (d, (c - d) * rates[a])
                    };
                    deaths_tot += deaths;
                    let survivors = c - deaths;
                    pool[s * AGES + a] += out;
                    let stay = survivors - out;
                    let na = (a + 1).min(100);
                    next[s * AGES + na] += stay;
                }
            }
            // Newborns also face infant mortality within the year.
            if stoch {
                let d0 = rng.binomial(next[0], qtab[0][0]);
                let d1 = rng.binomial(next[AGES], qtab[1][0]);
                deaths_tot += d0 + d1;
                next[0] -= d0;
                next[AGES] -= d1;
            } else {
                let infant_deaths = next[0] * qtab[0][0] + next[AGES] * qtab[1][0];
                deaths_tot += infant_deaths;
                next[0] *= 1.0 - qtab[0][0];
                next[AGES] *= 1.0 - qtab[1][0];
            }
            st.scratch = std::mem::replace(&mut st.cohorts, next);
        }

        // Redistribute the internal-migration pool by destination weight.
        // Migrants age one year in transit (pool age a -> a+1).
        let weights: Vec<f64> = settlements.iter().map(|st| destination_weight(st, st.pop_cache, inp)).collect();
        let wsum: f64 = weights.iter().sum();
        if wsum > 0.0 && inp.stochastic {
            // Small settlements receive whole people: Poisson arrivals,
            // each arrival's sex/age sampled from the pool, removed from
            // it. Large settlements share what remains deterministically.
            let pool_total: f64 = pool.iter().sum();
            let mut cdf = Vec::with_capacity(2 * AGES);
            let mut acc = 0.0;
            for m in pool.iter() { acc += m; cdf.push(acc); }
            for (i, st) in settlements.iter_mut().enumerate() {
                if st.pop_cache >= STOCHASTIC_POP { continue; }
                let expected = weights[i] / wsum * pool_total;
                let arrivals = rng.poisson(expected) as i64;
                for _ in 0..arrivals {
                    if pool_total <= 0.0 { break; }
                    let u = rng.f64() * pool_total;
                    let cell = cdf.iter().position(|&c| u <= c).unwrap_or(2 * AGES - 1);
                    if pool[cell] >= 1.0 { pool[cell] -= 1.0; }
                    let (sex, age) = (cell / AGES, cell % AGES);
                    st.cohorts[sex * AGES + (age + 1).min(100)] += 1.0;
                }
                if st.pop_cache < 0.6 && arrivals > 0 { st.integerized = true; }
            }
            let det_wsum: f64 = settlements.iter().enumerate()
                .filter(|(_, st)| st.pop_cache >= STOCHASTIC_POP)
                .map(|(i, _)| weights[i]).sum();
            if det_wsum > 0.0 {
                for (i, st) in settlements.iter_mut().enumerate() {
                    if st.pop_cache < STOCHASTIC_POP { continue; }
                    let share = weights[i] / det_wsum;
                    for s in 0..2 {
                        let dst = &mut st.cohorts[s * AGES + 1..s * AGES + AGES];
                        let src = &pool[s * AGES..s * AGES + AGES - 1];
                        for (d, m) in dst.iter_mut().zip(src.iter()) { *d += m * share; }
                        st.cohorts[s * AGES + 100] += pool[s * AGES + 100] * share;
                    }
                }
            }
        } else if wsum > 0.0 {
            for (i, st) in settlements.iter_mut().enumerate() {
                let share = weights[i] / wsum;
                if share <= 0.0 { continue; }
                for s in 0..2 {
                    let dst = &mut st.cohorts[s * AGES + 1..s * AGES + AGES];
                    let src = &pool[s * AGES..s * AGES + AGES - 1];
                    for (d, m) in dst.iter_mut().zip(src.iter()) { *d += m * share; }
                    st.cohorts[s * AGES + 100] += pool[s * AGES + 100] * share;
                }
            }
        }

        // International migration with diaspora pool (D20). Gross
        // decomposition: emigration churn 13k/yr (NSI 2024: 13,002
        // emigrants, 18,205 Bulgarian returnees among 52,189
        // immigrants). Returnees are half of gross immigration;
        // capacity is 3.5%/yr of the EU/rest pool + 0.2% of the
        // Türkiye pool. Cap off (default): net lever applies exactly
        // as before, pool tracked in shadow. Cap on: gross flows both
        // happen and a return shortfall reduces effective net.
        let requested = inp.net_migration;
        let gross_emi = 13_000.0 + (-requested).max(0.0);
        let gross_imm_req = 13_000.0 + requested.max(0.0);
        let eu_stock: f64 = pool_eu.iter().sum();
        let tr_stock: f64 = pool_tr.iter().sum();
        let capacity = 0.035 * eu_stock + 0.002 * tr_stock;
        let returnees = (0.5 * gross_imm_req).min(capacity);
        let shortfall = 0.5 * gross_imm_req - returnees;
        let (imm_settle, emi_settle, net) = if inp.diaspora_cap {
            let imm = gross_imm_req - shortfall;
            (imm, gross_emi, imm - gross_emi)
        } else {
            (requested.max(0.0), (-requested).max(0.0), requested)
        };
        if imm_settle > 0.0 {
            // Age profile: children, working-age bulge, some retirees.
            let prof: Vec<f64> = (0..AGES).map(|a| {
                let x = a as f64;
                0.55 * (-((x - 32.0) / 10.0).powi(2)).exp()
                    + 0.20 * (-((x - 8.0) / 6.0).powi(2)).exp()
                    + 0.16 * (-((x - 52.0) / 10.0).powi(2)).exp()
                    + 0.07 * (-((x - 66.0) / 7.0).powi(2)).exp()
            }).collect();
            let psum: f64 = prof.iter().sum();
            let w2: Vec<f64> = settlements.iter().map(|st| {
                let mut w = destination_weight(st, st.pop_cache, inp);
                if st.kind == 3 { w *= 1.0 + 1.5 * inp.remote_work.clamp(0.0, 1.0); }
                w
            }).collect();
            let wsum2: f64 = w2.iter().sum();
            if inp.stochastic {
                let mut cdf = Vec::with_capacity(AGES);
                let mut acc = 0.0;
                for m in prof.iter() { acc += m; cdf.push(acc); }
                let mut drawn = 0.0;
                for (i, st) in settlements.iter_mut().enumerate() {
                    if st.pop_cache >= STOCHASTIC_POP { continue; }
                    let arrivals = rng.poisson(imm_settle * w2[i] / wsum2) as i64;
                    drawn += arrivals as f64;
                    for _ in 0..arrivals {
                        let u = rng.f64() * psum;
                        let age = cdf.iter().position(|&c| u <= c).unwrap_or(AGES - 1);
                        let sex = if rng.f64() < 0.5 { 0 } else { 1 };
                        st.cohorts[sex * AGES + age] += 1.0;
                    }
                }
                let remaining = (imm_settle - drawn).max(0.0);
                let det_wsum: f64 = settlements.iter().enumerate()
                    .filter(|(_, st)| st.pop_cache >= STOCHASTIC_POP)
                    .map(|(i, _)| w2[i]).sum();
                if det_wsum > 0.0 {
                    for (i, st) in settlements.iter_mut().enumerate() {
                        if st.pop_cache < STOCHASTIC_POP { continue; }
                        let share = w2[i] / det_wsum;
                        for a in 0..AGES {
                            let m = remaining * prof[a] / psum * share;
                            st.cohorts[a] += m * 0.5;
                            st.cohorts[AGES + a] += m * 0.5;
                        }
                    }
                }
            } else {
                for (i, st) in settlements.iter_mut().enumerate() {
                    let share = w2[i] / wsum2;
                    for a in 0..AGES {
                        let m = imm_settle * prof[a] / psum * share;
                        st.cohorts[a] += m * 0.5;
                        st.cohorts[AGES + a] += m * 0.5;
                    }
                }
            }
        }
        if emi_settle > 0.0 {
            // Emigrants are drawn from ages 15-49, more from towns/villages.
            let mut denom = 0.0;
            let draws: Vec<f64> = settlements.iter().map(|st| {
                let kind_f = match st.kind { 0 => 0.55, 1 => 0.8, 2 => 1.15, _ => 1.25 };
                let base: f64 = (15..=49).map(|a| st.cohorts[a] + st.cohorts[AGES + a]).sum();
                denom += base * kind_f;
                base * kind_f
            }).collect();
            if denom > 0.0 {
                for (i, st) in settlements.iter_mut().enumerate() {
                    let take = emi_settle * draws[i] / denom;
                    let base: f64 = (15..=49).map(|a| st.cohorts[a] + st.cohorts[AGES + a]).sum();
                    if base > 0.0 {
                        let f = (take / base).min(0.5);
                        if inp.stochastic && st.pop_cache < STOCHASTIC_POP {
                            for a in 15..=49 {
                                for sex in 0..2 {
                                    let c = st.cohorts[sex * AGES + a];
                                    st.cohorts[sex * AGES + a] = c - rng.binomial(c, f);
                                }
                            }
                        } else {
                            for a in 15..=49 {
                                st.cohorts[a] *= 1.0 - f;
                                st.cohorts[AGES + a] *= 1.0 - f;
                            }
                        }
                    }
                }
            }
        }

        // Services with hysteresis, then extinction / revival.
        for st in settlements.iter_mut() {
            let pop = st.pop();
            let pupils = st.age_band(7, 14);
            if st.school && pupils < school_threshold * 0.7 { st.school = false; }
            if !st.school && pupils > school_threshold * 1.5 { st.school = true; }
            if st.clinic && pop < clinic_threshold * 0.75 { st.clinic = false; }
            if !st.clinic && pop > clinic_threshold * 1.4 { st.clinic = true; }
            if st.hospital && pop < hospital_threshold * 0.72 { st.hospital = false; }
            if !st.hospital && st.kind <= 2 && pop > hospital_threshold * 1.35 { st.hospital = true; }
            if pop < 0.6 && st.extinct_year == 0 {
                for c in st.cohorts.iter_mut() { *c = 0.0; }
                st.school = false; st.clinic = false; st.hospital = false;
                st.extinct_year = year;
            } else if pop >= if inp.stochastic { 1.0 } else { 2.0 } && st.extinct_year != 0 && st.extinct_year != START_YEAR {
                st.extinct_year = 0;
                st.revived = true;
            } else if pop >= if inp.stochastic { 1.0 } else { 2.0 } && st.extinct_year == START_YEAR {
                st.extinct_year = 0;
                st.revived = true;
            }
        }

        // Diaspora pool update: aging + mortality, returnees leave
        // (age-weighted 25-44 and 60+), new emigrants join EU pool.
        for pool in [&mut pool_eu, &mut pool_tr] {
            let mut next = [0.0f64; AGES];
            for a in 0..AGES - 1 {
                let q = mortality_q(a, 1);
                next[a + 1] += pool[a] * (1.0 - q);
            }
            next[AGES - 1] += pool[AGES - 1] * (1.0 - mortality_q(AGES - 1, 1));
            *pool = next;
        }
        {
            let w: Vec<f64> = (0..AGES).map(|a| {
                let x = a as f64;
                pool_eu[a] * (0.6 * (-((x - 34.0) / 11.0).powi(2)).exp()
                    + 0.25 * (-((x - 8.0) / 6.0).powi(2)).exp()
                    + 0.3 * (-((x - 64.0) / 7.0).powi(2)).exp())
            }).collect();
            let wsum: f64 = w.iter().sum();
            if wsum > 0.0 {
                for a in 0..AGES {
                    pool_eu[a] = (pool_eu[a] - returnees * w[a] / wsum).max(0.0);
                }
            }
            let ew: Vec<f64> = (0..AGES).map(|a| {
                if (15..=49).contains(&a) {
                    (-(((a as f64) - 29.0) / 9.0).powi(2)).exp()
                } else { 0.0 }
            }).collect();
            let ewsum: f64 = ew.iter().sum();
            for a in 0..AGES { pool_eu[a] += gross_emi * ew[a] / ewsum; }
        }
        diaspora.push([pool_eu.iter().sum(), pool_tr.iter().sum(),
                       returnees, capacity, net, requested]);

        record(&mut settlements, yi, births_tot, deaths_tot, net, &mut rows, &mut pyramid, &mut history);
        let expected = pop_before + births_tot - deaths_tot + net;
        // Extinction snap removes <1 person per newly empty settlement;
        // that is the only sanctioned leak, tracked here.
        conservation_error = conservation_error.max((rows.last().unwrap().pop - expected).abs());
    }

    Output { rows, pyramid, history, settlements, conservation_error, diaspora }
}

// -------------------------------------------------------------- ensemble
pub struct Ensemble {
    pub runs: usize,
    /// Per year: (pop mean, empty mean, empty p10, empty p90, under50 mean)
    pub years: Vec<(f64, f64, f64, f64, f64)>,
    /// Per settlement: P(extinct by 2050), P(extinct by 2100),
    /// median extinction year (0 if <50% extinct by 2100), mean pop 2050.
    pub places: Vec<(f64, f64, i32, f64)>,
    pub settlements: Vec<Settlement>,
}

pub fn ensemble(inp: &Input, runs: usize) -> Ensemble {
    let mut pop_sum = vec![0.0; YEARS];
    let mut under50_sum = vec![0.0; YEARS];
    let mut empty_runs: Vec<Vec<f64>> = vec![Vec::new(); YEARS];
    let mut extinct_years: Vec<Vec<i32>> = vec![Vec::new(); N_SETTLEMENTS];
    let mut pop2050_sum = vec![0.0; N_SETTLEMENTS];
    let mut last_settlements = Vec::new();
    for r in 0..runs {
        let run_inp = Input { stochastic: true, seed: inp.seed.wrapping_add(7919 * r as u64 + 1), ..*inp };
        let out = simulate(&run_inp);
        for (yi, row) in out.rows.iter().enumerate() {
            pop_sum[yi] += row.pop;
            under50_sum[yi] += row.under_50;
            empty_runs[yi].push(row.empty);
        }
        for (i, st) in out.settlements.iter().enumerate() {
            // Already-empty in 2025 counts as extinct from the start;
            // revived settlements report extinct_year 0 in that run.
            extinct_years[i].push(st.extinct_year);
            pop2050_sum[i] += out.history[i * YEARS + 25];
        }
        last_settlements = out.settlements;
    }
    let pct = |v: &mut Vec<f64>, q: f64| -> f64 {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        v[((v.len() - 1) as f64 * q).round() as usize]
    };
    let years = (0..YEARS).map(|yi| {
        let mut e = empty_runs[yi].clone();
        (pop_sum[yi] / runs as f64,
         e.iter().sum::<f64>() / runs as f64,
         pct(&mut e.clone(), 0.10), pct(&mut e, 0.90),
         under50_sum[yi] / runs as f64)
    }).collect();
    let places = (0..N_SETTLEMENTS).map(|i| {
        let ys = &extinct_years[i];
        let by = |year: i32| ys.iter().filter(|&&y| y != 0 && y <= year).count() as f64 / runs as f64;
        let mut sorted: Vec<i32> = ys.iter().cloned().filter(|&y| y != 0).collect();
        sorted.sort();
        let median = if sorted.len() > runs / 2 { sorted[runs / 2] } else { 0 };
        (by(2050), by(2100), median, pop2050_sum[i] / runs as f64)
    }).collect();
    Ensemble { runs, years, places, settlements: last_settlements }
}

// ------------------------------------------------------------- targeting
/// Municipality targeting: which places can still be saved?
/// Runs the baseline plus two intervention ladders (regional jobs, remote
/// work, school/clinic protection) and aggregates settlements by
/// municipality. A municipality is "savable" when intervention materially
/// changes its 2050 outcome; "critical" when it empties regardless;
/// "safe" when it holds up without help. Intervention is modelled as a
/// national lever applied everywhere, so the ranking measures response
/// elasticity — places near viability thresholds respond most — not a
/// literal per-municipality budget allocation.
pub struct MunicipalityReport {
    pub municipality: String,
    pub district: usize,
    pub settlements: usize,
    pub pop2025: f64,
    pub pop2050_base: f64,
    pub pop2050_l1: f64,
    pub pop2050_l2: f64,
    pub empty2050_base: usize,
    pub empty2050_l2: usize,
    pub empty2100_base: usize,
    pub empty2100_l2: usize,
    pub class: &'static str, // safe | savable | declining | critical
}

pub fn targeting(inp: &Input) -> Vec<MunicipalityReport> {
    let l1 = Input { regional_jobs: 0.5, remote_work: 0.4,
        school_protection: 0.9, health_protection: 0.9, ..*inp };
    let l2 = Input { regional_jobs: 1.0, remote_work: 1.0,
        school_protection: 1.0, health_protection: 1.0, ..*inp };
    let base = simulate(inp);
    let out1 = simulate(&l1);
    let out2 = simulate(&l2);
    let yi50 = (2050 - START_YEAR) as usize;
    let yi00 = YEARS - 1;
    let mut map: std::collections::BTreeMap<(String, usize), MunicipalityReport> =
        std::collections::BTreeMap::new();
    for (i, st) in base.settlements.iter().enumerate() {
        let key = (st.municipality.clone(), st.district);
        let r = map.entry(key).or_insert_with(|| MunicipalityReport {
            municipality: st.municipality.clone(), district: st.district,
            settlements: 0, pop2025: 0.0, pop2050_base: 0.0, pop2050_l1: 0.0,
            pop2050_l2: 0.0, empty2050_base: 0, empty2050_l2: 0,
            empty2100_base: 0, empty2100_l2: 0, class: "declining",
        });
        r.settlements += 1;
        r.pop2025 += base.history[i * YEARS];
        r.pop2050_base += base.history[i * YEARS + yi50];
        r.pop2050_l1 += out1.history[i * YEARS + yi50];
        r.pop2050_l2 += out2.history[i * YEARS + yi50];
        if base.history[i * YEARS + yi50] < 0.6 { r.empty2050_base += 1; }
        if out2.history[i * YEARS + yi50] < 0.6 { r.empty2050_l2 += 1; }
        if base.history[i * YEARS + yi00] < 0.6 { r.empty2100_base += 1; }
        if out2.history[i * YEARS + yi00] < 0.6 { r.empty2100_l2 += 1; }
    }
    let mut reports: Vec<MunicipalityReport> = map.into_values().collect();
    for r in &mut reports {
        let empty_share = r.empty2050_base as f64 / r.settlements as f64;
        // Extinction response is a post-2050 phenomenon (near-term empty
        // count is baked into age structure), so classify on 2100.
        let empty_share_l2 = r.empty2100_l2 as f64 / r.settlements as f64;
        let decline = 1.0 - r.pop2050_base / r.pop2025.max(1.0);
        let gain = r.pop2050_l1 / r.pop2050_base.max(1.0) - 1.0;
        let avoided = r.empty2100_base as f64 - r.empty2100_l2 as f64;
        r.class = if empty_share < 0.10 && decline < 0.15 {
            "safe"
        } else if empty_share_l2 > 0.40 && gain < 0.08 {
            "critical"
        } else if avoided >= 2.0 || gain >= 0.08 {
            "savable"
        } else {
            "declining"
        };
    }
    // Rank: savable first by empty settlements avoided, then by pop gain.
    reports.sort_by(|a, b| {
        let rank = |r: &MunicipalityReport| match r.class {
            "savable" => 0, "declining" => 1, "critical" => 2, _ => 3,
        };
        rank(a).cmp(&rank(b)).then_with(|| {
            let av = (a.empty2100_base as f64 - a.empty2100_l2 as f64)
                + (a.pop2050_l1 - a.pop2050_base) / 5000.0;
            let bv = (b.empty2100_base as f64 - b.empty2100_l2 as f64)
                + (b.pop2050_l1 - b.pop2050_base) / 5000.0;
            bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
        })
    });
    reports
}

// ---------------------------------------------------------------- fiscal
/// Pension/fiscal module, computed from the simulated national age
/// structure (5-year pyramid groups). Anchored to NOI 2025: 2.06M
/// pensioners, 2.85M insured persons, average pension 499 EUR/month =
/// 53.4% of average insurable income (934 EUR), pension expenditure
/// 12.3B EUR = 11.2% of GDP, state transfer covering a deficit of
/// about 5.1% of GDP. All money in real 2025 euros; GDP grows with
/// contributor numbers times productivity (wage) growth.
pub struct FiscalYear {
    pub pensioners: f64,
    pub contributors: f64,
    pub support_ratio: f64, // contributors per pensioner
    pub spending_pct_gdp: f64,
    pub deficit_pct_gdp: f64, // spending minus contributions, % GDP
    pub replacement: f64,     // avg pension / avg insurable income
    pub required_rate: f64,   // contribution rate that would balance
    pub debt_pct_gdp: f64,    // if deficits are debt-financed at 3% real
    pub assets_pct_gdp: f64,  // second-pillar (UPF) assets
    pub second_replacement: f64, // avg UPF pension / avg insurable income
    pub total_replacement: f64,  // NOI + UPF for a typical pensioner
    pub pillar2_inflow_pct_gdp: f64,
}

const FISCAL_GDP_2025: f64 = 110.0e9;
const FISCAL_WAGE_2025: f64 = 933.6 * 12.0; // avg insurable income, EUR/yr
const FISCAL_REPLACEMENT_2025: f64 = 0.534;

pub fn fiscal_series(out: &Output, inp: &Input) -> Vec<FiscalYear> {
    // Insured-person rate by 5-year age group (group 0 = 0-4 ... 20 = 100+),
    // shaped like Bulgarian employment rates, scaled to 2.845M insured in 2025.
    const INSURED_RATE: [f64; 21] = [
        0.0, 0.0, 0.0, 0.02, 0.42, 0.78, 0.85, 0.86, 0.85, 0.82, 0.75,
        0.55, 0.18, 0.05, 0.01, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ];
    // Pension receipt below retirement age (disability/survivor/early).
    const EARLY_RATE: [f64; 21] = [
        0.0, 0.0, 0.0, 0.005, 0.01, 0.015, 0.02, 0.03, 0.05, 0.08, 0.15,
        0.28, 0.35, 0.35, 0.35, 0.35, 0.35, 0.35, 0.35, 0.35, 0.35,
    ];
    let group_pop = |yi: usize, g: usize| -> f64 {
        out.pyramid[(yi * 21 + g) * 2] + out.pyramid[(yi * 21 + g) * 2 + 1]
    };
    let contributors_raw = |yi: usize| -> f64 {
        (0..21).map(|g| group_pop(yi, g) * INSURED_RATE[g]).sum()
    };
    let insured_scale = 2_845_000.0 / contributors_raw(0).max(1.0);
    let contributors_2025 = contributors_raw(0) * insured_scale;

    let mut replacement = FISCAL_REPLACEMENT_2025;
    let mut debt = 0.0f64; // EUR, accumulated pension deficits
    // Second pillar (universal pension funds): assets EUR 13.85B at
    // end-2025 (FSC: UPF = 86.9% of BGN 31.17B total fund assets),
    // 4.13M member accounts, 5% contribution for those born after 1959.
    let mut assets = 13.85e9f64;
    let coverage = 0.92 * (1.0 - inp.optout.clamp(0.0, 1.0));
    // Full-career second-pension replacement from the accumulation
    // formula: 40 years of contributions growing with wages, invested
    // at the real fund return, annuitised over ~20 years of retirement.
    let accum = |rate: f64| -> f64 {
        let q = (1.0 + inp.fund_return.clamp(-0.02, 0.10)) / (1.0 + inp.wage_growth);
        let fv: f64 = (0..40).map(|t| q.powi(t)).sum::<f64>() * rate;
        fv / 18.0 // annuity divisor, years
    };
    let second_replacement_full = accum(inp.pillar2_rate.clamp(0.0, 0.15)) * coverage / 0.92;
    let mut result = Vec::with_capacity(YEARS);
    for yi in 0..YEARS {
        let year = START_YEAR + yi as i32;
        // Statutory retirement age: sex-averaged ~63.6 in 2025, rising to
        // 65 by 2037 (women's schedule), plus the user lever.
        let retire_age = 63.6 + 1.4 * ((year - 2025) as f64 / 12.0).min(1.0)
            + inp.retire_shift;
        let mut pensioners = 0.0;
        for g in 0..21 {
            let (_lo, hi) = (g as f64 * 5.0, g as f64 * 5.0 + 5.0);
            let above = ((hi - retire_age) / 5.0).clamp(0.0, 1.0);
            let coverage = above * 0.97 + (1.0 - above) * EARLY_RATE[g];
            pensioners += group_pop(yi, g) * coverage;
        }
        let contributors = contributors_raw(yi) * insured_scale
            * inp.employment.clamp(0.5, 1.4);
        let wage = FISCAL_WAGE_2025 * (1.0 + inp.wage_growth).powi(yi as i32);
        let wage_bill = contributors * wage;
        let gdp = FISCAL_GDP_2025 * (contributors / contributors_2025)
            * (1.0 + inp.wage_growth).powi(yi as i32);
        // Share of pensioners who spent a career in the second pillar:
        // first UPF pensions 2021, full-career cohorts from ~2060.
        let upf_share = ((year - 2021) as f64 / 39.0).clamp(0.02, 1.0);
        let maturity = ((year - 2025) as f64 / 35.0).clamp(0.08, 1.0);
        let second_replacement = second_replacement_full * maturity;
        // NOI spending is calibrated net of the current 5% pillar; a
        // larger pillar lowers NOI pensions later (statutory reduction),
        // abolishing it raises them back. 85% offset.
        let noi_offset = pensioners * upf_share * wage
            * (accum(0.05) - second_replacement_full) * maturity * 0.85;
        let spending = pensioners * replacement * wage + noi_offset;
        let contributions = inp.contrib_rate.clamp(0.0, 0.6) * wage_bill;
        let deficit = spending - contributions;
        debt = debt * 1.03 + deficit;
        // Second-pillar asset dynamics. Assets recorded at start of year.
        let assets_start = assets;
        let inflow = inp.pillar2_rate.clamp(0.0, 0.15) * wage_bill * coverage;
        let mut payouts = pensioners * upf_share * second_replacement * wage;
        if yi == 1 {
            // One-off transfer of opted-out balances to NOI.
            debt -= inp.optout.clamp(0.0, 1.0) * assets;
            assets *= 1.0 - inp.optout.clamp(0.0, 1.0);
        }
        let available = assets * (1.0 + inp.fund_return.clamp(-0.02, 0.10)) + inflow;
        if payouts > available {
            // Fund exhausted: pensions scale down to what the fund can pay.
            // This bites late-century at low returns: a 5% pillar earning
            // barely above wage growth cannot sustain a 12% replacement
            // rate when the support ratio falls toward 1.15.
            payouts = available.max(0.0);
        }
        let paid_replacement = if pensioners * upf_share * wage > 0.0 {
            payouts / (pensioners * upf_share * wage)
        } else { 0.0 };
        assets = (available - payouts).max(0.0);
        result.push(FiscalYear {
            pensioners,
            contributors,
            support_ratio: contributors / pensioners.max(1.0),
            spending_pct_gdp: 100.0 * spending / gdp,
            deficit_pct_gdp: 100.0 * deficit / gdp,
            replacement,
            required_rate: spending / wage_bill.max(1.0),
            debt_pct_gdp: 100.0 * debt / gdp,
            assets_pct_gdp: 100.0 * assets_start / gdp,
            second_replacement: paid_replacement,
            total_replacement: replacement + paid_replacement * upf_share,
            pillar2_inflow_pct_gdp: 100.0 * inflow / gdp,
        });
        // Replacement dynamics: existing pensions are indexed at
        // `indexation` of wage growth (Swiss rule); new pensioners enter
        // near the 2025 replacement rate. Turnover ~1/22 of the stock/yr.
        let indexed = replacement * (1.0 + inp.indexation.clamp(0.0, 1.5) * inp.wage_growth)
            / (1.0 + inp.wage_growth);
        replacement = indexed * (21.0 / 22.0) + FISCAL_REPLACEMENT_2025 / 22.0;
    }
    result
}

// ------------------------------------------------------------- validation
pub struct Anchor { pub name: &'static str, pub model: f64, pub observed: f64, pub tol: f64, pub unit: &'static str }
impl Anchor { pub fn pass(&self) -> bool { (self.model - self.observed).abs() <= self.tol } }

pub fn validate() -> Vec<Anchor> {
    let base = simulate(&Input::default());
    let fiscal = fiscal_series(&base, &Input::default());
    let workforce = workforce_series(&base, &Input::default());
    let r0 = &base.rows[0];
    let r1 = &base.rows[1];
    let r2050 = &base.rows[(2050 - START_YEAR) as usize];
    vec![
        Anchor { name: "Population end-2025 (exact roster)", model: r0.pop, observed: ANCHOR_POP, tol: 1.0, unit: "" },
        Anchor { name: "Urban share 2025", model: 100.0 * r0.urban / r0.pop, observed: 73.9, tol: 0.6, unit: "%" },
        Anchor { name: "Share aged 65+ 2025", model: 100.0 * r0.share_65, observed: 24.3, tol: 0.3, unit: "%" },
        Anchor { name: "Share under 15, 2025", model: 100.0 * r0.share_u15, observed: 13.9, tol: 0.3, unit: "%" },
        Anchor { name: "Mean age 2025", model: r0.mean_age, observed: 45.4, tol: 0.4, unit: "yr" },
        Anchor { name: "Births in first year", model: r1.births, observed: ANCHOR_BIRTHS, tol: 2_000.0, unit: "" },
        Anchor { name: "Deaths in first year", model: r1.deaths, observed: ANCHOR_DEATHS, tol: 3_000.0, unit: "" },
        Anchor { name: "Empty settlements 2025 (exact)", model: r0.empty, observed: ANCHOR_EMPTY, tol: 0.5, unit: "" },
        Anchor { name: "Settlements with 1-49 people (exact)", model: r0.under_50, observed: ANCHOR_1_TO_49, tol: 0.5, unit: "" },
        Anchor { name: "Schools (est. buildings)", model: r0.schools, observed: ANCHOR_SCHOOLS, tol: 420.0, unit: "" },
        Anchor { name: "Life expectancy, men", model: life_expectancy(0), observed: 71.6, tol: 0.8, unit: "yr" },
        Anchor { name: "Life expectancy, women", model: life_expectancy(1), observed: 78.6, tol: 0.8, unit: "yr" },
        // Soft anchor: UN WPP2024 medium starts from a higher base
        // (~6.67M in 2026 vs NSI 6.42M), so compare the 2025->2050
        // decline ratio, not the level. UN: 5.40M/6.67M = 0.810.
        Anchor { name: "Pop. ratio 2050/2025 (UN medium 0.81)", model: r2050.pop / r0.pop, observed: 0.81, tol: 0.07, unit: "" },
        Anchor { name: "Conservation leak (persons/yr max)", model: base.conservation_error, observed: 0.0, tol: 260.0, unit: "" },
        // Named-place anchors from the real roster (NRNM 31.12.2025):
        // Sofia city, and the two districts holding most empty villages.
        Anchor { name: "Sofia city population", model: r0.sofia, observed: 1_213_134.0, tol: 1.0, unit: "" },
        // Pension/fiscal anchors (NOI 2025).
        Anchor { name: "Pensioners 2025 (NOI)", model: fiscal[0].pensioners, observed: 2_059_800.0, tol: 90_000.0, unit: "" },
        Anchor { name: "Insured persons 2025 (NOI)", model: fiscal[0].contributors, observed: 2_845_000.0, tol: 30_000.0, unit: "" },
        Anchor { name: "Pension spending 2025 (% GDP)", model: fiscal[0].spending_pct_gdp, observed: 11.2, tol: 0.7, unit: "%" },
        Anchor { name: "Support ratio 2025 (insured/pensioner)", model: fiscal[0].support_ratio, observed: 1.38, tol: 0.08, unit: "" },
        Anchor { name: "UPF assets 2025 (% GDP, FSC)", model: fiscal[0].assets_pct_gdp, observed: 12.6, tol: 1.2, unit: "%" },
        Anchor { name: "UPF inflow 2025 (% GDP)", model: fiscal[0].pillar2_inflow_pct_gdp, observed: 1.35, tol: 0.35, unit: "%" },
        Anchor { name: "Empty in Gabrovo + Veliko Tarnovo districts",
                 model: base.settlements.iter()
                     .filter(|st| st.pop2024 >= 0.0 && (DISTRICTS[st.district].0 == "Габрово"
                         || DISTRICTS[st.district].0 == "Велико Търново")
                         && st.extinct_year == START_YEAR)
                     .count() as f64,
                 observed: 123.0, tol: 0.5, unit: "" },
        // Workforce anchors (NSI 31.12.2025; teachers 2024/25).
        Anchor { name: "Physicians 2025 (NSI)", model: workforce[0].doctors, observed: 30_409.0, tol: 1.0, unit: "" },
        Anchor { name: "Nurses 2025 (NSI)", model: workforce[0].nurses, observed: 28_357.0, tol: 1.0, unit: "" },
        Anchor { name: "Teachers 2024/25 (NSI)", model: workforce[0].teachers, observed: 69_200.0, tol: 1.0, unit: "" },
        Anchor { name: "Nurses per physician 2025", model: workforce[0].nurses_per_doctor, observed: 0.93, tol: 0.02, unit: "" },
        Anchor { name: "Physicians aged 55+ share", model: 100.0 * workforce[0].doctors_55, observed: 54.5, tol: 0.6, unit: "%" },
        Anchor { name: "Teachers aged 55+ share", model: 100.0 * workforce[0].teachers_55, observed: 33.3, tol: 1.5, unit: "%" },
        Anchor { name: "Pupils per teacher 2025", model: workforce[0].pupils_per_teacher, observed: 10.3, tol: 1.2, unit: "" },
        // Diaspora anchors (UN DESA International Migrant Stock 2024).
        Anchor { name: "Diaspora stock abroad 2024 (UN DESA)", model: base.diaspora[0][0] + base.diaspora[0][1], observed: 1_252_234.0, tol: 1.0, unit: "" },
        Anchor { name: "Diaspora in Türkiye 2024 (UN DESA)", model: base.diaspora[0][1], observed: 348_052.0, tol: 1.0, unit: "" },
    ]
}

// ------------------------------------------------------------ flattening
/// Flat f64 layout shared by WASM and the desktop JSON endpoint:
/// header[32], rows[YEARS*24], pyramid[YEARS*42],
/// settlements[N*(9+YEARS)] = x,y,kind,region,pop0,extinct_year,
/// school_final,clinic_final,district, pop_by_year...
pub const ROW_STRIDE: usize = 24;
pub fn flatten(out: &Output) -> Vec<f64> {
    let mut v = Vec::with_capacity(32 + YEARS * ROW_STRIDE + YEARS * 42 + N_SETTLEMENTS * (9 + YEARS));
    let mut header = [0.0f64; 32];
    header[0] = START_YEAR as f64;
    header[1] = YEARS as f64;
    header[2] = ROW_STRIDE as f64;
    header[3] = N_SETTLEMENTS as f64;
    header[4] = out.conservation_error;
    header[6] = 12.0; // fiscal stride, block appended after settlements
    header[7] = 12.0; // workforce stride, block appended after fiscal
    header[8] = 6.0; // diaspora stride, block appended after workforce
    v.extend_from_slice(&header);
    for r in &out.rows {
        v.extend_from_slice(&[
            r.year as f64, r.pop, r.urban, r.rural, r.births, r.deaths, r.net_mig,
            r.mean_age, r.share_65, r.share_u15, r.old_dep, r.working, r.empty,
            r.under_50, r.under_10, r.schools, r.school_places, r.clinics,
            r.hospitals, r.sofia, r.nw_pop, r.revived, 0.0, 0.0,
        ]);
    }
    v.extend_from_slice(&out.pyramid);
    for (i, st) in out.settlements.iter().enumerate() {
        v.extend_from_slice(&[
            st.x, st.y, st.kind as f64, st.region as f64,
            out.history[i * YEARS], st.extinct_year as f64,
            if st.school { 1.0 } else { 0.0 }, if st.clinic { 1.0 } else { 0.0 },
            st.district as f64,
        ]);
        v.extend_from_slice(&out.history[i * YEARS..(i + 1) * YEARS]);
    }
    v
}


// ---------------------------------------------------------------------
// Health & education workforce (v0.10.0, D19).
//
// Anchors (NSI 31.12.2025 unless noted): physicians 30,409 (47.3/10k),
// aged <=35 19.6%, 55-64 29.2%, 65-74 20.1%, 75+ 5.2% (54.5% aged 55+);
// nurses 28,357 (44.1/10k, 0.93 per physician), >76% aged 45+, 18.4%
// aged 65+; teachers 69,200 (2024/25), one-third aged 55+, pupils
// 713.5k. Graduate output (OECD 2023): medical 31.0/100k (~1,990/yr),
// nursing 7.6/100k (~490/yr) vs OECD 45.7. Entrants = graduates x
// retention (doctors 0.55, nurses 0.80, teachers 2,200/yr assumed
// pedagogy entrants) x training lever. Each profession is an age
// cohort 22..=85 with mortality, retirement hazard (doctors latest),
// and attrition/emigration scaled by the wf_emigration lever. Demand
// starts at the 2025 stock and evolves with need: doctors/nurses with
// age-weighted population (65+ counts 3.5x), teachers with pupils
// aged 7-18 from the pyramid. Gap = stock/demand - 1. The nurse level
// shortfall vs EU (4.4 vs 8.5 per 1,000) is a level fact, not in the
// gap, which measures drift from 2025.
pub struct WorkforceYear {
    pub doctors: f64,
    pub nurses: f64,
    pub teachers: f64,
    pub doctor_gap: f64,
    pub nurse_gap: f64,
    pub teacher_gap: f64,
    pub doctors_55: f64,  // share aged 55+
    pub nurses_55: f64,
    pub teachers_55: f64,
    pub pupils_per_teacher: f64,
    pub nurses_per_doctor: f64,
    pub entrants: f64, // all three professions
}

struct Profession {
    stock: f64,
    /// (age_lo, age_hi, share) initial age distribution.
    bands: &'static [(usize, usize, f64)],
    entrants: f64,
    entry_age: usize,
    retire_mid: f64, // age of 50% annual retirement hazard centre
    attrition: f64,  // annual non-retirement exit rate, young-weighted
}

const PROFESSIONS: [Profession; 3] = [
    Profession { // physicians
        stock: 30_409.0,
        bands: &[(24, 35, 0.196), (36, 44, 0.120), (45, 54, 0.139),
                 (55, 64, 0.292), (65, 74, 0.201), (75, 85, 0.052)],
        entrants: 1_990.0 * 0.55, entry_age: 26, retire_mid: 69.0,
        attrition: 0.008,
    },
    Profession { // nurses
        stock: 28_357.0,
        bands: &[(22, 34, 0.110), (35, 44, 0.130), (45, 54, 0.300),
                 (55, 64, 0.276), (65, 74, 0.150), (75, 85, 0.034)],
        entrants: 490.0 * 0.80, entry_age: 23, retire_mid: 64.0,
        attrition: 0.010,
    },
    Profession { // teachers
        stock: 69_200.0,
        bands: &[(23, 29, 0.090), (30, 39, 0.190), (40, 49, 0.200),
                 (50, 54, 0.187), (55, 59, 0.169), (60, 69, 0.164)],
        entrants: 2_200.0, entry_age: 24, retire_mid: 63.0,
        attrition: 0.012,
    },
];

pub fn workforce_series(out: &Output, inp: &Input) -> Vec<WorkforceYear> {
    // Need indices per year.
    let need_health: Vec<f64> = out.rows.iter()
        .map(|r| r.pop * (1.0 + 2.5 * r.share_65)).collect();
    let pupils: Vec<f64> = (0..YEARS).map(|yi| {
        // Pyramid groups: 0,1-4,5-9,10-14,15-19,...; pupils 7-18 approx
        // 3/5 of 5-9 + 10-14 + 4/5 of 15-19, both sexes.
        let g = |grp: usize| out.pyramid[yi * 42 + grp * 2] + out.pyramid[yi * 42 + grp * 2 + 1];
        0.6 * g(2) + g(3) + 0.8 * g(4)
    }).collect();

    let mut cohorts: Vec<[f64; 86]> = PROFESSIONS.iter().map(|p| {
        let mut c = [0.0f64; 86];
        for &(lo, hi, share) in p.bands {
            for a in lo..=hi { c[a] = p.stock * share / (hi - lo + 1) as f64; }
        }
        c
    }).collect();

    let mut series = Vec::with_capacity(YEARS);
    for yi in 0..YEARS {
        let stocks: Vec<f64> = cohorts.iter().map(|c| c.iter().sum()).collect();
        let share55: Vec<f64> = cohorts.iter().zip(&stocks)
            .map(|(c, s)| c[55..].iter().sum::<f64>() / s).collect();
        let demand = [
            PROFESSIONS[0].stock * need_health[yi] / need_health[0],
            PROFESSIONS[1].stock * need_health[yi] / need_health[0],
            PROFESSIONS[2].stock * pupils[yi] / pupils[0],
        ];
        let entrants: f64 = PROFESSIONS.iter().map(|p| p.entrants).sum::<f64>()
            * inp.training;
        series.push(WorkforceYear {
            doctors: stocks[0], nurses: stocks[1], teachers: stocks[2],
            doctor_gap: stocks[0] / demand[0] - 1.0,
            nurse_gap: stocks[1] / demand[1] - 1.0,
            teacher_gap: stocks[2] / demand[2] - 1.0,
            doctors_55: share55[0], nurses_55: share55[1],
            teachers_55: share55[2],
            pupils_per_teacher: pupils[yi] / stocks[2],
            nurses_per_doctor: stocks[1] / stocks[0],
            entrants,
        });
        if yi + 1 == YEARS { break; }
        for (pi, p) in PROFESSIONS.iter().enumerate() {
            let c = &mut cohorts[pi];
            let mut next = [0.0f64; 86];
            for a in 22..85 {
                if c[a] <= 0.0 { continue; }
                let mort = 0.0004 * (1.09f64).powf((a as f64 - 30.0).max(0.0));
                let retire = 1.0 / (1.0 + (-(a as f64 - p.retire_mid) / 2.5).exp());
                let young = if a < 40 { 1.6 } else if a < 55 { 1.0 } else { 0.3 };
                let attr = p.attrition * young * inp.wf_emigration;
                let stay = (1.0 - mort - retire * 0.55 - attr).clamp(0.0, 1.0);
                next[a + 1] += c[a] * stay;
            }
            next[p.entry_age] += p.entrants * inp.training;
            *c = next;
        }
    }
    series
}

/// Flatten with fiscal + workforce blocks appended (needs Input levers).
pub fn flatten_fiscal(out: &Output, inp: &Input) -> Vec<f64> {
    let mut v = flatten(out);
    for f in fiscal_series(out, inp) {
        v.extend_from_slice(&[
            f.pensioners, f.contributors, f.support_ratio, f.spending_pct_gdp,
            f.deficit_pct_gdp, f.replacement, f.required_rate, f.debt_pct_gdp,
            f.assets_pct_gdp, f.second_replacement, f.total_replacement,
            f.pillar2_inflow_pct_gdp,
        ]);
    }
    for w in workforce_series(out, inp) {
        v.extend_from_slice(&[
            w.doctors, w.nurses, w.teachers, w.doctor_gap, w.nurse_gap,
            w.teacher_gap, w.doctors_55, w.nurses_55, w.teachers_55,
            w.pupils_per_teacher, w.nurses_per_doctor, w.entrants,
        ]);
    }
    for d in &out.diaspora { v.extend_from_slice(d); }
    v
}

pub fn to_json(out: &Output) -> String {
    to_json_input(out, &Input::default())
}

pub fn to_json_input(out: &Output, inp: &Input) -> String {
    let flat = flatten_fiscal(out, inp);
    let mut s = String::with_capacity(flat.len() * 7);
    s.push('[');
    for (i, x) in flat.iter().enumerate() {
        if i > 0 { s.push(','); }
        if x.abs() >= 100.0 || *x == x.trunc() {
            s.push_str(&format!("{}", x.round() as i64));
        } else {
            s.push_str(&format!("{:.3}", x));
        }
    }
    s.push(']');
    s
}
