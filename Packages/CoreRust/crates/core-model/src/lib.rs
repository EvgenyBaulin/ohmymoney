//! The category model of the OhMyMoney core: an exact dictionary over a multinomial naive Bayes,
//! both nothing but integer counts; its portable file; what it may learn from; and its honest
//! measurement in the order things happened. A port of the Swift target `CoreModel`: the same
//! features, the same counts, the same answers, the same file byte for byte.
//!
//! Floating point appears only while a prediction or a measurement is being weighed and never
//! leaves: what comes out is a category and basis points. Nothing here panics on data, and
//! nothing here is unsafe.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod category_example;
pub mod category_features;
pub mod category_model;
pub mod category_model_file;
pub mod category_model_options;
pub mod category_training;
pub mod csv_export_reader;
pub mod evaluation_report;
pub mod prequential_evaluation;

pub use category_example::{
    CategoryExample, CategoryModelReadiness, CategoryPrediction, CategoryQuery, CategorySuggestion, Reason,
};
pub use category_model::{CategoryModel, Changes, Summary};
pub use category_model_options::CategoryModelOptions;
