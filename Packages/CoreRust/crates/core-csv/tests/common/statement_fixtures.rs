//! Synthetic statements with the structure of the real bank files and invented content: invented
//! people, phones, shops and sums. Nothing here comes from a real statement.

// MARK: Format B (semicolon, every field quoted, no bank named)

pub const RAIFFEISEN_HEADER: &str = "Дата операции;Выполнено банком;Номер документа;Сумма в валюте операции (поступления);Сумма в валюте операции (расходы);Валюта операции;Сумма в валюте счета (поступления);Сумма в валюте счета (расходы);Валюта счета;Детали операции (назначение платежа);Номер карты";

#[derive(Debug, Clone)]
pub struct RaiffRow {
    pub moment: String,
    pub done: String,
    pub doc: String,
    pub income: String,
    pub expense: String,
    pub details: String,
    pub card: String,
}

pub fn raiffeisen_line(row: &RaiffRow) -> String {
    let currency = "RUB";
    [
        &row.moment,
        &row.done,
        &row.doc,
        &row.income,
        &row.expense,
        currency,
        &row.income,
        &row.expense,
        currency,
        &row.details,
        &row.card,
    ]
    .iter()
    .map(|f| format!("\"{f}\""))
    .collect::<Vec<_>>()
    .join(";")
}

fn raiff(moment: &str, done: &str, doc: &str, income: &str, expense: &str, details: &str, card: &str) -> RaiffRow {
    RaiffRow {
        moment: moment.into(),
        done: done.into(),
        doc: doc.into(),
        income: income.into(),
        expense: expense.into(),
        details: details.into(),
        card: card.into(),
    }
}

/// Rows covering every wording template of the format. Row order is part of the tests.
pub fn raiffeisen_rows() -> Vec<RaiffRow> {
    vec![
        raiff("14.09.2026 10:15", "15.09.2026", "DOC0001", "", "150,00", " SAMPLE CAFE", "*1111"),
        raiff("14.09.2026 10:15", "15.09.2026", "DOC0002", "", "150,00", " SAMPLE CAFE", "*1111"),
        raiff("14.09.2026 11:00", "В обработке", "DOC0003", "", "2 208,50", " SAMPLE SHOP", "*1111"),
        raiff(
            "14.09.2026 12:00",
            "15.09.2026",
            "DOC0004",
            "",
            "3 300,00",
            " Телефон получателя 79001112233 Сообщение  Идентификатор операции СБП A123456 Банк получателя Яндекс",
            "",
        ),
        raiff(
            "13.09.2026 09:00",
            "13.09.2026",
            "",
            "10 000,00",
            "",
            " Анна Ивановна Т На отпуск На отпуск На счет: *2222",
            "",
        ),
        raiff(
            "13.09.2026 09:30",
            "13.09.2026",
            "DOC0006",
            "",
            "500,00",
            " Перевели: Иван П. Перевод средств по номеру телефона На счет: *3333 Со счета: *2222",
            "",
        ),
        raiff(
            "12.09.2026 08:00",
            "12.09.2026",
            "DOC0007",
            "",
            "590,00",
            " КИОН Оплата услуг КИОН Оплата услуг Со счета: *2222",
            "",
        ),
        raiff(
            "12.09.2026 08:10",
            "12.09.2026",
            "DOC0008",
            "",
            "300,00",
            " Провайдер услуг Мобильная связь Телефон 79001112233",
            "",
        ),
        raiff("05.09.2026 00:00", "05.09.2026", "DOC0009", "124,00", "", " Кэшбэк за сентябрь На счет: *2222", ""),
        raiff("11.09.2026 15:00", "11.09.2026", "DOC0010", "990,00", "", " Возврат от SAMPLE SHOP", "*1111"),
        raiff(
            "10.09.2026 09:00",
            "10.09.2026",
            "DOC0011",
            "25 000,00",
            "",
            " Вознагр.по дог.ГПХ за 09.2026 ООО Пример",
            "",
        ),
        raiff("10.09.2026 10:00", "10.09.2026", "", "1 000,00", "", " Т-Банк", "*1111"),
        raiff(
            "09.09.2026 20:00",
            "10.09.2026",
            "DOC0013",
            "",
            "946,40",
            " CARD **1111 11AUG RUB 946.40 SAMPLESHOP",
            "*1111",
        ),
        raiff("08.09.2026 10:00", "08.09.2026", "", "700,00", "", " Пришел перевод: Алексей В.", ""),
        raiff("08.09.2026 11:00", "08.09.2026", "DOC0015", "", "1 000,00", " Рублевый перевод между счетами", ""),
        raiff("08.09.2026 12:00", "08.09.2026", "DOC0016", "12,00", "", " Кэшбэк от SAMPLE MARKET На счет: *2222", ""),
        raiff("08.09.2026 13:00", "08.09.2026", "", "300,00", "", " Мария А Мария Мария На счет: *2222", ""),
        raiff(
            "08.09.2026 14:00",
            "08.09.2026",
            "DOC0018",
            "",
            "100,00",
            " Телефон получателя 79001112233 Банк получателя Сбербанк",
            "",
        ),
        raiff(
            "08.09.2026 15:00",
            "08.09.2026",
            "DOC0019",
            "",
            "400,00",
            " Телефон получателя 79001112233 Сообщение За обед Идентификатор операции СБП X9 Банк получателя Т-Банк",
            "",
        ),
    ]
}

/// The file as a bank writes it: a byte-order mark, mixed line endings.
pub fn raiffeisen_csv_of(rows: &[RaiffRow]) -> Vec<u8> {
    let mut text = format!("\u{FEFF}{RAIFFEISEN_HEADER}");
    for (index, row) in rows.iter().enumerate() {
        text += if index % 2 == 0 { "\r\n" } else { "\n" };
        text += &raiffeisen_line(row);
    }
    (text + "\r\n").into_bytes()
}

pub fn raiffeisen_csv() -> Vec<u8> {
    raiffeisen_csv_of(&raiffeisen_rows())
}

// MARK: Format A (semicolon, no quotes)

pub const VTB_HEADER: &str = "Название продукта;Карта;Номер счёта/Кредитного договора;Дата и время операции;Списание/Зачисление;Сумма в валюте операции;Валюта операции;Сумма в валюте счёта;Валюта счёта;Комиссия в валюте счёта;Кешбэк;Наименование операции;Тип операции;Категория;Наименование ТСП;Код МСС;Комментарий к операции;Статус операции";

pub const VTB_LINES: &[&str] = &[
    // 0 purchase with cashback
    "Мастер-счёт в рублях;220024******1111;40817810000000000402;14.09.2026 10:15;Списание;-1786,0;RUB;-1786,0;RUB;0,0;130,0;АЗС;Оплата товаров и услуг;Транспорт;FUEL 12345_INT;5541;;Операция выполнена",
    // 1 incoming transfer
    "Мастер-счёт в рублях;;40817810000000000402;13.09.2026 09:00;Зачисление;5000,0;RUB;5000,0;RUB;0,0;0,0;Анна Ивановна Т;Входящий перевод СБП;Входящие переводы;;;;Операция выполнена",
    // 2 sign contradicts the word
    "Мастер-счёт в рублях;;40817810000000000402;12.09.2026 09:00;Списание;700,0;RUB;700,0;RUB;0,0;0,0;Исходящий;Исходящий перевод СБП;Переводы;;;;Операция выполнена",
    // 3 declined
    "Мастер-счёт в рублях;220024******1111;40817810000000000402;12.09.2026 10:00;Списание;-3588,0;RUB;-3588,0;RUB;0,0;0,0;Покупки;Оплата товаров и услуг;Покупки;SAMPLE STORE;5311;;Операция отклонена",
    // 4 pending
    "Мастер-счёт в рублях;220024******1111;40817810000000000402;11.09.2026 10:00;Списание;-250,0;RUB;-250,0;RUB;0,0;0,0;Кафе;Оплата товаров и услуг;Кафе;SAMPLE CAFE;5812;;В обработке",
    // 5 cash deposit, trailing blank in the type
    "Мастер-счёт в рублях;;40817810000000000402;10.09.2026 10:00;Зачисление;2000,0;RUB;2000,0;RUB;0,0;0,0;Наличные;\"Внесение наличных через ATM \";Операции с наличными;;;;Операция выполнена",
    // 6 purchase with a fee
    "Мастер-счёт в рублях;220024******1111;40817810000000000402;09.09.2026 10:00;Списание;-1000,0;RUB;-1000,0;RUB;15,0;0,0;Снятие;Оплата товаров и услуг;Прочее;SAMPLE KIOSK MOSCOW RUS;5499;Комментарий;Операция выполнена",
    // 7 wrong column count
    "Мастер-счёт в рублях;;40817810000000000402;08.09.2026 10:00",
];

pub fn vtb_csv() -> Vec<u8> {
    let mut lines = vec![VTB_HEADER];
    lines.extend_from_slice(VTB_LINES);
    format!("\u{FEFF}{}\n", lines.join("\n")).into_bytes()
}

// MARK: Format C (text layer of a PDF)

#[derive(Debug, Clone)]
pub struct TBankRow {
    pub op_date: String,
    pub post_date: String,
    pub amount_cents: i64,
    pub description: String,
    pub card: String,
    pub time: String,
    pub post_time: String,
    /// Description continuation on the time line and on further lines.
    pub time_line_text: String,
    pub more: Vec<String>,
    /// Put a single space between description and card, as one real line does.
    pub tight_card: bool,
}

impl TBankRow {
    pub fn new(amount_cents: i64, description: &str, card: &str) -> Self {
        TBankRow {
            op_date: "15.09.2026".into(),
            post_date: "15.09.2026".into(),
            amount_cents,
            description: description.into(),
            card: card.into(),
            time: "10:15".into(),
            post_time: "10:20".into(),
            time_line_text: String::new(),
            more: vec![],
            tight_card: false,
        }
    }

    pub fn at(mut self, time: &str, post_time: &str) -> Self {
        self.time = time.into();
        self.post_time = post_time.into();
        self
    }
}

pub fn money(cents: i64, decimal_comma: bool, signed: bool) -> String {
    let magnitude = cents.abs();
    let mut digits = (magnitude / 100).to_string();
    let mut grouped = String::new();
    while digits.len() > 3 {
        grouped = format!(" {}{grouped}", &digits[digits.len() - 3..]);
        digits.truncate(digits.len() - 3);
    }
    grouped = digits + &grouped;
    let sign = if signed { if cents < 0 { "-" } else { "+" } } else { "" };
    format!("{sign}{grouped}{}{:02} ₽", if decimal_comma { "," } else { "." }, magnitude % 100)
}

/// `String.padding(toLength:withPad:startingAt:)`: cut or filled with spaces to a count of
/// characters.
pub fn pad(text: &str, length: usize) -> String {
    let count = text.chars().count();
    if count >= length { text.chars().take(length).collect() } else { format!("{text}{}", " ".repeat(length - count)) }
}

pub const TBANK_HEAD: &[&str] = &[
    "                                                                       АО «ТБанк»",
    "                                                                       г. Москва, ул. Пример, д. 1",
    "",
    "Справка о движении средств",
    "Номер договора: 1000000001",
    "Дата заключения договора: 01.01.2026",
    "Номер лицевого счета: 40817810000000000001",
    "Движение средств за период с 01.09.2026 по 30.09.2026",
];

pub const TBANK_TABLE_HEAD: &[&str] = &[
    "Дата и время       Дата и время        Сумма в валюте     Сумма операции     Описание операции             Номер карты",
    "операции           списания            операции           в валюте карты",
];

pub const TBANK_PAGE_BREAK: &[&str] = &[
    "               АО «ТБанк» универсальная лицензия № 2673, р/с 30101810145250000974 в ГУ Банка России",
    "                          БИК 044525974 ИНН 7710140679 КПП 771301001",
    "                                                  2",
];

pub fn tbank_row_lines(row: &TBankRow) -> Vec<String> {
    let gap = if row.tight_card { " " } else { "    " };
    let mut lines = vec![format!(
        "{}{}{}{}{}{gap}{}",
        pad(&row.op_date, 20),
        pad(&row.post_date, 20),
        pad(&money(row.amount_cents, false, true), 26),
        pad(&money(row.amount_cents, false, true), 25),
        row.description,
        row.card
    )];
    let mut time_line = pad(&row.time, 20) + &pad(&row.post_time, 20);
    if !row.time_line_text.is_empty() {
        time_line += &" ".repeat(51);
        time_line += &row.time_line_text;
    }
    lines.push(time_line);
    lines.extend(row.more.iter().map(|m| format!("{}{m}", " ".repeat(91))));
    lines
}

pub fn tbank_rows() -> Vec<TBankRow> {
    vec![
        TBankRow::new(5_000_000, "Пополнение. Система быстрых платежей", "1111"),
        TBankRow::new(-301_400, "Оплата в SAMPLE SHOP MOSCOW RUS", "1111").at("11:00", "11:05"),
        TBankRow {
            time_line_text: "номеру телефона".into(),
            more: vec!["+70001112233".into()],
            ..TBankRow::new(-100_000, "Внешний перевод по", "—").at("12:00", "12:00")
        },
        TBankRow {
            tight_card: true,
            ..TBankRow::new(-84_100, "Оплата в SAMPLE.TECH G TULA", "1111").at("13:00", "13:01")
        },
        TBankRow::new(1_234, "Кэшбэк за обычные покупки", "1111").at("14:00", "14:00"),
        TBankRow::new(-5_900, "Комиссия за использование Кубышки", "—").at("03:00", "03:00"),
        TBankRow::new(-1_000_000, "Внутренний перевод на договор 1000000002", "—").at("16:00", "16:00"),
    ]
}

pub struct TBankFile {
    pub rows: Vec<TBankRow>,
    pub footer_income: Option<i64>,
    pub footer_expense: Option<i64>,
    pub page_break_after: Option<usize>,
}

impl Default for TBankFile {
    fn default() -> Self {
        TBankFile { rows: tbank_rows(), footer_income: None, footer_expense: None, page_break_after: Some(3) }
    }
}

impl TBankFile {
    pub fn lines(&self) -> Vec<String> {
        let mut lines: Vec<String> = TBANK_HEAD.iter().chain(TBANK_TABLE_HEAD).map(|s| s.to_string()).collect();
        for (index, row) in self.rows.iter().enumerate() {
            lines.extend(tbank_row_lines(row));
            if self.page_break_after == Some(index) {
                lines.extend(TBANK_PAGE_BREAK.iter().chain(TBANK_TABLE_HEAD).map(|s| s.to_string()));
            }
        }
        let income =
            self.footer_income.unwrap_or_else(|| self.rows.iter().map(|r| r.amount_cents).filter(|c| *c > 0).sum());
        let expense = self
            .footer_expense
            .unwrap_or_else(|| -self.rows.iter().map(|r| r.amount_cents).filter(|c| *c < 0).sum::<i64>());
        lines.extend([
            String::new(),
            format!("Пополнения:    {}", money(income, true, false)),
            format!("Расходы:       {}", money(expense, true, false)),
            String::new(),
            "С уважением,".into(),
            "Руководитель дополнительного офиса                                  Т.Т. Пример".into(),
        ]);
        lines.extend(TBANK_PAGE_BREAK.iter().map(|s| s.to_string()));
        lines
    }
}

pub fn tbank_lines() -> Vec<String> {
    TBankFile::default().lines()
}
