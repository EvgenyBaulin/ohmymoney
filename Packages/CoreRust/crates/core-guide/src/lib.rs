//! The guide of the OhMyMoney core, as data: the cards of the first launch, the tutorial and the
//! conditions that say its tasks are done, «Что нового» by version, «Показать, куда нажимать»,
//! the lessons, the checklist of the first month and the mode of a beginner. A port of the Swift
//! target `CoreGuide`: the same texts, the same tasks, the same answers. Every platform draws them
//! its own way; nothing here knows how.
//!
//! Nothing here panics on data, and nothing here is unsafe.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

#[macro_use]
mod catalog_macros;
pub mod beginner_mode;
pub mod first_month;
pub mod guide_catalog;
mod guide_catalog_habits;
mod guide_catalog_release213;
pub mod guide_lessons;
pub mod guide_model;
pub mod guide_profile;
pub mod guide_progress;
pub mod guide_targets;
pub mod guide_walkthrough;
pub mod swift_text;

pub use beginner_mode::{BeginnerFacts, BeginnerMode, BeginnerSection, BeginnerUnlock};
pub use first_month::{FirstMonth, FirstMonthCondition, FirstMonthFacts, FirstMonthProgress, FirstMonthTask};
pub use guide_catalog::GuideCatalog;
pub use guide_lessons::{GuideLesson, GuideLessons};
pub use guide_model::{
    GuideCard, GuideCondition, GuideFacts, GuideHint, GuideOperation, GuideScenario, GuideScenarioKind, GuideTask,
    GuideText, GuideVersion,
};
pub use guide_profile::{GuideAudience, GuideLifestyle, GuideProfile, GuideTrait};
pub use guide_progress::{GuideEvent, GuideProgress};
pub use guide_walkthrough::{GuideWalkthrough, WalkthroughMove, WalkthroughSource};
