//! Example plugin: numbers the flowchart steps of the page top-to-bottom, left-to-right
//! ("1. Recibir pedido"…). Shows the plugin ABI: `alloc`, `run(ptr, len) -> ptr<<32 | len`,
//! JSON in (page, shapes, selection, params), JSON out (commands).

use serde_json::{Value, json};

#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: i32) -> i32 {
    let mut v = Vec::<u8>::with_capacity(len.max(0) as usize);
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p as i32
}

fn answer(v: &Value) -> i64 {
    let bytes = v.to_string().into_bytes().into_boxed_slice();
    let len = bytes.len() as i64;
    let ptr = Box::into_raw(bytes) as *mut u8 as i64;
    (ptr << 32) | len
}

#[unsafe(no_mangle)]
pub extern "C" fn run(ptr: i32, len: i32) -> i64 {
    // SAFETY: the host wrote `len` bytes at `ptr`, which `alloc` returned.
    let input = unsafe { std::slice::from_raw_parts(ptr as *const u8, len.max(0) as usize) };
    let Ok(v) = serde_json::from_slice::<Value>(input) else { return answer(&json!({"message": "bad input"})) };
    let roles = ["flow.process", "flow.decision", "flow.data", "flow.document", "flow.subprocess"];
    let mut steps: Vec<&Value> = v["shapes"]
        .as_array()
        .map(|a| a.iter().filter(|s| s["master"].as_str().is_some_and(|m| roles.contains(&m))).collect())
        .unwrap_or_default();
    // Reading order: rows from the top (y up), then left to right.
    steps.sort_by(|a, b| {
        let (ay, by) = (a["y"].as_f64().unwrap_or(0.0), b["y"].as_f64().unwrap_or(0.0));
        let row = (by - ay).abs() > 0.3;
        if row { by.total_cmp(&ay) } else { a["x"].as_f64().unwrap_or(0.0).total_cmp(&b["x"].as_f64().unwrap_or(0.0)) }
    });
    let commands: Vec<Value> = steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let text = s["text"].as_str().unwrap_or("");
            // Drop an earlier number so running twice is stable.
            let bare = match text.split_once(". ") {
                Some((n, rest)) if n.chars().all(|c| c.is_ascii_digit()) => rest,
                _ => text,
            };
            json!({"id": "shape.setText", "params": {"id": s["id"], "text": format!("{}. {bare}", i + 1)}})
        })
        .collect();
    let n = commands.len();
    answer(&json!({"commands": commands, "message": format!("{n} pasos numerados")}))
}
