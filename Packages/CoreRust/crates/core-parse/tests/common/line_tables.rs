//! The tables of the entry line, shared by the parser tests and the language tests.

use super::*;
use core_kit::model::{ForWhom, TransactionKind};

pub fn russian() -> Vec<LineCase> {
    vec![
        // Канонические примеры.
        LineCase::new("кофе 250").amount("250").note("кофе"),
        LineCase::new("такси (1000+600)/2").amount("800").expression("(1000+600)/2").note("такси"),
        LineCase::new("кофе 250 вчера").amount("250").date("2026-09-17").note("кофе"),
        LineCase::new("цветы 2000 для Ани").amount("2000").person(anya()).for_whom(ForWhom::Other).note("цветы"),
        LineCase::new("+50000 доход").amount("50000").kind(TransactionKind::Income),
        LineCase::new("возврат 500").amount("500").kind(TransactionKind::Refund),
        LineCase::new("2k кофе").amount("2000").note("кофе"),
        LineCase::new("1 250,50 продукты").amount("1250.5").note("продукты"),
        // Перед «к» одинокая запятая — дробная: полторы тысячи, а не полтора миллиона.
        LineCase::new("обед 1,500к").amount("1500").note("обед"),
        LineCase::new("обед 12,345к").amount("12345").note("обед"),
        // Выражения.
        LineCase::new("3000\u{00F7}4").amount("750").expression("3000\u{00F7}4"),
        LineCase::new("1500\u{00D7}3\u{2212}2000 ремонт")
            .amount("2500")
            .expression("1500\u{00D7}3\u{2212}2000")
            .note("ремонт"),
        LineCase::new("120+80.5+45 ужин").amount("245.5").expression("120+80.5+45").note("ужин"),
        LineCase::new("обед 3000 \u{00F7} 4").amount("750").expression("3000 \u{00F7} 4").note("обед"),
        // Даты.
        LineCase::new("кофе 250 сегодня").amount("250").date("2026-09-18").note("кофе"),
        LineCase::new("ужин 2 500 позавчера").amount("2500").date("2026-09-16").note("ужин"),
        LineCase::new("такси 450 12.09").amount("450").date("2026-09-12").note("такси"),
        LineCase::new("кофе 250 12.10").amount("250").date("2025-10-12").note("кофе"),
        LineCase::new("продукты 1500 12.09.2026").amount("1500").date("2026-09-12").note("продукты"),
        LineCase::new("подписка 199 2026-09-01").amount("199").date("2026-09-01").note("подписка"),
        // Валюты.
        LineCase::new("кофе 250 руб").amount("250").currency("RUB").note("кофе"),
        LineCase::new("кофе 250\u{20BD}").amount("250").currency("RUB").note("кофе"),
        LineCase::new("кофе 250р").amount("250").currency("RUB").note("кофе"),
        LineCase::new("оплата 100 долларов").amount("100").currency("USD").note("оплата"),
        LineCase::new("такси 1 200 \u{20B8}").amount("1200").currency("KZT").note("такси"),
        LineCase::new("обед 250 лир").amount("250").currency("TRY").note("обед"),
        // Тип операции.
        LineCase::new("зарплата 120000").amount("120000").kind(TransactionKind::Income),
        LineCase::new("возврат денег 1500").amount("1500").kind(TransactionKind::Reimbursement),
        LineCase::new("возврат 1200 куртка").amount("1200").kind(TransactionKind::Refund).note("куртка"),
        // Цели и долги.
        LineCase::new("цель Квартира 50000").amount("50000").goal(flat_goal()),
        LineCase::new("взнос 10000 цель MacBook").amount("10000").goal(macbook_goal()).note("взнос"),
        LineCase::new("кредит Ипотека 30000").amount("30000").debt(mortgage()),
        LineCase::new("платёж по долгу Ипотека 25000").amount("25000").debt(mortgage()).note("платёж по"),
        // Для кого.
        LineCase::new("обед 800 для друзей").amount("800").for_whom(ForWhom::Friends).note("обед"),
        LineCase::new("подарок 5000 жене").amount("5000").for_whom(ForWhom::Partner).note("подарок"),
        LineCase::new("подарок 3000 для Маши").amount("3000").person(masha()).for_whom(ForWhom::Other).note("подарок"),
        LineCase::new("обед 700 для Пети").amount("700").unknown_person("Пети").for_whom(ForWhom::Other).note("обед"),
        // Имя из двух слов склоняется целиком: каждое слово — со своим окончанием.
        LineCase::new("подарок 3000 для Анны Петровой")
            .amount("3000")
            .person(anna_petrova())
            .for_whom(ForWhom::Other)
            .note("подарок"),
        // Места, события, способы оплаты.
        LineCase::new("продукты 1 250,50 Пятёрочка").amount("1250.5").place(pyaterochka()).note("продукты"),
        LineCase::new("кофе 250 в Пятёрочке").amount("250").place(pyaterochka()).note("кофе"),
        LineCase::new("кофе 300 в Кофемании").amount("300").unknown_place("Кофемании").note("кофе"),
        LineCase::new("продукты 2500 в Азбуке вкуса").amount("2500").place(azbuka()).note("продукты"),
        LineCase::new("продукты 2 500,75 Азбука вкуса").amount("2500.75").place(azbuka()).note("продукты"),
        LineCase::new("подарок 3000 День рождения").amount("3000").event(birthday()).note("подарок"),
        LineCase::new("кофе 250 Тинькофф").amount("250").payment(tinkoff()).note("кофе"),
        LineCase::new("обед 500 наличные").amount("500").payment(cash()).note("обед"),
        // «в» перед событием — не новое место: событие узнаётся, а предлог не остаётся в описании.
        LineCase::new("торт 3000 в День рождения").amount("3000").event(birthday()).note("торт"),
        LineCase::new("торт 3000 в День рождения в Пятёрочке")
            .amount("3000")
            .event(birthday())
            .place(pyaterochka())
            .note("торт"),
        // День недели — дата; месяц и время за «в» остаются в описании.
        LineCase::new("обед 500 в среду").amount("500").date("2026-09-16").note("обед"),
        LineCase::new("отпуск 50000 в январе").amount("50000").note("отпуск в январе"),
        LineCase::new("обед 500 в 12:30").amount("500").note("обед в 12:30"),
        LineCase::new("кофе 250 в обед").amount("250").note("кофе в обед"),
        LineCase::new("такси 900 в эту пятницу").amount("900").date("2026-09-18").note("такси"),
        LineCase::new("обед 800 во вторник в Пятёрочке")
            .amount("800")
            .date("2026-09-15")
            .place(pyaterochka())
            .note("обед"),
        // Всё вместе.
        LineCase::new("торт 2 500 вчера в Пятёрочке для Ани День рождения тинек")
            .amount("2500")
            .date("2026-09-17")
            .place(pyaterochka())
            .person(anya())
            .for_whom(ForWhom::Other)
            .event(birthday())
            .payment(tinkoff())
            .note("торт"),
        // Без суммы строка не сохраняется, но разбирается.
        LineCase::new("кофе вчера").date("2026-09-17").note("кофе"),
    ]
}

pub fn english() -> Vec<LineCase> {
    vec![
        // Канонические примеры.
        LineCase::new("coffee 250").amount("250").note("coffee"),
        LineCase::new("taxi (1000+600)/2").amount("800").expression("(1000+600)/2").note("taxi"),
        LineCase::new("coffee 250 yesterday").amount("250").date("2026-09-17").note("coffee"),
        LineCase::new("flowers 2000 for Anya").amount("2000").person(anya()).for_whom(ForWhom::Other).note("flowers"),
        LineCase::new("+50000 income").amount("50000").kind(TransactionKind::Income),
        LineCase::new("refund 500").amount("500").kind(TransactionKind::Refund),
        LineCase::new("2k coffee").amount("2000").note("coffee"),
        LineCase::new("1,250.50 groceries").amount("1250.5").note("groceries"),
        // Выражения.
        LineCase::new("3000\u{00F7}4 lunch").amount("750").expression("3000\u{00F7}4").note("lunch"),
        LineCase::new("1500\u{00D7}3\u{2212}2000 repair")
            .amount("2500")
            .expression("1500\u{00D7}3\u{2212}2000")
            .note("repair"),
        LineCase::new("120+80.5+45 dinner").amount("245.5").expression("120+80.5+45").note("dinner"),
        LineCase::new("tea 2.5k").amount("2500").note("tea"),
        // Даты.
        LineCase::new("coffee 250 today").amount("250").date("2026-09-18").note("coffee"),
        LineCase::new("dinner 1500 day before yesterday").amount("1500").date("2026-09-16").note("dinner"),
        LineCase::new("lunch 500 12.09").amount("500").date("2026-09-12").note("lunch"),
        LineCase::new("taxi 450 12.09.2026").amount("450").date("2026-09-12").note("taxi"),
        LineCase::new("rent 45000 2026-09-01").amount("45000").date("2026-09-01").note("rent"),
        // Валюты.
        LineCase::new("lunch 12.5 usd").amount("12.5").currency("USD").note("lunch"),
        LineCase::new("$250 hotel").amount("250").currency("USD").note("hotel"),
        LineCase::new("shopping 100 euro").amount("100").currency("EUR").note("shopping"),
        LineCase::new("coffee 250 rub").amount("250").currency("RUB").note("coffee"),
        LineCase::new("market 300 tenge").amount("300").currency("KZT").note("market"),
        LineCase::new("taxi 40 dirhams").amount("40").currency("AED").note("taxi"),
        // Тип операции.
        LineCase::new("salary 120000").amount("120000").kind(TransactionKind::Income),
        LineCase::new("money back 1500").amount("1500").kind(TransactionKind::Reimbursement),
        LineCase::new("refund 1200 jacket").amount("1200").kind(TransactionKind::Refund).note("jacket"),
        // Цели и долги.
        LineCase::new("goal MacBook 50000").amount("50000").goal(macbook_goal()),
        LineCase::new("goal Квартира 15000").amount("15000").goal(flat_goal()),
        LineCase::new("car loan payment 15000").amount("15000").debt(car_loan()).note("payment"),
        // Для кого.
        LineCase::new("coffee 250 for me").amount("250").for_whom(ForWhom::Me).note("coffee"),
        LineCase::new("book 1000 for family").amount("1000").for_whom(ForWhom::Family).note("book"),
        LineCase::new("dinner 800 for friends").amount("800").for_whom(ForWhom::Friends).note("dinner"),
        LineCase::new("gift 3000 for John").amount("3000").person(john()).for_whom(ForWhom::Other).note("gift"),
        LineCase::new("gift 700 for Peter").amount("700").unknown_person("Peter").for_whom(ForWhom::Other).note("gift"),
        // Места, события, способы оплаты.
        LineCase::new("coffee 250 at Starbucks").amount("250").place(starbucks()).note("coffee"),
        LineCase::new("coffee 250 Starbucks").amount("250").place(starbucks()).note("coffee"),
        LineCase::new("lunch 500 at Kofemania").amount("500").unknown_place("Kofemania").note("lunch"),
        LineCase::new("flights 15000 Trip to Georgia").amount("15000").event(georgia_trip()).note("flights"),
        LineCase::new("cake 3000 birthday").amount("3000").event(birthday()).note("cake"),
        LineCase::new("coffee 250 cash").amount("250").payment(cash()).note("coffee"),
        // «in» before a payment method is not a new place.
        LineCase::new("lunch 500 in cash").amount("500").payment(cash()).note("lunch"),
        LineCase::new("lunch 500 in cash at Starbucks").amount("500").payment(cash()).place(starbucks()).note("lunch"),
        // A weekday, a month or a time behind "at" / "in" is not a place.
        LineCase::new("coffee 250 at 9am").amount("250").note("coffee at 9am"),
        LineCase::new("taxi 700 at 11:45pm").amount("700").note("taxi at 11:45pm"),
        LineCase::new("lunch 500 at noon").amount("500").note("lunch at noon"),
        LineCase::new("coffee 250 in the morning").amount("250").note("coffee in the morning"),
        LineCase::new("rent 45000 in January").amount("45000").note("rent in January"),
        LineCase::new("sandwich 300 for lunch").amount("300").note("sandwich for lunch"),
        LineCase::new("dinner 900 on Friday at Starbucks")
            .amount("900")
            .date("2026-09-18")
            .place(starbucks())
            .note("dinner"),
        // Всё вместе.
        LineCase::new("cake 2 500 yesterday at Starbucks for Anya birthday cash")
            .amount("2500")
            .date("2026-09-17")
            .place(starbucks())
            .person(anya())
            .for_whom(ForWhom::Other)
            .event(birthday())
            .payment(cash())
            .note("cake"),
        LineCase::new("coffee yesterday").date("2026-09-17").note("coffee"),
    ]
}
