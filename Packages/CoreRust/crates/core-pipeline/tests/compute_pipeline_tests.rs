//! Port of CorePipelineTests/ComputePipelineTests.swift.
//!
//! Every test waits on gates the test opens itself, never on sleeps: whatever the scheduler does,
//! the outcome is the same. Each runs under a time limit of a minute, so a pipeline that hangs
//! fails instead of holding the whole run.
#![allow(non_snake_case)]

use std::collections::{BTreeSet, HashMap};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use core_kit::{FixedClock, Instant};
use core_pipeline::*;

/// Runs `body` on its own thread and fails if it takes longer than a minute.
fn with_time_limit(body: impl FnOnce() + Send + 'static) {
    let (done, finished) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        body();
        let _ = done.send(());
    });
    match finished.recv_timeout(Duration::from_secs(60)) {
        Ok(()) => worker.join().unwrap(),
        Err(RecvTimeoutError::Disconnected) => {
            if let Err(panic) = worker.join() {
                std::panic::resume_unwind(panic);
            }
        }
        Err(RecvTimeoutError::Timeout) => panic!("the test did not finish within a minute"),
    }
}

fn fixed_now() -> Instant {
    Instant::from_seconds(1_790_000_000)
}

fn pipeline(steps: Vec<PipelineStep>) -> ComputePipeline {
    ComputePipeline::with_clock(steps, Box::new(FixedClock::new(fixed_now())))
}

#[derive(Debug)]
struct Failure;

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Failure")
    }
}

impl std::error::Error for Failure {}

#[derive(Clone, Copy, PartialEq)]
enum GateState {
    Closed,
    Open,
    Failing,
}

/// A door a step waits at until the test opens it. Cancelling the waiting step makes it fail with
/// `CancellationError`, the way a real step reacts to ⌘R — unless the gate ignores cancellation,
/// like a call that cannot be interrupted: then the step stays inside until the gate opens.
struct Gate {
    state: Mutex<GateState>,
    changed: Condvar,
    ignores_cancellation: bool,
}

impl Gate {
    fn new(ignores_cancellation: bool) -> Arc<Gate> {
        Arc::new(Gate { state: Mutex::new(GateState::Closed), changed: Condvar::new(), ignores_cancellation })
    }

    fn open(&self) {
        *self.state.lock().unwrap() = GateState::Open;
        self.changed.notify_all();
    }

    /// Everybody waiting — and everybody who comes later — gets an error instead.
    fn fail(&self) {
        *self.state.lock().unwrap() = GateState::Failing;
        self.changed.notify_all();
    }

    fn wait(self: &Arc<Self>, token: &CancelToken) -> Result<(), StepError> {
        if !self.ignores_cancellation {
            let gate = self.clone();
            token.on_cancel(move || {
                let _guard = gate.state.lock().unwrap();
                gate.changed.notify_all();
            });
        }
        let mut state = self.state.lock().unwrap();
        loop {
            match *state {
                GateState::Open => return Ok(()),
                GateState::Failing => return Err(Failure.into()),
                GateState::Closed => {}
            }
            if !self.ignores_cancellation && token.is_cancelled() {
                return Err(StepError::cancelled());
            }
            state = self.changed.wait(state).unwrap();
        }
    }
}

/// Counts the runs that are inside a step at the same moment.
#[derive(Default)]
struct RunTracker {
    state: Mutex<TrackerState>,
    changed: Condvar,
}

#[derive(Default)]
struct TrackerState {
    active: HashMap<RunId, i64>,
    entered: HashMap<RunId, i64>,
    most_runs_at_once: usize,
}

impl RunTracker {
    fn enter(&self, run: RunId) {
        let mut state = self.state.lock().unwrap();
        *state.active.entry(run).or_default() += 1;
        state.most_runs_at_once = state.most_runs_at_once.max(state.active.len());
        *state.entered.entry(run).or_default() += 1;
        self.changed.notify_all();
    }

    /// Returns once `count` steps of the run are inside — not merely announced as running.
    fn wait_until_inside(&self, run: RunId, count: i64) {
        let mut state = self.state.lock().unwrap();
        while state.entered.get(&run).copied().unwrap_or(0) < count {
            state = self.changed.wait(state).unwrap();
        }
    }

    fn leave(&self, run: RunId) {
        let mut state = self.state.lock().unwrap();
        let now = state.active.get(&run).copied().unwrap_or(1) - 1;
        if now == 0 {
            state.active.remove(&run);
        } else {
            state.active.insert(run, now);
        }
    }

    fn most_runs_at_once(&self) -> usize {
        self.state.lock().unwrap().most_runs_at_once
    }
}

#[derive(Debug)]
struct Broken;

impl std::fmt::Display for Broken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Broken")
    }
}

impl std::error::Error for Broken {}

/// Fails the first time, succeeds afterwards.
#[derive(Default)]
struct Flaky {
    calls: Mutex<i64>,
}

impl Flaky {
    fn call(&self) -> Result<i64, StepError> {
        let mut calls = self.calls.lock().unwrap();
        *calls += 1;
        if *calls == 1 { Err(Broken.into()) } else { Ok(*calls) }
    }
}

/// Hands out 1, 2, 3…
#[derive(Default)]
struct Counter {
    value: Mutex<i64>,
}

impl Counter {
    fn next(&self) -> i64 {
        let mut value = self.value.lock().unwrap();
        *value += 1;
        *value
    }
}

/// Reads the single event stream of a pipeline.
struct EventLog {
    events: Receiver<PipelineEvent>,
    seen: Vec<PipelineEvent>,
}

impl EventLog {
    fn new(pipeline: &ComputePipeline) -> EventLog {
        EventLog { events: pipeline.events().unwrap(), seen: Vec::new() }
    }

    fn read(&mut self, done: impl Fn(&[PipelineEvent]) -> bool) {
        while !done(&self.seen) {
            match self.events.recv_timeout(Duration::from_secs(60)) {
                Ok(event) => self.seen.push(event),
                Err(_) => panic!("the events stopped before the condition held: {:?}", self.seen),
            }
        }
    }

    fn outcomes(&self, run: RunId, step: &str) -> Vec<StepOutcomeKind> {
        self.seen.iter().filter(|e| e.run_id == run && e.step_id.0 == step).map(|e| e.outcome.kind()).collect()
    }

    fn final_outcome(&self, run: RunId, step: &str) -> Option<StepOutcome> {
        self.seen
            .iter()
            .rev()
            .find(|e| e.run_id == run && e.step_id.0 == step && e.outcome.is_final())
            .map(|e| e.outcome.clone())
    }

    fn runs(&self) -> BTreeSet<RunId> {
        self.seen.iter().map(|e| e.run_id).collect()
    }
}

/// Every listed step of the run has reached a final outcome.
fn has_all_final(seen: &[PipelineEvent], run: RunId, steps: &[&str]) -> bool {
    steps.iter().all(|step| seen.iter().any(|e| e.run_id == run && e.step_id.0 == *step && e.outcome.is_final()))
}

fn kind(outcome: Option<StepOutcome>) -> Option<StepOutcomeKind> {
    outcome.map(|o| o.kind())
}

use StepOutcomeKind::{Cancelled, Failed, Running, Skipped, Succeeded};

/// ⌘R three times in a row while the first run is still inside its steps: the first two end as
/// cancelled, each step succeeds exactly once and only for the last run, and no two runs are
/// ever inside their steps together.
///
/// The steps do not react to cancellation, so the first run stays inside until the gate opens. A
/// pipeline that started a newer run without waiting for the older one to stop would let it in
/// next to the first, and the tracker would count two runs at once.
#[test]
fn threeRunsInARowLeaveOnlyTheLastOne() {
    with_time_limit(|| {
        let gate = Gate::new(true);
        let tracker = Arc::new(RunTracker::default());
        let step = |id: &'static str, depends_on: &[&str]| {
            let (gate, tracker) = (gate.clone(), tracker.clone());
            PipelineStep::new(id, depends_on, move |inputs, token| {
                tracker.enter(inputs.run_id);
                let waited = gate.wait(token);
                tracker.leave(inputs.run_id);
                waited?;
                Ok(format!("{id} of {}", inputs.run_id))
            })
        };
        let ids = ["rates", "data", "owed"];
        let pipeline = pipeline(vec![step("rates", &[]), step("data", &[]), step("owed", &["data"])]);
        let mut log = EventLog::new(&pipeline);

        pipeline.run(RunId(1));
        // Both steps of the first run that need nothing are inside before the next ⌘R: `running`
        // alone is announced before a step has even started.
        tracker.wait_until_inside(RunId(1), 2);
        pipeline.run(RunId(2));
        pipeline.run(RunId(3));
        // Give a pipeline that does not wait every chance to let a newer run in while the first
        // is still held. A correct one never does, however long this lasts.
        let mut turns = 0;
        while turns < 100 && tracker.most_runs_at_once() < 2 {
            turns += 1;
            std::thread::yield_now();
        }
        gate.open();
        log.read(|seen| has_all_final(seen, RunId(3), &ids));
        pipeline.idle();

        for run in [RunId(1), RunId(2)] {
            for id in ids {
                assert_eq!(kind(log.final_outcome(run, id)), Some(Cancelled), "{run} {id}");
                assert!(!log.outcomes(run, id).contains(&Succeeded));
            }
        }
        for id in ids {
            let successes: Vec<&PipelineEvent> =
                log.seen.iter().filter(|e| e.step_id.0 == id && e.outcome.kind() == Succeeded).collect();
            assert_eq!(successes.len(), 1);
            assert_eq!(successes[0].run_id, RunId(3));
        }
        assert_eq!(
            log.final_outcome(RunId(3), "owed").and_then(|o| o.value::<String>()).as_deref(),
            Some("owed of run 3")
        );
        assert_eq!(tracker.most_runs_at_once(), 1);
        assert!(log.seen.iter().all(|e| e.at == fixed_now()));
    });
}

/// Two ⌘R pressed in order on the main thread may reach the pipeline the other way round: the
/// older id is ignored, not run after the newer one.
#[test]
fn anOlderRunArrivingLateIsIgnored() {
    with_time_limit(|| {
        let pipeline = pipeline(vec![PipelineStep::new("data", &[], |inputs, _| Ok(inputs.run_id.0))]);
        let mut log = EventLog::new(&pipeline);

        pipeline.run(RunId(5));
        pipeline.run(RunId(4));
        pipeline.run(RunId(5));
        pipeline.idle();
        pipeline.run(RunId(6));
        pipeline.idle();
        log.read(|seen| has_all_final(seen, RunId(6), &["data"]));

        assert_eq!(log.runs(), BTreeSet::from([RunId(5), RunId(6)]));
        assert_eq!(log.outcomes(RunId(5), "data"), vec![Running, Succeeded]);
        assert_eq!(pipeline.last_run_id(), Some(RunId(6)));
    });
}

/// Without network the rates step hangs, and later fails; the data step and what depends on it
/// publish long before that and are not touched by the failure.
#[test]
fn dataDoesNotWaitForRates() {
    with_time_limit(|| {
        let network = Gate::new(false);
        let gate = network.clone();
        let pipeline = pipeline(vec![
            PipelineStep::new("rates", &[], move |_, token| {
                gate.wait(token)?;
                Ok(0i64)
            }),
            PipelineStep::new("data", &[], |_, _| Ok(42i64)),
            PipelineStep::new("forecast", &["data"], |inputs, _| Ok(inputs.value::<i64>("data")? + 1)),
        ]);
        let mut log = EventLog::new(&pipeline);
        let run = RunId::FIRST;

        pipeline.run(run);
        log.read(|seen| has_all_final(seen, run, &["data", "forecast"]));
        assert_eq!(log.final_outcome(run, "data").and_then(|o| o.value::<i64>()), Some(42));
        assert_eq!(log.final_outcome(run, "forecast").and_then(|o| o.value::<i64>()), Some(43));
        assert!(log.final_outcome(run, "rates").is_none());
        assert_eq!(log.outcomes(run, "rates"), vec![Running]);

        network.fail();
        log.read(|seen| has_all_final(seen, run, &["rates"]));
        let Some(StepOutcome::Failed(failure)) = log.final_outcome(run, "rates") else {
            panic!("rates should have failed")
        };
        assert_eq!(failure.type_name, "Failure");
        assert_eq!(log.outcomes(run, "data"), vec![Running, Succeeded]);
        pipeline.idle();
    });
}

/// B fails: C, which does not need it, succeeds; D, which does, is skipped. Retrying B reruns B
/// and D inside the same run and leaves C alone.
#[test]
fn aFailedStepIsRetriedWithItsDependents() {
    with_time_limit(|| {
        let flaky = Arc::new(Flaky::default());
        let pipeline = pipeline(vec![
            PipelineStep::new("B", &[], move |_, _| flaky.call()),
            PipelineStep::new("C", &[], |_, _| Ok("C".to_string())),
            PipelineStep::new("D", &["B"], |inputs, _| Ok(inputs.value::<i64>("B")? * 10)),
        ]);
        let mut log = EventLog::new(&pipeline);
        let run = RunId(7);

        pipeline.run(run);
        log.read(|seen| has_all_final(seen, run, &["B", "C", "D"]));
        pipeline.idle();
        assert_eq!(kind(log.final_outcome(run, "B")), Some(Failed));
        assert_eq!(kind(log.final_outcome(run, "C")), Some(Succeeded));
        let Some(StepOutcome::Skipped { dependency_failed }) = log.final_outcome(run, "D") else {
            panic!("D should have been skipped")
        };
        assert_eq!(dependency_failed, StepId::new("B"));
        assert_eq!(log.outcomes(run, "D"), vec![Skipped]);

        pipeline.retry("B");
        log.read(|seen| seen.iter().filter(|e| e.step_id.0 == "D" && e.outcome.kind() == Succeeded).count() == 1);
        pipeline.idle();
        assert_eq!(log.outcomes(run, "B"), vec![Running, Failed, Running, Succeeded]);
        assert_eq!(log.outcomes(run, "D"), vec![Skipped, Running, Succeeded]);
        assert_eq!(log.final_outcome(run, "D").and_then(|o| o.value::<i64>()), Some(20));
        assert_eq!(log.outcomes(run, "C"), vec![Running, Succeeded]);
        assert_eq!(log.runs(), BTreeSet::from([run]));
    });
}

/// «Повторить» on the forecast while the rates still wait for the network: the retry needs only
/// the data, which is there, so the forecast is ready again long before the rates end.
#[test]
fn aRetryDoesNotWaitForAStepItDoesNotNeed() {
    with_time_limit(|| {
        let network = Gate::new(false);
        let flaky = Arc::new(Flaky::default());
        let gate = network.clone();
        let pipeline = pipeline(vec![
            PipelineStep::new("rates", &[], move |_, token| {
                gate.wait(token)?;
                Ok(0i64)
            }),
            PipelineStep::new("data", &[], |_, _| Ok(42i64)),
            PipelineStep::new("forecast", &["data"], move |inputs, _| Ok(flaky.call()? + inputs.value::<i64>("data")?)),
        ]);
        let mut log = EventLog::new(&pipeline);
        let run = RunId::FIRST;

        pipeline.run(run);
        log.read(|seen| has_all_final(seen, run, &["data", "forecast"]));
        assert_eq!(kind(log.final_outcome(run, "forecast")), Some(Failed));

        pipeline.retry("forecast");
        log.read(|seen| seen.iter().any(|e| e.step_id.0 == "forecast" && e.outcome.kind() == Succeeded));
        assert_eq!(log.final_outcome(run, "forecast").and_then(|o| o.value::<i64>()), Some(44));
        assert_eq!(log.outcomes(run, "forecast"), vec![Running, Failed, Running, Succeeded]);
        assert_eq!(log.outcomes(run, "data"), vec![Running, Succeeded]);
        assert_eq!(log.outcomes(run, "rates"), vec![Running]);

        network.open();
        log.read(|seen| has_all_final(seen, run, &["rates"]));
        pipeline.idle();
        assert_eq!(kind(log.final_outcome(run, "rates")), Some(Succeeded));
        assert_eq!(log.runs(), BTreeSet::from([run]));
    });
}

/// Retrying the data while the forecast is still working on the old data: that forecast is
/// stopped and waited for, then started again on the new data. The rates, outside the retry, are
/// not touched.
#[test]
fn aRetryRestartsADependentStillRunningOnTheOldResult() {
    with_time_limit(|| {
        let network = Gate::new(false);
        let slow = Gate::new(false);
        let counter = Arc::new(Counter::default());
        let (rates_gate, forecast_gate) = (network.clone(), slow.clone());
        let pipeline = pipeline(vec![
            PipelineStep::new("rates", &[], move |_, token| {
                rates_gate.wait(token)?;
                Ok(0i64)
            }),
            PipelineStep::new("data", &[], move |_, _| Ok(counter.next())),
            PipelineStep::new("forecast", &["data"], move |inputs, token| {
                let data = inputs.value::<i64>("data")?;
                forecast_gate.wait(token)?;
                Ok(data * 10)
            }),
        ]);
        let mut log = EventLog::new(&pipeline);
        let run = RunId::FIRST;

        pipeline.run(run);
        log.read(|seen| seen.iter().any(|e| e.step_id.0 == "forecast" && e.outcome.kind() == Running));
        assert_eq!(log.final_outcome(run, "data").and_then(|o| o.value::<i64>()), Some(1));

        pipeline.retry("data");
        log.read(|seen| seen.iter().filter(|e| e.step_id.0 == "forecast" && e.outcome.kind() == Running).count() == 2);
        slow.open();
        log.read(|seen| has_all_final(seen, run, &["forecast"]));
        assert_eq!(log.final_outcome(run, "forecast").and_then(|o| o.value::<i64>()), Some(20));
        assert_eq!(log.outcomes(run, "data"), vec![Running, Succeeded, Running, Succeeded]);
        // The attempt the retry replaced reports nothing: its `running` is followed by the new one.
        assert_eq!(log.outcomes(run, "forecast"), vec![Running, Running, Succeeded]);
        assert_eq!(log.outcomes(run, "rates"), vec![Running]);

        network.open();
        log.read(|seen| has_all_final(seen, run, &["rates"]));
        pipeline.idle();
        assert_eq!(kind(log.final_outcome(run, "rates")), Some(Succeeded));
    });
}

/// A new run cancels a retry that is still waiting.
#[test]
fn aNewRunCancelsARetryInFlight() {
    with_time_limit(|| {
        let gate = Gate::new(false);
        let flaky = Arc::new(Flaky::default());
        let door = gate.clone();
        let pipeline = pipeline(vec![PipelineStep::new("B", &[], move |_, token| {
            let value = flaky.call()?;
            door.wait(token)?;
            Ok(value)
        })]);
        let mut log = EventLog::new(&pipeline);

        pipeline.run(RunId(1));
        log.read(|seen| has_all_final(seen, RunId(1), &["B"]));
        assert_eq!(kind(log.final_outcome(RunId(1), "B")), Some(Failed));

        pipeline.retry("B");
        log.read(|seen| seen.iter().filter(|e| e.outcome.kind() == Running).count() == 2);
        pipeline.run(RunId(2));
        log.read(|seen| {
            seen.iter().any(|e| e.run_id == RunId(1) && e.outcome.kind() == Cancelled)
                && seen.iter().any(|e| e.run_id == RunId(2) && e.outcome.kind() == Running)
        });
        gate.open();
        log.read(|seen| has_all_final(seen, RunId(2), &["B"]));
        pipeline.idle();
        assert_eq!(log.outcomes(RunId(1), "B"), vec![Running, Failed, Running, Cancelled]);
        assert_eq!(log.outcomes(RunId(2), "B"), vec![Running, Succeeded]);
    });
}

/// A step that depends on a step the pipeline does not have is skipped, not stuck.
#[test]
fn anUnknownDependencySkipsTheStep() {
    with_time_limit(|| {
        let pipeline = pipeline(vec![PipelineStep::new("D", &["nowhere"], |_, _| Ok(1i64))]);
        let mut log = EventLog::new(&pipeline);
        pipeline.run(RunId::FIRST);
        log.read(|seen| has_all_final(seen, RunId::FIRST, &["D"]));
        assert_eq!(kind(log.final_outcome(RunId::FIRST, "D")), Some(Skipped));
    });
}

/// Two steps that wait on each other are skipped, not stuck; the rest of the run goes on.
#[test]
fn aCycleIsSkippedNotStuck() {
    with_time_limit(|| {
        let pipeline = pipeline(vec![
            PipelineStep::new("A", &["B"], |_, _| Ok(1i64)),
            PipelineStep::new("B", &["A"], |_, _| Ok(2i64)),
            PipelineStep::new("C", &[], |_, _| Ok(3i64)),
        ]);
        let mut log = EventLog::new(&pipeline);
        pipeline.run(RunId::FIRST);
        log.read(|seen| has_all_final(seen, RunId::FIRST, &["A", "B", "C"]));
        pipeline.idle();
        assert_eq!(kind(log.final_outcome(RunId::FIRST, "A")), Some(Skipped));
        assert_eq!(kind(log.final_outcome(RunId::FIRST, "B")), Some(Skipped));
        assert_eq!(log.final_outcome(RunId::FIRST, "C").and_then(|o| o.value::<i64>()), Some(3));
    });
}

#[test]
fn inputsRefuseAStepTheyDoNotCarry() {
    let inputs = PipelineInputs::new(RunId::FIRST, HashMap::from([(StepId::new("data"), Arc::new(3i64) as StepValue)]));
    assert_eq!(inputs.value::<i64>("data"), Ok(3));
    assert_eq!(inputs.value::<i64>("rates"), Err(PipelineError::MissingInput(StepId::new("rates"))));
    assert_eq!(inputs.value::<String>("data"), Err(PipelineError::MissingInput(StepId::new("data"))));
    assert!(RunId(2) > RunId::FIRST);
    assert_eq!(RunId::FIRST.next(), RunId(2));
}
