//! Port of CoreAnalytics/Ledger.swift.

use std::collections::{HashMap, HashSet};

use core_accounting::category_tree::CategoryTree;
use core_accounting::income_rule::IncomeRule;
use core_accounting::kind_fields::KindFields;
use core_accounting::my_expenses_rule::MyExpensesRule;
use core_accounting::operation_link::OperationLink;
use core_accounting::quality_resolver::{ManualQualityHistory, QualityResolver};
use core_accounting::refund_index::RefundIndex;
use core_accounting::row_totals::RowTotals;
use core_csv::csv_value;
use core_kit::kit::name_key::NameKey;
use core_kit::model::{
    Debt, ForWhom, Quality, QualitySource, ReimbursementLink, ReimbursementStatus, SystemRole, Transaction,
    TransactionEntry, TransactionKind,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Instant, MonthKey, Uuid};

use crate::dataset::Dataset;
use crate::period::{DayArithmetic, DayRange, Period};

/// One part of one live operation, with everything the analytics ask about it already worked
/// out. Overview, Analytics, Reports and the Transactions filter all read these rows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LedgerRow {
    pub transaction_id: Uuid,
    pub part_id: Uuid,
    /// Position of the part inside its operation; 0 is the first part.
    pub part_index: usize,
    pub kind: TransactionKind,
    /// The day of the operation, in the calendar the ledger was built with.
    pub day: DateOnly,
    /// The moment of the operation.
    pub occurred_at: Instant,
    pub day_number: i64,
    /// 1 = Monday … 7 = Sunday.
    pub weekday: i64,
    /// The month the money belongs to: `period_month ?? month of the date` for income, the month
    /// of the date for everything else.
    pub month: MonthKey,
    pub currency: CurrencyCode,
    /// The part in the operation's own currency.
    pub amount_e4: AmountE4,
    /// The part in rubles.
    pub amount_rub_e4: AmountE4,
    /// Its signed contribution to my expenses; a refund taken back from a purchase counts in the
    /// purchase, which comes in cheaper by what its refunds took back.
    pub contribution: AmountE4,
    /// On a refund part: the purchase part it takes back from, when that purchase is live.
    pub refund_of_part_id: Option<Uuid>,
    /// On a purchase part: what its refunds took back, in the operation's currency and in rubles.
    pub refunded_e4: AmountE4,
    pub refunded_rub_e4: AmountE4,
    pub category_id: Option<Uuid>,
    /// The top-level category the part is filed under.
    pub root_category_id: Option<Uuid>,
    pub system_role: Option<SystemRole>,
    /// The stored quality, or the one `QualityResolver` gives; `None` for income and
    /// reimbursements.
    pub quality: Option<Quality>,
    pub for_whom: ForWhom,
    pub for_person_id: Option<Uuid>,
    pub place_id: Option<Uuid>,
    pub payment_method_id: Option<Uuid>,
    pub event_id: Option<Uuid>,
    pub goal_id: Option<Uuid>,
    pub reimbursable: bool,
    pub reimbursement_status: Option<ReimbursementStatus>,
    pub debtor_person_id: Option<Uuid>,
    pub is_goal_contribution: bool,
    pub debt_id: Option<Uuid>,
    pub credit_debt_id: Option<Uuid>,
    /// What the operation was written for by the app itself, from its `external_id`.
    pub link: Option<OperationLink>,
    /// The card that paid, a card of `payment_method_id`; `None` — the account itself.
    pub card_id: Option<Uuid>,
    /// The owner marked the operation «разовое».
    pub is_one_off: bool,
}

impl LedgerRow {
    /// The person the part is about: whom it was for, or who owes it.
    pub fn person_id(&self) -> Option<Uuid> {
        self.for_person_id.or(self.debtor_person_id)
    }

    pub fn is_first_part(&self) -> bool {
        self.part_index == 0
    }

    pub fn is_income(&self) -> bool {
        IncomeRule::is_income_kind(self.kind, self.link.as_ref())
    }
}

/// How a ledger came from the one before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerChange {
    /// The `identity` of the ledger this one was worked out from.
    pub parent: Uuid,
    /// Operations that are new, replaced or gone.
    pub operations: HashSet<Uuid>,
}

type Companions = HashMap<String, (AmountE4, AmountE4)>;

/// The flat, sorted list of every part of every live operation, built once per `Dataset` and
/// shared by every section of every window.
#[derive(Debug, Clone)]
pub struct Ledger {
    pub dataset: Dataset,
    pub calendar: CalendarContext,
    pub tree: CategoryTree,
    /// Sorted by day, then by the moment of the operation, then by part.
    pub rows: Vec<LedgerRow>,
    /// The first day with a live operation of any kind.
    pub first_day: Option<DateOnly>,
    rows_by_month: HashMap<MonthKey, Vec<usize>>,
    row_index_by_part: HashMap<Uuid, usize>,
    entries_by_id: HashMap<Uuid, TransactionEntry>,
    search_keys: HashMap<Uuid, String>,
    returned_by_part: HashMap<Uuid, AmountE4>,
    companions_by_part: Companions,
    /// Which refunds take back from which purchase parts, over the live operations.
    pub refund_index: RefundIndex,
    builder: RowBuilder,
    /// Tells this ledger from another one.
    pub identity: Uuid,
    /// How this ledger came from the one before it; `None` for a ledger built whole.
    pub change: Option<LedgerChange>,
}

impl Ledger {
    /// The most operations a delta is worked out for; a bigger change is built whole.
    const DELTA_LIMIT: usize = 64;

    pub fn new(dataset: Dataset, calendar: CalendarContext) -> Ledger {
        let tree = CategoryTree::new(&dataset.categories);
        let debts = dataset.debts_by_id();
        let refunds = RefundIndex::new(&dataset.entries, &debts);
        let builder = RowBuilder {
            tree: tree.clone(),
            debts,
            history: ManualQualityHistory::from_entries(&dataset.entries),
            refunds: refunds.clone(),
            names: SearchNames::new(&dataset),
        };

        let mut alive: Vec<(&TransactionEntry, DateOnly)> = dataset
            .entries
            .iter()
            .filter(|e| !e.transaction.is_deleted())
            .map(|e| (e, calendar.day_of_transaction(&e.transaction)))
            .collect();
        alive.sort_by(|(l, ld), (r, rd)| {
            (ld, l.transaction.occurred_at, l.id()).cmp(&(rd, r.transaction.occurred_at, r.id()))
        });

        let mut rows: Vec<LedgerRow> = Vec::with_capacity(alive.len() * 2);
        let mut entries_by_id = HashMap::new();
        let mut search_keys = HashMap::new();
        let mut companions = Companions::new();
        for (stored, day) in &alive {
            entries_by_id.insert(stored.id(), (*stored).clone());
            Self::add_companion(&stored.transaction, &mut companions);
            let (made, key) = builder.make(stored, *day);
            search_keys.insert(stored.id(), key);
            rows.extend(made);
        }
        let first_day = alive.first().map(|(_, day)| *day);
        let (rows_by_month, row_index_by_part) = Self::indexes(&rows);
        let returned_by_part = Self::returned(&dataset.links, &entries_by_id, &row_index_by_part);
        Ledger {
            dataset,
            calendar,
            tree,
            rows,
            first_day,
            rows_by_month,
            row_index_by_part,
            entries_by_id,
            search_keys,
            returned_by_part,
            companions_by_part: companions,
            refund_index: refunds,
            builder,
            identity: Uuid::new_v4(),
            change: None,
        }
    }

    /// The shortfalls and write-offs the app wrote for a part paid for somebody else.
    fn add_companion(transaction: &Transaction, companions: &mut Companions) {
        match OperationLink::from_external_id(transaction.external_id.as_deref()) {
            Some(OperationLink::Shortfall { part, .. }) => {
                companions.entry(part.to_lowercase()).or_default().0 += transaction.amount_rub_e4;
            }
            Some(OperationLink::RemainderWriteOff { part, .. }) => {
                companions.entry(part.to_lowercase()).or_default().1 += transaction.amount_rub_e4;
            }
            _ => {}
        }
    }

    fn indexes(rows: &[LedgerRow]) -> (HashMap<MonthKey, Vec<usize>>, HashMap<Uuid, usize>) {
        let mut rows_by_month: HashMap<MonthKey, Vec<usize>> = HashMap::new();
        let mut row_index_by_part = HashMap::with_capacity(rows.len());
        for (index, row) in rows.iter().enumerate() {
            rows_by_month.entry(row.month).or_default().push(index);
            row_index_by_part.insert(row.part_id, index);
        }
        (rows_by_month, row_index_by_part)
    }

    /// A link counts only while both the reimbursement and the operation of the part it closes
    /// are alive.
    fn returned(
        links: &[ReimbursementLink],
        entries: &HashMap<Uuid, TransactionEntry>,
        parts: &HashMap<Uuid, usize>,
    ) -> HashMap<Uuid, AmountE4> {
        let mut returned: HashMap<Uuid, AmountE4> = HashMap::new();
        for link in links {
            let Some(reimbursement) = entries.get(&link.reimbursement_tx_id) else { continue };
            if reimbursement.transaction.kind != TransactionKind::Reimbursement || !parts.contains_key(&link.part_id) {
                continue;
            }
            *returned.entry(link.part_id).or_default() += link.amount_e4;
        }
        returned
    }

    /// The ledger of `next`, the same one `Ledger::new(next, calendar)` builds, worked out from
    /// this one when only a few operations differ.
    pub fn updated(&self, next: Dataset, calendar: Option<CalendarContext>) -> Ledger {
        let wanted = calendar.unwrap_or_else(|| self.calendar.clone());
        if wanted.time_zone != self.calendar.time_zone
            || wanted.unrecorded_zone != self.calendar.unrecorded_zone
            || wanted.first_weekday != self.calendar.first_weekday
        {
            return Ledger::new(next, wanted);
        }
        match self.delta(&next) {
            Some(ledger) => ledger,
            None => Ledger::new(next, wanted),
        }
    }

    pub fn delta(&self, next: &Dataset) -> Option<Ledger> {
        let dataset = &self.dataset;
        if next.categories != dataset.categories
            || next.people != dataset.people
            || next.places != dataset.places
            || next.events != dataset.events
            || next.payment_methods != dataset.payment_methods
            || next.cards != dataset.cards
            || next.debts != dataset.debts
            || next.deleted_debts != dataset.deleted_debts
            || next.links != dataset.links
        {
            return None;
        }
        let mut added: Vec<TransactionEntry> = Vec::new();
        let mut alive_ids: HashSet<Uuid> = HashSet::with_capacity(self.entries_by_id.len());
        let mut seen = 0;
        for entry in next.entries.iter().filter(|e| !e.transaction.is_deleted()) {
            // The same id twice has no single answer: the whole build decides.
            if !alive_ids.insert(entry.id()) {
                return None;
            }
            match self.entries_by_id.get(&entry.id()) {
                Some(old) => {
                    seen += 1;
                    if old != entry {
                        added.push(entry.clone());
                    }
                }
                None => added.push(entry.clone()),
            }
            if added.len() > Self::DELTA_LIMIT {
                return None;
            }
        }
        let mut removed: Vec<TransactionEntry> = Vec::new();
        if seen < self.entries_by_id.len() {
            for (id, entry) in &self.entries_by_id {
                if !alive_ids.contains(id) {
                    removed.push(entry.clone());
                    if removed.len() > Self::DELTA_LIMIT {
                        return None;
                    }
                }
            }
        }
        let replaced: Vec<TransactionEntry> =
            added.iter().filter_map(|e| self.entries_by_id.get(&e.id()).cloned()).collect();
        let mut gone = removed;
        gone.extend(replaced);
        if added.is_empty() && gone.is_empty() {
            let mut copy = self.clone();
            copy.dataset = next.clone();
            copy.change = Some(LedgerChange { parent: self.identity, operations: HashSet::new() });
            copy.identity = Uuid::new_v4();
            return Some(copy);
        }

        // Operations that something else in the ledger is made of.
        let targets: HashSet<Uuid> =
            next.entries.iter().flat_map(|e| e.parts.iter()).filter_map(|p| p.refund_of_part_id).collect();
        for entry in added.iter().chain(gone.iter()) {
            if !matches!(entry.transaction.kind, TransactionKind::Expense | TransactionKind::Income)
                || entry.parts.iter().any(|p| {
                    (p.quality_source == Some(QualitySource::Manual) && p.quality.is_some()) || targets.contains(&p.id)
                })
            {
                return None;
            }
            if matches!(
                OperationLink::from_external_id(entry.transaction.external_id.as_deref()),
                Some(OperationLink::Shortfall { .. }) | Some(OperationLink::RemainderWriteOff { .. })
            ) {
                return None;
            }
        }
        let debts = next.debts_by_id();
        let refunds = self.refund_index.replacing(&gone, &added, &debts)?;

        let calendar = &self.calendar;
        // The first day is the one thing that cannot be kept when its operation goes.
        let mut first_day = self.first_day;
        for entry in &gone {
            let first = first_day?;
            if calendar.day_of_transaction(&entry.transaction) == first {
                return None;
            }
        }
        let gone_ids: HashSet<Uuid> = gone.iter().map(|e| e.id()).collect();
        let mut entries_by_id = self.entries_by_id.clone();
        let mut search_keys = self.search_keys.clone();
        for id in &gone_ids {
            entries_by_id.remove(id);
            search_keys.remove(id);
        }
        let mut rows = self.rows.clone();
        rows.retain(|r| !gone_ids.contains(&r.transaction_id));

        let builder = RowBuilder {
            tree: self.tree.clone(),
            debts,
            history: self.builder.history.clone(),
            refunds: refunds.clone(),
            names: self.builder.names.clone(),
        };
        for entry in &added {
            let day = calendar.day_of_transaction(&entry.transaction);
            entries_by_id.insert(entry.id(), entry.clone());
            let (made, key) = builder.make(entry, day);
            search_keys.insert(entry.id(), key);
            first_day = Some(first_day.map_or(day, |f| f.min(day)));
            let Some(first_row) = made.first() else { continue };
            let position = Self::insertion_point(first_row, &rows);
            rows.splice(position..position, made);
        }

        let (rows_by_month, row_index_by_part) = Self::indexes(&rows);
        let returned_by_part = Self::returned(&next.links, &entries_by_id, &row_index_by_part);
        let mut operations: HashSet<Uuid> = added.iter().map(|e| e.id()).collect();
        operations.extend(gone_ids);
        Some(Ledger {
            dataset: next.clone(),
            calendar: calendar.clone(),
            tree: self.tree.clone(),
            rows,
            first_day,
            rows_by_month,
            row_index_by_part,
            entries_by_id,
            search_keys,
            returned_by_part,
            companions_by_part: self.companions_by_part.clone(),
            refund_index: refunds,
            builder,
            identity: Uuid::new_v4(),
            change: Some(LedgerChange { parent: self.identity, operations }),
        })
    }

    /// Where the rows of an operation go: after every row that sorts before it.
    fn insertion_point(row: &LedgerRow, rows: &[LedgerRow]) -> usize {
        rows.partition_point(|other| {
            (other.day, other.occurred_at, other.transaction_id) < (row.day, row.occurred_at, row.transaction_id)
        })
    }

    pub fn debts_by_id(&self) -> HashMap<Uuid, Debt> {
        self.dataset.debts_by_id()
    }

    pub fn entry(&self, id: Uuid) -> Option<&TransactionEntry> {
        self.entries_by_id.get(&id)
    }

    /// The live operations, in no particular order.
    pub fn entries(&self) -> impl Iterator<Item = &TransactionEntry> {
        self.entries_by_id.values()
    }

    /// The row of one part of a live operation.
    pub fn row_of_part(&self, part_id: Uuid) -> Option<&LedgerRow> {
        self.row_index_by_part.get(&part_id).map(|i| &self.rows[*i])
    }

    /// Lower-cased text of the operation that the search box matches against.
    pub fn search_key(&self, transaction_id: Uuid) -> Option<&str> {
        self.search_keys.get(&transaction_id).map(String::as_str)
    }

    /// What people gave back for this part, through live reimbursements, in rubles.
    pub fn returned_for_part(&self, part_id: Uuid) -> AmountE4 {
        self.returned_by_part.get(&part_id).copied().unwrap_or_default()
    }

    /// What is still owed on a part paid for somebody else, in rubles.
    pub fn remaining(&self, row: &LedgerRow) -> AmountE4 {
        std::cmp::max(AmountE4::ZERO, row.amount_rub_e4 - self.returned_for_part(row.part_id))
    }

    /// What refunds took back from a purchase part, in its currency.
    pub fn refunded(&self, part_id: Uuid) -> AmountE4 {
        self.refund_index.refunded(part_id)
    }

    /// The rubles of the shortfalls and of what was written off of a part paid for somebody else.
    pub fn companions_rub(&self, part_id: Uuid) -> (AmountE4, AmountE4) {
        self.companions_by_part.get(&part_id.uuid_string().to_lowercase()).copied().unwrap_or_default()
    }

    /// Rows whose day falls in the span, by date.
    pub fn rows_in(&self, range: DayRange) -> &[LedgerRow] {
        if range.is_empty() {
            return &self.rows[..0];
        }
        let start = range.start.day_number();
        let end = range.end.day_number();
        let lower = self.rows.partition_point(|r| r.day_number < start);
        let upper = self.rows.partition_point(|r| r.day_number <= end);
        &self.rows[lower..upper.max(lower)]
    }

    /// Rows whose money belongs to one of these months.
    pub fn rows_attributed_to(&self, months: &[MonthKey]) -> Vec<&LedgerRow> {
        let mut indices: Vec<usize> = Vec::new();
        for month in months {
            indices.extend(self.rows_by_month.get(month).map(|v| v.as_slice()).unwrap_or_default());
        }
        indices.sort_unstable();
        indices.into_iter().map(|i| &self.rows[i]).collect()
    }

    /// The totals of the day header, of a selection and of the delete dialog.
    pub fn row_totals(&self, transaction_ids: &[Uuid]) -> RowTotals {
        let entries: Vec<&TransactionEntry> =
            transaction_ids.iter().filter_map(|id| self.entries_by_id.get(id)).collect();
        RowTotals::from_entries(entries, &self.dataset.debts_by_id(), &self.refund_index)
    }

    /// My expenses for the days of the span, by date.
    pub fn expenses(&self, range: DayRange) -> AmountE4 {
        AmountE4::sum(self.rows_in(range).iter().map(|r| r.contribution))
    }

    /// Income that belongs to the months, optionally only what arrived on or before `not_after`.
    pub fn income_attributed_to(&self, months: &[MonthKey], not_after: Option<DateOnly>) -> AmountE4 {
        AmountE4::sum(
            self.rows_attributed_to(months)
                .into_iter()
                .filter(|r| r.is_income() && not_after.is_none_or(|n| r.day <= n))
                .map(|r| r.amount_rub_e4),
        )
    }

    /// Income of a period: by the month it is for when the period is made of whole months, by
    /// date otherwise.
    pub fn income(&self, period: &Period) -> AmountE4 {
        if period.is_whole_months() {
            return self.income_attributed_to(&period.months(), None);
        }
        self.income_by_date(period.range)
    }

    /// Income that arrived on the days of the span, whatever month it is for.
    pub fn income_by_date(&self, range: DayRange) -> AmountE4 {
        AmountE4::sum(self.rows_in(range).iter().filter(|r| r.is_income()).map(|r| r.amount_rub_e4))
    }

    /// Income rows of a period, with the same rule as `income`.
    pub fn income_rows(&self, period: &Period) -> Vec<&LedgerRow> {
        if period.is_whole_months() {
            return self.rows_attributed_to(&period.months()).into_iter().filter(|r| r.is_income()).collect();
        }
        self.rows_in(period.range).iter().filter(|r| r.is_income()).collect()
    }
}

/// Turns one operation into its rows and its search key, from what the ledger holds besides it.
#[derive(Debug, Clone)]
struct RowBuilder {
    tree: CategoryTree,
    debts: HashMap<Uuid, Debt>,
    history: ManualQualityHistory,
    refunds: RefundIndex,
    names: SearchNames,
}

impl RowBuilder {
    fn make(&self, stored: &TransactionEntry, day: DateOnly) -> (Vec<LedgerRow>, String) {
        // What an income stored before its kind lost those fields is read as if it were not there.
        let entry = KindFields::masked(stored);
        let transaction = &entry.transaction;
        let key = self.names.key(&entry, &self.tree);
        let debt = transaction.debt_id.and_then(|id| self.debts.get(&id));
        let credit_debt = transaction.credit_debt_id.and_then(|id| self.debts.get(&id));
        let month = if transaction.kind == TransactionKind::Income {
            transaction.period_month.unwrap_or(day.month_key())
        } else {
            day.month_key()
        };
        let day_number = day.day_number();
        let link = OperationLink::from_external_id(transaction.external_id.as_deref());
        let rows = entry
            .parts
            .iter()
            .enumerate()
            .map(|(index, part)| {
                let quality = if transaction.kind.has_quality() {
                    Some(part.quality.unwrap_or_else(|| {
                        QualityResolver::resolve_part(part, transaction, &self.tree, &self.history).quality
                    }))
                } else {
                    None
                };
                let contribution = if self.refunds.is_linked(part.id) {
                    AmountE4::ZERO
                } else {
                    MyExpensesRule::contribution(part, transaction, debt, credit_debt)
                        + self.refunds.moved_contribution(part.id)
                };
                LedgerRow {
                    transaction_id: transaction.id,
                    part_id: part.id,
                    part_index: index,
                    kind: transaction.kind,
                    day,
                    occurred_at: transaction.occurred_at,
                    day_number,
                    weekday: day.weekday(),
                    month,
                    currency: transaction.currency.clone(),
                    amount_e4: part.amount_e4,
                    amount_rub_e4: part.amount_rub_e4,
                    contribution,
                    refund_of_part_id: self.refunds.purchase_part(part.id),
                    refunded_e4: self.refunds.refunded(part.id),
                    refunded_rub_e4: self.refunds.refunded_rub(part.id),
                    category_id: part.category_id,
                    root_category_id: self.tree.root(part.category_id).map(|c| c.id).or(part.category_id),
                    system_role: self.tree.system_role(part.category_id),
                    quality,
                    for_whom: part.for_whom,
                    for_person_id: part.for_person_id,
                    place_id: transaction.place_id,
                    payment_method_id: transaction.payment_method_id,
                    event_id: part.event_id,
                    goal_id: part.goal_id,
                    reimbursable: part.reimbursable,
                    // Only a purchase is waited for: a part of it paid for somebody else without
                    // a stored status is still expected.
                    reimbursement_status: if part.reimbursable && transaction.kind == TransactionKind::Expense {
                        Some(part.reimbursement_status.unwrap_or(ReimbursementStatus::Expected))
                    } else {
                        part.reimbursement_status
                    },
                    debtor_person_id: part.debtor_person_id,
                    is_goal_contribution: QualityResolver::is_goal_contribution(
                        part.goal_id,
                        part.category_id,
                        &self.tree,
                    ),
                    debt_id: transaction.debt_id,
                    credit_debt_id: transaction.credit_debt_id,
                    link: link.clone(),
                    card_id: transaction.card_id,
                    is_one_off: transaction.is_one_off,
                }
            })
            .collect();
        (rows, key)
    }
}

/// Names the search box can find an operation by. Built once per ledger.
#[derive(Debug, Clone, Default)]
struct SearchNames {
    categories: HashMap<Uuid, String>,
    people: HashMap<Uuid, String>,
    places: HashMap<Uuid, String>,
    methods: HashMap<Uuid, String>,
    events: HashMap<Uuid, String>,
    cards: HashMap<Uuid, String>,
}

fn index<'a>(items: impl Iterator<Item = (Uuid, &'a String)>) -> HashMap<Uuid, String> {
    let mut map = HashMap::new();
    for (id, name) in items {
        map.entry(id).or_insert_with(|| name.clone());
    }
    map
}

impl SearchNames {
    fn new(dataset: &Dataset) -> Self {
        SearchNames {
            categories: index(dataset.categories.iter().map(|c| (c.id, &c.name))),
            people: index(dataset.people.iter().map(|p| (p.id, &p.name))),
            places: index(dataset.places.iter().map(|p| (p.id, &p.name))),
            methods: index(dataset.payment_methods.iter().map(|m| (m.id, &m.name))),
            events: index(dataset.events.iter().map(|e| (e.id, &e.name))),
            cards: index(dataset.cards.iter().map(|c| (c.id, &c.name))),
        }
    }

    /// Description, part notes, place, payment method and card, categories with their parents,
    /// people, events and the amount as typed in a CSV, joined and folded as names are.
    fn key(&self, entry: &TransactionEntry, tree: &CategoryTree) -> String {
        let transaction = &entry.transaction;
        let mut fields: Vec<String> = Vec::new();
        let name_of = |map: &HashMap<Uuid, String>, id: Option<Uuid>, fields: &mut Vec<String>| {
            if let Some(name) = id.and_then(|id| map.get(&id)) {
                fields.push(name.clone());
            }
        };
        if let Some(note) = &transaction.note {
            fields.push(note.clone());
        }
        name_of(&self.places, transaction.place_id, &mut fields);
        name_of(&self.methods, transaction.payment_method_id, &mut fields);
        name_of(&self.cards, transaction.card_id, &mut fields);
        fields.push(csv_value::amount(transaction.amount_e4));
        if let Some(expression) = &transaction.amount_expr {
            fields.push(expression.clone());
        }
        for part in &entry.parts {
            if let Some(note) = &part.note {
                fields.push(note.clone());
            }
            if let Some(id) = part.category_id {
                name_of(&self.categories, Some(id), &mut fields);
                name_of(&self.categories, tree.parent(Some(id)).map(|p| p.id), &mut fields);
            }
            name_of(&self.people, part.for_person_id, &mut fields);
            name_of(&self.people, part.debtor_person_id, &mut fields);
            name_of(&self.events, part.event_id, &mut fields);
        }
        // The case and «ё» against «е» do not count, as names are compared everywhere.
        NameKey::fold(&fields.join("\n"))
    }
}
