//! The guide pointing at one place at a time: the window darkened around the element of the
//! current step, the words beside it, «Далее» or a click on the element for the next step, Esc to
//! leave. Only the order lives here; how the place is lit is the app's.

use crate::guide_catalog::GuideCatalog;
use crate::guide_model::{GuideCard, GuideHint, GuideTask};
use crate::swift_text;

/// What the steps came from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WalkthroughSource {
    /// A task of the tutorial, by its id.
    Task(String),
    /// «Показать, куда нажимать».
    WhereToClick,
    /// «Показать, где» of a card, by its id.
    Card(String),
}

/// What a move did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WalkthroughMove {
    /// The next step is on.
    Moved,
    /// That was the last step: the walk is over.
    Finished,
    /// Nothing: the click was not on the place of the step, or the step is typed, not clicked.
    Ignored,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GuideWalkthrough {
    pub source: WalkthroughSource,
    pub steps: Vec<GuideHint>,
    index: usize,
}

impl GuideWalkthrough {
    /// `None` without steps: there is nothing to point at.
    pub fn new(source: WalkthroughSource, steps: Vec<GuideHint>) -> Option<GuideWalkthrough> {
        if steps.is_empty() {
            return None;
        }
        Some(GuideWalkthrough { source, steps, index: 0 })
    }

    /// The walk of a task of the tutorial.
    pub fn of_task(task: &GuideTask) -> Option<GuideWalkthrough> {
        Self::new(WalkthroughSource::Task(task.id.clone()), task.hints.clone())
    }

    /// «Показать, куда нажимать»: every place of the main window, one after another.
    pub fn where_to_click() -> Option<GuideWalkthrough> {
        Self::new(WalkthroughSource::WhereToClick, GuideCatalog::where_to_click().to_vec())
    }

    /// «Показать, где» of a card: one step, the card's own words at its place. `None` for a card
    /// that points at nothing.
    pub fn of_card(card: &GuideCard) -> Option<GuideWalkthrough> {
        let target = card.target.as_ref()?;
        let mut step = GuideHint::new(target, card.title.clone());
        step.why = Some(card.body.clone());
        Self::new(WalkthroughSource::Card(card.id.clone()), vec![step])
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn current(&self) -> &GuideHint {
        &self.steps[self.index]
    }

    pub fn is_last(&self) -> bool {
        self.index == self.steps.len() - 1
    }

    /// «Шаг 2 из 3», counted from one.
    pub fn position(&self) -> (usize, usize) {
        (self.index + 1, self.steps.len())
    }

    /// «Далее»: the next step, or the end after the last. Named as in Swift; a walk is no iterator.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> WalkthroughMove {
        if self.is_last() {
            return WalkthroughMove::Finished;
        }
        self.index += 1;
        WalkthroughMove::Moved
    }

    /// A click on the element `target`: the next step when it is the place of this one and the
    /// step is a click.
    pub fn clicked(&mut self, target: &str) -> WalkthroughMove {
        if !swift_text::equal(target, &self.current().target) || !self.current().advances_on_click {
            return WalkthroughMove::Ignored;
        }
        self.next()
    }
}
