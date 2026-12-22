//! Hand-written WASM exports: zero imports, no wasm-bindgen.
//! The browser calls `bg_sim(...)`, then reads `bg_len()` f64 values from
//! the returned pointer (layout: see `flatten` in lib.rs).

use crate::{flatten_fiscal, settlement_names_json, simulate, Input};

static mut BUFFER: Vec<f64> = Vec::new();

/// # Safety
/// Single-threaded WASM; the returned pointer is valid until the next call.
#[no_mangle]
pub extern "C" fn bg_sim(
    tfr: f64,
    mort_improvement: f64,
    net_migration: f64,
    internal_scale: f64,
    regional_jobs: f64,
    remote_work: f64,
    school_protection: f64,
    health_protection: f64,
    feedback: f64,
    seed: f64,
    stochastic: f64,
    retire_shift: f64,
    contrib_rate: f64,
    indexation: f64,
    wage_growth: f64,
    employment: f64,
    pillar2_rate: f64,
    fund_return: f64,
    optout: f64,
    training: f64,
    wf_emigration: f64,
    diaspora_cap: f64,
) -> *const f64 {
    let input = Input {
        tfr,
        mort_improvement,
        net_migration,
        internal_scale,
        regional_jobs,
        remote_work,
        school_protection,
        health_protection,
        feedback,
        stochastic: stochastic > 0.5,
        retire_shift,
        contrib_rate,
        indexation,
        wage_growth,
        employment,
        pillar2_rate,
        fund_return,
        optout,
        training,
        wf_emigration,
        diaspora_cap: diaspora_cap > 0.5,
        seed: if seed > 0.0 { seed as u64 } else { Input::default().seed },
    };
    let flat = flatten_fiscal(&simulate(&input), &input);
    unsafe {
        let buf = std::ptr::addr_of_mut!(BUFFER);
        *buf = flat;
        (*buf).as_ptr()
    }
}

#[no_mangle]
pub extern "C" fn bg_len() -> usize {
    unsafe { (*std::ptr::addr_of!(BUFFER)).len() }
}

static mut NAMES: Vec<u8> = Vec::new();

/// Settlement names JSON (roster order), UTF-8 bytes.
#[no_mangle]
pub extern "C" fn bg_names() -> *const u8 {
    unsafe {
        let buf = std::ptr::addr_of_mut!(NAMES);
        if (*buf).is_empty() {
            *buf = settlement_names_json().into_bytes();
        }
        (*buf).as_ptr()
    }
}

#[no_mangle]
pub extern "C" fn bg_names_len() -> usize {
    unsafe { (*std::ptr::addr_of!(NAMES)).len() }
}
