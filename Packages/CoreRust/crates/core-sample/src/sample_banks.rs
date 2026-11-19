//! Port of CoreSample/SampleBanks.swift.

use std::collections::HashMap;

use core_accounting::banks::banks_migration::{BanksMigration, MigratingBankAccount};
use core_kit::Uuid;

use crate::sample_data_set::SampleDataSet;

impl SampleDataSet {
    /// The set with every account under a bank, as an update of the books leaves them: a bank of
    /// the account's own name (`BanksMigration`), accounts called alike under one. Derived from
    /// the accounts, never drawn — no id, moment or amount of any row moves. A bank or an account
    /// already filed stays; doing it twice changes nothing more.
    pub fn assigning_banks(&self) -> SampleDataSet {
        let plan = BanksMigration::plan(
            &self
                .payment_methods
                .iter()
                .map(|m| MigratingBankAccount {
                    id: m.id,
                    name: m.name.clone(),
                    archived: m.archived,
                    has_bank: m.bank_id.is_some(),
                })
                .collect::<Vec<_>>(),
            &[],
        );
        if plan.assignments.is_empty() {
            return self.clone();
        }
        let mut set = self.clone();
        let mut banks: HashMap<Uuid, Uuid> = HashMap::new();
        for assignment in &plan.assignments {
            banks.entry(assignment.account).or_insert(assignment.bank);
        }
        for account in &mut set.payment_methods {
            if account.bank_id.is_none()
                && let Some(bank) = banks.get(&account.id)
            {
                account.bank_id = Some(*bank);
            }
        }
        set.banks = self.banks.iter().cloned().chain(plan.banks).collect();
        set
    }
}
