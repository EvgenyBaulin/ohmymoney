//! What another app shares with this one and what a recogniser read off a picture: the handoff
//! from a share extension, the flow a document goes to, and the matching of a recognised
//! purchase with the operations of the books.

pub mod import_document_route;
pub mod import_match;
pub mod import_supplement;
pub mod shared_import_item;

pub use import_document_route::ImportDocumentRoute;
pub use import_match::*;
pub use import_supplement::{ImportSupplement, ImportSupplementField};
pub use shared_import_item::{SharedImportFailure, SharedImportItem, SharedImportKind};
