//! Desktop GUI: serves the embedded interactive UI on 127.0.0.1 and answers
//! /api/sim with the native Rust core. Fully offline, zero crates.
//! Closing this console window stops the simulator.

use bulgaria_depop::{settlement_names_json, simulate, to_json_input, Input};
use std::io::{Read, Write};
use std::net::TcpListener;

const UI: &str = include_str!("../ui.html");

fn query_param(query: &str, key: &str) -> Option<f64> {
    for pair in query.split('&') {
        let mut it = pair.splitn(2, '=');
        if it.next() == Some(key) {
            return it.next().and_then(|v| v.parse().ok());
        }
    }
    None
}

fn handle(mut stream: std::net::TcpStream) {
    let mut buf = [0u8; 8192];
    let n = match stream.read(&mut buf) {
        Ok(n) => n,
        Err(_) => return,
    };
    let req = String::from_utf8_lossy(&buf[..n]);
    let path = req
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .unwrap_or("/")
        .to_string();
    let (content_type, body) = if let Some(q) = path.strip_prefix("/api/sim?") {
        let g = |k: &str, d: f64| query_param(q, k).unwrap_or(d);
        let d = Input::default();
        let input = Input {
            tfr: g("tfr", d.tfr),
            mort_improvement: g("mort", d.mort_improvement),
            net_migration: g("net", d.net_migration),
            internal_scale: g("internal", d.internal_scale),
            regional_jobs: g("jobs", d.regional_jobs),
            remote_work: g("remote", d.remote_work),
            school_protection: g("school", d.school_protection),
            health_protection: g("health", d.health_protection),
            feedback: g("feedback", d.feedback),
            stochastic: g("stochastic", 0.0) > 0.5,
            retire_shift: g("retire", d.retire_shift),
            contrib_rate: g("contrib", d.contrib_rate),
            indexation: g("indexation", d.indexation),
            wage_growth: g("wage", d.wage_growth),
            employment: g("employment", d.employment),
            pillar2_rate: g("pillar2", d.pillar2_rate),
            fund_return: g("fundreturn", d.fund_return),
            optout: g("optout", d.optout),
            training: g("training", d.training),
            wf_emigration: g("wfemig", d.wf_emigration),
            diaspora_cap: g("diaspora", 0.0) > 0.5,
            seed: { let v = g("seed", 0.0); if v > 0.0 { v as u64 } else { d.seed } },
        };
        ("application/json", to_json_input(&simulate(&input), &input))
    } else if path == "/api/names" {
        ("application/json; charset=utf-8", settlement_names_json())
    } else if path == "/" || path.starts_with("/index") {
        ("text/html; charset=utf-8", UI.to_string())
    } else {
        ("text/plain", "not found".to_string())
    };
    let status = if body == "not found" { "404 Not Found" } else { "200 OK" };
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.write_all(resp.as_bytes());
}

fn open_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let no_open = args.iter().any(|a| a == "--no-open");
    let mut port: u16 = 8771;
    for w in args.windows(2) {
        if w[0] == "--port" {
            port = w[1].parse().unwrap_or(8771);
        }
    }
    let mut listener = None;
    for p in port..port + 30 {
        if let Ok(l) = TcpListener::bind(("127.0.0.1", p)) {
            port = p;
            listener = Some(l);
            break;
        }
    }
    let listener = listener.expect("could not bind a local port");
    let url = format!("http://127.0.0.1:{port}/");
    println!("Bulgarian depopulation simulator (Rust core, offline)");
    println!("Open {url}  — close this window to stop.");
    if !no_open {
        open_browser(&url);
    }
    for stream in listener.incoming() {
        if let Ok(s) = stream {
            std::thread::spawn(move || handle(s));
        }
    }
}
