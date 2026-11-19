//! The calculation pipeline of the OhMyMoney core: the steps of one run (rates, aggregates,
//! statuses, the model, the forecast, advice) as a graph, runs that never overlap, a failed step
//! that only skips what depends on it, and «Повторить» inside the live run. A port of the Swift
//! target `CorePipeline`, with threads where Swift has an actor and tasks.
//!
//! Nothing here is unsafe.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod compute_pipeline;
pub mod pipeline_types;

pub use compute_pipeline::ComputePipeline;
pub use pipeline_types::{
    CancelToken, CancellationError, PipelineError, PipelineEvent, PipelineInputs, PipelineStep, RunId, StepError,
    StepFailure, StepId, StepOutcome, StepOutcomeKind, StepValue, StepWork,
};
