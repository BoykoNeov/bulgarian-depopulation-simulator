use bulgaria_depop::{simulate, validate, Input, START_YEAR};

#[test]
fn anchors_pass() {
    let anchors = validate();
    let misses: Vec<&str> = anchors.iter().filter(|a| !a.pass()).map(|a| a.name).collect();
    assert!(misses.is_empty(), "anchor misses: {misses:?}");
}

#[test]
fn conservation_holds() {
    let out = simulate(&Input::default());
    // Only the extinction snap (<1 person per newly empty settlement) leaks.
    assert!(out.conservation_error < 260.0, "leak {}", out.conservation_error);
}

#[test]
fn feedback_loop_bites() {
    let on = simulate(&Input::default());
    let off = simulate(&Input { feedback: 0.0, ..Default::default() });
    let (a, b) = (on.rows.last().unwrap(), off.rows.last().unwrap());
    assert!(a.empty > b.empty, "feedback should empty more settlements: {} vs {}", a.empty, b.empty);
    // Note: school counts do NOT fall with feedback — it concentrates
    // survivors into larger settlements where schools stay viable.
    assert!(a.pop < b.pop);
}

#[test]
fn protecting_schools_keeps_schools() {
    let base = simulate(&Input::default());
    let prot = simulate(&Input { school_protection: 0.9, ..Default::default() });
    assert!(prot.rows.last().unwrap().schools > base.rows.last().unwrap().schools);
}

#[test]
fn higher_fertility_raises_population() {
    let low = simulate(&Input { tfr: 1.4, ..Default::default() });
    let high = simulate(&Input { tfr: 2.1, ..Default::default() });
    assert!(high.rows.last().unwrap().pop > low.rows.last().unwrap().pop + 500_000.0);
}

#[test]
fn extinction_is_monotone_in_baseline() {
    let out = simulate(&Input::default());
    for w in out.rows.windows(2) {
        assert!(w[1].empty >= w[0].empty - 0.5, "empty fell {} -> {}", w[0].empty, w[1].empty);
    }
    assert_eq!(out.rows[0].year, START_YEAR);
}

#[test]
fn deterministic() {
    let a = simulate(&Input::default());
    let b = simulate(&Input::default());
    assert_eq!(a.rows.last().unwrap().pop, b.rows.last().unwrap().pop);
    assert_eq!(a.rows.last().unwrap().empty, b.rows.last().unwrap().empty);
}

#[test]
fn stochastic_seed_reproducible_and_integer() {
    let inp = Input { stochastic: true, seed: 42, ..Default::default() };
    let a = simulate(&inp);
    let b = simulate(&inp);
    assert_eq!(a.rows.last().unwrap().empty, b.rows.last().unwrap().empty);
    // Different seed, (almost surely) different extinction count.
    let c = simulate(&Input { seed: 43, ..inp });
    assert!(c.rows.last().unwrap().empty != a.rows.last().unwrap().empty
        || c.rows.last().unwrap().pop != a.rows.last().unwrap().pop);
    // Small settlements hold whole people.
    for (i, st) in a.settlements.iter().enumerate() {
        let pop2030 = a.history[i * bulgaria_depop::YEARS + 5];
        if st.pop2024 < 150.0 && pop2030 < 150.0 {
            assert_eq!(pop2030, pop2030.round(), "{} pop2030 {pop2030}", st.name_bg);
        }
    }
}

#[test]
fn ensemble_extinction_probabilities_sane() {
    let ens = bulgaria_depop::ensemble(&Input::default(), 4);
    assert_eq!(ens.runs, 4);
    for &(p50, p00, _, _) in &ens.places {
        assert!((0.0..=1.0).contains(&p50) && (0.0..=1.0).contains(&p00));
        assert!(p00 >= p50 - 0.26, "extinction prob should not fall much: {p50} -> {p00}");
    }
    // Ensemble mean empty count in 2050 exceeds the deterministic count:
    // fractional cohorts cannot die out and fractional in-migration always
    // arrives, so the deterministic model understates extinction. The gap
    // is the finding, bounded here as a sanity check.
    let det = simulate(&Input::default());
    let mean_empty_2050 = ens.years[25].1;
    assert!(mean_empty_2050 > det.rows[25].empty
        && mean_empty_2050 < det.rows[25].empty + 250.0,
        "ensemble {mean_empty_2050} vs deterministic {}", det.rows[25].empty);
}

#[test]
fn fiscal_levers_bite() {
    let base_inp = Input::default();
    let out = simulate(&base_inp);
    let base = bulgaria_depop::fiscal_series(&out, &base_inp);
    // 2025 anchors in the NOI ballpark.
    assert!((base[0].pensioners - 2_059_800.0).abs() < 90_000.0);
    assert!((base[0].spending_pct_gdp - 11.2).abs() < 0.7);
    // Retiring 3 years later: fewer pensioners, smaller deficit.
    let later = bulgaria_depop::fiscal_series(&out,
        &Input { retire_shift: 3.0, ..base_inp });
    assert!(later[25].pensioners < base[25].pensioners - 100_000.0);
    assert!(later[25].deficit_pct_gdp < base[25].deficit_pct_gdp - 0.5);
    // Full wage indexation raises replacement and spending vs Swiss rule.
    let full = bulgaria_depop::fiscal_series(&out,
        &Input { indexation: 1.0, ..base_inp });
    assert!(full[25].replacement > base[25].replacement + 0.03);
    assert!(full[25].spending_pct_gdp > base[25].spending_pct_gdp);
    // Contribution rate at the required level balances the system.
    let balanced = bulgaria_depop::fiscal_series(&out,
        &Input { contrib_rate: base[25].required_rate, ..base_inp });
    assert!(balanced[25].deficit_pct_gdp.abs() < 0.05);
}

#[test]
fn second_pillar_dynamics() {
    let base_inp = Input::default();
    let out = simulate(&base_inp);
    let base = bulgaria_depop::fiscal_series(&out, &base_inp);
    // FSC anchors end-2025.
    assert!((base[0].assets_pct_gdp - 12.6).abs() < 1.2);
    assert!((base[0].pillar2_inflow_pct_gdp - 1.35).abs() < 0.35);
    // Assets accumulate for decades.
    assert!(base[25].assets_pct_gdp > 30.0, "2050 assets {}", base[25].assets_pct_gdp);
    // Higher returns (multifund) raise total replacement and assets.
    let multi = bulgaria_depop::fiscal_series(&out,
        &Input { fund_return: 0.045, ..base_inp });
    assert!(multi[35].total_replacement > base[35].total_replacement + 0.02);
    assert!(multi[35].assets_pct_gdp > base[35].assets_pct_gdp);
    // Abolishing pillar 2: assets transfer to NOI, debt drops, but NOI
    // spending rises later as the statutory reduction unwinds.
    let abolish = bulgaria_depop::fiscal_series(&out,
        &Input { optout: 1.0, pillar2_rate: 0.0, contrib_rate: 0.248, ..base_inp });
    assert!(abolish[5].assets_pct_gdp < 1.0);
    assert!(abolish[5].debt_pct_gdp < base[5].debt_pct_gdp);
    assert!(abolish[50].spending_pct_gdp > base[50].spending_pct_gdp);
    // Raising pillar 2 to 8% (diverted from NOI) cuts NOI spending later.
    let bigger = bulgaria_depop::fiscal_series(&out,
        &Input { pillar2_rate: 0.08, contrib_rate: 0.168, ..base_inp });
    assert!(bigger[50].spending_pct_gdp < base[50].spending_pct_gdp);
    assert!(bigger[50].total_replacement > base[50].total_replacement);
}

#[test]
fn targeting_classifies_municipalities() {
    let reports = bulgaria_depop::targeting(&Input::default());
    assert_eq!(reports.len(), 265);
    let count = |c: &str| reports.iter().filter(|r| r.class == c).count();
    assert!(count("safe") >= 10 && count("savable") >= 50);
    assert!(count("critical") >= 1 && count("critical") <= 30);
    // Intervention never increases total empty settlements by 2100.
    let base_empty: usize = reports.iter().map(|r| r.empty2100_base).sum();
    let l2_empty: usize = reports.iter().map(|r| r.empty2100_l2).sum();
    assert!(l2_empty < base_empty, "{l2_empty} vs {base_empty}");
    // Top savable municipality avoids a meaningful number of extinctions.
    let top = &reports[0];
    assert_eq!(top.class, "savable");
    assert!(top.empty2100_base - top.empty2100_l2 >= 10);
}
