//! Port of CoreAccounting/Accounts/AccountBalances.swift.

use std::collections::{BTreeSet, HashMap, HashSet};

use core_kit::model::{
    BalanceKey, Debt, DebtDirection, DebtEntry, DebtEntryKind, DebtOrigin, PaymentMethod, ReconciledBalance,
    Reconciliation, ReconciliationKind, TransactionEntry, TransactionKind, Transfer,
};
use core_kit::{AmountE4, CalendarContext, DateOnly, Instant, Uuid};

use crate::category_tree::CategoryTree;
use crate::kind_fields::KindFields;
use crate::operation_link::OperationLink;
use crate::quality_resolver::QualityResolver;
use crate::refund_rules::RefundRules;

/// What a movement is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MovementSource {
    Operation(Uuid),
    TransferOut(Uuid),
    TransferIn(Uuid),
    /// A line of a debt journal: money borrowed or lent through the journal alone.
    Journal(Uuid),
}

impl MovementSource {
    /// A text that orders movements of one moment the same way on every platform.
    fn sort_key(&self) -> (u8, Uuid) {
        match self {
            MovementSource::Operation(id) => (0, *id),
            MovementSource::TransferOut(id) => (1, *id),
            MovementSource::TransferIn(id) => (2, *id),
            MovementSource::Journal(id) => (3, *id),
        }
    }
}

/// How much of its moment a movement knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MovementTiming {
    /// `at` is the moment it happened.
    Moment,
    /// Only its day is known, and `at` is the start of that day.
    Day(DateOnly),
    /// Neither: a journal line written without a date.
    Undated,
}

/// One movement of money on one account in one currency.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AccountMovement {
    pub key: BalanceKey,
    pub at: Instant,
    /// Signed, in the currency of `key`: plus came in, minus went out.
    pub amount_e4: AmountE4,
    pub source: MovementSource,
    pub timing: MovementTiming,
}

impl AccountMovement {
    pub fn new(key: BalanceKey, at: Instant, amount_e4: AmountE4, source: MovementSource) -> Self {
        AccountMovement { key, at, amount_e4, source, timing: MovementTiming::Moment }
    }
}

/// The balance of one account in one currency: the latest count of it and what moved since.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountBalance {
    pub key: BalanceKey,
    /// The latest count of the key, or `None` when it was never counted.
    pub anchor: Option<ReconciledBalance>,
    /// The moment of that count.
    pub anchor_at: Option<Instant>,
    /// The day of that count: the day of its moment in the zone it was made in.
    pub anchor_day: Option<DateOnly>,
    /// Σ of `movements`.
    pub moved_since_anchor: AmountE4,
    /// What moved after the count and up to now, oldest first.
    pub movements: Vec<AccountMovement>,
    /// Journal lines dated only by the day of the count, left out.
    pub journal_lines_on_anchor_day: i64,
    /// Journal lines with no date at all, left out.
    pub undated_journal_lines: i64,
}

impl AccountBalance {
    pub fn new(key: BalanceKey) -> Self {
        AccountBalance {
            key,
            anchor: None,
            anchor_at: None,
            anchor_day: None,
            moved_since_anchor: AmountE4::ZERO,
            movements: Vec::new(),
            journal_lines_on_anchor_day: 0,
            undated_journal_lines: 0,
        }
    }

    /// The money on the key now; `None` while it was never counted — a balance is never guessed.
    pub fn amount_e4(&self) -> Option<AmountE4> {
        self.anchor.as_ref().map(|a| a.actual_e4 + self.moved_since_anchor)
    }
}

/// A purchase on credit as the opening line of its debt repeats it: the same debt, day and
/// amount. Each purchase explains one such line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CreditOpening {
    pub debt_id: Uuid,
    pub day: DateOnly,
    pub amount: AmountE4,
}

/// One count of a key: the balance counted, its moment and the day of that moment.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Anchor {
    balance: ReconciledBalance,
    at: Instant,
    day: DateOnly,
}

/// The money on every account, per currency: the latest count of each (account, currency) plus
/// every real movement of money after the moment of that count.
///
/// * A count is a `ReconciledBalance` of a reconciliation of accounts or an opening.
/// * Operations move their account — the main one when they name none — by what moved on it.
///   Lines of the books, purchases on credit and money put into a goal move nothing.
/// * A transfer moves one key down and another up.
/// * Money borrowed or lent through a debt journal alone moves the account of its line.
/// * Nothing is converted; someone else's card has no balance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountBalances {
    balances: HashMap<BalanceKey, AccountBalance>,
    /// Every movement of every key, oldest first — up to now and after.
    movements_by_key: HashMap<BalanceKey, Vec<AccountMovement>>,
    /// Every count of every key, in the order of the book.
    anchors_by_key: HashMap<BalanceKey, Vec<Anchor>>,
    keys: Vec<BalanceKey>,
    unassigned_operations: i64,
    now: Instant,
    calendar: CalendarContext,
}

impl AccountBalances {
    pub fn empty() -> Self {
        AccountBalances {
            balances: HashMap::new(),
            movements_by_key: HashMap::new(),
            anchors_by_key: HashMap::new(),
            keys: Vec::new(),
            unassigned_operations: 0,
            now: Instant::EPOCH,
            calendar: CalendarContext::utc(),
        }
    }

    /// The balances as of `now`. `reconciliations` give the kind and the moment of each count;
    /// `balances` are the counts in the order of the book; `debts` are every debt, closed ones
    /// included; `calendar` gives the days.
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        entries: &[TransactionEntry],
        transfers: &[Transfer],
        debt_entries: &[DebtEntry],
        debts: &HashMap<Uuid, Debt>,
        reconciliations: &[Reconciliation],
        balances: &[ReconciledBalance],
        accounts: &[PaymentMethod],
        tree: &CategoryTree,
        now: Instant,
        calendar: &CalendarContext,
    ) -> AccountBalances {
        let main_id = accounts.iter().find(|a| a.is_default && !a.archived).map(|a| a.id);
        let mut movements: HashMap<BalanceKey, Vec<AccountMovement>> = HashMap::new();
        let mut unassigned = 0;

        for entry in entries {
            if let Some(moved) = Self::movement(entry, main_id, tree) {
                movements.entry(moved.key.clone()).or_default().push(moved);
            } else if main_id.is_none()
                && entry.transaction.payment_method_id.is_none()
                && !entry.transaction.is_deleted()
            {
                unassigned += 1;
            }
        }
        for transfer in transfers {
            let from = transfer.from();
            let to = transfer.to();
            movements.entry(from.clone()).or_default().push(AccountMovement::new(
                from,
                transfer.occurred_at,
                -transfer.from_amount_e4,
                MovementSource::TransferOut(transfer.id),
            ));
            movements.entry(to.clone()).or_default().push(AccountMovement::new(
                to,
                transfer.occurred_at,
                transfer.to_amount_e4,
                MovementSource::TransferIn(transfer.id),
            ));
        }
        let mut openings = Self::credit_openings(entries, calendar);
        for line in debt_entries {
            let Some(debt) = debts.get(&line.debt_id) else { continue };
            let Some(moved) = Self::journal_movement(line, debt, main_id, &mut openings, calendar) else { continue };
            movements.entry(moved.key.clone()).or_default().push(moved);
        }
        // Someone else's card keeps no balance.
        let borrowed: HashSet<Uuid> = accounts.iter().filter(|a| a.is_borrowed()).map(|a| a.id).collect();
        if !borrowed.is_empty() {
            movements.retain(|key, _| !borrowed.contains(&key.account_id));
        }
        for list in movements.values_mut() {
            list.sort_by_key(|l| (l.at, l.source.sort_key()));
        }

        // A count is on the day of its moment in the zone it was made in.
        let mut counted: HashMap<Uuid, (Instant, DateOnly)> = HashMap::new();
        for reconciliation in reconciliations.iter().filter(|r| r.kind != ReconciliationKind::Total) {
            let Some(at) = reconciliation.reconciled_at else { continue };
            counted.entry(reconciliation.id).or_insert((at, calendar.day_of_reconciliation(reconciliation)));
        }
        let mut anchors: HashMap<BalanceKey, Vec<Anchor>> = HashMap::new();
        for balance in balances.iter().filter(|b| !borrowed.contains(&b.account_id)) {
            let Some((at, day)) = counted.get(&balance.reconciliation_id) else { continue };
            anchors.entry(balance.key()).or_default().push(Anchor { balance: balance.clone(), at: *at, day: *day });
        }

        let mut keys: BTreeSet<BalanceKey> = movements.keys().cloned().collect();
        keys.extend(anchors.keys().cloned());
        for account in accounts.iter().filter(|a| !a.archived && a.has_balance()) {
            for currency in account.currencies() {
                keys.insert(BalanceKey::new(account.id, currency));
            }
        }
        let mut result = AccountBalances {
            balances: HashMap::new(),
            movements_by_key: movements,
            anchors_by_key: anchors,
            keys: keys.into_iter().collect(),
            unassigned_operations: unassigned,
            now,
            calendar: calendar.clone(),
        };
        let mut computed = HashMap::new();
        for key in &result.keys {
            let anchor = result.anchors_by_key.get(key).and_then(|a| a.last());
            computed.insert(key.clone(), result.balance_of(key, anchor, now));
        }
        result.balances = computed;
        result
    }

    /// Live accounts × their currencies, and every other key with a count or a movement.
    pub fn keys(&self) -> &[BalanceKey] {
        &self.keys
    }

    /// Live operations with no account while there is no main account to take them.
    pub fn unassigned_operations(&self) -> i64 {
        self.unassigned_operations
    }

    /// The moment the balances are worked out for.
    pub fn now(&self) -> Instant {
        self.now
    }

    pub fn get(&self, key: &BalanceKey) -> Option<&AccountBalance> {
        self.balances.get(key)
    }

    /// The balance of the key at `instant`: its latest count made by then plus what moved after
    /// the count and up to `instant`; `None` when the key was not counted by then.
    pub fn balance(&self, key: &BalanceKey, instant: Instant) -> Option<AmountE4> {
        let anchor = self.anchors_by_key.get(key).and_then(|a| a.iter().rev().find(|a| a.at <= instant));
        self.balance_of(key, anchor, instant).amount_e4()
    }

    /// The movements of the key after `after` and up to `through`, oldest first.
    pub fn movements(&self, key: &BalanceKey, after: Instant, through: Instant) -> Vec<AccountMovement> {
        self.movements_by_key
            .get(key)
            .map(|list| list.iter().filter(|m| m.at > after && m.at <= through).cloned().collect())
            .unwrap_or_default()
    }

    /// The latest count of the key and its moment.
    pub fn latest_anchor(&self, key: &BalanceKey) -> Option<(ReconciledBalance, Instant)> {
        self.anchors_by_key.get(key).and_then(|a| a.last()).map(|a| (a.balance.clone(), a.at))
    }

    /// The moment everything written on the key has happened by.
    pub fn moment_ahead(&self, key: &BalanceKey) -> Instant {
        let last = self.movements_by_key.get(key).and_then(|m| m.last()).map(|m| m.at).unwrap_or(self.now);
        std::cmp::max(self.now, last)
    }

    /// The money on the key once everything written on it has happened.
    pub fn balance_ahead(&self, key: &BalanceKey) -> Option<AmountE4> {
        self.balance(key, self.moment_ahead(key))
    }

    /// The moment of the latest movement of the key once `removed` are taken away.
    pub fn latest_movement(&self, key: &BalanceKey, removed: &[AccountMovement]) -> Option<Instant> {
        let mut taken: HashMap<&AccountMovement, i64> = HashMap::new();
        for movement in removed.iter().filter(|m| m.key == *key) {
            *taken.entry(movement).or_default() += 1;
        }
        for movement in self.movements_by_key.get(key).map(|m| m.as_slice()).unwrap_or_default().iter().rev() {
            if let Some(count) = taken.get_mut(movement)
                && *count > 0
            {
                *count -= 1;
                continue;
            }
            if movement.timing == MovementTiming::Undated {
                continue;
            }
            return Some(movement.at);
        }
        None
    }

    /// The latest instant a movement may have happened at: its moment, or for one known only by
    /// its day the last second of that day; `None` for a journal line with no date.
    pub fn last_instant(&self, movement: &AccountMovement) -> Option<Instant> {
        match movement.timing {
            MovementTiming::Moment => Some(movement.at),
            MovementTiming::Day(day) => {
                let calendar = &self.calendar;
                let next = calendar.day_of(calendar.start_of_day(day).adding_seconds(36 * 3600));
                Some(calendar.start_of_day(next).adding_seconds(-1))
            }
            MovementTiming::Undated => None,
        }
    }

    /// The latest instant any movement of the key may have happened at once `removed` are taken
    /// away.
    pub fn latest_instant(&self, key: &BalanceKey, removed: &[AccountMovement]) -> Option<Instant> {
        let mut taken: HashMap<&AccountMovement, i64> = HashMap::new();
        for movement in removed.iter().filter(|m| m.key == *key) {
            *taken.entry(movement).or_default() += 1;
        }
        let mut latest: Option<Instant> = None;
        for movement in self.movements_by_key.get(key).map(|m| m.as_slice()).unwrap_or_default() {
            if let Some(count) = taken.get_mut(movement)
                && *count > 0
            {
                *count -= 1;
                continue;
            }
            let Some(instant) = self.last_instant(movement) else { continue };
            if latest.is_none_or(|l| instant > l) {
                latest = Some(instant);
            }
        }
        latest
    }

    /// Whether the key was ever counted or ever moved, at any moment.
    pub fn has_history(&self, key: &BalanceKey) -> bool {
        self.anchors_by_key.get(key).is_some_and(|a| !a.is_empty())
            || self.movements_by_key.get(key).is_some_and(|m| !m.is_empty())
    }

    /// Every count of the key, in the order of the book, each with its moment.
    pub fn anchors(&self, key: &BalanceKey) -> Vec<(ReconciledBalance, Instant)> {
        self.anchors_by_key.get(key).map(|a| a.iter().map(|a| (a.balance.clone(), a.at)).collect()).unwrap_or_default()
    }

    /// The owner's day of `instant`, read in the calendar the balances were worked out in.
    pub fn day(&self, instant: Instant) -> DateOnly {
        self.calendar.day_of(instant)
    }

    /// The day of a count: the day of its moment in the zone it was made in.
    pub fn count_day(&self, count: &ReconciledBalance, at: Instant) -> DateOnly {
        self.anchors_by_key
            .get(&count.key())
            .and_then(|a| a.iter().find(|a| a.balance.id == count.id))
            .map(|a| a.day)
            .unwrap_or_else(|| self.day(at))
    }

    /// What moved on the key after `after` and up to `through`, signed.
    pub fn moved(&self, key: &BalanceKey, after: Instant, through: Instant) -> AmountE4 {
        let start = Anchor {
            balance: ReconciledBalance {
                reconciliation_id: Uuid::new_v4(),
                account_id: key.account_id,
                currency: key.currency.clone(),
                actual_e4: AmountE4::ZERO,
                ..Default::default()
            },
            at: after,
            day: self.calendar.day_of(after),
        };
        self.balance_of(key, Some(&start), through).moved_since_anchor
    }

    /// What the books expect for the count `count_id`: the count before it plus what moved
    /// between the two. `None` for a first count and for a count these balances do not hold.
    pub fn expected(&self, count_id: Uuid) -> Option<AmountE4> {
        for (key, anchors) in &self.anchors_by_key {
            let Some(index) = anchors.iter().position(|a| a.balance.id == count_id) else { continue };
            if index == 0 {
                return None;
            }
            let previous = &anchors[index - 1];
            return Some(
                previous.balance.actual_e4 + self.balance_of(key, Some(previous), anchors[index].at).moved_since_anchor,
            );
        }
        None
    }

    /// Whether a movement lies in the window of a count made at `through` whose previous count was
    /// made at `after`.
    pub fn window_holds(&self, movement: &AccountMovement, after: Instant, through: Instant) -> bool {
        match movement.timing {
            MovementTiming::Undated => return false,
            MovementTiming::Day(day) => {
                if day == self.calendar.day_of(after) {
                    return false;
                }
            }
            MovementTiming::Moment => {}
        }
        movement.at > after && movement.at <= through
    }

    /// The count whose window holds the movement.
    pub fn count_holding(&self, movement: &AccountMovement) -> Option<ReconciledBalance> {
        let anchors = self.anchors_by_key.get(&movement.key)?;
        for index in 1..anchors.len() {
            if self.window_holds(movement, anchors[index - 1].at, anchors[index].at) {
                return Some(anchors[index].balance.clone());
            }
        }
        None
    }

    fn balance_of(&self, key: &BalanceKey, anchor: Option<&Anchor>, end: Instant) -> AccountBalance {
        let mut balance = AccountBalance {
            anchor: anchor.map(|a| a.balance.clone()),
            anchor_at: anchor.map(|a| a.at),
            anchor_day: anchor.map(|a| a.day),
            ..AccountBalance::new(key.clone())
        };
        for movement in self.movements_by_key.get(key).map(|m| m.as_slice()).unwrap_or_default() {
            match movement.timing {
                MovementTiming::Undated => {
                    balance.undated_journal_lines += 1;
                    continue;
                }
                MovementTiming::Day(day) => {
                    if Some(day) == anchor.map(|a| a.day) {
                        balance.journal_lines_on_anchor_day += 1;
                        continue;
                    }
                }
                MovementTiming::Moment => {}
            }
            if movement.at > end {
                continue;
            }
            if let Some(anchor) = anchor
                && movement.at <= anchor.at
            {
                continue;
            }
            balance.movements.push(movement.clone());
            balance.moved_since_anchor += movement.amount_e4;
        }
        balance
    }

    /// Whether an operation moves money between the owner's accounts at all.
    pub fn moves_money(entry: &TransactionEntry, tree: &CategoryTree) -> bool {
        let masked = KindFields::masked(entry);
        let transaction = &masked.transaction;
        if transaction.is_deleted() {
            return false;
        }
        if OperationLink::from_external_id(transaction.external_id.as_deref()).is_some_and(|l| l.is_bookkeeping()) {
            return false;
        }
        if transaction.kind == TransactionKind::Expense && transaction.credit_debt_id.is_some() {
            return false;
        }
        // A refund the owner is still waiting for has not reached the account yet.
        if transaction.kind == TransactionKind::Refund && transaction.refund_waiting_until.is_some() {
            return false;
        }
        // The part of a returned thing bought in instalments that the bank took off the debt.
        if transaction.kind == TransactionKind::Refund
            && RefundRules::instalment_return_key_of(transaction.external_id.as_deref()).is_some()
        {
            return false;
        }
        if matches!(transaction.kind, TransactionKind::Expense | TransactionKind::Refund)
            && KindFields::is_goal_only(entry, tree)
        {
            return false;
        }
        true
    }

    /// The one movement of an operation, or `None` when it moves nothing or has no account.
    pub fn movement(entry: &TransactionEntry, main_id: Option<Uuid>, tree: &CategoryTree) -> Option<AccountMovement> {
        let masked = KindFields::masked(entry);
        let transaction = &masked.transaction;
        if !Self::moves_money(&masked, tree) {
            return None;
        }
        let account_id = transaction.payment_method_id.or(main_id)?;
        let moved = transaction.moved_money();
        let mut amount = moved.amount;
        if matches!(transaction.kind, TransactionKind::Expense | TransactionKind::Refund) {
            let goals: Vec<bool> = masked
                .parts
                .iter()
                .map(|p| QualityResolver::is_goal_contribution(p.goal_id, p.category_id, tree))
                .collect();
            if goals.contains(&true) {
                let weights: Vec<AmountE4> = masked.parts.iter().map(|p| p.amount_e4).collect();
                let shares = moved.amount.allocated(&weights, transaction.amount_e4);
                amount = AmountE4::sum(shares.into_iter().zip(goals).filter(|(_, goal)| !goal).map(|(s, _)| s));
            }
        }
        let signed = if transaction.kind == TransactionKind::Expense { -amount } else { amount };
        Some(AccountMovement::new(
            BalanceKey::new(account_id, moved.currency),
            transaction.occurred_at,
            signed,
            MovementSource::Operation(transaction.id),
        ))
    }

    /// Every purchase on credit, deleted ones too.
    pub fn credit_openings(entries: &[TransactionEntry], calendar: &CalendarContext) -> HashMap<CreditOpening, i64> {
        let mut openings = HashMap::new();
        for entry in entries.iter().filter(|e| e.transaction.kind == TransactionKind::Expense) {
            let Some(debt_id) = entry.transaction.credit_debt_id else { continue };
            let key = CreditOpening {
                debt_id,
                day: calendar.day_of_transaction(&entry.transaction),
                amount: entry.transaction.amount_e4,
            };
            *openings.entry(key).or_insert(0) += 1;
        }
        openings
    }

    /// The money a line of a debt journal moved on an account, or `None` when it moved none: only
    /// a `borrowed` line written without an operation, not the price of a purchase on credit.
    pub fn journal_movement(
        line: &DebtEntry,
        debt: &Debt,
        main_id: Option<Uuid>,
        openings: &mut HashMap<CreditOpening, i64>,
        calendar: &CalendarContext,
    ) -> Option<AccountMovement> {
        if line.kind != DebtEntryKind::Borrowed || line.transaction_id.is_some() || line.debt_id != debt.id {
            return None;
        }
        let lent = debt.direction == DebtDirection::OwedToMe;
        if !lent && debt.origin == DebtOrigin::Purchase {
            return None;
        }
        let day = line.date.or_else(|| line.occurred_at.map(|at| calendar.day_of(at)));
        if !lent && let Some(day) = day {
            let key = CreditOpening { debt_id: debt.id, day, amount: line.amount_e4 };
            if let Some(count) = openings.get_mut(&key)
                && *count > 0
            {
                *count -= 1;
                return None;
            }
        }
        let account_id = line.payment_method_id.or(main_id)?;
        let key = BalanceKey::new(account_id, line.account_currency.clone().unwrap_or_else(|| debt.currency.clone()));
        let magnitude = line.account_amount_e4.unwrap_or_else(|| line.amount_e4.magnitude());
        let signed = if lent { -magnitude } else { magnitude };
        let source = MovementSource::Journal(line.id);
        if let Some(moment) = line.occurred_at {
            return Some(AccountMovement::new(key, moment, signed, source));
        }
        if let Some(day) = day {
            return Some(AccountMovement {
                key,
                at: calendar.start_of_day(day),
                amount_e4: signed,
                source,
                timing: MovementTiming::Day(day),
            });
        }
        Some(AccountMovement {
            key,
            at: Self::DISTANT_PAST,
            amount_e4: signed,
            source,
            timing: MovementTiming::Undated,
        })
    }

    /// `Date.distantPast` of Foundation.
    pub const DISTANT_PAST: Instant = Instant::from_seconds(-62_135_769_600);
}
