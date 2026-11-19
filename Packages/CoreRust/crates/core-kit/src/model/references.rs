//! Port of CoreKit/Model/References.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// Two levels: category → subcategory. A category is never deleted from under an operation:
/// its operations move to another category first, or it is archived; one still named by a
/// deleted operation can only be archived. System categories, and the subcategories of goals
/// and debts under them, cannot be renamed or removed.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<Uuid>,
    pub kind: CategoryKind,
    pub name: String,
    pub sort: i64,
    pub archived: bool,
    /// Empty on a subcategory: it inherits the quality of its parent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<Quality>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_role: Option<SystemRole>,
    /// Spending that cannot be stopped — food, rent, utilities — counted in the obligatory
    /// spending of the safety cushion. `nil` on a subcategory inherits its parent, `nil` on a top
    /// category means no (`CategoryTree.isEssential`); only an expense category says yes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub essential: Option<bool>,
    /// The tax an income in this category owes; `nil` on a subcategory follows its parent, on a
    /// category means none (`CategoryTree.tax(of:)`). Only an income category has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax: Option<IncomeTax>,
    /// The basket of the budget the category belongs to (`categories.basket`); `nil` on a
    /// subcategory follows its parent, on a category reads from `essential`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basket: Option<BudgetBasket>,
    /// The English name the device made of `name` for the language model and the exchange; never
    /// shown, never searched. `nil`: not made yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translation: Option<CategoryTranslation>,
    /// The mark of the category in the list of operations (`categories.icon`, `categories.color`):
    /// a `CategoryIcon` name and a `CategoryTone` key as stored; `nil` means none of its own
    /// (`CategoryTree.appearance(of:)`). Two optionals rather than one value, so that a saved
    /// category written before they existed still decodes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

impl Default for Category {
    fn default() -> Self {
        Category {
            id: Uuid::new_v4(),
            parent_id: None,
            kind: Default::default(),
            name: Default::default(),
            sort: 0,
            archived: false,
            quality: None,
            system_role: None,
            essential: None,
            tax: None,
            basket: None,
            translation: None,
            icon: Default::default(),
            color: Default::default(),
        }
    }
}

/// An English name made of a category's name, with the name it was made of: a rename leaves the
/// two apart, and the English name is made again.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryTranslation {
    pub english: String,
    pub source: String,
}

impl Default for CategoryTranslation {
    fn default() -> Self {
        CategoryTranslation { english: Default::default(), source: Default::default() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: Uuid,
    pub name: String,
    pub relation: PersonRelation,
    pub aliases: Vec<String>,
    pub archived: bool,
    /// The birthday, for the reminder to think of a gift; `nil`: not told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub birthday: Option<Birthday>,
    /// What the owner is ready to spend on a gift for the person, in rubles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gift_budget_e4: Option<AmountE4>,
}

impl Default for Person {
    fn default() -> Self {
        Person {
            id: Uuid::new_v4(),
            name: Default::default(),
            relation: PersonRelation::Other,
            aliases: Vec::new(),
            archived: false,
            birthday: None,
            gift_budget_e4: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub id: Uuid,
    pub name: String,
    pub aliases: Vec<String>,
    pub archived: bool,
}

impl Default for Place {
    fn default() -> Self {
        Place { id: Uuid::new_v4(), name: Default::default(), aliases: Vec::new(), archived: false }
    }
}

/// An account: a card, cash, a bank account. The table keeps its old name, and so does every
/// `payment_method_id` that points at it.
///
/// An account holds an ordered set of currencies: `currency` is the first, its main one, and
/// `otherCurrencies` the rest in the owner's order. Money is kept per account and currency.
/// `isDefault` marks the main account — exactly one live account has it — which comes first
/// in every list.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentMethod {
    pub id: Uuid,
    pub name: String,
    pub kind: PaymentMethodKind,
    /// The main currency. `nil` on an account saved without one, which counts as rubles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<CurrencyCode>,
    pub aliases: Vec<String>,
    pub is_default: bool,
    pub archived: bool,
    /// The group the account is filed under, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<Uuid>,
    /// The place the owner dragged it to; 0 everywhere means alphabetical.
    pub sort: i64,
    /// The currencies after the main one, in the owner's order.
    pub other_currencies: Vec<CurrencyCode>,
    /// The bank the account belongs to. Every account the app or the update makes has one; `nil`
    /// is an account a hand edit left without, which is read as a bank of its own name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank_id: Option<Uuid>,
    /// How the bank rounds the cashback of one purchase; the cards of the account follow it.
    pub cashback_rounding: CashbackRounding,
    /// When the bank pays the cashback out; `nil`: not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cashback_payout: Option<CashbackPayout>,
    /// The account the cashback comes to as points, when the bank pays it so (points count as
    /// the currency of that account, one to one); `nil`: it comes as money to this account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cashback_points_account_id: Option<Uuid>,
    /// The interest the account earns — a deposit or a savings account; `nil`: it earns none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interest: Option<DepositTerms>,
    /// The money of the account is the owner's safety cushion, every currency of it.
    pub cushion: bool,
    /// The terms of a credit card, in the main currency of the account; `nil`: not a credit card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit: Option<CreditCardTerms>,
    /// The card a purchase on the account is made with unless it says otherwise — always a card
    /// of this account; `nil`: none chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_card_id: Option<Uuid>,
    /// The key of one of the twelve palette colours (`01` to `12`) the account is drawn in;
    /// `nil`: none chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    /// The owner hid the account: it is left out of the screens until unlocked, and counted in the
    /// totals with a note that a part is hidden.
    pub hidden: bool,
    /// «Не больше N в месяц» of the whole account, cards and categories together, in rubles;
    /// `nil`: no ceiling. A rule may have a ceiling of its own besides (`CashbackRule`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cashback_monthly_cap_e4: Option<AmountE4>,
    /// The day of the month the bank opens the choice of the month's cashback categories (1…31,
    /// the last day of a shorter month standing in); `nil`: the bank offers no choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cashback_choice_day: Option<i64>,
    /// Someone else's card (`BorrowedCardTerms`): whose it is and the category of money moved from
    /// it; `nil`: the owner's own account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub borrowed: Option<BorrowedCardTerms>,
    /// The nearest points the bank burns on this account, when it holds points
    /// (`cashbackPointsAccountId` of another account names it); `nil`: nothing is said to burn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points_burn: Option<PointsBurn>,
    /// A wallet of the digital ruble: rubles only, no interest and no cashback (`AccountRules`).
    pub digital_ruble: bool,
    /// An account the owner puts money aside to — a piggy bank, round-ups — with interest or not.
    pub piggy: bool,
    /// `.iis`: an individual investment account, the money moved into it a contribution towards
    /// the deduction; `nil` — none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_deduction: Option<TaxDeductionKind>,
    /// Points earned and spent only at a place or on a category (schema 35); `None`: anywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points_scope: Option<PointsScope>,
}

impl Default for PaymentMethod {
    fn default() -> Self {
        PaymentMethod {
            id: Uuid::new_v4(),
            name: Default::default(),
            kind: PaymentMethodKind::Card,
            currency: None,
            aliases: Vec::new(),
            is_default: false,
            archived: false,
            group_id: None,
            sort: 0,
            other_currencies: Vec::new(),
            bank_id: None,
            cashback_rounding: CashbackRounding::standard(),
            cashback_payout: None,
            cashback_points_account_id: None,
            interest: None,
            cushion: false,
            credit: None,
            main_card_id: None,
            accent: None,
            hidden: false,
            cashback_monthly_cap_e4: None,
            cashback_choice_day: None,
            borrowed: None,
            points_burn: None,
            digital_ruble: false,
            piggy: false,
            tax_deduction: None,
            points_scope: None,
        }
    }
}

/// Birthdays, New Year, trips. Yearly events are recreated next year with the same
/// `seriesId` so the two years can be compared.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: Uuid,
    pub name: String,
    pub kind: EventKind,
    pub start_date: DateOnly,
    pub end_date: DateOnly,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_e4: Option<AmountE4>,
    pub recurring_yearly: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series_id: Option<Uuid>,
    pub archived: bool,
    /// The one currency of a trip (`kind = .trip`); `nil` — none. A second country is typed in
    /// the entry line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trip_currency: Option<CurrencyCode>,
    /// The currency `budgetE4` is kept in; `nil` — the default currency of the moment, read at the
    /// time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_currency: Option<CurrencyCode>,
}

impl Default for Event {
    fn default() -> Self {
        Event {
            id: Uuid::new_v4(),
            name: Default::default(),
            kind: EventKind::Other,
            start_date: Default::default(),
            end_date: Default::default(),
            budget_e4: None,
            recurring_yearly: false,
            series_id: None,
            archived: false,
            trip_currency: None,
            budget_currency: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Template {
    pub id: Uuid,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_e4: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<CurrencyCode>,
    pub pinned: bool,
    pub use_count: i64,
    /// Put away rather than deleted, so it can be brought back.
    pub archived: bool,
}

impl Default for Template {
    fn default() -> Self {
        Template {
            id: Uuid::new_v4(),
            text: Default::default(),
            category_id: None,
            amount_e4: None,
            currency: None,
            pinned: false,
            use_count: 0,
            archived: false,
        }
    }
}

/// A saving goal. Contributions are good expenses in an automatically created
/// subcategory of the system Goals category.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub id: Uuid,
    pub name: String,
    pub target_e4: AmountE4,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_date: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_plan_e4: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subcategory_id: Option<Uuid>,
    pub archived: bool,
    /// The currency of the target, the plan and the progress.
    pub currency: CurrencyCode,
    /// The month the monthly plan counts from: money put in before it is not paid ahead of the
    /// plan. `nil` — from the month of the first contribution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_start_month: Option<MonthKey>,
    /// The account the money of the goal is kept on; `nil` — not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<Uuid>,
    /// A contribution from the allocation of an income also moves the money to `accountId`.
    pub transfers_on_contribution: bool,
    /// The place the owner dragged it to; 0 everywhere means alphabetical.
    pub sort: i64,
    /// «Зачем коплю»: why the owner saves for it, in his words (`GoalWhy.clean`); shown in the hard
    /// moments — goal money looks spent, the plan is lowered, the goal is deleted. `nil`: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why_note: Option<String>,
}

impl Default for Goal {
    fn default() -> Self {
        Goal {
            id: Uuid::new_v4(),
            name: Default::default(),
            target_e4: Default::default(),
            target_date: None,
            monthly_plan_e4: None,
            subcategory_id: None,
            archived: false,
            currency: CurrencyCode::rub(),
            plan_start_month: None,
            account_id: None,
            transfers_on_contribution: false,
            sort: 0,
            why_note: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Debt {
    pub id: Uuid,
    pub direction: DebtDirection,
    pub type_: DebtType,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_id: Option<Uuid>,
    pub currency: CurrencyCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interest_rate: Option<Decimal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_payment_e4: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_day: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remind_days_before: Option<i64>,
    /// `true` for debts that existed before the app: their payments are expenses in Loans.
    pub payments_are_expenses: bool,
    pub origin: DebtOrigin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub closed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loans_subcategory_id: Option<Uuid>,
    /// When the debt was deleted; `nil` — it is not. A deleted debt leaves every list and figure
    /// of the debts, while the operations that point at it count as they did and the money of its
    /// journal stays on the accounts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<Instant>,
    /// The bank charges interest on what is owed, day by day, and a payment pays that interest
    /// first. Only a debt with a rate (`interestRate`) says so.
    pub accrues_interest: bool,
    /// A grace period: until `mainFrom` the dues are the grace payment, from it on the main one;
    /// `nil` — the debt has none. Only a debt I owe, paid on a day of the month, has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grace: Option<DebtGrace>,
    /// The months the main payment is worked out over at the rate of the debt, when the owner
    /// did not type it (`monthlyPaymentE4`); `nil` — not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repay_months: Option<i64>,
    /// Dues every few days from a first day instead of on `paymentDay` of every month.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<DebtSteps>,
    /// «Рассрочка»: a purchase I owe for, paid in this many parts; `nil` — not one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<i64>,
    /// What the instalment plan costs above the price, all parts together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub markup_e4: Option<AmountE4>,
    /// The full cost of credit from the contract, % a year.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub psk: Option<Decimal>,
    /// The bank takes an early repayment on any day; `false` — only on a payment day.
    pub prepay_any_day: bool,
    /// How many days before an early repayment the bank wants the application; `nil` — one day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prepay_notice_days: Option<i64>,
    /// An early repayment the owner plans; not money.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planned_prepay: Option<PlannedPrepay>,
    /// In the payoff ladder: `nil` — the standard rule, every debt I owe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_ladder: Option<bool>,
    /// A pledge or a deposit owed back to me.
    pub pledge: bool,
    /// The day a pledge is due back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_by: Option<DateOnly>,
    /// The owner has seen the terms this version added for the debt, or the debt was made with
    /// them.
    pub terms_reviewed: bool,
    /// A credit holiday or a restructuring: no due falls inside it and the later ones move on;
    /// `nil` — none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause: Option<DebtPause>,
    /// `.mortgageInterest`: the interest this loan was paid counts towards the deduction for the
    /// interest of a mortgage; `nil` — none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_deduction: Option<TaxDeductionKind>,
    /// The day the loan was taken out, as the contract says, often before the books began; not the
    /// day it was written into the app and not its first due. `nil` — not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_on: Option<DateOnly>,
    /// What was borrowed on `openedOn`, in `currency`. It moves no money: the balance the books
    /// began with is the first line of the journal. `nil` — not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_amount_e4: Option<AmountE4>,
}

impl Default for Debt {
    fn default() -> Self {
        Debt {
            id: Uuid::new_v4(),
            direction: Default::default(),
            type_: Default::default(),
            name: Default::default(),
            person_id: None,
            currency: CurrencyCode::rub(),
            interest_rate: None,
            monthly_payment_e4: None,
            payment_day: None,
            remind_days_before: None,
            payments_are_expenses: true,
            origin: DebtOrigin::Existing,
            note: None,
            closed: false,
            loans_subcategory_id: None,
            deleted_at: None,
            accrues_interest: false,
            grace: None,
            repay_months: None,
            steps: None,
            parts: None,
            markup_e4: None,
            psk: None,
            prepay_any_day: true,
            prepay_notice_days: None,
            planned_prepay: None,
            in_ladder: None,
            pledge: false,
            return_by: None,
            terms_reviewed: false,
            pause: None,
            tax_deduction: None,
            opened_on: None,
            original_amount_e4: None,
        }
    }
}

/// When a loan was taken out and for how much, in the currency of the debt: where its balance
/// starts, which may lie before the books began.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebtOpening {
    pub day: DateOnly,
    /// Always above zero.
    pub amount_e4: AmountE4,
    pub currency: CurrencyCode,
}

impl Default for DebtOpening {
    fn default() -> Self {
        DebtOpening { day: Default::default(), amount_e4: Default::default(), currency: Default::default() }
    }
}

/// One line of a debt journal. `amountE4` is signed: plus grows the debt, minus reduces it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebtEntry {
    pub id: Uuid,
    pub debt_id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_amount_e4: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<Decimal>,
    pub amount_e4: AmountE4,
    pub kind: DebtEntryKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transaction_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Money borrowed or lent through the journal alone, with no operation: the account it went
    /// into or out of (`nil` — the main account), when, and what moved on that account when it
    /// does not hold the debt's currency.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_method_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occurred_at: Option<Instant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_currency: Option<CurrencyCode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_amount_e4: Option<AmountE4>,
    /// «В этом месяце больше платежей не будет»: on a payment, the due it was made for is closed
    /// although the payment is smaller than the monthly one. Only a `payment` carries it
    /// (`DebtRules.makeEntry`).
    pub closes_term: bool,
    /// A part of the loan drawn later — a term of tuition the bank paid. Only money that grows the
    /// debt is one: a `borrowed` line or an `adjustment` with a positive amount.
    pub tranche: bool,
    /// An early repayment and what the owner chose for it; only a `payment` carries one. `nil` —
    /// an ordinary payment, which closes dues as it always did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prepay: Option<PrepayChoice>,
}

impl Default for DebtEntry {
    fn default() -> Self {
        DebtEntry {
            id: Uuid::new_v4(),
            debt_id: Default::default(),
            group_name: None,
            date: None,
            description: None,
            full_amount_e4: None,
            share: None,
            amount_e4: Default::default(),
            kind: Default::default(),
            transaction_id: None,
            note: None,
            payment_method_id: None,
            occurred_at: None,
            account_currency: None,
            account_amount_e4: None,
            closes_term: false,
            tranche: false,
            prepay: None,
        }
    }
}

/// Links a reimbursement operation to the parts it closes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReimbursementLink {
    pub id: Uuid,
    pub reimbursement_tx_id: Uuid,
    pub part_id: Uuid,
    pub amount_e4: AmountE4,
}

impl Default for ReimbursementLink {
    fn default() -> Self {
        ReimbursementLink {
            id: Uuid::new_v4(),
            reimbursement_tx_id: Default::default(),
            part_id: Default::default(),
            amount_e4: Default::default(),
        }
    }
}

/// Bank of Russia rate for one day. Rates are decimal strings in the database.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rate {
    pub date: DateOnly,
    pub currency: CurrencyCode,
    /// Rubles per `nominal` units, exactly as published (56.2349 for 100 JPY) — despite the
    /// name, which is the schema's; `perUnit` is the rate for one unit.
    pub rub_per_unit: Decimal,
    pub nominal: i64,
    pub source: RateSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetched_at: Option<Instant>,
}

impl Default for Rate {
    fn default() -> Self {
        Rate {
            date: Default::default(),
            currency: Default::default(),
            rub_per_unit: Default::default(),
            nominal: 1,
            source: RateSource::Cbr,
            fetched_at: None,
        }
    }
}

impl Category {
    pub fn new(kind: CategoryKind, name: &str) -> Self {
        Category { kind, name: name.to_string(), ..Default::default() }
    }

    pub fn is_system(&self) -> bool {
        self.system_role.is_some()
    }

    /// What the category says of its own mark, before a parent is asked.
    pub fn appearance(&self) -> CategoryAppearance {
        CategoryAppearance { icon: self.icon.clone(), color: self.color.clone() }
    }

    pub fn set_appearance(&mut self, appearance: CategoryAppearance) {
        self.icon = appearance.icon;
        self.color = appearance.color;
    }

    /// The English name of the category as it is named now; `None` when none was made yet or
    /// the one made is of a name the category no longer has.
    pub fn english_name(&self) -> Option<String> {
        let translation = self.translation.as_ref()?;
        (translation.source == self.name).then(|| translation.english.clone())
    }

    pub fn is_subcategory(&self) -> bool {
        self.parent_id.is_some()
    }

    /// Limits are forbidden on system categories.
    pub fn accepts_limit(&self) -> bool {
        self.system_role.is_none()
    }
}

impl PaymentMethod {
    pub fn new(name: &str, kind: PaymentMethodKind) -> Self {
        PaymentMethod { name: name.to_string(), kind, ..Default::default() }
    }

    /// A credit card: an account with a limit, whose balance may go below zero.
    pub fn is_credit_card(&self) -> bool {
        self.credit.is_some()
    }

    /// The one account every operation without an account of its own belongs to.
    pub fn is_main(&self) -> bool {
        self.is_default
    }

    /// The currency the account moves when an operation is in one it does not hold.
    pub fn main_currency(&self) -> CurrencyCode {
        self.currency.clone().unwrap_or_else(CurrencyCode::rub)
    }

    /// Every currency the account holds, the main one first, each once.
    pub fn currencies(&self) -> Vec<CurrencyCode> {
        let mut seen = BTreeSet::new();
        std::iter::once(self.main_currency())
            .chain(self.other_currencies.iter().cloned())
            .filter(|code| seen.insert(code.clone()))
            .collect()
    }

    pub fn holds(&self, currency: &CurrencyCode) -> bool {
        *currency == self.main_currency() || self.other_currencies.contains(currency)
    }
}

impl Event {
    pub fn covers(&self, day: DateOnly) -> bool {
        day >= self.start_date && day <= self.end_date
    }
}

impl Debt {
    pub fn new(direction: DebtDirection, type_: DebtType, name: &str) -> Self {
        Debt { direction, type_, name: name.to_string(), ..Default::default() }
    }

    pub fn is_deleted(&self) -> bool {
        self.deleted_at.is_some()
    }

    /// «Оформлен: дата и сумма» when both are said and the sum is above zero.
    pub fn opening(&self) -> Option<DebtOpening> {
        let day = self.opened_on?;
        let amount = self.original_amount_e4.filter(|a| *a > AmountE4::ZERO)?;
        Some(DebtOpening { day, amount_e4: amount, currency: self.currency.clone() })
    }

    /// «Рассрочка»: a purchase on credit paid in a number of parts.
    pub fn is_instalment_plan(&self) -> bool {
        self.origin == DebtOrigin::Purchase && self.parts.is_some()
    }

    /// Whether the debt has dues at all: paid every few days, or on a day of the month that asks
    /// for something — a monthly payment, a grace period, or a main payment worked out over a
    /// number of months.
    pub fn has_dues(&self) -> bool {
        if self.steps.is_some() {
            return true;
        }
        if self.payment_day.is_none() {
            return false;
        }
        if self.monthly_payment_e4.is_some_and(|m| m.raw > 0) {
            return true;
        }
        self.grace.is_some() || self.repay_months.is_some()
    }
}

impl Rate {
    pub fn new(date: DateOnly, currency: CurrencyCode, rub_per_unit: Decimal, nominal: i64) -> Self {
        Rate { date, currency, rub_per_unit, nominal, ..Default::default() }
    }

    /// Rubles for one unit of the currency, with the nominal already applied.
    pub fn per_unit(&self) -> Decimal {
        if self.nominal <= 1 { self.rub_per_unit } else { self.rub_per_unit / Decimal::from(self.nominal) }
    }

    /// Converts an amount in this currency into rubles, rounded half away from zero to stored
    /// units. The product is exact: units × rubles quoted ÷ nominal, rounded once.
    pub fn to_rubles(&self, amount: AmountE4) -> Result<AmountE4, CoreError> {
        let nominal = i128::from(self.nominal.max(1));
        let mantissa = self.rub_per_unit.mantissa();
        let scale = 10i128.checked_pow(self.rub_per_unit.scale());
        let exact = scale.and_then(|scale| {
            let numerator = i128::from(amount.raw).checked_mul(mantissa)?;
            let denominator = scale.checked_mul(nominal)?;
            Some((numerator, denominator))
        });
        match exact {
            Some((numerator, denominator)) => {
                let quotient = numerator / denominator;
                let remainder = numerator % denominator;
                let rounded = if remainder.unsigned_abs() * 2 >= denominator.unsigned_abs() {
                    if numerator < 0 { quotient - 1 } else { quotient + 1 }
                } else {
                    quotient
                };
                i64::try_from(rounded).map(AmountE4::new).map_err(|_| CoreError::AmountOutOfRange)
            }
            None => {
                let product = amount.decimal().checked_mul(self.per_unit()).ok_or(CoreError::AmountOutOfRange)?;
                AmountE4::from_decimal(product)
            }
        }
    }
}
