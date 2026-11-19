//! Port of CoreKit/Model/CashbackChoice.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// «Категория банка → ваша»: what a bank calls a category of its monthly choice, and the
/// owner's category it stands for (`bank_cashback_categories`). Each bank keeps its own table,
/// since one bank's «Супермаркеты» is not another's; one label may stand for several of the
/// owner's categories, each a row of its own.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BankCategoryMapping {
    pub id: Uuid,
    pub bank_id: Uuid,
    /// The bank's words, as the owner typed them.
    pub label: String,
    /// A category or a subcategory of expenses; its subcategories go with it.
    pub category_id: Uuid,
    /// Merchant codes the bank counts in this label. A purchase that has a code and meets a row
    /// with a non-empty list belongs to the label by the code alone; a purchase without a code,
    /// or a row without a list, goes by `categoryId` as before.
    #[serde(default)]
    pub include_codes: MerchantCodeList,
    /// Merchant codes the bank leaves out of this label (they win over `includeCodes`).
    #[serde(default)]
    pub exclude_codes: MerchantCodeList,
}

impl Default for BankCategoryMapping {
    fn default() -> Self {
        BankCategoryMapping {
            id: Uuid::new_v4(),
            bank_id: Default::default(),
            label: Default::default(),
            category_id: Default::default(),
            include_codes: MerchantCodeList::empty(),
            exclude_codes: MerchantCodeList::empty(),
        }
    }
}

/// One category a bank offers for a month (`cashback_offers`): its label and percent, on an
/// account or on one of its cards, and whether the owner took it. Taking an offer writes the
/// month's rule of the account (`CashbackRule` with `month`), which is what every figure of
/// cashback reads; the offer is the memory of what was on the table.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CashbackOffer {
    pub id: Uuid,
    pub account_id: Uuid,
    /// `nil`: the account's own offer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_id: Option<Uuid>,
    pub month: MonthKey,
    pub label: String,
    pub percent: CashbackPercent,
    pub chosen: bool,
}

impl Default for CashbackOffer {
    fn default() -> Self {
        CashbackOffer {
            id: Uuid::new_v4(),
            account_id: Default::default(),
            card_id: None,
            month: Default::default(),
            label: Default::default(),
            percent: Default::default(),
            chosen: false,
        }
    }
}

impl BankCategoryMapping {
    pub fn has_codes(&self) -> bool {
        !self.include_codes.is_empty() || !self.exclude_codes.is_empty()
    }

    /// A label of the bank as labels are compared: trimmed, lower case, «ё» as «е».
    pub fn normalized(label: &str) -> String {
        text::lowercased(text::trimmed(label)).replace('ё', "е")
    }
}
