//! The values a run of the pipeline is made of: run and step names, what a step receives and
//! returns, how it ended, and the events that report it.

use std::any::{Any, TypeId};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use core_kit::Instant;

/// The number of one full run. The caller creates it — the app does so on the main thread,
/// where ⌘R is pressed — and ids only grow. Two calls made in order on the main thread can
/// still reach the pipeline in the opposite order, so the pipeline ignores an id that is not
/// newer than the last one it accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RunId(pub u64);

impl RunId {
    pub const FIRST: RunId = RunId(1);

    pub fn next(self) -> RunId {
        RunId(self.0.wrapping_add(1))
    }
}

impl fmt::Display for RunId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "run {}", self.0)
    }
}

/// The name of one step: «rates», «data», «forecast». Plain strings, so the app names its steps
/// without the core knowing them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StepId(pub String);

impl StepId {
    pub fn new(name: &str) -> StepId {
        StepId(name.to_string())
    }
}

impl From<&str> for StepId {
    fn from(name: &str) -> Self {
        StepId::new(name)
    }
}

impl fmt::Display for StepId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipelineError {
    /// A step asked for the result of a step it does not depend on, or of one that gave a value
    /// of another type.
    MissingInput(StepId),
}

impl fmt::Display for PipelineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PipelineError::MissingInput(step) => write!(f, "missingInput({step})"),
        }
    }
}

impl std::error::Error for PipelineError {}

/// What a step returned: any value, shared by the steps that depend on it.
pub type StepValue = Arc<dyn Any + Send + Sync>;

/// What a step receives: the run it belongs to and the results of the steps it depends on.
#[derive(Clone)]
pub struct PipelineInputs {
    pub run_id: RunId,
    values: HashMap<StepId, StepValue>,
}

impl PipelineInputs {
    pub fn new(run_id: RunId, values: HashMap<StepId, StepValue>) -> PipelineInputs {
        PipelineInputs { run_id, values }
    }

    /// The result of `step`, when this step depends on it and it is a `T`.
    pub fn value<T: Clone + 'static>(&self, step: &str) -> Result<T, PipelineError> {
        self.values
            .get(&StepId::new(step))
            .and_then(|value| value.downcast_ref::<T>())
            .cloned()
            .ok_or_else(|| PipelineError::MissingInput(StepId::new(step)))
    }

    pub fn step_ids(&self) -> HashSet<StepId> {
        self.values.keys().cloned().collect()
    }
}

impl fmt::Debug for PipelineInputs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PipelineInputs").field("run_id", &self.run_id).field("steps", &self.step_ids()).finish()
    }
}

/// How a step learns that its run was cancelled — by a newer run, a retry or `cancel()`. A step
/// asks `is_cancelled` between pieces of work, or has `on_cancel` wake it where it waits; a step
/// that does neither finishes, and its result is dropped.
#[derive(Clone, Default)]
pub struct CancelToken(Arc<TokenState>);

#[derive(Default)]
struct TokenState {
    cancelled: AtomicBool,
    handlers: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
}

impl CancelToken {
    pub fn new() -> CancelToken {
        CancelToken::default()
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::SeqCst)
    }

    /// Cancels, and runs every handler once. Cancelling again does nothing.
    pub fn cancel(&self) {
        if self.0.cancelled.swap(true, Ordering::SeqCst) {
            return;
        }
        let handlers = std::mem::take(&mut *self.0.handlers.lock().unwrap_or_else(PoisonError::into_inner));
        for handler in handlers {
            handler();
        }
    }

    /// Runs `handler` when the token is cancelled — at once if it already is.
    pub fn on_cancel(&self, handler: impl FnOnce() + Send + 'static) {
        let mut handlers = self.0.handlers.lock().unwrap_or_else(PoisonError::into_inner);
        if self.is_cancelled() {
            drop(handlers);
            handler();
        } else {
            handlers.push(Box::new(handler));
        }
    }
}

impl fmt::Debug for CancelToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("CancelToken").field(&self.is_cancelled()).finish()
    }
}

/// The error a step throws when it stops because its run was cancelled: it ends as `cancelled`,
/// not as `failed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CancellationError;

impl fmt::Display for CancellationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CancellationError")
    }
}

impl std::error::Error for CancellationError {}

/// Why a step stopped: the name of its error type, its description, and whether it was the
/// cancellation of its run. Any error converts to it with `?`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepError {
    pub type_name: String,
    pub message: String,
    pub is_cancellation: bool,
}

impl StepError {
    pub fn cancelled() -> StepError {
        StepError::from(CancellationError)
    }
}

impl<E: std::error::Error + Send + Sync + 'static> From<E> for StepError {
    fn from(error: E) -> Self {
        StepError {
            type_name: short_type_name(std::any::type_name::<E>()),
            message: format!("{error:?}"),
            is_cancellation: TypeId::of::<E>() == TypeId::of::<CancellationError>(),
        }
    }
}

/// The name of a type without its path and parameters, as Swift's `String(describing:)` names it:
/// `a::b::Failure<T>` is `Failure`.
fn short_type_name(full: &str) -> String {
    let bare = full.split('<').next().unwrap_or(full);
    bare.rsplit("::").next().unwrap_or(bare).to_string()
}

/// One node of the graph. A step without dependencies starts as soon as the run starts; a step
/// with dependencies starts as soon as all of them have succeeded, without waiting for the steps
/// it does not depend on. The work runs on a thread of its own.
pub type StepWork = Arc<dyn Fn(&PipelineInputs, &CancelToken) -> Result<StepValue, StepError> + Send + Sync>;

#[derive(Clone)]
pub struct PipelineStep {
    pub id: StepId,
    pub depends_on: Vec<StepId>,
    pub run: StepWork,
}

impl PipelineStep {
    pub fn new<T, F>(id: &str, depends_on: &[&str], work: F) -> PipelineStep
    where
        T: Any + Send + Sync,
        F: Fn(&PipelineInputs, &CancelToken) -> Result<T, StepError> + Send + Sync + 'static,
    {
        PipelineStep {
            id: StepId::new(id),
            depends_on: depends_on.iter().map(|name| StepId::new(name)).collect(),
            run: Arc::new(move |inputs, token| work(inputs, token).map(|value| Arc::new(value) as StepValue)),
        }
    }
}

impl fmt::Debug for PipelineStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PipelineStep").field("id", &self.id).field("depends_on", &self.depends_on).finish()
    }
}

/// Why a step failed, without the error value itself: a type name and a description are what
/// the app shows and logs (never amounts or names — the steps throw their own error types,
/// whose descriptions carry none).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StepFailure {
    pub type_name: String,
    pub message: String,
}

impl StepFailure {
    pub fn new(type_name: &str, message: &str) -> StepFailure {
        StepFailure { type_name: type_name.to_string(), message: message.to_string() }
    }
}

impl From<&StepError> for StepFailure {
    fn from(error: &StepError) -> Self {
        StepFailure { type_name: error.type_name.clone(), message: error.message.clone() }
    }
}

impl fmt::Display for StepFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.type_name)
    }
}

/// What happened to one step of one run.
#[derive(Clone)]
pub enum StepOutcome {
    Running,
    Succeeded(StepValue),
    Failed(StepFailure),
    /// A step it depends on failed, was skipped or was cancelled, so it never started.
    Skipped {
        dependency_failed: StepId,
    },
    /// The run was cancelled — by a newer run or by `cancel()` — before the step finished.
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StepOutcomeKind {
    Running,
    Succeeded,
    Failed,
    Skipped,
    Cancelled,
}

impl StepOutcomeKind {
    pub fn raw_value(self) -> &'static str {
        match self {
            StepOutcomeKind::Running => "running",
            StepOutcomeKind::Succeeded => "succeeded",
            StepOutcomeKind::Failed => "failed",
            StepOutcomeKind::Skipped => "skipped",
            StepOutcomeKind::Cancelled => "cancelled",
        }
    }
}

impl StepOutcome {
    pub fn kind(&self) -> StepOutcomeKind {
        match self {
            StepOutcome::Running => StepOutcomeKind::Running,
            StepOutcome::Succeeded(_) => StepOutcomeKind::Succeeded,
            StepOutcome::Failed(_) => StepOutcomeKind::Failed,
            StepOutcome::Skipped { .. } => StepOutcomeKind::Skipped,
            StepOutcome::Cancelled => StepOutcomeKind::Cancelled,
        }
    }

    /// `running` is the only outcome that is followed by another one for the same step.
    pub fn is_final(&self) -> bool {
        self.kind() != StepOutcomeKind::Running
    }

    pub fn value<T: Clone + 'static>(&self) -> Option<T> {
        match self {
            StepOutcome::Succeeded(value) => value.downcast_ref::<T>().cloned(),
            _ => None,
        }
    }
}

impl fmt::Debug for StepOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StepOutcome::Failed(failure) => write!(f, "failed({failure})"),
            StepOutcome::Skipped { dependency_failed } => write!(f, "skipped({dependency_failed})"),
            other => f.write_str(other.kind().raw_value()),
        }
    }
}

#[derive(Clone)]
pub struct PipelineEvent {
    pub run_id: RunId,
    pub step_id: StepId,
    pub outcome: StepOutcome,
    pub at: Instant,
}

impl fmt::Display for PipelineEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.run_id, self.step_id, self.outcome.kind().raw_value())
    }
}

impl fmt::Debug for PipelineEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {:?}", self.run_id, self.step_id, self.outcome)
    }
}
