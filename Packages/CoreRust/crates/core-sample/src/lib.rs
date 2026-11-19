//! The synthetic data of the OhMyMoney core: the starter category catalog and starter sets, and
//! a whole fictional history with its accounts and every feature, drawn from a seed. A port of the
//! Swift target `CoreSample`: the same seed, the same «today» and the same time zone give the same
//! data byte for byte — the same random draws, the same order, the same ids.
//!
//! No floating point, nothing here is unsafe.

#![forbid(unsafe_code)]
#![allow(clippy::too_many_arguments)]
// The tables of a layer are tuples, row for row as the Swift source keeps them.
#![allow(clippy::type_complexity)]

pub mod sample_accounts;
pub mod sample_allocation19;
mod sample_banks;
pub mod sample_capital17;
mod sample_cards;
pub mod sample_catalog;
mod sample_counts12;
pub mod sample_credit19;
pub mod sample_data_set;
pub mod sample_expectations;
mod sample_feature_layers;
mod sample_history_writer;
pub mod sample_loan_and_savings16;
pub mod sample_planning;
pub mod sample_planning12;
mod sample_references12;
pub mod seeded_random;
pub mod starter_appearance;
pub mod starter_category_names;
mod starter_lifestyle_names;
pub mod starter_sets;
mod text_fold;

pub use sample_catalog::{CategorySeed, SampleCatalog};
pub use sample_data_set::{SampleDataGenerator, SampleDataSet};
pub use sample_expectations::{ForOthers, Month, SampleExpectations};
pub use sample_planning::SamplePlanning;
pub use seeded_random::SeededRandom;
pub use starter_appearance::StarterAppearance;
pub use starter_category_names::StarterCategoryNames;
pub use starter_sets::{Lifestyle, StarterAdditions, StarterChoice, StarterLimitSeed, StarterSets};
