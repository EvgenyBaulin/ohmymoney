//! Port of CoreAccounting/CreditCards/CreditMinimumRules.swift.

use core_kit::model::CreditStatementOverride;
use core_kit::{DateOnly, Uuid};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreditMinimumIssue {
    WrongStatement,
    NegativeMinimum,
    InvalidDeadline,
}

/// The rows a save writes and deletes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreditMinimumChange {
    pub upsert: Option<CreditStatementOverride>,
    pub delete_id: Option<Uuid>,
}

/// Manual minima belong to a particular bank statement.
pub struct CreditMinimumRules;

impl CreditMinimumRules {
    pub fn saving(
        value: Option<&CreditStatementOverride>,
        account_id: Uuid,
        closes_on: DateOnly,
        existing: &[CreditStatementOverride],
    ) -> Result<CreditMinimumChange, CreditMinimumIssue> {
        let current = existing.iter().find(|o| o.account_id == account_id && o.closes_on == closes_on);
        let Some(value) = value else {
            return Ok(CreditMinimumChange { upsert: None, delete_id: current.map(|c| c.id) });
        };
        if value.account_id != account_id || value.closes_on != closes_on {
            return Err(CreditMinimumIssue::WrongStatement);
        }
        if value.minimum_e4.is_negative() {
            return Err(CreditMinimumIssue::NegativeMinimum);
        }
        if value.due <= closes_on {
            return Err(CreditMinimumIssue::InvalidDeadline);
        }
        let mut value = value.clone();
        if let Some(current) = current {
            value.id = current.id;
        }
        Ok(CreditMinimumChange { upsert: Some(value), delete_id: None })
    }
}
