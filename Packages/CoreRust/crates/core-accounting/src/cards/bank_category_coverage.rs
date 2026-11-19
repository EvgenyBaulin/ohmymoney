//! Port of CoreAccounting/Cards/BankCategoryCoverage.swift.

use core_kit::Uuid;
use core_kit::model::{BankCategoryMapping, MerchantCode};

use crate::category_tree::CategoryTree;

/// Which purchases the rows of a bank's table «категория банка → ваша» take, merchant codes
/// counted.
pub struct BankCategoryCoverage;

impl BankCategoryCoverage {
    /// Whether `rows` cover a purchase of `category_id` with merchant code `mcc`: by the code when
    /// the row has lists (an excluded code loses, a non-empty include list must hold it), else by
    /// the row's category and what lies under it.
    pub fn covers(
        rows: &[BankCategoryMapping],
        category_id: Option<Uuid>,
        mcc: Option<&str>,
        tree: &CategoryTree,
    ) -> bool {
        let code = MerchantCode::normalized(mcc);
        rows.iter().any(|row| {
            if let Some(code) = code.as_deref()
                && row.has_codes()
            {
                if row.exclude_codes.contains_mcc(Some(code)) {
                    return false;
                }
                if !row.include_codes.is_empty() {
                    return row.include_codes.contains_mcc(Some(code));
                }
            }
            Self::is_under(category_id, row.category_id, tree)
        })
    }

    /// Whether one of `rows` names `mcc` in its include list and does not exclude it.
    pub fn names(rows: &[BankCategoryMapping], mcc: Option<&str>) -> bool {
        let Some(code) = MerchantCode::normalized(mcc) else { return false };
        rows.iter().any(|r| r.include_codes.contains_mcc(Some(&code)) && !r.exclude_codes.contains_mcc(Some(&code)))
    }

    /// Whether `id` is `ancestor` or lies under it.
    pub fn is_under(id: Option<Uuid>, ancestor: Uuid, tree: &CategoryTree) -> bool {
        let mut current = id;
        let mut depth = 0;
        while let Some(value) = current {
            if depth >= 8 {
                break;
            }
            if value == ancestor {
                return true;
            }
            current = tree.parent(Some(value)).map(|p| p.id);
            depth += 1;
        }
        false
    }
}
