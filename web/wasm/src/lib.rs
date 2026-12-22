//! cobmigrate in the browser, with no bindings generator: plain `extern "C"`
//! functions over linear memory, as cobfront's playground does it.
//!
//! JavaScript calls `cm_alloc(n)`, writes a JSON request there, calls
//! `cm_run(ptr, n)`, and reads `cm_out_len()` bytes of JSON at `cm_out_ptr()`.
//!
//! Request: `{"source": "...", "strict": bool, "review": bool}`, or
//! `{"catalog": true}` for the rules.

use cobmigrate::{diff, fix, scan, Options};
use serde_json::{json, Value};

static mut OUT: Vec<u8> = Vec::new();

#[no_mangle]
pub extern "C" fn cm_alloc(n: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(n.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[no_mangle]
pub extern "C" fn cm_out_ptr() -> *const u8 {
    unsafe { (*std::ptr::addr_of!(OUT)).as_ptr() }
}

#[no_mangle]
pub extern "C" fn cm_out_len() -> usize {
    unsafe { (*std::ptr::addr_of!(OUT)).len() }
}

/// Runs one request.
///
/// # Safety
/// `p` came from `cm_alloc(n)` and holds `n` bytes. The buffer is taken over.
#[no_mangle]
pub unsafe extern "C" fn cm_run(p: *mut u8, n: usize) {
    let bytes = Vec::from_raw_parts(p, n, n.max(1));
    let reply = match serde_json::from_slice::<Value>(&bytes) {
        Ok(req) => run(&req),
        Err(e) => json!({ "error": e.to_string() }),
    };
    *std::ptr::addr_of_mut!(OUT) = serde_json::to_vec(&reply).unwrap_or_default();
}

fn run(req: &Value) -> Value {
    if req["catalog"] == true {
        return json!({ "version": env!("CARGO_PKG_VERSION"), "rules": cobmigrate::catalog::RULES });
    }
    let source = req["source"].as_str().unwrap_or("");
    let opts = Options {
        strict: req["strict"] == true,
        ..Default::default()
    };
    let none = |_: &str| None;
    let report = scan(source, &none, &opts);
    let fixed = fix(source, &none, &opts, req["review"] == true);
    let left = scan(&fixed.text, &none, &opts).findings.len();
    let lines: Vec<Value> = diff::lines(source, &fixed.text)
        .iter()
        .map(|(o, l)| json!([o.to_string(), l]))
        .collect();
    json!({ "report": report, "fixed": fixed.text, "applied": fixed.applied, "left": left, "diff": lines })
}
