//! Port of CoreKit/Model/TaxDeduction.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// What a personal income tax deduction may be claimed for. The raw value is what the database
    /// keeps (`transaction_parts.tax_deduction`, `debts.tax_deduction`,
    /// `payment_methods.tax_deduction`) and what the CSV writes; it never changes once shipped, and a
    /// later build may add a value, which this one reads as none.
    pub enum TaxDeductionKind {
        /// Treatment and medicines for the owner or the family.
        Medical = "medical",
        /// Expensive treatment from the government's list: no limit.
        MedicalExpensive = "medical_expensive",
        /// The owner's own education (or a brother's or sister's).
        Education = "education",
        /// A child's education: its own limit per child.
        EducationChild = "education_child",
        /// Sport and fitness services.
        Sport = "sport",
        /// A contribution to an individual investment account.
        Iis = "iis",
        /// The interest paid on a mortgage.
        MortgageInterest = "mortgage_interest",
    }
}

impl TaxDeductionKind {
    pub const PART_KINDS: [TaxDeductionKind; 6] =
        [Self::Medical, Self::MedicalExpensive, Self::Education, Self::EducationChild, Self::Sport, Self::Iis];
    pub const DEBT_KINDS: [TaxDeductionKind; 1] = [Self::MortgageInterest];
    pub const ACCOUNT_KINDS: [TaxDeductionKind; 1] = [Self::Iis];

    /// The kinds that share the social limit of the deduction.
    pub fn shares_social_limit(self) -> bool {
        self == Self::Medical || self == Self::Education || self == Self::Sport
    }

    pub fn part(stored: Option<&str>) -> Option<Self> {
        stored.and_then(Self::from_raw_value).filter(|k| Self::PART_KINDS.contains(k))
    }

    pub fn debt(stored: Option<&str>) -> Option<Self> {
        stored.and_then(Self::from_raw_value).filter(|k| Self::DEBT_KINDS.contains(k))
    }

    pub fn account(stored: Option<&str>) -> Option<Self> {
        stored.and_then(Self::from_raw_value).filter(|k| Self::ACCOUNT_KINDS.contains(k))
    }
}
