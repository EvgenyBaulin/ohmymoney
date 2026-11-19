//! The shared vectors of CoreKit (`Fixtures/vectors/CoreKit/*.json`, written by the Swift core):
//! every topic file must be one this reader knows, and every case of it must come out the same.
//!
//! Until the vectors are in the repository the reader says so loudly and checks nothing; a topic
//! file it has no handler for fails, so a vector is never taken for checked when it was not.
#![allow(non_snake_case)]

use std::path::PathBuf;

use serde_json::Value;

type Handler = fn(&Value, &Value) -> Result<(), String>;

/// The topics this reader checks, by file name. A topic of the Swift vectors gets its handler
/// here when it lands.
const HANDLERS: &[(&str, Handler)] = &[];

fn vectors_folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../Fixtures/vectors/CoreKit")
}

#[test]
fn coreKitVectorsComeOutTheSame() {
    let folder = vectors_folder();
    let Ok(listing) = std::fs::read_dir(&folder) else {
        println!("SKIPPED: {} is missing — the CoreKit vectors are not checked", folder.display());
        return;
    };
    let mut files: Vec<PathBuf> = listing
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "{} holds no vectors", folder.display());
    let mut failures = Vec::new();
    for file in files {
        let topic = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let document: Value = match serde_json::from_str(&text) {
            Ok(document) => document,
            Err(error) => {
                failures.push(format!("{topic}: not JSON ({error})"));
                continue;
            }
        };
        if document["schemaVersion"] != 1 {
            failures.push(format!("{topic}: schemaVersion is not 1"));
            continue;
        }
        let Some((_, handler)) = HANDLERS.iter().find(|(name, _)| *name == topic) else {
            failures.push(format!("{topic}: no handler in the Rust reader — the topic is not checked"));
            continue;
        };
        let cases = document["cases"].as_array().cloned().unwrap_or_default();
        for (index, case) in cases.iter().enumerate() {
            if let Err(problem) = handler(&case["input"], &case["expected"]) {
                failures.push(format!("{topic}[{index}]: {problem}"));
            }
        }
    }
    assert!(failures.is_empty(), "vectors:\n{}", failures.join("\n"));
}
