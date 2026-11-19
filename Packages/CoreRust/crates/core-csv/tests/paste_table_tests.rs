//! The operations dragged into Numbers or Mail: a header and rows, amounts as numbers with a dot,
//! days as `YYYY-MM-DD`.
#![allow(non_snake_case)]

use std::sync::LazyLock;

use core_csv::paste_table::{Cell, Labels, PasteTable, operations_paste_table};
use core_kit::model::*;
use core_kit::{AmountE4, CurrencyCode, DateOnly, Instant, Uuid};

static FOOD: LazyLock<Uuid> = LazyLock::new(Uuid::new_v4);
static TAXI: LazyLock<Uuid> = LazyLock::new(Uuid::new_v4);
static CARD: LazyLock<Uuid> = LazyLock::new(Uuid::new_v4);

fn labels(ru: bool) -> Labels<'static> {
    let words = |list: [&str; 8]| list.map(String::from);
    let [day, kind, description, category, account, amount, currency, rubles] = if ru {
        words(["Дата", "Тип", "Описание", "Категория", "Счёт", "Сумма", "Валюта", "В рублях"])
    } else {
        words(["Date", "Type", "Description", "Category", "Account", "Amount", "Currency", "In rubles"])
    };
    let kinds: Box<dyn Fn(TransactionKind) -> String> = if ru {
        Box::new(|k| if k == TransactionKind::Income { "Доход" } else { "Расход" }.into())
    } else {
        Box::new(|k| if k == TransactionKind::Income { "Income" } else { "Expense" }.into())
    };
    Labels { day, kind, description, category, account, amount, currency, rubles, kinds }
}

fn entry(
    kind: TransactionKind,
    whole: i64,
    note: Option<&str>,
    currency: &str,
    rubles: Option<i64>,
    categories: &[Uuid],
) -> TransactionEntry {
    let transaction = Transaction {
        kind,
        occurred_at: Instant::from_seconds(1_793_000_000),
        currency: CurrencyCode::new(currency),
        amount_e4: AmountE4::whole(whole),
        amount_rub_e4: AmountE4::whole(rubles.unwrap_or(whole)),
        note: note.map(String::from),
        payment_method_id: Some(*CARD),
        ..Transaction::default()
    };
    let parts = categories
        .iter()
        .map(|id| TransactionPart {
            transaction_id: transaction.id,
            category_id: Some(*id),
            amount_e4: AmountE4::whole(whole / categories.len() as i64),
            ..TransactionPart::default()
        })
        .collect();
    TransactionEntry { transaction, parts }
}

fn table(ru: bool, hides: bool) -> PasteTable {
    let entries = [
        entry(TransactionKind::Expense, 1_234, Some("Кофе\tс собой"), "RUB", None, &[*FOOD]),
        entry(TransactionKind::Expense, 30, Some("Taxi"), "USD", Some(2_400), &[*TAXI, *FOOD]),
        entry(TransactionKind::Income, 50_000, None, "RUB", None, &[]),
    ];
    operations_paste_table(
        &entries,
        &labels(ru),
        hides,
        &|_| DateOnly::new(2026, 10, 31),
        &|id| {
            if id == *FOOD {
                Some("Food".into())
            } else if id == *TAXI {
                Some("Taxi".into())
            } else {
                None
            }
        },
        &|_| Some("Card".into()),
    )
}

#[test]
fn theHeaderIsInTheInterfaceLanguage() {
    assert!(
        table(true, false)
            .tab_separated()
            .starts_with("Дата\tТип\tОписание\tКатегория\tСчёт\tСумма\tВалюта\tВ рублях\n")
    );
    assert!(
        table(false, false)
            .tab_separated()
            .starts_with("Date\tType\tDescription\tCategory\tAccount\tAmount\tCurrency\tIn rubles\n")
    );
}

/// Amounts are numbers with a dot, without separators of thousands or a sign; days are ISO.
#[test]
fn amountsAreNumbersAndDaysAreISO() {
    let text = table(false, false).tab_separated();
    let lines: Vec<&str> = text.split('\n').filter(|l| !l.is_empty()).collect();
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[1], "2026-10-31\tExpense\tКофе с собой\tFood\tCard\t1234\tRUB\t1234");
    assert_eq!(lines[2], "2026-10-31\tExpense\tTaxi\tTaxi, Food\tCard\t30\tUSD\t2400");
    assert_eq!(lines[3], "2026-10-31\tIncome\t\t\tCard\t50000\tRUB\t50000");
    assert!(!lines.concat().contains('\u{2212}'));
    assert!(!lines.concat().contains("1,234"));
}

#[test]
fn fractionsKeepTheirDot() {
    let table = PasteTable::new(
        vec!["a".into()],
        vec![vec![Cell::Amount(AmountE4::new(12_345_678))], vec![Cell::Amount(AmountE4::new(5))]],
    );
    assert_eq!(table.tab_separated(), "a\n1234.5678\n0.0005\n");
}

/// With amounts hidden the table carries no amount at all.
#[test]
fn hiddenAmountsLeaveTheAmountColumnsOut() {
    let text = table(true, true).tab_separated();
    assert!(text.starts_with("Дата\tТип\tОписание\tКатегория\tСчёт\n"));
    assert!(!text.contains("1234"));
    assert!(!text.contains("50000"));
    assert!(!text.contains("RUB"));
}

#[test]
fn htmlIsATableWithEscapedText() {
    let table = PasteTable::new(
        vec!["Name".into(), "Sum".into()],
        vec![vec![Cell::Text("A & <b>".into()), Cell::Amount(AmountE4::whole(5))]],
    );
    assert_eq!(
        table.html(),
        "<table>\n<tr><th>Name</th><th>Sum</th></tr>\n<tr><td>A &amp; &lt;b&gt;</td><td align=\"right\">5</td></tr>\n</table>\n"
    );
}

#[test]
fn aLineBreakInADescriptionStaysInItsCell() {
    let table = PasteTable::new(
        vec!["x".into(), "y".into()],
        vec![vec![Cell::Text("one\ntwo".into()), Cell::Text("three".into())]],
    );
    assert_eq!(table.tab_separated(), "x\ty\none two\tthree\n");
}
