//! Who wrote a row: the owner, or the app itself from other rows (a reconciliation difference,
//! interest, the surplus of money back, a fee, a tax). Both go into the journal alike — the
//! owner chose to keep everything —, and both are weighed by the same rules: two devices that
//! computed the same row the same way have nothing to choose between, two that computed it
//! differently (one was offline while the books under it changed) wait in the list of
//! conflicts like any other row, out of the sums until the owner chooses. The role only says
//! how the list words it.

use crate::swift_text;
use crate::sync_format::{Fields, SyncValue, field};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncRowRole {
    Owner,
    Computed,
}

impl SyncRowRole {
    /// The prefixes of `external_id` of the operations and transfers the app writes itself.
    pub const COMPUTED_PREFIXES: [&'static str; 13] = [
        "reconcile:",
        "reimb:",
        "writeoff:",
        "transfer:",
        "ccinterest:",
        "debtinterest:",
        "debtmarkup:",
        "debtcost:",
        "instreturn:",
        "pledgeloss:",
        "npd:",
        "tax:",
        "alloc:",
    ];

    pub fn of(table: &str, fields: &Fields) -> SyncRowRole {
        if !swift_text::equal(table, "transactions") && !swift_text::equal(table, "transfers") {
            return SyncRowRole::Owner;
        }
        let Some(SyncValue::String(external)) = field(fields, "external_id") else { return SyncRowRole::Owner };
        if Self::COMPUTED_PREFIXES.iter().any(|prefix| swift_text::has_prefix(external, prefix)) {
            SyncRowRole::Computed
        } else {
            SyncRowRole::Owner
        }
    }
}
