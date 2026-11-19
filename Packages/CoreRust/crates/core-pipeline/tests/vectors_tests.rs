//! The shared vectors of CorePipeline (`Fixtures/vectors/CorePipeline/*.json`, written by the Swift
//! core): graphs of steps run, retried and run again; for every step of every run the sequence of
//! what happened to it, its value and why it failed or was skipped — worked out by the Rust
//! pipeline and compared byte for byte.
//!
//! A topic file this reader has no handler for fails, so a vector is never taken for checked when
//! it was not.
#![allow(non_snake_case)]

#[path = "../../../shared-tests/vectors.rs"]
mod vectors;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use core_kit::{FixedClock, Instant};
use core_pipeline::*;
use serde_json::{Value, json};

const HANDLERS: &[(&str, vectors::Handler)] = &[("graphs", graphs)];

#[test]
fn theCorePipelineVectorsAgreeByteForByte() {
    let folder = vectors::folder(env!("CARGO_MANIFEST_DIR"), "CorePipeline");
    match vectors::check_folder(folder, HANDLERS) {
        Ok(count) => println!("CorePipeline vectors: {count} topics, byte for byte"),
        Err(problems) => panic!("{problems}"),
    }
}

#[derive(Debug)]
struct VectorFailure;

impl std::fmt::Display for VectorFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VectorFailure")
    }
}

impl std::error::Error for VectorFailure {}

struct Node {
    id: String,
    depends_on: Vec<String>,
    behavior: String,
}

fn nodes(input: &Value) -> Result<Vec<Node>, String> {
    input["steps"]
        .as_array()
        .ok_or("no steps")?
        .iter()
        .map(|step| {
            Ok(Node {
                id: step["id"].as_str().ok_or("id")?.to_string(),
                depends_on: step["depends_on"]
                    .as_array()
                    .ok_or("depends_on")?
                    .iter()
                    .map(|d| d.as_str().map(str::to_string).ok_or("dependency".to_string()))
                    .collect::<Result<_, _>>()?,
                behavior: step["behavior"].as_str().ok_or("behavior")?.to_string(),
            })
        })
        .collect()
}

fn graphs(input: &Value) -> Result<Value, String> {
    let nodes = nodes(input)?;
    let calls: Arc<Mutex<HashMap<String, i64>>> = Arc::default();
    let steps: Vec<PipelineStep> = nodes
        .iter()
        .enumerate()
        .map(|(index, node)| {
            let (id, deps, behavior, calls) =
                (node.id.clone(), node.depends_on.clone(), node.behavior.clone(), calls.clone());
            let names: Vec<&str> = node.depends_on.iter().map(String::as_str).collect();
            PipelineStep::new(&node.id, &names, move |inputs, _| {
                let call = {
                    let mut counts = calls.lock().map_err(|_| VectorFailure)?;
                    let count = counts.entry(id.clone()).or_default();
                    *count += 1;
                    *count
                };
                if behavior == "fail" || (behavior == "flaky" && call == 1) {
                    return Err(VectorFailure.into());
                }
                let mut value = 1000 * (index as i64 + 1);
                for dep in &deps {
                    value += inputs.value::<i64>(dep)?;
                }
                Ok(value)
            })
        })
        .collect();
    let pipeline = ComputePipeline::with_clock(steps, Box::new(FixedClock::new(Instant::from_seconds(1_790_000_000))));
    let events = pipeline.events().ok_or("no events")?;
    pipeline.run(RunId(1));
    pipeline.idle();
    if let Some(retry) = input["retry"].as_str() {
        pipeline.retry(retry);
    }
    pipeline.idle();
    pipeline.run(RunId(2));
    pipeline.idle();
    pipeline.finish();
    drop(pipeline);
    let seen: Vec<PipelineEvent> = events.iter().collect();
    let runs: Vec<Value> = [RunId(1), RunId(2)]
        .iter()
        .map(|run| {
            let mine: Vec<&PipelineEvent> = seen.iter().filter(|e| e.run_id == *run).collect();
            let steps: Vec<Value> = nodes
                .iter()
                .map(|node| {
                    let events: Vec<&&PipelineEvent> = mine.iter().filter(|e| e.step_id.0 == node.id).collect();
                    let outcomes: Vec<String> = events
                        .iter()
                        .map(|e| match &e.outcome {
                            StepOutcome::Skipped { dependency_failed } => format!("skipped:{dependency_failed}"),
                            other => other.kind().raw_value().to_string(),
                        })
                        .collect();
                    let last = events.iter().rev().find(|e| e.outcome.is_final()).map(|e| &e.outcome);
                    let failure = match last {
                        Some(StepOutcome::Failed(why)) => json!(why.type_name),
                        _ => Value::Null,
                    };
                    let value = last.and_then(StepOutcome::value::<i64>).map_or(Value::Null, |v| json!(v));
                    json!({ "id": node.id, "outcomes": outcomes, "value": value, "failure": failure })
                })
                .collect();
            json!({ "run": run.0, "steps": steps })
        })
        .collect();
    Ok(json!(runs))
}
