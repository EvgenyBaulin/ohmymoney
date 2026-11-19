//! The reader of the shared vectors (`Fixtures/vectors/<target>/*.json`, written by the Swift
//! core), for the tests of every crate: for every topic file the Rust core works out each case
//! from its input, the whole document is written the way the Swift side writes it
//! (`JSONSerialization` with `.prettyPrinted`, `.sortedKeys`, `.withoutEscapingSlashes`, then one
//! LF) and compared byte for byte. A test includes it with `#[path = …] mod vectors;`.
//!
//! A topic file this reader has no handler for fails, so a vector is never taken for checked
//! when it was not.
#![allow(dead_code)]

use std::path::PathBuf;

use serde_json::{Map, Value, json};

pub type Handler = fn(&Value) -> Result<Value, String>;

/// The folder of a target's vectors, from a crate of `Packages/CoreRust/crates`.
pub fn folder(manifest_dir: &str, target: &str) -> PathBuf {
    PathBuf::from(manifest_dir).join("../../../../Fixtures/vectors").join(target)
}

/// `JSONSerialization` with `.prettyPrinted` and `.sortedKeys`: two spaces a level, `" : "`
/// between a key and its value, slashes as they are.
pub fn apple_pretty(value: &Value, depth: usize, out: &mut String) {
    let pad = |depth: usize| "  ".repeat(depth);
    match value {
        Value::Object(map) => {
            if map.is_empty() {
                out.push_str("{\n\n");
                out.push_str(&pad(depth));
                out.push('}');
                return;
            }
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push_str("{\n");
            for (index, key) in keys.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                out.push_str(&serde_json::to_string(key).unwrap_or_default());
                out.push_str(" : ");
                apple_pretty(&map[*key], depth + 1, out);
                out.push_str(if index + 1 < keys.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(depth));
            out.push('}');
        }
        Value::Array(items) => {
            if items.is_empty() {
                out.push_str("[\n\n");
                out.push_str(&pad(depth));
                out.push(']');
                return;
            }
            out.push_str("[\n");
            for (index, item) in items.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                apple_pretty(item, depth + 1, out);
                out.push_str(if index + 1 < items.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(depth));
            out.push(']');
        }
        other => out.push_str(&serde_json::to_string(other).unwrap_or_default()),
    }
}

/// Where two byte strings first differ, as the Swift side reports it.
pub fn difference(expected: &[u8], actual: &[u8]) -> Option<String> {
    let offset = expected.iter().zip(actual).position(|(a, b)| a != b).unwrap_or(expected.len().min(actual.len()));
    if offset >= expected.len().max(actual.len()) {
        return None;
    }
    let line = expected[..offset.min(expected.len())].iter().filter(|b| **b == b'\n').count() + 1;
    let show = |bytes: &[u8]| bytes.get(offset).map(|b| b.to_string()).unwrap_or_else(|| "EOF".into());
    Some(format!("first difference at byte {offset} (line {line}): expected {}, got {}", show(expected), show(actual)))
}

/// One topic file: each case worked out and compared, then the whole document byte for byte.
pub fn check(topic: &str, bytes: &[u8], handler: Handler) -> Result<(), String> {
    let document: Value = serde_json::from_slice(bytes).map_err(|e| format!("not JSON ({e})"))?;
    if document["schemaVersion"] != 1 {
        return Err("schemaVersion is not 1".into());
    }
    let cases = document["cases"].as_array().ok_or("no cases")?;
    let mut worked = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let expected = handler(&case["input"]).map_err(|e| format!("[{index}]: {e}"))?;
        if expected != case["expected"] {
            return Err(format!("[{index}] input {}: expected {}, got {}", case["input"], case["expected"], expected));
        }
        let mut written = Map::new();
        written.insert("expected".into(), expected);
        written.insert("input".into(), case["input"].clone());
        worked.push(Value::Object(written));
    }
    let mut out = String::new();
    apple_pretty(&json!({ "cases": worked, "schemaVersion": 1 }), 0, &mut out);
    out.push('\n');
    match difference(bytes, out.as_bytes()) {
        Some(problem) => Err(format!("{topic}: {problem}")),
        None => Ok(()),
    }
}

/// Every topic of the folder, each with its handler; the number of topics checked. A missing
/// folder, an empty one or a topic without a handler fails.
pub fn check_folder(folder: PathBuf, handlers: &[(&str, Handler)]) -> Result<usize, String> {
    let listing = std::fs::read_dir(&folder).map_err(|e| format!("{} is missing: {e}", folder.display()))?;
    let mut files: Vec<PathBuf> = listing
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("{} holds no vectors", folder.display()));
    }
    let mut failures = Vec::new();
    let mut checked = 0;
    for file in files {
        let topic = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        let bytes = std::fs::read(&file).unwrap_or_default();
        let Some((_, handler)) = handlers.iter().find(|(name, _)| *name == topic) else {
            failures.push(format!("{topic}: no handler in the Rust reader — the topic is not checked"));
            continue;
        };
        match check(&topic, &bytes, *handler) {
            Ok(()) => checked += 1,
            Err(problem) => failures.push(format!("{topic}: {problem}")),
        }
    }
    if failures.is_empty() { Ok(checked) } else { Err(failures.join("\n")) }
}
