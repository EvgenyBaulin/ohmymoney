//! The model on disk, in a portable format: JSON with the weights and the vocabulary of features.
//!
//! Every number in the file is an integer, and every list is written in a fixed order, so the same
//! examples produce the same bytes on every platform — the Swift core's bytes, to the last one.
//! That is what lets the file be checked by its checksum at all.
//!
//! The file is a cache. The truth is the database, and a file that fails any of the checks below
//! is refused and the model trained again from the operations.

use std::collections::BTreeMap;

use core_archive::json::{self, JsonValue};
use core_archive::sha256;
use core_kit::{DateOnly, Instant, Uuid};

use crate::category_features;
use crate::category_model::{CategoryModel, Exact, FORMAT_VERSION};
use crate::category_model_options::CategoryModelOptions;

pub const FORMAT: &str = "io.github.EvgenyBaulin.ohmymoney.category-model";
/// A model larger than this is not one of ours, and is not read into memory to find out.
pub const MAXIMUM_BYTES: usize = 16 * 1024 * 1024;

/// Why a file was not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    NotOurFormat,
    AnotherFormatVersion,
    AnotherFeatureVersion,
    AnotherSetOfOptions,
    Unreadable,
    TooLarge,
    CountsDoNotAddUp,
    NegativeWeight,
}

impl Refusal {
    pub fn raw_value(self) -> &'static str {
        match self {
            Refusal::NotOurFormat => "notOurFormat",
            Refusal::AnotherFormatVersion => "anotherFormatVersion",
            Refusal::AnotherFeatureVersion => "anotherFeatureVersion",
            Refusal::AnotherSetOfOptions => "anotherSetOfOptions",
            Refusal::Unreadable => "unreadable",
            Refusal::TooLarge => "tooLarge",
            Refusal::CountsDoNotAddUp => "countsDoNotAddUp",
            Refusal::NegativeWeight => "negativeWeight",
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.raw_value())
    }
}

impl std::error::Error for Refusal {}

/// The moment a model was trained, as `yyyy-MM-dd'T'HH:mm:ss'Z'` in UTC writes it.
pub fn trained_at_text(moment: Instant) -> String {
    core_csv::csv_value::instant(moment)
}

fn sorted_weights(by_class: &BTreeMap<Uuid, i64>) -> JsonValue {
    JsonValue::Array(
        by_class
            .iter()
            .map(|(id, weight)| {
                JsonValue::object(vec![
                    ("id", JsonValue::String(id.uuid_string())),
                    ("weight", JsonValue::int(*weight)),
                ])
            })
            .collect(),
    )
}

fn options_json(options: &CategoryModelOptions) -> JsonValue {
    JsonValue::object(vec![
        ("minimumExamples", JsonValue::int(options.minimum_examples)),
        ("minimumPerClass", JsonValue::int(options.minimum_per_class)),
        ("confidenceThresholdBp", JsonValue::int(options.confidence_threshold_bp)),
        ("suggestionFloorBp", JsonValue::int(options.suggestion_floor_bp)),
        ("halfLifeDays", JsonValue::int(options.half_life_days)),
        ("featureSmoothingMilli", JsonValue::int(options.feature_smoothing_milli)),
        ("priorSmoothingMilli", JsonValue::int(options.prior_smoothing_milli)),
        ("exactMinimumObservations", JsonValue::int(options.exact_minimum_observations)),
        ("topK", JsonValue::int(options.top_k)),
    ])
}

/// The file of `model`: `JSONEncoder` with sorted keys and unescaped slashes, compact.
pub fn data(model: &CategoryModel, trained_at: Instant) -> Vec<u8> {
    let classes = model
        .class_documents
        .iter()
        .map(|(id, documents)| {
            JsonValue::object(vec![
                ("id", JsonValue::String(id.uuid_string())),
                ("documents", JsonValue::int(*documents)),
                ("weight", JsonValue::int(model.class_weight.get(id).copied().unwrap_or(0))),
                ("featureTotal", JsonValue::int(model.feature_total.get(id).copied().unwrap_or(0))),
            ])
        })
        .collect();
    let features = model
        .feature_weight
        .iter()
        .map(|(key, by_class)| {
            JsonValue::object(vec![("key", JsonValue::String(key.clone())), ("byClass", sorted_weights(by_class))])
        })
        .collect();
    let exact = model
        .exact
        .iter()
        .map(|(key, entry)| {
            JsonValue::object(vec![
                ("key", JsonValue::String(key.clone())),
                ("documents", JsonValue::int(entry.documents)),
                ("byClass", sorted_weights(&entry.by_class)),
            ])
        })
        .collect();
    let payload = JsonValue::object(vec![
        ("format", JsonValue::string(FORMAT)),
        ("formatVersion", JsonValue::int(FORMAT_VERSION)),
        ("featureVersion", JsonValue::int(category_features::VERSION)),
        ("trainedAt", JsonValue::String(trained_at_text(trained_at))),
        ("anchorDay", JsonValue::String(model.anchor_day.iso())),
        ("options", options_json(&model.options)),
        ("documents", JsonValue::int(model.documents)),
        ("classes", JsonValue::Array(classes)),
        ("features", JsonValue::Array(features)),
        ("exact", JsonValue::Array(exact)),
    ]);
    json::compact(&payload).into_bytes()
}

/// Lower-case hex, the spelling the archive already uses.
pub fn checksum(data: &[u8]) -> String {
    sha256::hex_digest(data)
}

// MARK: Reading, as `JSONDecoder` reads the Swift shapes: every field required, of its type.

fn field<'a>(object: &'a JsonValue, key: &str) -> Result<&'a JsonValue, Refusal> {
    match object {
        JsonValue::Object(_) => object.get(key).ok_or(Refusal::Unreadable),
        _ => Err(Refusal::Unreadable),
    }
}

fn text_field<'a>(object: &'a JsonValue, key: &str) -> Result<&'a str, Refusal> {
    match field(object, key)? {
        JsonValue::String(text) => Ok(text),
        _ => Err(Refusal::Unreadable),
    }
}

fn int_field(object: &JsonValue, key: &str) -> Result<i64, Refusal> {
    match field(object, key)? {
        JsonValue::Number(text) => json::int(text).ok_or(Refusal::Unreadable),
        _ => Err(Refusal::Unreadable),
    }
}

fn array_field<'a>(object: &'a JsonValue, key: &str) -> Result<&'a [JsonValue], Refusal> {
    match field(object, key)? {
        JsonValue::Array(items) => Ok(items),
        _ => Err(Refusal::Unreadable),
    }
}

fn options_from(value: &JsonValue) -> Result<CategoryModelOptions, Refusal> {
    Ok(CategoryModelOptions {
        minimum_examples: int_field(value, "minimumExamples")?,
        minimum_per_class: int_field(value, "minimumPerClass")?,
        confidence_threshold_bp: int_field(value, "confidenceThresholdBp")?,
        suggestion_floor_bp: int_field(value, "suggestionFloorBp")?,
        half_life_days: int_field(value, "halfLifeDays")?,
        feature_smoothing_milli: int_field(value, "featureSmoothingMilli")?,
        prior_smoothing_milli: int_field(value, "priorSmoothingMilli")?,
        exact_minimum_observations: int_field(value, "exactMinimumObservations")?,
        top_k: int_field(value, "topK")?,
    })
}

struct WeightRow {
    id: String,
    weight: i64,
}

fn weight_rows(row: &JsonValue) -> Result<Vec<WeightRow>, Refusal> {
    array_field(row, "byClass")?
        .iter()
        .map(|entry| Ok(WeightRow { id: text_field(entry, "id")?.to_string(), weight: int_field(entry, "weight")? }))
        .collect()
}

struct ClassRow {
    id: String,
    documents: i64,
    weight: i64,
    feature_total: i64,
}

struct FeatureRow {
    key: String,
    by_class: Vec<WeightRow>,
}

struct ExactRow {
    key: String,
    documents: i64,
    by_class: Vec<WeightRow>,
}

struct Payload {
    anchor_day: DateOnly,
    options: CategoryModelOptions,
    documents: i64,
    classes: Vec<ClassRow>,
    features: Vec<FeatureRow>,
    exact: Vec<ExactRow>,
}

fn payload(root: &JsonValue) -> Result<Payload, Refusal> {
    text_field(root, "format")?;
    int_field(root, "formatVersion")?;
    int_field(root, "featureVersion")?;
    text_field(root, "trainedAt")?;
    let anchor_day = DateOnly::from_iso(text_field(root, "anchorDay")?).ok_or(Refusal::Unreadable)?;
    let options = options_from(field(root, "options")?)?;
    let documents = int_field(root, "documents")?;
    let classes = array_field(root, "classes")?
        .iter()
        .map(|row| {
            Ok(ClassRow {
                id: text_field(row, "id")?.to_string(),
                documents: int_field(row, "documents")?,
                weight: int_field(row, "weight")?,
                feature_total: int_field(row, "featureTotal")?,
            })
        })
        .collect::<Result<Vec<_>, Refusal>>()?;
    let features = array_field(root, "features")?
        .iter()
        .map(|row| Ok(FeatureRow { key: text_field(row, "key")?.to_string(), by_class: weight_rows(row)? }))
        .collect::<Result<Vec<_>, Refusal>>()?;
    let exact = array_field(root, "exact")?
        .iter()
        .map(|row| {
            Ok(ExactRow {
                key: text_field(row, "key")?.to_string(),
                documents: int_field(row, "documents")?,
                by_class: weight_rows(row)?,
            })
        })
        .collect::<Result<Vec<_>, Refusal>>()?;
    Ok(Payload { anchor_day, options, documents, classes, features, exact })
}

/// The model in `data`, or why not: a file of another format, version, set of features or set of
/// options, one that does not read, or one whose counts do not add up.
pub fn model(data: &[u8], expecting: &CategoryModelOptions) -> Result<CategoryModel, Refusal> {
    if data.len() > MAXIMUM_BYTES {
        return Err(Refusal::TooLarge);
    }
    let root = json::parse(data).ok_or(Refusal::Unreadable)?;
    // The header is read first, so a file of another version is refused as one rather than as
    // unreadable because a field of this version is missing from it.
    let format = text_field(&root, "format")?;
    let format_version = int_field(&root, "formatVersion")?;
    let feature_version = int_field(&root, "featureVersion")?;
    if format != FORMAT {
        return Err(Refusal::NotOurFormat);
    }
    if format_version != FORMAT_VERSION {
        return Err(Refusal::AnotherFormatVersion);
    }
    if feature_version != category_features::VERSION {
        return Err(Refusal::AnotherFeatureVersion);
    }
    let payload = payload(&root)?;
    if payload.options != *expecting {
        return Err(Refusal::AnotherSetOfOptions);
    }
    restored(payload)
}

fn id_of(text: &str) -> Result<Uuid, Refusal> {
    Uuid::parse(text).ok_or(Refusal::Unreadable)
}

fn restored(payload: Payload) -> Result<CategoryModel, Refusal> {
    let mut model = CategoryModel::new(payload.options, payload.anchor_day);
    let mut documents_by_class: BTreeMap<Uuid, i64> = BTreeMap::new();
    let mut weight_by_class: BTreeMap<Uuid, i64> = BTreeMap::new();
    let mut total_by_class: BTreeMap<Uuid, i64> = BTreeMap::new();
    for row in &payload.classes {
        let id = id_of(&row.id)?;
        if row.documents < 0 || row.weight < 0 || row.feature_total < 0 {
            return Err(Refusal::NegativeWeight);
        }
        documents_by_class.insert(id, row.documents);
        weight_by_class.insert(id, row.weight);
        total_by_class.insert(id, row.feature_total);
    }
    // A sum past the range of the integer is a file whose counts do not add up.
    let classes_sum = documents_by_class
        .values()
        .try_fold(0i64, |sum, value| sum.checked_add(*value))
        .ok_or(Refusal::CountsDoNotAddUp)?;
    if classes_sum != payload.documents {
        return Err(Refusal::CountsDoNotAddUp);
    }

    let mut feature_weight: BTreeMap<String, BTreeMap<Uuid, i64>> = BTreeMap::new();
    let mut summed: BTreeMap<Uuid, i64> = BTreeMap::new();
    for row in &payload.features {
        let mut by_class = BTreeMap::new();
        for entry in &row.by_class {
            let id = id_of(&entry.id)?;
            if entry.weight < 0 {
                return Err(Refusal::NegativeWeight);
            }
            if !documents_by_class.contains_key(&id) {
                return Err(Refusal::CountsDoNotAddUp);
            }
            by_class.insert(id, entry.weight);
            let sum = summed.entry(id).or_insert(0);
            *sum = sum.checked_add(entry.weight).ok_or(Refusal::CountsDoNotAddUp)?;
        }
        feature_weight.insert(row.key.clone(), by_class);
    }
    let non_zero: BTreeMap<Uuid, i64> =
        total_by_class.iter().filter(|(_, v)| **v != 0).map(|(k, v)| (*k, *v)).collect();
    if summed != non_zero {
        return Err(Refusal::CountsDoNotAddUp);
    }

    let mut exact: BTreeMap<String, Exact> = BTreeMap::new();
    let mut sightings: i64 = 0;
    for row in &payload.exact {
        let mut by_class = BTreeMap::new();
        for entry in &row.by_class {
            let id = id_of(&entry.id)?;
            if entry.weight < 0 {
                return Err(Refusal::NegativeWeight);
            }
            by_class.insert(id, entry.weight);
        }
        // Every sighting is one example, and an example has at most one exact key.
        if row.documents <= 0 {
            return Err(Refusal::CountsDoNotAddUp);
        }
        sightings = sightings.checked_add(row.documents).ok_or(Refusal::CountsDoNotAddUp)?;
        exact.insert(row.key.clone(), Exact { by_class, documents: row.documents });
    }
    if sightings > payload.documents {
        return Err(Refusal::CountsDoNotAddUp);
    }

    model.restore(payload.documents, documents_by_class, weight_by_class, feature_weight, total_by_class, exact);
    Ok(model)
}
