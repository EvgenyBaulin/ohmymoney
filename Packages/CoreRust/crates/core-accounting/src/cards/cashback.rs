//! Port of CoreAccounting/Cards/Cashback.swift.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use core_kit::kit::decimal_math;
use core_kit::kit::text;
use core_kit::kit::typed_number::TypedNumber;
use core_kit::model::{
    BankCategoryMapping, CashbackPercent, CashbackRounding, CashbackRule, MerchantCode, PaymentCard, PaymentMethod,
    PointsScope, Precision, TransactionDraft, TransactionEntry, TransactionKind,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Decimal, Instant, Money, MonthKey, Uuid};

use crate::cards::bank_category_coverage::BankCategoryCoverage;
use crate::cards::card_rules::CardRules;
use crate::cards::points_scope_rules::PointsScopeRules;
use crate::category_tree::CategoryTree;
use crate::kind_fields::KindFields;
use crate::operation_link::OperationLink;

/// Whose cashback rules price an operation: a card, or an account paid from without a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CashbackHolder {
    Card(Uuid),
    Account(Uuid),
}

/// Which holder's rules apply.
pub struct CashbackHolders;

impl CashbackHolders {
    /// The card the operation names; else its account; else the main account.
    pub fn holder(
        account_id: Option<Uuid>,
        card_id: Option<Uuid>,
        main_account_id: Option<Uuid>,
    ) -> Option<CashbackHolder> {
        if let Some(card) = card_id {
            return Some(CashbackHolder::Card(card));
        }
        account_id.or(main_account_id).map(CashbackHolder::Account)
    }

    /// Where the rules of an account are edited: the account itself, then each of its live cards.
    pub fn editable_holders(account_id: Uuid, cards: &[PaymentCard]) -> Vec<CashbackHolder> {
        std::iter::once(CashbackHolder::Account(account_id))
            .chain(CardRules::ordered(cards, account_id).into_iter().map(|c| CashbackHolder::Card(c.id)))
            .collect()
    }

    pub fn account(holder: CashbackHolder, cards: &[PaymentCard]) -> Option<Uuid> {
        match holder {
            CashbackHolder::Account(id) => Some(id),
            CashbackHolder::Card(id) => cards.iter().find(|c| c.id == id).map(|c| c.account_id),
        }
    }
}

/// The card of the rule, or its account when it has none.
pub fn holder_of(rule: &CashbackRule) -> CashbackHolder {
    rule.card_id.map(CashbackHolder::Card).unwrap_or(CashbackHolder::Account(rule.account_id))
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    holder: CashbackHolder,
    month: Option<MonthKey>,
    category_id: Option<Uuid>,
}

/// Every rule of every holder, indexed once, and the order they are chosen in.
#[derive(Debug, Clone)]
pub struct CashbackRuleBook {
    by_key: HashMap<Key, CashbackRule>,
    by_holder: HashMap<CashbackHolder, Vec<CashbackRule>>,
    tree: CategoryTree,
    account_of_card: HashMap<Uuid, Uuid>,
    rounding_of_account: HashMap<Uuid, CashbackRounding>,
    bank_of_account: HashMap<Uuid, Uuid>,
    coded_rows: HashMap<Uuid, HashMap<Uuid, Vec<BankCategoryMapping>>>,
    earning_scopes: HashMap<Uuid, PointsScope>,
}

impl CashbackRuleBook {
    pub fn new(
        rules: &[CashbackRule],
        tree: CategoryTree,
        cards: &[PaymentCard],
        accounts: &[PaymentMethod],
        mappings: &[BankCategoryMapping],
    ) -> Self {
        let mut by_key: HashMap<Key, CashbackRule> = HashMap::new();
        let mut by_holder: HashMap<CashbackHolder, Vec<CashbackRule>> = HashMap::new();
        for rule in rules {
            let key = Key { holder: holder_of(rule), month: rule.month, category_id: rule.category_id };
            // The database keeps one rule per key; of two a hand edit left, the first stays.
            if by_key.contains_key(&key) {
                continue;
            }
            by_key.insert(key, rule.clone());
            by_holder.entry(holder_of(rule)).or_default().push(rule.clone());
        }
        let mut account_of_card = HashMap::new();
        for card in cards {
            account_of_card.entry(card.id).or_insert(card.account_id);
        }
        let mut rounding_of_account = HashMap::new();
        let mut bank_of_account = HashMap::new();
        let mut by_id: HashMap<Uuid, PaymentMethod> = HashMap::new();
        for account in accounts {
            rounding_of_account.entry(account.id).or_insert_with(|| account.cashback_rounding.clone());
            if let Some(bank) = account.bank_id {
                bank_of_account.entry(account.id).or_insert(bank);
            }
            by_id.entry(account.id).or_insert_with(|| account.clone());
        }
        let mut by_bank: HashMap<Uuid, HashMap<Uuid, Vec<BankCategoryMapping>>> = HashMap::new();
        for row in mappings {
            by_bank.entry(row.bank_id).or_default().entry(row.category_id).or_default().push(row.clone());
        }
        let coded_rows = by_bank
            .into_iter()
            .map(|(bank, categories)| {
                (
                    bank,
                    categories
                        .into_iter()
                        .filter(|(_, rows)| rows.iter().any(|r| r.has_codes()))
                        .collect::<HashMap<_, _>>(),
                )
            })
            .filter(|(_, c)| !c.is_empty())
            .collect();
        let mut earning_scopes = HashMap::new();
        for account in accounts {
            if let Some(scope) = PointsScopeRules::earning_scope(Some(account.id), &by_id) {
                earning_scopes.insert(account.id, scope);
            }
        }
        CashbackRuleBook {
            by_key,
            by_holder,
            tree,
            account_of_card,
            rounding_of_account,
            bank_of_account,
            coded_rows,
            earning_scopes,
        }
    }

    pub fn earning_scope(&self, holder: CashbackHolder) -> Option<PointsScope> {
        self.account(holder).and_then(|a| self.earning_scopes.get(&a).cloned())
    }

    pub fn earns(&self, holder: CashbackHolder, category_id: Option<Uuid>, place_id: Option<Uuid>) -> bool {
        PointsScopeRules::covers(self.earning_scope(holder).as_ref(), category_id, place_id, &self.tree)
    }

    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }

    pub fn rules(&self, holder: CashbackHolder) -> Vec<CashbackRule> {
        self.by_holder.get(&holder).cloned().unwrap_or_default()
    }

    /// The rules that price a holder: its own, and for a card the rules of its account that the
    /// card has no rule of its own for.
    pub fn effective_rules(&self, holder: CashbackHolder) -> Vec<CashbackRule> {
        let own = self.rules(holder);
        let CashbackHolder::Card(id) = holder else { return own };
        let Some(account) = self.account_of_card.get(&id).copied() else { return own };
        let taken: std::collections::HashSet<(Option<MonthKey>, Option<Uuid>)> =
            own.iter().map(|r| (r.month, r.category_id)).collect();
        let mut result = own;
        result.extend(
            self.rules(CashbackHolder::Account(account))
                .into_iter()
                .filter(|r| !taken.contains(&(r.month, r.category_id))),
        );
        result
    }

    pub fn account(&self, holder: CashbackHolder) -> Option<Uuid> {
        match holder {
            CashbackHolder::Account(id) => Some(id),
            CashbackHolder::Card(id) => self.account_of_card.get(&id).copied(),
        }
    }

    pub fn rounding(&self, holder: Option<CashbackHolder>) -> CashbackRounding {
        holder
            .and_then(|h| self.account(h))
            .and_then(|a| self.rounding_of_account.get(&a).cloned())
            .unwrap_or_else(CashbackRounding::standard)
    }

    /// The rule that prices a purchase of `category_id` in `month`: the month's rule of the
    /// subcategory, of its category, the «always» of each, then «everything else»; a card's rule
    /// before its account's; with a merchant code and a bank table with code lists, a rule whose
    /// rows name the code comes first and one whose rows leave it out is passed over.
    pub fn rule(
        &self,
        holder: CashbackHolder,
        category_id: Option<Uuid>,
        month: MonthKey,
        mcc: Option<&str>,
    ) -> Option<CashbackRule> {
        let mut holders = vec![holder];
        if let CashbackHolder::Card(id) = holder
            && let Some(account) = self.account_of_card.get(&id)
        {
            holders.push(CashbackHolder::Account(*account));
        }
        if !holders.iter().any(|h| self.by_holder.contains_key(h)) {
            return None;
        }
        let path = self.category_path(category_id);
        let coded =
            self.account(holder).and_then(|a| self.bank_of_account.get(&a)).and_then(|b| self.coded_rows.get(b));
        let code = if coded.is_none() { None } else { MerchantCode::normalized(mcc) };
        for scope in [Some(month), None] {
            if let (Some(coded), Some(code)) = (coded, code.as_deref()) {
                for held in &holders {
                    let named = self.rules(*held).into_iter().filter(|rule| {
                        rule.month == scope
                            && rule
                                .category_id
                                .and_then(|c| coded.get(&c))
                                .is_some_and(|rows| BankCategoryCoverage::names(rows, Some(code)))
                    });
                    if let Some(best) = named.max_by(Self::lower_percent_first) {
                        return Some(best);
                    }
                }
            }
            for category in &path {
                for held in &holders {
                    let Some(rule) =
                        self.by_key.get(&Key { holder: *held, month: scope, category_id: Some(*category) })
                    else {
                        continue;
                    };
                    if let Some(rows) = coded.and_then(|c| c.get(category))
                        && !BankCategoryCoverage::covers(rows, category_id, code.as_deref(), &self.tree)
                    {
                        continue;
                    }
                    return Some(rule.clone());
                }
            }
        }
        for scope in [Some(month), None] {
            for held in &holders {
                if let Some(rule) = self.by_key.get(&Key { holder: *held, month: scope, category_id: None }) {
                    return Some(rule.clone());
                }
            }
        }
        None
    }

    /// The lower percent first, then the larger id, so `max` takes the higher percent and, of two
    /// equal, the smaller id.
    fn lower_percent_first(left: &CashbackRule, right: &CashbackRule) -> Ordering {
        left.percent.cmp(&right.percent).then_with(|| right.id.cmp(&left.id))
    }

    fn category_path(&self, category_id: Option<Uuid>) -> Vec<Uuid> {
        let Some(category_id) = category_id else { return Vec::new() };
        let mut path = vec![category_id];
        let mut current = category_id;
        while let Some(parent) = self.tree.parent(Some(current)) {
            if path.contains(&parent.id) || path.len() >= 8 {
                break;
            }
            path.push(parent.id);
            current = parent.id;
        }
        path
    }
}

/// Why the field «Кэшбэк» does not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CashbackInputProblem {
    Malformed,
    Negative,
    PercentAboveHundred,
    PercentTooPrecise,
    TooLarge,
}

/// What the owner typed in the field «Кэшбэк»: an amount or a percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CashbackInput {
    Amount(AmountE4),
    Percent(CashbackPercent),
    Unreadable(CashbackInputProblem),
}

impl CashbackInput {
    /// `None` for an empty field.
    pub fn read(text_value: &str) -> Option<CashbackInput> {
        let trimmed = text::trimmed(text_value);
        if trimmed.is_empty() {
            return None;
        }
        if let Some(number) = trimmed.strip_suffix('%').or_else(|| trimmed.strip_suffix('％')) {
            let number = text::trimmed_spaces(number);
            let Some(value) = decimal_math::parse(number) else {
                return Some(CashbackInput::Unreadable(CashbackInputProblem::Malformed));
            };
            if value < Decimal::ZERO {
                return Some(CashbackInput::Unreadable(CashbackInputProblem::Negative));
            }
            if value > Decimal::from(100) {
                return Some(CashbackInput::Unreadable(CashbackInputProblem::PercentAboveHundred));
            }
            return Some(match CashbackPercent::from_decimal(value) {
                Some(percent) => CashbackInput::Percent(percent),
                None => CashbackInput::Unreadable(CashbackInputProblem::PercentTooPrecise),
            });
        }
        let Some(reading) = TypedNumber::read(trimmed) else {
            return Some(CashbackInput::Unreadable(if TypedNumber::is_too_large(trimmed) {
                CashbackInputProblem::TooLarge
            } else {
                CashbackInputProblem::Malformed
            }));
        };
        if reading.value < Decimal::ZERO {
            return Some(CashbackInput::Unreadable(CashbackInputProblem::Negative));
        }
        match AmountE4::from_decimal(reading.value) {
            Ok(amount) if amount <= AmountE4::INPUT_LIMIT => Some(CashbackInput::Amount(amount)),
            _ => Some(CashbackInput::Unreadable(CashbackInputProblem::TooLarge)),
        }
    }
}

/// Where an expectation comes from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CashbackSource {
    /// The rules that priced it, each once, in the order of the parts.
    Rules(Vec<Uuid>),
    /// The figure the owner typed for the operation.
    Override,
}

/// The cashback one operation is expected to earn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashbackExpectation {
    /// In the currency that moved on the account, to the kopeck; below zero for a refund of no
    /// purchase.
    pub money: Money,
    pub rubles: AmountE4,
    pub holder: Option<CashbackHolder>,
    pub source: CashbackSource,
    /// What each rule gave before the one rounding, in the money that moved.
    pub by_rule: BTreeMap<Uuid, Decimal>,
}

pub(crate) fn mul(a: Decimal, b: Decimal) -> Decimal {
    a.checked_mul(b).unwrap_or(Decimal::ZERO)
}

pub(crate) fn div(a: Decimal, b: Decimal) -> Decimal {
    a.checked_div(b).unwrap_or(Decimal::ZERO)
}

/// How much cashback to expect. An expectation only: nothing here ever becomes income.
pub struct CashbackMath;

impl CashbackMath {
    /// Whether an operation can earn cashback at all.
    pub fn earns(entry: &TransactionEntry, tree: &CategoryTree) -> bool {
        let transaction = &entry.transaction;
        match transaction.kind {
            TransactionKind::Expense => {}
            TransactionKind::Refund => {
                if entry.parts.iter().any(|p| p.refund_of_part_id.is_some()) {
                    return false;
                }
            }
            TransactionKind::Income | TransactionKind::Reimbursement => return false,
        }
        if transaction.credit_debt_id.is_some()
            || KindFields::is_goal_only(entry, tree)
            || entry.parts.iter().all(|p| tree.is_loan_category(p.category_id))
        {
            return false;
        }
        match OperationLink::from_external_id(transaction.external_id.as_deref()) {
            Some(OperationLink::TransferFee(_)) => false,
            Some(link) if link.is_bookkeeping() => false,
            _ => true,
        }
    }

    /// The cashback a saved operation is expected to earn, or `None` when it earns none or its
    /// holder has no rule for any of its parts.
    pub fn expected(
        entry: &TransactionEntry,
        holder: Option<CashbackHolder>,
        book: &CashbackRuleBook,
        tree: &CategoryTree,
        calendar: &CalendarContext,
        refunded: &dyn Fn(Uuid) -> AmountE4,
    ) -> Option<CashbackExpectation> {
        if !Self::earns(entry, tree) {
            return None;
        }
        let transaction = &entry.transaction;
        let moved = transaction.moved_money();
        let total = transaction.amount_e4;
        let sign = if transaction.kind == TransactionKind::Refund { Decimal::NEGATIVE_ONE } else { Decimal::ONE };
        let weights: Vec<AmountE4> = entry.parts.iter().map(|p| p.amount_e4).collect();
        let bases = moved.amount.allocated(&weights, total);

        if let Some(typed) = transaction.kept_cashback() {
            let refunded_total = AmountE4::sum(entry.parts.iter().map(|p| refunded(p.id)));
            let kept = if total.is_zero() {
                Decimal::ONE
            } else {
                div((total - refunded_total).decimal(), total.decimal()).max(Decimal::ZERO)
            };
            return Self::expectation(
                mul(mul(sign, typed.amount.decimal()), kept),
                transaction,
                holder,
                CashbackSource::Override,
                &CashbackRounding { precision: Precision::Cents, ..CashbackRounding::standard() },
            );
        }
        let holder_value = holder?;
        // The month of the rule is the month of the day the purchase was made on, in the zone it
        // was recorded in.
        let month = calendar.day_of_transaction(transaction).month_key();
        let mut value = Decimal::ZERO;
        let mut used: Vec<Uuid> = Vec::new();
        let mut by_rule: BTreeMap<Uuid, Decimal> = BTreeMap::new();
        let scope = book.earning_scope(holder_value);
        for (part, base) in entry.parts.iter().zip(bases.iter()) {
            if tree.is_loan_category(part.category_id)
                || !PointsScopeRules::covers(scope.as_ref(), part.category_id, transaction.place_id, tree)
            {
                continue;
            }
            let Some(rule) = book.rule(holder_value, part.category_id, month, transaction.mcc.as_deref()) else {
                continue;
            };
            if !used.contains(&rule.id) {
                used.push(rule.id);
            }
            let amount = part.amount_e4.decimal();
            let left = if amount.is_zero() {
                Decimal::ZERO
            } else {
                div(amount - refunded(part.id).decimal(), amount).max(Decimal::ZERO)
            };
            let earned = mul(mul(base.decimal(), left), rule.percent.fraction());
            value += earned;
            *by_rule.entry(rule.id).or_default() += mul(sign, earned);
        }
        if used.is_empty() {
            return None;
        }
        let mut result = Self::expectation(
            mul(sign, value),
            transaction,
            holder,
            CashbackSource::Rules(used),
            &book.rounding(holder),
        )?;
        result.by_rule = by_rule;
        Some(result)
    }

    /// The same for the ↓ panel, before anything is saved; the draft is recorded in the zone of
    /// the calendar.
    pub fn expected_draft(
        draft: &TransactionDraft,
        holder: Option<CashbackHolder>,
        book: &CashbackRuleBook,
        tree: &CategoryTree,
        calendar: &CalendarContext,
    ) -> Option<CashbackExpectation> {
        let entry = Self::entry(draft, calendar)?;
        Self::expected(&entry, holder, book, tree, calendar, &|_| AmountE4::ZERO)
    }

    /// A typed percent of the draft's base, rounded the way the account's bank rounds.
    pub fn amount(percent: CashbackPercent, draft: &TransactionDraft, rounding: &CashbackRounding) -> Option<Money> {
        let moved = Self::moved_money(draft);
        let value = rounding.apply(mul(moved.amount.decimal().abs(), percent.fraction()));
        AmountE4::from_decimal(value).ok().map(|amount| Money::new(amount, moved.currency))
    }

    /// What moves on the account for a draft: its «Списано со счёта», else its own amount.
    pub fn moved_money(draft: &TransactionDraft) -> Money {
        if let (Some(currency), Some(amount)) = (&draft.account_currency, draft.account_amount) {
            return Money::new(amount, currency.clone());
        }
        Money::new(draft.amount, draft.currency.clone())
    }

    fn entry(draft: &TransactionDraft, calendar: &CalendarContext) -> Option<TransactionEntry> {
        let mut draft = draft.clone();
        if draft.parts.is_empty() {
            draft.normalize_single_part();
        }
        let rate = if draft.currency == CurrencyCode::rub() { Some(Decimal::ONE) } else { draft.rate };
        draft
            .materialize(Uuid::new_v4(), Instant::EPOCH, &calendar.time_zone, &|amount| match rate {
                None => Ok(amount),
                Some(rate) => AmountE4::from_decimal(
                    amount.decimal().checked_mul(rate).ok_or(core_kit::CoreError::AmountOutOfRange)?,
                ),
            })
            .ok()
    }

    fn expectation(
        value: Decimal,
        transaction: &core_kit::model::Transaction,
        holder: Option<CashbackHolder>,
        source: CashbackSource,
        rounding: &CashbackRounding,
    ) -> Option<CashbackExpectation> {
        let moved = transaction.moved_money();
        let rounded = rounding.apply(value);
        let amount = AmountE4::from_decimal(rounded).ok()?;
        let rubles = if moved.currency == CurrencyCode::rub() {
            amount
        } else if moved.amount.is_zero() {
            AmountE4::ZERO
        } else {
            let exact = div(mul(rounded, transaction.amount_rub_e4.decimal()), moved.amount.decimal());
            AmountE4::from_decimal(decimal_math::round(exact, 2)).unwrap_or(AmountE4::ZERO)
        };
        Some(CashbackExpectation {
            money: Money::new(amount, moved.currency),
            rubles,
            holder,
            source,
            by_rule: BTreeMap::new(),
        })
    }
}
