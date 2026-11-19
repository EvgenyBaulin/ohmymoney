//! The calculation pipeline: rates, aggregates, statuses, the category model, the forecast,
//! anomalies, advice and reminders, each a step of one run off the main thread.
//!
//! The steps form a graph rather than a strict line: a step without dependencies starts at once,
//! a step with dependencies starts as soon as all of them have succeeded, and a step never waits
//! for a step it does not depend on. So Overview does not wait for the network: the rates step
//! and the data step run side by side.
//!
//! Runs never overlap. `run` stops the steps of the run before it at once and replaces the
//! current task under the same lock, so a second ⌘R that arrives while the first is still
//! winding down cannot slip in between: every new run waits until the one before it has actually
//! stopped, and only then starts. A failed step does not stop the others — the steps that depend
//! on it are skipped, the rest carry on.
//!
//! `retry` reruns a step together with its dependents inside the live run, straight away, on the
//! results the other steps have published so far. Like every step it waits only for its own
//! dependencies: «Повторить» on the forecast does not wait for the rates that still hang on the
//! network. The only thing it waits for is an attempt of a step it reruns that is still in
//! flight: that attempt is cancelled, its result dropped, and the step starts again once it has
//! ended, so a step never runs twice at once.
//!
//! Everything that happens is reported on one channel, meant for exactly one consumer, in the
//! order it happened: every event is sent under the pipeline's lock. Built on threads, a lock and
//! condition variables only — no runtime of tasks —, so it runs the same wherever the core does.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

use core_kit::{Clock, SystemClock};

use crate::pipeline_types::{
    CancelToken, PipelineEvent, PipelineInputs, PipelineStep, RunId, StepError, StepFailure, StepId, StepOutcome,
    StepValue,
};

/// A piece of work on a thread of its own: its cancellation and its end, which others wait for.
#[derive(Clone)]
struct Task {
    token: CancelToken,
    done: Arc<Completion>,
}

#[derive(Default)]
struct Completion {
    finished: Mutex<bool>,
    changed: Condvar,
}

impl Task {
    fn spawn(work: impl FnOnce(CancelToken) + Send + 'static) -> Task {
        let task = Task { token: CancelToken::new(), done: Arc::new(Completion::default()) };
        let (token, done) = (task.token.clone(), task.done.clone());
        thread::spawn(move || {
            work(token);
            *done.finished.lock().unwrap_or_else(PoisonError::into_inner) = true;
            done.changed.notify_all();
        });
        task
    }

    /// Returns once the work has ended.
    fn wait(&self) {
        let mut finished = self.done.finished.lock().unwrap_or_else(PoisonError::into_inner);
        while !*finished {
            finished = self.done.changed.wait(finished).unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn is(&self, other: &Task) -> bool {
        Arc::ptr_eq(&self.done, &other.done)
    }
}

/// What one run knows about its steps. Results are published the moment a step succeeds, so a
/// retry can start on them while other steps of the run are still going.
struct LiveRun {
    id: RunId,
    results: HashMap<StepId, StepValue>,
    /// Steps that failed, were skipped or were cancelled: their dependents are skipped.
    unavailable: HashSet<StepId>,
    /// Steps not started yet, waiting for their dependencies.
    waiting: HashSet<StepId>,
    /// The attempt of each step in flight.
    attempts: HashMap<StepId, Attempt>,
    is_cancelled: bool,
}

impl LiveRun {
    fn is_drained(&self) -> bool {
        self.attempts.is_empty() && self.waiting.is_empty()
    }
}

struct Attempt {
    number: u64,
    token: CancelToken,
    /// A retry replaced this attempt: it has been cancelled, and whatever it returns is dropped.
    /// Its step waits in `waiting` to start again once it has ended.
    is_superseded: bool,
}

struct State {
    sender: Option<Sender<PipelineEvent>>,
    /// Ends once the last run accepted — and every retry inside it — has stopped. The next run
    /// waits for it, and so does `idle`.
    current: Option<Task>,
    last_accepted: Option<RunId>,
    /// The run whose steps are live. Kept here rather than inside a task, so that a retry joins
    /// it instead of queueing behind it.
    live: Option<LiveRun>,
    attempt_count: u64,
    /// Grows each time the live run is found drained; a waiter for the drain waits for it to
    /// change.
    drain_generation: u64,
    is_finished: bool,
}

struct Shared {
    steps: Vec<PipelineStep>,
    step_ids: HashSet<StepId>,
    clock: Box<dyn Clock>,
    state: Mutex<State>,
    drained: Condvar,
}

pub struct ComputePipeline {
    shared: Arc<Shared>,
    events: Mutex<Option<Receiver<PipelineEvent>>>,
}

impl ComputePipeline {
    pub fn new(steps: Vec<PipelineStep>) -> ComputePipeline {
        Self::with_clock(steps, Box::new(SystemClock))
    }

    pub fn with_clock(steps: Vec<PipelineStep>, clock: Box<dyn Clock>) -> ComputePipeline {
        let (sender, receiver) = channel();
        let step_ids = steps.iter().map(|step| step.id.clone()).collect();
        let shared = Shared {
            steps,
            step_ids,
            clock,
            state: Mutex::new(State {
                sender: Some(sender),
                current: None,
                last_accepted: None,
                live: None,
                attempt_count: 0,
                drain_generation: 0,
                is_finished: false,
            }),
            drained: Condvar::new(),
        };
        ComputePipeline { shared: Arc::new(shared), events: Mutex::new(Some(receiver)) }
    }

    /// The stream of events, for its one consumer: the first call takes it, later calls get
    /// `None`. It ends after `finish`.
    pub fn events(&self) -> Option<Receiver<PipelineEvent>> {
        self.events.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    /// The id of the last run accepted, if any.
    pub fn last_run_id(&self) -> Option<RunId> {
        self.shared.lock().last_accepted
    }

    /// Whether `finish` has been called. `run` and `retry` do nothing from then on.
    pub fn is_finished(&self) -> bool {
        self.shared.lock().is_finished
    }

    /// Starts a full run. An id that is not newer than the last accepted one is ignored: two
    /// calls made in order on the main thread may reach the pipeline the other way round.
    pub fn run(&self, id: RunId) {
        let mut state = self.shared.lock();
        if state.is_finished || state.last_accepted.is_some_and(|last| id <= last) {
            return;
        }
        state.last_accepted = Some(id);
        // A new run makes the one before it pointless: stop its steps now. The new run starts
        // only once they have actually ended, so two runs never touch the network or the
        // database together.
        self.shared.stop_live(&mut state);
        let previous = state.current.clone();
        if let Some(previous) = &previous {
            previous.token.cancel();
        }
        let shared = self.shared.clone();
        state.current = Some(Task::spawn(move |token| shared.start(id, previous, &token)));
    }

    /// Reruns one step and every step that depends on it, inside the live run, with the results
    /// the other steps have published so far. Ignored while the last accepted run has not
    /// started yet — it is about to run every step anyway. A new `run` cancels a retry in flight.
    pub fn retry(&self, step: &str) {
        let step = StepId::new(step);
        let mut guard = self.shared.lock();
        let state = &mut *guard;
        if state.is_finished || !self.shared.step_ids.contains(&step) {
            return;
        }
        let Some(run) = state.live.as_mut() else { return };
        if Some(run.id) != state.last_accepted || run.is_cancelled {
            return;
        }
        for id in self.shared.dependents(&step) {
            run.results.remove(&id);
            run.unavailable.remove(&id);
            run.waiting.insert(id.clone());
            if let Some(attempt) = run.attempts.get_mut(&id)
                && !attempt.is_superseded
            {
                attempt.is_superseded = true;
                attempt.token.cancel();
            }
        }
        self.shared.advance(state);
        // The run's own task may have ended already; this one lasts until the retry is done, so
        // the next run and `idle` wait for it as well.
        let previous = state.current.clone();
        let shared = self.shared.clone();
        state.current = Some(Task::spawn(move |_| {
            if let Some(previous) = previous {
                previous.wait();
            }
            shared.wait_drained();
        }));
    }

    /// Cancels whatever is running. The steps in flight end as `cancelled`.
    pub fn cancel(&self) {
        let mut state = self.shared.lock();
        if let Some(current) = &state.current {
            current.token.cancel();
        }
        self.shared.stop_live(&mut state);
    }

    /// Returns once nothing is running or queued. For tests and for shutting down.
    pub fn idle(&self) {
        loop {
            let Some(task) = self.shared.lock().current.clone() else { return };
            task.wait();
            if self.shared.lock().current.as_ref().is_some_and(|current| current.is(&task)) {
                return;
            }
        }
    }

    /// Ends the event stream: the consumer's loop finishes. Nothing runs after that — a run
    /// started later would read a database that is being closed.
    pub fn finish(&self) {
        let mut state = self.shared.lock();
        state.is_finished = true;
        if let Some(current) = &state.current {
            current.token.cancel();
        }
        self.shared.stop_live(&mut state);
        state.sender = None;
    }
}

impl Drop for ComputePipeline {
    /// The stream ends with the pipeline, as it does when the Swift actor goes away.
    fn drop(&mut self) {
        self.shared.lock().sender = None;
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn start(self: &Arc<Self>, id: RunId, previous: Option<Task>, token: &CancelToken) {
        Self::settle(previous, token);
        {
            let mut state = self.lock();
            if token.is_cancelled() {
                for step in &self.steps {
                    self.emit(&state, id, &step.id, StepOutcome::Cancelled);
                }
                return;
            }
            state.live = Some(LiveRun {
                id,
                results: HashMap::new(),
                unavailable: HashSet::new(),
                waiting: self.step_ids.clone(),
                attempts: HashMap::new(),
                is_cancelled: false,
            });
            self.advance(&mut state);
        }
        self.wait_drained();
    }

    /// Waits for a task to end. If the waiting task itself is cancelled — by a newer run — the
    /// cancellation is passed on to the task it waits for.
    fn settle(task: Option<Task>, token: &CancelToken) {
        let Some(task) = task else { return };
        let inner = task.token.clone();
        token.on_cancel(move || inner.cancel());
        task.wait();
    }

    /// Returns once no step of the live run is in flight or waiting.
    fn wait_drained(&self) {
        let mut state = self.lock();
        if state.live.as_ref().is_none_or(LiveRun::is_drained) {
            return;
        }
        let generation = state.drain_generation;
        while state.drain_generation == generation {
            state = self.drained.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn resume_if_drained(&self, state: &mut State) {
        if state.live.as_ref().is_none_or(LiveRun::is_drained) {
            state.drain_generation = state.drain_generation.wrapping_add(1);
            self.drained.notify_all();
        }
    }

    /// Starts every waiting step whose dependencies have all succeeded and skips every one whose
    /// dependency is unavailable. Skipping a step can make its own dependents skippable, so the
    /// pass repeats until nothing changes.
    fn advance(self: &Arc<Self>, state: &mut State) {
        let Some(mut run) = state.live.take() else {
            self.resume_if_drained(state);
            return;
        };
        if run.is_cancelled {
            state.live = Some(run);
            self.resume_if_drained(state);
            return;
        }
        let mut changed = true;
        while changed {
            changed = false;
            // A step whose replaced attempt is still ending waits for it.
            for step in &self.steps {
                if !run.waiting.contains(&step.id) || run.attempts.contains_key(&step.id) {
                    continue;
                }
                let broken = step
                    .depends_on
                    .iter()
                    .find(|dependency| run.unavailable.contains(*dependency) || !self.step_ids.contains(*dependency));
                if let Some(broken) = broken {
                    run.waiting.remove(&step.id);
                    run.unavailable.insert(step.id.clone());
                    self.emit(state, run.id, &step.id, StepOutcome::Skipped { dependency_failed: broken.clone() });
                    changed = true;
                } else if step.depends_on.iter().all(|dependency| run.results.contains_key(dependency)) {
                    run.waiting.remove(&step.id);
                    let attempt = self.launch(state, step, &run);
                    run.attempts.insert(step.id.clone(), attempt);
                }
            }
        }
        if run.attempts.is_empty() {
            // Nothing is in flight and nothing can start: the steps still waiting wait on each
            // other in a cycle — a programming error, reported as a skip rather than a hang.
            for step in &self.steps {
                if run.waiting.contains(&step.id) {
                    run.unavailable.insert(step.id.clone());
                    let reason = step.depends_on.first().cloned().unwrap_or_else(|| step.id.clone());
                    self.emit(state, run.id, &step.id, StepOutcome::Skipped { dependency_failed: reason });
                }
            }
            run.waiting.clear();
        }
        state.live = Some(run);
        self.resume_if_drained(state);
    }

    fn launch(self: &Arc<Self>, state: &mut State, step: &PipelineStep, run: &LiveRun) -> Attempt {
        state.attempt_count += 1;
        let number = state.attempt_count;
        let values = run
            .results
            .iter()
            .filter(|(id, _)| step.depends_on.contains(id))
            .map(|(id, value)| (id.clone(), value.clone()))
            .collect();
        let inputs = PipelineInputs::new(run.id, values);
        self.emit(state, run.id, &step.id, StepOutcome::Running);
        let token = CancelToken::new();
        let (shared, work, step_id, run_id, attempt_token) =
            (self.clone(), step.run.clone(), step.id.clone(), run.id, token.clone());
        // The work runs on its own thread, never under the pipeline's lock.
        thread::spawn(move || {
            let result = work(&inputs, &attempt_token);
            shared.finished(&step_id, number, run_id, result);
        });
        Attempt { number, token, is_superseded: false }
    }

    fn finished(self: &Arc<Self>, step_id: &StepId, number: u64, run_id: RunId, result: Result<StepValue, StepError>) {
        let mut state = self.lock();
        let belongs = state.live.as_ref().is_some_and(|run| {
            run.id == run_id && run.attempts.get(step_id).is_some_and(|attempt| attempt.number == number)
        });
        if !belongs {
            // Runs never overlap, so a step always reports to its own live run. Were that ever
            // broken, the result would belong to a run nobody waits for.
            self.emit(&state, run_id, step_id, StepOutcome::Cancelled);
            return;
        }
        let Some(mut run) = state.live.take() else { return };
        let Some(attempt) = run.attempts.remove(step_id) else {
            state.live = Some(run);
            return;
        };
        if attempt.is_superseded {
            // Dropped without an event: the retry that replaced it reports the step again.
        } else if run.is_cancelled {
            // A step that ignored the cancellation and finished anyway still belongs to a run
            // nobody waits for.
            run.unavailable.insert(step_id.clone());
            self.emit(&state, run_id, step_id, StepOutcome::Cancelled);
        } else {
            match result {
                Ok(value) => {
                    run.results.insert(step_id.clone(), value.clone());
                    self.emit(&state, run_id, step_id, StepOutcome::Succeeded(value));
                }
                Err(error) => {
                    run.unavailable.insert(step_id.clone());
                    let outcome = if error.is_cancellation {
                        StepOutcome::Cancelled
                    } else {
                        StepOutcome::Failed(StepFailure::from(&error))
                    };
                    self.emit(&state, run_id, step_id, outcome);
                }
            }
        }
        state.live = Some(run);
        self.advance(&mut state);
    }

    /// Cancels the live run: its waiting steps end as `cancelled` at once, the ones in flight as
    /// soon as they stop.
    fn stop_live(&self, state: &mut State) {
        let Some(mut run) = state.live.take() else { return };
        if run.is_cancelled {
            state.live = Some(run);
            return;
        }
        run.is_cancelled = true;
        for step in &self.steps {
            if run.waiting.contains(&step.id) {
                self.emit(state, run.id, &step.id, StepOutcome::Cancelled);
            }
        }
        let waiting: Vec<StepId> = run.waiting.drain().collect();
        run.unavailable.extend(waiting);
        for attempt in run.attempts.values() {
            attempt.token.cancel();
        }
        state.live = Some(run);
        self.resume_if_drained(state);
    }

    /// The step and everything that depends on it, directly or through other steps.
    fn dependents(&self, root: &StepId) -> HashSet<StepId> {
        let mut scope: HashSet<StepId> = HashSet::from([root.clone()]);
        let mut changed = true;
        while changed {
            changed = false;
            for step in &self.steps {
                if !scope.contains(&step.id) && step.depends_on.iter().any(|dependency| scope.contains(dependency)) {
                    scope.insert(step.id.clone());
                    changed = true;
                }
            }
        }
        scope
    }

    fn emit(&self, state: &State, run_id: RunId, step_id: &StepId, outcome: StepOutcome) {
        if let Some(sender) = &state.sender {
            let _ = sender.send(PipelineEvent { run_id, step_id: step_id.clone(), outcome, at: self.clock.now() });
        }
    }
}
