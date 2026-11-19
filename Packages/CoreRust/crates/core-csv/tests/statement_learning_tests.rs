//! A statement learns from what the owner typed by hand: the line that merged with his coffee
//! teaches the pair, the next line of the same text of the same account is filled by it. Every
//! file is synthetic (`statement_fixtures`).
#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::statement_fixtures::{self as fixtures, RaiffRow};
use core_csv::statements::statement_descriptions::clean_merchant;
use core_csv::statements::statement_duplicates::StatementManualEntry;
use core_csv::statements::statement_entry_builder::{self, EntryRequest, StatementEntryChoice, StatementRubles};
use core_csv::statements::statement_import_preview::{self, StatementPreview, StatementRowDisposition};
use core_csv::statements::statement_learning;
use core_csv::statements::statement_model::*;
use core_csv::statements::statement_parsers;
use core_csv::statements::statement_profile;
use core_csv::statements::statement_transfers::StatementIdentity;
use core_kit::kit::travel_day::TravelDay;
use core_kit::learning::bank_text_memory::{BankTextFill, BankTextMemory, BankTextScope};
use core_kit::model::*;
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Instant, Uuid};

struct World {
    card: Uuid,
    bank: Uuid,
    cafe: Uuid,
    place: Uuid,
    partner: Uuid,
    today: DateOnly,
}

impl World {
    fn new() -> Self {
        World {
            card: Uuid::new_v4(),
            bank: Uuid::new_v4(),
            cafe: Uuid::new_v4(),
            place: Uuid::new_v4(),
            partner: Uuid::new_v4(),
            today: DateOnly::new(2026, 9, 30),
        }
    }

    fn scope(&self) -> BankTextScope {
        BankTextScope { account_id: self.card, bank_id: Some(self.bank) }
    }

    fn categories(&self) -> Vec<Category> {
        vec![Category { id: self.cafe, kind: CategoryKind::Expense, name: "Кафе".into(), ..Category::default() }]
    }

    /// A coffee the owner typed by hand on the card: his place, words, category and «for whom».
    fn hand_typed(&self, whole: i64, day: i64, note: &str, for_whom: ForWhom) -> TransactionEntry {
        let id = Uuid::new_v4();
        let at = CalendarContext::moscow().moment(DateOnly::new(2026, 9, day), 9, 0);
        let transaction = Transaction {
            id,
            kind: TransactionKind::Expense,
            occurred_at: at,
            currency: CurrencyCode::new("RUB"),
            amount_e4: AmountE4::whole(whole),
            amount_rub_e4: AmountE4::whole(whole),
            note: Some(note.into()),
            place_id: Some(self.place),
            payment_method_id: Some(self.card),
            created_at: at,
            updated_at: at,
            ..Transaction::default()
        };
        let part = TransactionPart {
            transaction_id: id,
            category_id: Some(self.cafe),
            amount_e4: AmountE4::whole(whole),
            for_whom,
            ..TransactionPart::default()
        };
        TransactionEntry { transaction, parts: vec![part] }
    }

    fn coffee(&self, whole: i64, day: i64) -> TransactionEntry {
        self.hand_typed(whole, day, "Кофе с Машей", ForWhom::Partner)
    }

    fn preview(&self, parse: &StatementParseResult, manual: &[StatementManualEntry]) -> StatementPreview {
        statement_import_preview::build_preview(
            parse,
            &self.card.uuid_string(),
            &[],
            manual,
            &StatementIdentity::default(),
            self.today,
        )
    }

    fn teach(&self, memory: &mut BankTextMemory, preview: &StatementPreview, entries: &[TransactionEntry]) -> bool {
        let ticks: BTreeSet<usize> = preview.rows.iter().map(|r| r.index).collect();
        statement_learning::teach(memory, preview, &ticks, &BTreeMap::new(), &self.scope(), &|id| {
            entries.iter().find(|e| e.id().uuid_string() == id).cloned()
        })
    }
}

fn manual(entry: &TransactionEntry, day: i64) -> StatementManualEntry {
    StatementManualEntry::new(
        &entry.id().uuid_string(),
        DateOnly::new(2026, 9, day),
        AmountE4::whole(-(entry.transaction.amount_e4.raw / 10_000)),
    )
}

fn parsed_csv(data: &[u8]) -> StatementParseResult {
    match statement_parsers::parse_csv(data, &statement_profile::all()) {
        StatementOutcome::Parsed(result) => *result,
        other => panic!("not parsed: {other:?}"),
    }
}

fn is_ask(disposition: &StatementRowDisposition) -> bool {
    matches!(disposition, StatementRowDisposition::ManualAsk { .. })
}

// MARK: Raiffeisen: a CSV that names no bank

#[test]
fn raiffeisenLineFilledByWhatTheMergedCoffeeTaught() {
    let world = World::new();
    let coffee = world.coffee(150, 14);
    let parse = parsed_csv(&fixtures::raiffeisen_csv());
    // The file never names its bank: the account the owner chose is the scope.
    assert!(!statement_profile::raiffeisen_csv().file_names_the_bank);
    let first = world.preview(&parse, &[manual(&coffee, 14)]);
    let merged =
        first.rows.iter().filter(|r| matches!(r.disposition, StatementRowDisposition::ManualMerge { .. })).count();
    assert_eq!(merged, 1);
    let mut memory = BankTextMemory::default();
    assert!(world.teach(&mut memory, &first, std::slice::from_ref(&coffee)));
    // The twin line of the same file, and next week's line of the same text, are filled.
    let twin = first
        .rows
        .iter()
        .find(|r| r.disposition == StatementRowDisposition::New && r.operation.description.contains("SAMPLE CAFE"))
        .unwrap();
    let fill = statement_learning::fill(&memory, &twin.operation, &world.scope()).unwrap();
    assert_eq!(fill.category_id, Some(world.cafe));
    assert_eq!(fill.place_id, Some(world.place));
    assert_eq!(fill.note.as_deref(), Some("Кофе с Машей"));
    assert_eq!(fill.for_whom, Some(ForWhom::Partner));
    let next_week = RaiffRow {
        moment: "21.09.2026 10:15".into(),
        done: "22.09.2026".into(),
        doc: "DOC0101".into(),
        income: String::new(),
        expense: "180,00".into(),
        details: " SAMPLE CAFE".into(),
        card: "*1111".into(),
    };
    let later = parsed_csv(&fixtures::raiffeisen_csv_of(&[next_week]));
    let second = world.preview(&later, &[]);
    assert_eq!(second.rows[0].disposition, StatementRowDisposition::New);
    assert_eq!(
        statement_learning::fill(&memory, &second.rows[0].operation, &world.scope()).and_then(|f| f.category_id),
        Some(world.cafe)
    );
    // A line of another text is not filled.
    let other = first.rows.iter().find(|r| r.operation.description.contains("SAMPLE SHOP")).unwrap();
    assert_eq!(statement_learning::fill(&memory, &other.operation, &world.scope()), None);
}

#[test]
fn filledLineIsWrittenWithTheLearnedFields() {
    let world = World::new();
    let coffee = world.coffee(150, 14);
    let mut memory = BankTextMemory::default();
    let parse = parsed_csv(&fixtures::raiffeisen_csv());
    world.teach(&mut memory, &world.preview(&parse, &[manual(&coffee, 14)]), std::slice::from_ref(&coffee));
    let line = parse.operations.iter().find(|o| o.description.contains("SAMPLE CAFE")).unwrap();
    let places: BTreeSet<Uuid> = [world.place].into_iter().collect();
    let fill = statement_learning::checked(
        &statement_learning::fill(&memory, line, &world.scope()).unwrap(),
        TransactionKind::Expense,
        &world.categories(),
        &places,
        &BTreeSet::new(),
    );
    let choice = statement_learning::choice(&StatementEntryChoice::new(None), false, false, &fill);
    let rubles = StatementRubles {
        amount: line.amount.magnitude(),
        rate: None,
        rate_date: None,
        source: None,
        is_provisional: false,
    };
    let entry = statement_entry_builder::entry(EntryRequest {
        operation: line,
        account_id: world.card,
        account_key: &world.card.uuid_string(),
        import_id: Some(Uuid::new_v4()),
        zone_id: TravelDay::MOSCOW_ID,
        rubles: &rubles,
        choice: &choice,
        id: Uuid::new_v4(),
        now: Instant::from_seconds(0),
    });
    assert_eq!(entry.transaction.note.as_deref(), Some("Кофе с Машей"));
    assert_eq!(entry.transaction.place_id, Some(world.place));
    assert_eq!(entry.parts[0].category_id, Some(world.cafe));
    assert_eq!(entry.parts[0].category_source, CategorySource::Imported);
    assert_eq!(entry.parts[0].for_whom, ForWhom::Partner);
}

// MARK: VTB

#[test]
fn vtbPurchaseLearnsByItsCleanedPlace() {
    let world = World::new();
    let parse = parsed_csv(&fixtures::vtb_csv());
    // Line 0: «FUEL 12345_INT», 1 786 ₽ on 14.09; the owner typed 1 790 ₽ (inside 1 %).
    let fuel = world.hand_typed(1_790, 14, "Бензин", ForWhom::Me);
    let first = world.preview(&parse, &[manual(&fuel, 14)]);
    let mut memory = BankTextMemory::default();
    assert!(world.teach(&mut memory, &first, std::slice::from_ref(&fuel)));
    let line = parse.operations.iter().find(|o| o.merchant.as_deref() == Some("FUEL")).unwrap();
    assert_eq!(statement_learning::text_of(line), "FUEL");
    assert_eq!(statement_learning::fill(&memory, line, &world.scope()).unwrap().note.as_deref(), Some("Бензин"));
    // The point number differs at another station of the chain: the cleaned place is the same.
    let mut other = line.clone();
    other.merchant = Some(clean_merchant("FUEL 99881_INT"));
    assert_eq!(
        statement_learning::fill(&memory, &other, &world.scope()).and_then(|f| f.note).as_deref(),
        Some("Бензин")
    );
}

// MARK: T-Bank: the text layer of a PDF

#[test]
fn tbankPDFLineLearnsAndFillsTheNextMonth() {
    let world = World::new();
    let StatementOutcome::Parsed(parse) =
        statement_parsers::parse_pdf_text(&fixtures::tbank_lines(), &statement_profile::all())
    else {
        panic!("not parsed");
    };
    // «Оплата в SAMPLE SHOP MOSCOW RUS», 3 014 ₽ on 15.09.
    let shop = world.hand_typed(3_014, 15, "Подарок маме", ForWhom::Family);
    let first = world.preview(&parse, &[manual(&shop, 15)]);
    let mut memory = BankTextMemory::default();
    assert!(world.teach(&mut memory, &first, std::slice::from_ref(&shop)));
    let line = parse.operations.iter().find(|o| o.merchant.as_deref() == Some("SAMPLE SHOP")).unwrap();
    let mut next_month = line.clone();
    next_month.moment = StatementMoment::day(DateOnly::new(2026, 10, 15));
    next_month.amount = AmountE4::whole(-999);
    let fill = statement_learning::fill(&memory, &next_month, &world.scope()).unwrap();
    assert_eq!(fill.note.as_deref(), Some("Подарок маме"));
    assert_eq!(fill.for_whom, Some(ForWhom::Family));
}

// MARK: Boundaries

#[test]
fn anotherBankWithTheSameTextIsNotFilled() {
    let world = World::new();
    let mut memory = BankTextMemory::default();
    let line = ImportedOperation {
        profile_id: "p".into(),
        source_index: 0,
        moment: StatementMoment::day(world.today),
        amount: AmountE4::whole(-150),
        kind: StatementOperationKind::Purchase,
        description: "SAMPLE CAFE".into(),
        merchant: Some("SAMPLE CAFE".into()),
        ..ImportedOperation::default()
    };
    statement_learning::learn(&mut memory, &line, &world.coffee(150, 14), &world.scope());
    let foreign = BankTextScope { account_id: Uuid::new_v4(), bank_id: Some(Uuid::new_v4()) };
    let bankless = BankTextScope { account_id: Uuid::new_v4(), bank_id: None };
    assert_eq!(statement_learning::fill(&memory, &line, &foreign), None);
    assert_eq!(statement_learning::fill(&memory, &line, &bankless), None);
    // Another account of the same bank does use it.
    let sibling = BankTextScope { account_id: Uuid::new_v4(), bank_id: Some(world.bank) };
    assert_eq!(statement_learning::fill(&memory, &line, &sibling).and_then(|f| f.category_id), Some(world.cafe));
}

#[test]
fn incomeOfTheSameNameIsNotFilledFromAnExpense() {
    let world = World::new();
    let mut memory = BankTextMemory::default();
    let out = ImportedOperation {
        profile_id: "p".into(),
        source_index: 0,
        moment: StatementMoment::day(world.today),
        amount: AmountE4::whole(-500),
        kind: StatementOperationKind::PersonTransferOut,
        description: "x".into(),
        counterparty: StatementCounterparty { name: Some("Иван П.".into()), ..StatementCounterparty::default() },
        ..ImportedOperation::default()
    };
    statement_learning::learn(&mut memory, &out, &world.coffee(500, 30), &world.scope());
    let mut back = out.clone();
    back.amount = AmountE4::whole(500);
    back.kind = StatementOperationKind::PersonTransferIn;
    assert!(statement_learning::fill(&memory, &out, &world.scope()).is_some());
    assert_eq!(statement_learning::fill(&memory, &back, &world.scope()), None);
}

#[test]
fn heldReplacementAndUnpickedQuestionTeachNothing() {
    let world = World::new();
    let parse = parsed_csv(&fixtures::raiffeisen_csv());
    // 165 ₽ against the bank's 150 ₽: 10 % apart, asked about, not merged.
    let coffee = world.coffee(165, 14);
    let asked = world.preview(&parse, &[manual(&coffee, 14)]);
    assert!(asked.rows.iter().any(|r| is_ask(&r.disposition)));
    let mut memory = BankTextMemory::default();
    assert!(!world.teach(&mut memory, &asked, std::slice::from_ref(&coffee)));
    // Once the owner picks his coffee, the line teaches.
    let row = asked.rows.iter().find(|r| is_ask(&r.disposition)).unwrap();
    let coffee_id = coffee.id().uuid_string();
    let ticks: BTreeSet<usize> = [row.index].into_iter().collect();
    let picks: BTreeMap<usize, String> = [(row.index, coffee_id.clone())].into_iter().collect();
    let taught = statement_learning::teach(&mut memory, &asked, &ticks, &picks, &world.scope(), &|id| {
        (id == coffee_id).then(|| coffee.clone())
    });
    assert!(taught);
    assert!(!memory.is_empty());
}

#[test]
fn ownersEditTeachesThePairAnew() {
    let world = World::new();
    let coffee = world.coffee(150, 14);
    let mut memory = BankTextMemory::default();
    let parse = parsed_csv(&fixtures::raiffeisen_csv());
    world.teach(&mut memory, &world.preview(&parse, &[manual(&coffee, 14)]), std::slice::from_ref(&coffee));
    let line = parse.operations.iter().find(|o| o.description.contains("SAMPLE CAFE")).unwrap();
    // The next line was filled: the operation written from it is remembered.
    let filled_id = Uuid::new_v4();
    assert!(memory.filled(filled_id, &world.scope(), TransactionKind::Expense, &statement_learning::text_of(line)));
    assert!(memory.remembers(filled_id));
    // The owner corrects it: a lunch for himself, not a coffee for his partner.
    let lunch = Uuid::new_v4();
    let fill = BankTextFill {
        place_id: Some(world.place),
        note: Some("Обед".into()),
        category_id: Some(lunch),
        for_whom: Some(ForWhom::Me),
        for_person_id: None,
    };
    assert!(memory.relearn(filled_id, &fill));
    let fill = statement_learning::fill(&memory, line, &world.scope()).unwrap();
    assert_eq!(fill.note.as_deref(), Some("Обед"));
    assert_eq!(fill.category_id, Some(lunch));
    // The merged hand-typed operation is remembered too.
    assert!(memory.remembers(coffee.id()));
    assert!(!memory.remembers(Uuid::new_v4()));
}

#[test]
fn checkedDropsWhatNoLongerHolds() {
    let world = World::new();
    let goals = Uuid::new_v4();
    let goal_child = Uuid::new_v4();
    let income = Uuid::new_v4();
    let archived = Uuid::new_v4();
    let mut list = world.categories();
    list.extend([
        Category {
            id: goals,
            kind: CategoryKind::Expense,
            name: "Цели".into(),
            system_role: Some(SystemRole::Goals),
            ..Category::default()
        },
        Category {
            id: goal_child,
            parent_id: Some(goals),
            kind: CategoryKind::Expense,
            name: "Отпуск".into(),
            ..Category::default()
        },
        Category { id: income, kind: CategoryKind::Income, name: "Зарплата".into(), ..Category::default() },
        Category {
            id: archived,
            kind: CategoryKind::Expense,
            name: "Старое".into(),
            archived: true,
            ..Category::default()
        },
    ]);
    let none = BTreeSet::new();
    let category = |id: Uuid, kind: TransactionKind| {
        statement_learning::checked(
            &BankTextFill { category_id: Some(id), ..BankTextFill::default() },
            kind,
            &list,
            &none,
            &none,
        )
        .category_id
    };
    assert_eq!(category(world.cafe, TransactionKind::Expense), Some(world.cafe));
    assert_eq!(category(goal_child, TransactionKind::Expense), None);
    assert_eq!(category(income, TransactionKind::Expense), None);
    assert_eq!(category(income, TransactionKind::Income), Some(income));
    assert_eq!(category(archived, TransactionKind::Expense), None);
    assert_eq!(category(Uuid::new_v4(), TransactionKind::Expense), None);
    let gone = statement_learning::checked(
        &BankTextFill {
            place_id: Some(world.place),
            for_whom: Some(ForWhom::Other),
            for_person_id: Some(world.partner),
            ..BankTextFill::default()
        },
        TransactionKind::Expense,
        &list,
        &none,
        &none,
    );
    assert!(gone.place_id.is_none() && gone.for_person_id.is_none() && gone.for_whom.is_none());
    let income2 = statement_learning::checked(
        &BankTextFill { for_whom: Some(ForWhom::Partner), ..BankTextFill::default() },
        TransactionKind::Income,
        &list,
        &none,
        &none,
    );
    assert_eq!(income2.for_whom, None);
}

#[test]
fn ruleWinsForItsFieldsAndTheLearnedPairFillsTheRest() {
    let world = World::new();
    let rule_category = Uuid::new_v4();
    let fill = BankTextFill {
        place_id: Some(world.place),
        note: Some("Кофе".into()),
        category_id: Some(world.cafe),
        for_whom: Some(ForWhom::Partner),
        for_person_id: None,
    };
    let choice = statement_learning::choice(&StatementEntryChoice::new(Some(rule_category)), true, false, &fill);
    assert_eq!(choice.category_id, Some(rule_category));
    assert_eq!(choice.place_id, Some(world.place));
    assert_eq!(choice.note.as_deref(), Some("Кофе"));
    assert_eq!(choice.for_whom, Some(ForWhom::Partner));
}
