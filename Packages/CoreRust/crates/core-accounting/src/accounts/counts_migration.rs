//! Port of CoreAccounting/Accounts/CountsMigration.swift.

use std::collections::HashMap;

use core_kit::{AmountE4, Uuid};

/// The operation a count points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MigratingCountOperation {
    None,
    Live,
    Binned,
}

/// A compared count of a sheet of accounts written before the update, as the update reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MigratingCount {
    pub id: Uuid,
    pub reconciliation_id: Uuid,
    /// `None` when the stored value does not read as a number: counted as not zero.
    pub difference_e4: Option<AmountE4>,
    pub operation: MigratingCountOperation,
}

/// Whether each compared count of a sheet written before the update records its difference.
pub struct CountsMigration;

impl CountsMigration {
    pub fn records_difference(rows: &[MigratingCount]) -> HashMap<Uuid, bool> {
        let mut sheet_has_operation: HashMap<Uuid, bool> = HashMap::new();
        let mut sheet_all_at_zero: HashMap<Uuid, bool> = HashMap::new();
        for row in rows {
            if row.operation != MigratingCountOperation::None {
                sheet_has_operation.insert(row.reconciliation_id, true);
            }
            let at_zero = row.difference_e4.is_some_and(|d| d.is_zero());
            let all = sheet_all_at_zero.get(&row.reconciliation_id).copied().unwrap_or(true) && at_zero;
            sheet_all_at_zero.insert(row.reconciliation_id, all);
        }
        rows.iter()
            .map(|row| {
                let mode = match row.operation {
                    MigratingCountOperation::Live => true,
                    MigratingCountOperation::Binned => false,
                    MigratingCountOperation::None => {
                        sheet_has_operation.get(&row.reconciliation_id).copied().unwrap_or(false)
                            || sheet_all_at_zero.get(&row.reconciliation_id).copied().unwrap_or(false)
                    }
                };
                (row.id, mode)
            })
            .collect()
    }
}
