use bulgaria_depop::{ensemble, fiscal_series, parse_scenario_code, simulate, targeting, validate, workforce_series, Input, DISTRICTS, END_YEAR, START_YEAR, YEARS};

fn fmt(n: f64) -> String {
    let s = format!("{}", n.round() as i64);
    let (sign, digits) = if let Some(d) = s.strip_prefix('-') { ("-", d) } else { ("", &s[..]) };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 { out.push(','); }
        out.push(c);
    }
    format!("{sign}{out}")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("run");
    match cmd {
        "validate" => {
            let anchors = validate();
            let passed = anchors.iter().filter(|a| a.pass()).count();
            println!("Validation anchors (NSI end-2025 unless noted)  {passed}/{} pass", anchors.len());
            for a in &anchors {
                println!("  {:<44} model {:>12.2}{}   observed {:>12.2}{}   {}",
                    a.name, a.model, a.unit, a.observed, a.unit,
                    if a.pass() { "PASS" } else { "MISS" });
            }
        }
        "scenarios" => {
            println!("{:<12} {:>10} {:>10} {:>10} {:>8} {:>8} {:>8} {:>8}",
                "scenario", "2050", "2075", "2100", "empty50", "empty00", "school00", "65+ 2100");
            for name in Input::PRESETS {
                let out = simulate(&Input::preset(name).unwrap());
                let at = |y: i32| &out.rows[(y - START_YEAR) as usize];
                println!("{:<12} {:>10} {:>10} {:>10} {:>8.0} {:>8.0} {:>8.0} {:>7.1}%",
                    name, fmt(at(2050).pop), fmt(at(2075).pop), fmt(at(2100).pop),
                    at(2050).empty, at(2100).empty, at(2100).schools, 100.0 * at(2100).share_65);
            }
        }
        "place" => {
            // bg-depop place <name|ekatte> [scenario]
            let query = args.get(1).map(|s| s.to_lowercase()).unwrap_or_default();
            let scen = args.get(2).map(|s| s.as_str()).unwrap_or("baseline");
            let inp = Input::preset(scen).unwrap_or_default();
            let out = simulate(&inp);
            let mut found = 0;
            for (i, st) in out.settlements.iter().enumerate() {
                if st.name_bg.to_lowercase() == query || st.name_en.to_lowercase() == query
                    || st.ekatte.to_string() == query {
                    found += 1;
                    let at = |y: i32| out.history[i * YEARS + (y - START_YEAR) as usize];
                    println!("{} ({}) EKATTE {:05}, общ. {}, обл. {} — pop 2024 {}, 2025 {}",
                        st.name_bg, st.name_en, st.ekatte, st.municipality,
                        DISTRICTS[st.district].0, fmt(st.pop2024), fmt(at(2025)));
                    println!("  scenario '{scen}': 2030 {} · 2050 {} · 2075 {} · 2100 {}{}",
                        fmt(at(2030)), fmt(at(2050)), fmt(at(2075)), fmt(at(2100)),
                        if st.extinct_year > START_YEAR {
                            format!(" · empties in {}", st.extinct_year)
                        } else if st.extinct_year == START_YEAR {
                            " · already empty in 2025".to_string()
                        } else { String::new() });
                }
            }
            if found == 0 { eprintln!("no settlement named '{query}' (try Bulgarian or English name, or EKATTE code)"); }
        }
        "ensemble" => {
            // bg-depop ensemble [scenario] [runs]
            let scen = args.get(1).map(|s| s.as_str()).unwrap_or("baseline");
            let runs: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(32);
            let inp = Input::preset(scen).unwrap_or_default();
            let ens = ensemble(&inp, runs);
            println!("Stochastic ensemble '{scen}', {runs} runs (settlements <200 people are integer-valued with binomial/Poisson events)");
            println!("{:>6} {:>11} {:>22} {:>9}", "year", "pop mean", "empty mean [p10-p90]", "<50 mean");
            for (yi, (pop, empty, p10, p90, under50)) in ens.years.iter().enumerate() {
                let year = START_YEAR + yi as i32;
                if year % 10 == 0 || year == END_YEAR {
                    println!("{:>6} {:>11} {:>10.0} [{:.0}-{:.0}] {:>9.0}",
                        year, fmt(*pop), empty, p10, p90, under50);
                }
            }
            let risk50 = ens.places.iter().filter(|p| p.0 > 0.5).count();
            let risk00 = ens.places.iter().filter(|p| p.1 > 0.5).count();
            println!("settlements more likely empty than not: {risk50} by 2050, {risk00} by 2100");
            let mut named: Vec<usize> = (0..ens.places.len())
                .filter(|&i| ens.settlements[i].pop2024 >= 10.0 && ens.places[i].0 > 0.05)
                .collect();
            named.sort_by(|&a, &b| ens.places[b].0.partial_cmp(&ens.places[a].0)
                .unwrap_or(std::cmp::Ordering::Equal));
            println!("highest extinction risk by 2050 (places with 10+ people in 2024):");
            for &i in named.iter().take(15) {
                let st = &ens.settlements[i];
                println!("  {:<24} общ. {:<18} обл. {:<16} P(empty 2050) {:.0}%  P(2100) {:.0}%  mean pop 2050 {:.1}",
                    st.name_bg, st.municipality, DISTRICTS[st.district].0,
                    100.0 * ens.places[i].0, 100.0 * ens.places[i].1, ens.places[i].3);
            }
        }
        "fiscal" => {
            let scen = args.get(1).map(|s| s.as_str()).unwrap_or("baseline");
            let inp = Input::preset(scen).unwrap_or_default();
            let out = simulate(&inp);
            let fiscal = fiscal_series(&out, &inp);
            println!("Pension/fiscal module '{scen}' (NOI 2025 anchors: 2.06M pensioners, 2.85M insured, spending 11.2% GDP)");
            println!("{:>6} {:>10} {:>10} {:>7} {:>9} {:>9} {:>8} {:>9} {:>9} {:>9} {:>8}",
                "year", "pensioners", "insured", "ratio", "spend%GDP", "deficit%GDP", "replac.", "req.rate", "debt%GDP", "UPF%GDP", "tot.repl");
            for (yi, f) in fiscal.iter().enumerate() {
                let year = START_YEAR + yi as i32;
                if year % 5 == 0 || year == END_YEAR {
                    println!("{:>6} {:>10} {:>10} {:>7.2} {:>8.1}% {:>8.1}% {:>7.0}% {:>8.1}% {:>8.0}% {:>8.0}% {:>7.0}%",
                        year, fmt(f.pensioners), fmt(f.contributors), f.support_ratio,
                        f.spending_pct_gdp, f.deficit_pct_gdp, 100.0 * f.replacement,
                        100.0 * f.required_rate, f.debt_pct_gdp, f.assets_pct_gdp,
                        100.0 * f.total_replacement);
                }
            }
        }
        "targeting" => {
            let scen = args.get(1).map(|s| s.as_str()).unwrap_or("baseline");
            let inp = Input::preset(scen).unwrap_or_default();
            let reports = targeting(&inp);
            let count = |c: &str| reports.iter().filter(|r| r.class == c).count();
            println!("Municipality targeting '{scen}': {} municipalities — safe {}, savable {}, declining {}, critical {}",
                reports.len(), count("safe"), count("savable"), count("declining"), count("critical"));
            println!("Intervention ladder L1: jobs 50%, remote 40%, school/clinic protection 90%. L2: all 100%.");
            println!("{:>4} {:<22} {:<18} {:>9} {:>9} {:>9} {:>11} {:>11}",
                "#", "municipality", "district", "pop2025", "pop2050", "pop2050L1", "empty2100", "empty2100L2");
            for (i, r) in reports.iter().filter(|r| r.class == "savable").take(25).enumerate() {
                println!("{:>4} {:<22} {:<18} {:>9} {:>9} {:>9} {:>11} {:>11}",
                    i + 1, r.municipality, DISTRICTS[r.district].0,
                    fmt(r.pop2025), fmt(r.pop2050_base), fmt(r.pop2050_l1),
                    r.empty2100_base, r.empty2100_l2);
            }
            println!("\nMost critical (empty share 2100 even under L2):");
            let mut crit: Vec<_> = reports.iter().filter(|r| r.class == "critical").collect();
            crit.sort_by(|a, b| (b.empty2100_l2 as f64 / b.settlements as f64)
                .partial_cmp(&(a.empty2100_l2 as f64 / a.settlements as f64)).unwrap());
            for r in crit.iter().take(10) {
                println!("  {:<22} {:<18} pop2025 {:>8}  empty2100 {}/{} settlements",
                    r.municipality, DISTRICTS[r.district].0, fmt(r.pop2025),
                    r.empty2100_l2, r.settlements);
            }
        }
        "scenario" => {
            // bg-depop scenario <v1:...> — same code as browser share links
            let code = args.get(1).map(|s| s.as_str()).unwrap_or("");
            let Some(inp) = parse_scenario_code(code) else {
                eprintln!("usage: bg-depop scenario 'v1:tfr=1.72,net=-2,...' (copy from the web share link)");
                return;
            };
            let out = simulate(&inp);
            let at = |y: i32| &out.rows[(y - START_YEAR) as usize];
            println!("scenario {code}");
            for y in [2025, 2050, 2075, 2100] {
                let r = at(y);
                println!("  {y}: pop {} · empty {:.0} · 1-49 {:.0} · schools {:.0} · 65+ {:.1}%",
                    fmt(r.pop), r.empty, r.under_50, r.schools, 100.0 * r.share_65);
            }
        }
        "workforce" => {
            let name = args.get(1).map(|s| s.as_str()).unwrap_or("baseline");
            let inp = Input::preset(name).unwrap_or_default();
            let out = simulate(&inp);
            let wf = workforce_series(&out, &inp);
            println!("Health & education workforce '{name}' (gap = stock vs need-indexed demand, 2025 = 0)");
            println!("{:>6} {:>9} {:>7} {:>9} {:>7} {:>9} {:>7} {:>8} {:>8}",
                "year", "doctors", "gap%", "nurses", "gap%", "teachers", "gap%", "nurse/dr", "pupil/t");
            for y in [2025, 2030, 2040, 2050, 2075, 2100] {
                let w = &wf[(y - START_YEAR) as usize];
                println!("{:>6} {:>9} {:>6.1}% {:>9} {:>6.1}% {:>9} {:>6.1}% {:>8.2} {:>8.1}",
                    y, fmt(w.doctors), 100.0 * w.doctor_gap, fmt(w.nurses),
                    100.0 * w.nurse_gap, fmt(w.teachers), 100.0 * w.teacher_gap,
                    w.nurses_per_doctor, w.pupils_per_teacher);
            }
            let w50 = &wf[(2050 - START_YEAR) as usize];
            println!("aged 55+ in 2050: doctors {:.0}%, nurses {:.0}%, teachers {:.0}%",
                100.0 * w50.doctors_55, 100.0 * w50.nurses_55, 100.0 * w50.teachers_55);
        }
        "diaspora" => {
            // bg-depop diaspora [scenario] [cap]
            let name = args.get(1).map(|s| s.as_str()).unwrap_or("baseline");
            let mut inp = Input::preset(name).unwrap_or_default();
            if args.get(2).map(|s| s.as_str()) == Some("cap") { inp.diaspora_cap = true; }
            let out = simulate(&inp);
            println!("Diaspora '{name}'{} — UN DESA 2024 stock 1,252,234 (Türkiye 348,052)",
                if inp.diaspora_cap { " with return cap ON" } else { " (cap off, shadow pool)" });
            println!("{:>6} {:>10} {:>10} {:>10} {:>10} {:>10} {:>10}",
                "year", "pool EU+", "pool TR", "returnees", "capacity", "net eff", "pop");
            for y in [2025, 2030, 2040, 2050, 2075, 2100] {
                let d = &out.diaspora[(y - START_YEAR) as usize];
                println!("{:>6} {:>10} {:>10} {:>10} {:>10} {:>10} {:>10}",
                    y, fmt(d[0]), fmt(d[1]), fmt(d[2]), fmt(d[3]), fmt(d[4]),
                    fmt(out.rows[(y - START_YEAR) as usize].pop));
            }
        }
        "csv" => {
            let name = args.get(1).map(|s| s.as_str()).unwrap_or("baseline");
            let inp = Input::preset(name).unwrap_or_default();
            let out = simulate(&inp);
            println!("year,pop,urban,rural,births,deaths,net_mig,mean_age,share65,share_u15,old_dep,empty,under50,schools,clinics,hospitals");
            for r in &out.rows {
                println!("{},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:.2},{:.4},{:.4},{:.1},{:.0},{:.0},{:.0},{:.0},{:.0}",
                    r.year, r.pop, r.urban, r.rural, r.births, r.deaths, r.net_mig,
                    r.mean_age, r.share_65, r.share_u15, r.old_dep, r.empty, r.under_50,
                    r.schools, r.clinics, r.hospitals);
            }
        }
        _ => {
            let name = if cmd == "run" { args.get(1).map(|s| s.as_str()).unwrap_or("baseline") } else { cmd };
            let inp = Input::preset(name).unwrap_or_else(|| {
                eprintln!("unknown scenario '{name}', using baseline. Try: {}", Input::PRESETS.join(", "));
                Input::default()
            });
            let out = simulate(&inp);
            println!("Bulgarian depopulation simulator — scenario '{name}' ({START_YEAR}-{END_YEAR})");
            println!("{:>6} {:>11} {:>9} {:>9} {:>7} {:>7} {:>6} {:>6} {:>7} {:>7}",
                "year", "pop", "births", "deaths", "empty", "<50", "school", "clinic", "hosp", "65+");
            for r in &out.rows {
                if r.year % 5 == 0 || r.year == END_YEAR {
                    println!("{:>6} {:>11} {:>9} {:>9} {:>7.0} {:>7.0} {:>6.0} {:>6.0} {:>7.0} {:>6.1}%",
                        r.year, fmt(r.pop), fmt(r.births), fmt(r.deaths), r.empty,
                        r.under_50, r.schools, r.clinics, r.hospitals, 100.0 * r.share_65);
                }
            }
            println!("conservation leak max {:.1} persons/yr (extinction snap only)", out.conservation_error);
        }
    }
}
