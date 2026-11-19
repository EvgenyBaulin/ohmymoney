//! An SMS of a bank uses and teaches the same memory as the statements. Texts are made up.
#![allow(non_snake_case)]

use core_kit::learning::bank_text_memory::{BankTextFill, BankTextMemory, BankTextScope};
use core_kit::model::{ForWhom, Transaction, TransactionEntry, TransactionKind, TransactionPart};
use core_kit::{AmountE4, CurrencyCode, DateOnly, Instant, Uuid};
use core_parse::auto_entry::AutoEntryMemory;
use core_parse::quick_entry::{BankMessage, BankTextParser};

struct Fixture {
    account: Uuid,
    bank: Uuid,
    place: Uuid,
    category: Uuid,
    today: DateOnly,
}

impl Fixture {
    fn new() -> Self {
        Fixture {
            account: Uuid::new_v4(),
            bank: Uuid::new_v4(),
            place: Uuid::new_v4(),
            category: Uuid::new_v4(),
            today: DateOnly::new(2026, 9, 14),
        }
    }

    fn scope(&self) -> BankTextScope {
        BankTextScope { account_id: self.account, bank_id: Some(self.bank) }
    }

    fn message(&self, text: &str) -> BankMessage {
        BankTextParser::default().parse(text, Some(self.today)).expect("read")
    }

    fn typed(&self, whole: i64, source: Option<&str>, account: Option<Uuid>, deleted: bool) -> TransactionEntry {
        let mut transaction =
            Transaction::new(TransactionKind::Expense, Instant::EPOCH, CurrencyCode::rub(), AmountE4::whole(whole));
        transaction.note = Some("Кофе".into());
        transaction.place_id = Some(self.place);
        transaction.payment_method_id = Some(account.unwrap_or(self.account));
        transaction.source = source.map(String::from);
        if deleted {
            transaction.deleted_at = Some(Instant::from_seconds(1));
        }
        let id = transaction.id;
        TransactionEntry {
            transaction,
            parts: vec![TransactionPart {
                category_id: Some(self.category),
                for_whom: ForWhom::Partner,
                ..TransactionPart::new(id, AmountE4::whole(whole))
            }],
        }
    }

    fn plain(&self, whole: i64) -> TransactionEntry {
        self.typed(whole, None, None, false)
    }
}

#[test]
fn smsUsesThePairAStatementLineTaught() {
    let f = Fixture::new();
    let mut memory = BankTextMemory::default();
    // What a statement line «Оплата в KOFEMANIYA MOSCOW RUS» merged with taught.
    let fill = BankTextFill::new(Some(f.place), Some("Кофе"), Some(f.category), Some(ForWhom::Partner), None);
    assert!(memory.learn(&f.scope(), TransactionKind::Expense, "KOFEMANIYA", &fill, None));
    let sms = f.message("MIR-4417 07:55 Покупка 450р KOFEMANIYA Баланс: 12300р");
    let found = AutoEntryMemory::fill(&memory, &sms, &f.scope()).unwrap();
    assert_eq!(found.place_id, Some(f.place));
    assert_eq!(found.category_id, Some(f.category));
    // The same shop on a card of another bank is not filled.
    let foreign = BankTextScope { account_id: Uuid::new_v4(), bank_id: Some(Uuid::new_v4()) };
    assert_eq!(AutoEntryMemory::fill(&memory, &sms, &foreign), None);
    // An income of the same name is not either.
    let income = f.message("MIR-4417 10:00 Перевод от KOFEMANIYA 2500р Баланс: 15000р");
    assert_eq!(AutoEntryMemory::fill(&memory, &income, &f.scope()), None);
}

#[test]
fn smsOfAnOperationTypedByHandTeachesTheStatement() {
    let f = Fixture::new();
    let sms = f.message("Покупка, карта *7788. 450 ₽. KOFEMANIYA. Доступно 12 300 ₽");
    let mine = f.plain(450);
    let found =
        AutoEntryMemory::hand_typed(&sms, f.account, f.today, &[mine.clone(), f.plain(451)], |_| f.today).unwrap();
    assert_eq!(found.id(), mine.id());
    let mut memory = BankTextMemory::default();
    assert!(AutoEntryMemory::learn(&mut memory, &sms, &found, &f.scope()));
    // A statement's spelling of the same shop finds it.
    let fill = memory.fill(&f.scope(), TransactionKind::Expense, "Kofemaniya").unwrap();
    assert_eq!(fill.note.as_deref(), Some("Кофе"));
    assert_eq!(fill.for_whom, Some(ForWhom::Partner));
    assert!(memory.remembers(mine.id()));
}

#[test]
fn onlyOneHandTypedOperationOfTheAccountIsAMatch() {
    let f = Fixture::new();
    let sms = f.message("Покупка, карта *7788. 450 ₽. KOFEMANIYA. Доступно 12 300 ₽");
    let find =
        |entries: &[TransactionEntry]| AutoEntryMemory::hand_typed(&sms, f.account, f.today, entries, |_| f.today);
    assert_eq!(find(&[f.plain(450), f.plain(450)]), None);
    assert_eq!(find(&[f.typed(450, Some("statement"), None, false)]), None);
    assert_eq!(find(&[f.typed(450, None, Some(Uuid::new_v4()), false)]), None);
    assert_eq!(find(&[f.typed(450, None, None, true)]), None);
    assert_eq!(
        AutoEntryMemory::hand_typed(&sms, f.account, f.today, &[f.plain(450)], |_| DateOnly::new(2026, 9, 13)),
        None
    );
}
