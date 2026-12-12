//! Every scenario of the guide. A new noticeable feature of a version brings a card to that
//! version's «Что нового» and, when there is something to do, a task of the tutorial.

use std::sync::LazyLock;

use crate::catalog_macros::*;
use crate::guide_model::*;
use crate::guide_profile::*;
use crate::guide_progress::GuideEvent;
use crate::guide_targets;

pub struct GuideCatalog;

impl GuideCatalog {
    /// Every scenario: the first launch, the tutorial and every «Что нового».
    pub fn scenarios() -> Vec<GuideScenario> {
        let mut all = vec![Self::first_launch().clone(), Self::tutorial().clone()];
        all.extend(Self::whats_new().iter().cloned());
        all
    }

    /// The tasks of the tutorial for an owner who told the starter set `profile` (`None` — no
    /// set): the tasks for everyone, the ones of his ways of living and answers, and none about a
    /// life the set says is not his.
    pub fn tutorial_tasks(profile: Option<&GuideProfile>) -> Vec<GuideTask> {
        Self::tutorial().tasks.iter().filter(|task| task.audience.includes(profile)).cloned().collect()
    }

    /// Every «Что нового», oldest first.
    pub fn whats_new() -> &'static [GuideScenario] {
        static VALUE: LazyLock<Vec<GuideScenario>> = LazyLock::new(|| {
            [
                GuideCatalog::whats_new_14(),
                GuideCatalog::whats_new_15(),
                GuideCatalog::whats_new_16(),
                GuideCatalog::whats_new_17(),
                GuideCatalog::whats_new_18(),
                GuideCatalog::whats_new_19(),
                GuideCatalog::whats_new_110(),
                GuideCatalog::whats_new_111(),
                GuideCatalog::whats_new_112(),
                GuideCatalog::whats_new_113(),
                GuideCatalog::whats_new_27(),
                GuideCatalog::whats_new_28(),
                GuideCatalog::whats_new_29(),
                GuideCatalog::whats_new_211(),
                GuideCatalog::whats_new_213(),
            ]
            .into_iter()
            .cloned()
            .collect()
        });
        &VALUE
    }

    pub fn first_launch() -> &'static GuideScenario {
        static VALUE: LazyLock<GuideScenario> = LazyLock::new(|| {
            scenario!(
            kind: GuideScenarioKind::FirstLaunch,
            cards: vec![
              card!(
                id: "first.welcome",
                title: t(
                  "OhMyMoney — учёт денег на этом Mac", "OhMyMoney keeps your money on this Mac"),
                body: t(
                  "Записывайте траты и доходы, а OhMyMoney посчитает, куда уходят деньги и сколько можно тратить.",
                  "Write down what you spend and earn; OhMyMoney works out where the money goes and how much you can spend."
                ),
                symbol: "sum"),
              card!(
                id: "first.line",
                title: t("Одна строка — одна запись", "One line, one record"),
                body: t(
                  "Наберите «кофе 300» и нажмите Return. Сумма, дата и счёт понимаются из строки; Tab открывает все поля.",
                  "Type «coffee 300» and press Return. Amount, date and account are read from the line; Tab opens every field."
                ),
                symbol: "text.cursor", target: guide_targets::ENTRY_LINE),
              card!(
                id: "first.categories",
                title: t("Категории и оценка", "Categories and a verdict"),
                body: t(
                  "Каждая трата — в категории и с оценкой: хорошая, обычная или плохая. OhMyMoney учится на вашем выборе.",
                  "Every expense has a category and a verdict: good, ordinary or bad. OhMyMoney learns from your choices."
                ),
                symbol: "square.grid.2x2"),
              card!(
                id: "first.accounts",
                title: t("Счета и сверка", "Accounts and counts"),
                body: t(
                  "Банк, счёт, карта. Раз в неделю сверьте остаток — разница станет видна сразу.",
                  "Bank, account, card. Count the balance once a week and any difference shows at once."
                ),
                symbol: "building.columns"),
              card!(
                id: "first.planning",
                title: t("Сколько можно тратить", "What is free to spend"),
                body: t(
                  "Платежи, подписки, цели и лимиты — в «Планировании». Свободная сумма учитывает их все.",
                  "Payments, subscriptions, goals and limits live in Planning. The free amount takes them all into account."
                ),
                symbol: "calendar", target: guide_targets::SIDEBAR_PLANNING),
              card!(
                id: "first.privacy",
                title: t("Ваши данные — только у вас", "Your data stays with you"),
                body: t(
                  "База лежит на этом Mac. В сеть уходят только запросы курсов ЦБ и проверка обновлений.",
                  "The database stays on this Mac. Only exchange rates and update checks go to the network."
                ),
                symbol: "lock.shield"),
              card!(
                id: "first.help",
                title: t("Учитесь на учебных данных", "Practise on sample data"),
                body: t(
                  "«Справка → Учебный режим» — задания на учебной базе, ваша не трогается. «Справка → Показать, куда нажимать» — подписи на экране.",
                  "Help → Tutorial gives you tasks on sample data; yours is not touched. Help → Show Where to Click labels the screen."
                ),
                symbol: "graduationcap"),
            ])
        });
        &VALUE
    }

    pub fn tutorial() -> &'static GuideScenario {
        static VALUE: LazyLock<GuideScenario> = LazyLock::new(|| {
            scenario!(
            kind: GuideScenarioKind::Tutorial,
            tasks: vec![
              task!(
                id: "task.coffee",
                title: t("Запишите «кофе 300»", "Write down «coffee 300»"),
                hints: vec![
                  hint!(
                    target: guide_targets::ENTRY_LINE,
                    text: t("Щёлкните строку внизу", "Click the line below"),
                    why: t(
                      "Сюда пишется каждая трата и каждый доход — одной строкой.",
                      "Every expense and every income is written here, in one line."),
                    keys: "⌘N", gesture: t("Коснитесь строки ввода", "Tap the entry line")),
                  typed!(
                    t(
                      "Наберите в строке внизу «кофе 300» и нажмите Return",
                      "Type «coffee 300» in the line below and press Return"),
                    why: t(
                      "Сумму, дату и категорию OhMyMoney поймёт из строки сам.",
                      "OhMyMoney reads the amount, the date and the category from the line itself.")),
                ],
                done: GuideCondition::Any(vec![
                  GuideCondition::Operation { words: "кофе".into(), amount_e4: Some(3_000_000) },
                  GuideCondition::Operation { words: "coffee".into(), amount_e4: Some(3_000_000) },
                ])),
              // The tasks of a starter set: each writes into a category the set adds, so the owner sees
              // where his own spending goes.
              task!(
                id: "task.textbook",
                title: t("Запишите покупку учебника", "Write down a textbook"),
                hints: vec![
                  typed!(
                    t(
                      "Наберите «учебник 800» и нажмите Return", "Type «textbook 800» and press Return"),
                    why: t(
                      "Для таких трат набор добавил «Учебники» — увидите, сколько уходит на учёбу.",
                      "The set added «Textbooks» for it: you will see what your studies cost."))
                ],
                done: GuideCondition::Any(vec![
                  GuideCondition::Operation { words: "учебник".into(), amount_e4: None }, GuideCondition::Operation { words: "textbook".into(), amount_e4: None },
                ]),
                audience: GuideAudience::Only(GuideTrait::Lifestyle(GuideLifestyle::Student))),
              task!(
                id: "task.lunch",
                title: t("Запишите обед", "Write down a lunch"),
                hints: vec![
                  typed!(
                    t("Наберите «обед 450» и нажмите Return", "Type «lunch 450» and press Return"),
                    why: t(
                      "Для этого набор добавил «Обеды» — увидите, сколько стоят обеды за месяц.",
                      "The set added «Lunches» for it: you will see what lunches cost a month."))
                ],
                done: GuideCondition::Any(vec![
                  GuideCondition::Operation { words: "обед".into(), amount_e4: None }, GuideCondition::Operation { words: "lunch".into(), amount_e4: None },
                ]),
                audience: GuideAudience::Only(GuideTrait::Lifestyle(GuideLifestyle::Working))),
              task!(
                id: "task.client",
                title: t("Запишите оплату от заказчика", "Write down a payment from a client"),
                hints: vec![
                  typed!(
                    t(
                      "Наберите «+20000 заказчик» и нажмите Return", "Type «+20000 client» and press Return"
                    ),
                    why: t(
                      "«+» — это доход; он ляжет в «Заказчики» из набора.",
                      "«+» means income; it goes to «Clients» of the set."))
                ],
                done: GuideCondition::Any(vec![GuideCondition::Income { words: "заказ".into() }, GuideCondition::Income { words: "client".into() }]),
                audience: GuideAudience::Only(GuideTrait::Lifestyle(GuideLifestyle::Freelance))),
              task!(
                id: "task.familyHelp",
                title: t("Запишите помощь родным", "Write down help to your family"),
                hints: vec![
                  typed!(
                    t(
                      "Наберите «помощь маме 3000» и нажмите Return",
                      "Type «help mum 3000» and press Return"),
                    why: t(
                      "Для этого набор добавил «Помощь родным».", "The set added «Family help» for it."))
                ],
                done: GuideCondition::Any(vec![
                  GuideCondition::Operation { words: "помощ".into(), amount_e4: None }, GuideCondition::Operation { words: "help".into(), amount_e4: None },
                ]),
                audience: GuideAudience::Only(GuideTrait::Lifestyle(GuideLifestyle::Family))),
              task!(
                id: "task.date",
                title: t("Запишите свидание", "Write down a date"),
                hints: vec![
                  typed!(
                    t(
                      "Наберите «свидание 2500» и нажмите Return", "Type «date 2500» and press Return"),
                    why: t("Для этого набор добавил «Свидания».", "The set added «Dates» for it."))
                ],
                done: GuideCondition::Any(vec![
                  GuideCondition::Operation { words: "свидан".into(), amount_e4: None }, GuideCondition::Operation { words: "date".into(), amount_e4: None },
                ]),
                audience: GuideAudience::Only(GuideTrait::Lifestyle(GuideLifestyle::Partner))),
              task!(
                id: "task.kids",
                title: t("Запишите покупку для детей", "Write down something for the children"),
                hints: vec![
                  typed!(
                    t(
                      "Наберите «игрушки 1500» и нажмите Return", "Type «toys 1500» and press Return"),
                    why: t(
                      "Набор добавил категорию «Дети» — траты на детей видны отдельно.",
                      "The set added the category «Kids»: what the children cost shows apart."))
                ],
                done: GuideCondition::Any(vec![
                  GuideCondition::Operation { words: "игрушк".into(), amount_e4: None }, GuideCondition::Operation { words: "toy".into(), amount_e4: None },
                ]),
                audience: GuideAudience::Only(GuideTrait::Lifestyle(GuideLifestyle::Kids))),
              task!(
                id: "task.category",
                title: t("Поменяйте категорию операции", "Change the category of an operation"),
                hints: vec![
                  open!(
                    guide_targets::SIDEBAR_OPERATIONS, "Операции", "Transactions", keys: "⌘2",
                    why: t("Здесь все операции, новые сверху.", "Every operation, newest first.")),
                  hint!(
                    target: guide_targets::OPERATIONS_LIST,
                    text: t(
                      "Дважды щёлкните операцию и выберите другую категорию",
                      "Click an operation twice and pick another category"),
                    why: t(
                      "Итого запомнит ваш выбор и в следующий раз подставит его сам.",
                      "OhMyMoney remembers your choice and puts it in by itself next time."),
                    gesture: t("Коснитесь операции", "Tap an operation"), advances_on_click: false),
                ],
                done: GuideCondition::Event(GuideEvent::CATEGORY_CHANGED.into())),
              task!(
                id: "task.search",
                title: t("Найдите трату за прошлую неделю", "Find an expense from last week"),
                hints: vec![
                  open!(
                    guide_targets::SIDEBAR_OPERATIONS, "Операции", "Transactions", keys: "⌘2",
                    why: t("Поиск — вверху списка.", "The search is at the top of the list.")),
                  hint!(
                    target: guide_targets::OPERATIONS_SEARCH,
                    text: t("Наберите слово в поиске", "Type a word into the search"),
                    why: t(
                      "Поиск ищет по всей истории: слова, категорию и место.",
                      "The search looks through the whole history: words, category and place."),
                    keys: "⌘F", advances_on_click: false),
                ],
                done: GuideCondition::Event(GuideEvent::SEARCHED.into())),
              task!(
                id: "task.subscription",
                title: t("Заведите платёж по подписке", "Add a subscription payment"),
                hints: vec![
                  open!(
                    guide_targets::SIDEBAR_PLANNING, "Планирование", "Planning", keys: "⌘3",
                    why: t(
                      "Здесь платежи, подписки, лимиты и цели.",
                      "Payments, subscriptions, limits and goals live here.")),
                  hint!(
                    target: guide_targets::PLANNING_ADD_PAYMENT,
                    text: t("Нажмите «+ Платёж»", "Press «+ Payment»"),
                    why: t(
                      "Платёж напомнит о себе в срок и заранее вычтется из свободной суммы.",
                      "A payment reminds you when it is due and is taken off the free sum in advance.")),
                ],
                done: GuideCondition::ScheduledPaymentAdded,
                audience: GuideAudience::UnlessNot(GuideTrait::Subscriptions)),
              task!(
                id: "task.count",
                title: t("Сверьте остаток счёта", "Count the balance of an account"),
                hints: vec![
                  hint!(
                    target: guide_targets::TOOLBAR_RECONCILE,
                    text: t(
                      "Выберите «Вид» → «Сверка» в строке меню",
                      "Choose View → Count in the menu bar"),
                    why: t(
                      "Впишите, сколько денег на счёте на самом деле, — разница станет видна сразу.",
                      "Write what the account really holds, and any difference shows at once."))
                ],
                done: GuideCondition::CountMade),
              task!(
                id: "task.free",
                title: t(
                  "Посмотрите, сколько свободно до конца месяца", "See what is free to spend this month"),
                hints: vec![
                  open!(
                    guide_targets::SIDEBAR_PLANNING, "Планирование", "Planning", keys: "⌘3",
                    why: t(
                      "Свободная сумма — в начале экрана.", "The free sum is at the top of the screen.")),
                  hint!(
                    target: guide_targets::PLANNING_FREE_TO_SPEND,
                    text: t("Это свободная сумма", "This is the free sum"),
                    why: t(
                      "Столько можно тратить, не задев платежи, долги и цели.",
                      "What you can spend without touching payments, debts and goals.")),
                ],
                done: GuideCondition::Event(GuideEvent::FREE_TO_SPEND_SEEN.into())),
              task!(
                id: "task.transfer",
                title: t("Переведите деньги строкой", "Transfer money from the line"),
                hints: vec![
                  typed!(
                    t(
                      "Наберите «перевод 1000 основной наличные» и нажмите Return",
                      "Type «transfer 1000 main cash» and press Return"),
                    why: t(
                      "Перевод между своими счетами — не трата: деньги просто переезжают.",
                      "A transfer between your own accounts is not spending: the money only moves."))
                ],
                done: GuideCondition::Any(vec![GuideCondition::Event(GuideEvent::TRANSFER_FROM_LINE.into()), GuideCondition::TransferAdded])),
              task!(
                id: "task.forSomebody",
                title: t("Заплатите за другого", "Pay for somebody else"),
                hints: vec![
                  hint!(
                    target: guide_targets::ENTRY_DETAILS,
                    text: t("Откройте все поля операции", "Open every field of the operation"),
                    why: t("«На кого» — среди полей.", "«For whom» is among the fields."),
                    keys: "Tab"),
                  hint!(
                    target: guide_targets::ENTRY_FOR_WHOM,
                    text: t(
                      "В «На кого» выберите человека и ответьте, вернёт ли он деньги",
                      "In «For whom», pick the person and say whether they will pay you back"),
                    why: t(
                      "Деньги, которые вам вернут, не станут вашей тратой.",
                      "Money you will get back does not count as your spending."),
                    advances_on_click: false),
                ],
                done: GuideCondition::OperationForSomebodyElse),
              task!(
                id: "task.loan",
                title: t("Заведите кредит или долг", "Add a loan or a debt"),
                hints: vec![
                  open!(
                    guide_targets::SIDEBAR_DEBTS, "Долги", "Debts", keys: "⌘6",
                    why: t(
                      "Здесь «Я должен» и «Мне должны».", "«I owe» and «Owed to me» live here.")),
                  hint!(
                    target: guide_targets::DEBTS_ADD,
                    text: t("Нажмите «+ Долг»", "Press «+ Debt»"),
                    why: t(
                      "OhMyMoney напомнит о платеже и посчитает, сколько осталось.",
                      "OhMyMoney reminds you of each payment and counts what is left.")),
                ],
                done: GuideCondition::DebtAdded,
                audience: GuideAudience::Only(GuideTrait::Loans)),
              task!(
                id: "task.cushion",
                title: t("Заведите цель «Подушка»", "Add a goal «Cushion»"),
                hints: vec![
                  open!(
                    guide_targets::SIDEBAR_PLANNING, "Планирование", "Planning", keys: "⌘3",
                    why: t("Цели — внизу экрана.", "Goals are further down the screen.")),
                  hint!(
                    target: guide_targets::PLANNING_ADD_GOAL,
                    text: t("В блоке «Цели» нажмите «+ Цель»", "In Goals, press «+ Goal»"),
                    why: t(
                      "Отложенное на цель не попадёт в свободную сумму.",
                      "Money put aside for a goal stays out of the free sum.")),
                ],
                done: GuideCondition::GoalAdded,
                audience: GuideAudience::Only(GuideTrait::Cushion)),
              task!(
                id: "task.cashback",
                title: t("Задайте кэшбэк счёта", "Set the cashback of an account"),
                hints: vec![
                  hint!(
                    target: guide_targets::SETTINGS_ACCOUNTS,
                    text: t(
                      "«Настройки → Счета» → счёт → «Кэшбэк…»",
                      "Settings → Accounts → an account → «Cashback…»"),
                    why: t(
                      "OhMyMoney посчитает, сколько кэшбэка ждать, и скажет, если он не пришёл.",
                      "OhMyMoney works out the cashback to expect and tells you when it does not come."),
                    keys: "⌘,")
                ],
                done: GuideCondition::CashbackRuleAdded,
                audience: GuideAudience::Only(GuideTrait::Cashback)),
              task!(
                id: "task.spending",
                title: t("Откройте список «Операции»", "Open the Transactions list"),
                hints: vec![
                  hint!(
                    target: guide_targets::SIDEBAR_OPERATIONS,
                    text: t(
                      "Пункт «Операции» в боковой панели или ↓ в пустой строке",
                      "Transactions in the sidebar, or ↓ in the empty line"),
                    why: t(
                      "Все операции одним списком, поиск — по всей истории.",
                      "Every operation in one list, and a search through the whole history."),
                    keys: "↓")
                ],
                done: GuideCondition::Event(GuideEvent::OPERATIONS_OPENED.into())),
              task!(
                id: "task.currencyChart",
                title: t("Посмотрите график валюты", "Look at a currency chart"),
                hints: vec![
                  hint!(
                    target: guide_targets::SETTINGS_OVERVIEW_TILES,
                    text: t(
                      "«Настройки → Оформление» → плитка «График валюты»",
                      "Settings → Appearance → the Currency Chart tile"),
                    why: t(
                      "Плитка покажет курс и как он менялся за неделю, месяц или год.",
                      "The tile shows the rate and how it moved over a week, a month or a year."),
                    keys: "⌘,")
                ],
                done: GuideCondition::Event(GuideEvent::CURRENCY_CHART_SEEN.into())),
            ])
        });
        &VALUE
    }

    /// «Показать, куда нажимать»: the places of the main window one at a time, each with what it
    /// does and its keys.
    pub fn where_to_click() -> &'static Vec<GuideHint> {
        static VALUE: LazyLock<Vec<GuideHint>> = LazyLock::new(|| {
            vec![
                hint!(
      target: guide_targets::ENTRY_LINE, text: t("Запись операции", "Write an operation"),
      why: t(
        "Наберите «кофе 300» и Return — трата записана.",
        "Type «coffee 300» and Return, and the expense is written."),
      keys: "⌘N", advances_on_click: false),
                hint!(
      target: guide_targets::ENTRY_DETAILS, text: t("Все поля", "Every field"),
      why: t(
        "Категория, счёт, «за кого», дата — если строки мало.",
        "Category, account, «for whom», date — when the line is not enough."),
      keys: "Tab"),
                hint!(
      target: guide_targets::SIDEBAR_OVERVIEW, text: t("Обзор", "Overview"),
      why: t("Месяц одним взглядом.", "The month at a glance."), keys: "⌘1"),
                hint!(
      target: guide_targets::SIDEBAR_OPERATIONS, text: t("Операции", "Transactions"),
      why: t(
        "Все операции списком и поиск по истории.",
        "Every operation in a list and a search through the history."),
      keys: "⌘2"),
                hint!(
      target: guide_targets::SIDEBAR_PLANNING, text: t("Планирование", "Planning"),
      why: t(
        "Платежи, подписки, лимиты, цели и свободная сумма.",
        "Payments, subscriptions, limits, goals and the free sum."),
      keys: "⌘3"),
                hint!(
      target: guide_targets::SIDEBAR_CALENDAR, text: t("Календарь", "Calendar"),
      why: t(
        "Сколько стоил каждый день и какие платежи впереди.",
        "What each day cost and which payments are ahead."),
      keys: "⌘4"),
                hint!(
      target: guide_targets::SIDEBAR_CAPITAL, text: t("Капитал", "Capital"),
      why: t(
        "Что есть минус что должны, по месяцам.", "What you have minus what you owe, by month."),
      keys: "⌘5"),
                hint!(
      target: guide_targets::SIDEBAR_DEBTS, text: t("Долги", "Debts"),
      why: t("Кому должны вы и кто должен вам.", "Whom you owe and who owes you."),
      keys: "⌘6"),
                hint!(
      target: guide_targets::SIDEBAR_PURCHASES, text: t("Покупки", "Purchases"),
      why: t(
        "Список покупок, подарки, вещи и гарантии.",
        "The shopping list, gifts, belongings and warranties."),
      keys: "⌘7"),
                hint!(
      target: guide_targets::SIDEBAR_ANALYTICS, text: t("Аналитика", "Analytics"),
      why: t(
        "Куда уходят деньги: разрезы, прогноз и аномалии.",
        "Where the money goes: breakdowns, the forecast and anomalies."),
      keys: "⌘8"),
                hint!(
      target: guide_targets::SIDEBAR_REPORTS, text: t("Отчёты", "Reports"),
      why: t(
        "Таблицы за любой период и выгрузка в файл.",
        "Tables for any period and an export to a file."),
      keys: "⌘9"),
                hint!(
      target: guide_targets::TOOLBAR_RECONCILE,
      text: t(
        "Сверка остатка — в меню «Вид»", "Count the balance — in the View menu"),
      why: t(
        "Впишите, сколько денег на самом деле, — разница видна сразу.",
        "Write what you really have, and any difference shows at once."),
      keys: "⌥⌘R"),
                hint!(
      target: guide_targets::TOOLBAR_SETTINGS,
      text: t(
        "Настройки — внизу боковой панели", "Settings — at the foot of the sidebar"),
      why: t(
        "Счета, категории, валюты, оформление.", "Accounts, categories, currencies, appearance."),
      keys: "⌘,"),
            ]
        });
        &VALUE
    }

    pub fn whats_new_14() -> &'static GuideScenario {
        static VALUE: LazyLock<GuideScenario> = LazyLock::new(|| {
            scenario!(
            kind: GuideScenarioKind::WhatsNew(GuideVersion::new(1, 4)),
            cards: vec![
              card!(
                id: "new14.guide",
                title: t("Знакомство и учебный режим", "A tour and a tutorial"),
                body: t(
                  "«Справка → Учебный режим»: задания на учебных данных, ваша база не трогается.",
                  "Help → Tutorial: tasks on sample data, your database is not touched."),
                symbol: "graduationcap"),
              card!(
                id: "new14.starter",
                title: t("Стартовые наборы", "Starter sets"),
                body: t(
                  "«Настройки → Стартовый набор»: категории и лимиты под ваш образ жизни. Набор только добавляет.",
                  "Settings → Starter Set: categories and limits for the way you live. A set only adds."),
                symbol: "shippingbox"),
              card!(
                id: "new14.spending",
                title: t("«Траты» в боковой панели", "Spending in the sidebar"),
                body: t(
                  "Все операции — отдельным списком. ↓ в пустой строке переходит к самой новой.",
                  "Every operation in a list of its own. ↓ in the empty line goes to the latest."),
                symbol: "list.bullet", target: guide_targets::SIDEBAR_OPERATIONS),
              card!(
                id: "new14.approx",
                title: t("Серое «≈» для чужой валюты", "A grey «≈» for other currencies"),
                body: t(
                  "Трата в долларах без курса показывает «≈ 1,240 ₽» по курсу ЦБ. Только показ — цифры не меняются.",
                  "A dollar expense without a rate shows «≈ 1,240 ₽» at the central bank's rate. Display only."
                ),
                symbol: "approximately.equal"),
              card!(
                id: "new14.currencyChart",
                title: t("График валюты на Обзоре", "A currency chart on the Overview"),
                body: t(
                  "Плитка с парой валют, неделя, месяц или год, курс и изменение.",
                  "A tile with a currency pair over a week, month or year, the rate and the change."),
                symbol: "chart.xyaxis.line"),
              card!(
                id: "new14.forSomebody",
                title: t("Трата за другого", "Paying for somebody"),
                body: t(
                  "«За кого»: себе, за другого, пополам, поровну. «Вернёт?» — долг или подарок.",
                  "«For whom»: me, somebody else, half each, split evenly. «Pays back?» — a debt or a gift."
                ),
                symbol: "person.2"),
              card!(
                id: "new14.transfer",
                title: t("Перевод строкой", "A transfer from the line"),
                body: t(
                  "«перевод 5000 сбер т-банк» — перевод со счёта на счёт, а не трата.",
                  "«transfer 5000 sber tbank» moves money between accounts; it is not spending."),
                symbol: "arrow.left.arrow.right"),
              card!(
                id: "new14.expected",
                title: t("Ожидаемые поступления", "Expected income"),
                body: t(
                  "Можно удалить, закрыть полностью и вернуть из архива; имена могут совпадать.",
                  "Delete one, close it in full and bring it back from the archive; names may repeat."),
                symbol: "tray.and.arrow.down"),
              card!(
                id: "new14.quickEntry",
                title: t("Быстрый набор справа", "Quick entry at the side"),
                body: t(
                  "В подробной форме справа — строка, которая сначала показывает, что будет записано.",
                  "The form at the side has a line that shows what will be written before it is."),
                symbol: "sidebar.right"),
            ])
        });
        &VALUE
    }

    pub fn whats_new_15() -> &'static GuideScenario {
        static VALUE: LazyLock<GuideScenario> = LazyLock::new(|| {
            scenario!(
            kind: GuideScenarioKind::WhatsNew(GuideVersion::new(1, 5)),
            cards: vec![
              card!(
                id: "new15.calendar",
                title: t("Календарь трат", "A spending calendar"),
                body: t(
                  "Месяц или неделя: сколько потрачено в каждый день, дорогие дни отмечены, впереди — платежи. ⌘4.",
                  "A month or a week: what each day cost, costly days marked, payments ahead. ⌘4."),
                symbol: "calendar", target: guide_targets::SIDEBAR_CALENDAR),
              card!(
                id: "new15.hide",
                title: t("Скрыть суммы", "Hide amounts"),
                body: t(
                  "Кнопка с глазом или ⌃⌘H — все суммы становятся «•••».",
                  "The eye button or ⌃⌘H turns every amount into «•••»."),
                symbol: "eye.slash"),
              card!(
                id: "new15.lock",
                title: t("Блокировка Touch ID", "A Touch ID lock"),
                body: t(
                  "«Настройки → Основные»: «OhMyMoney» закрывается после простоя и при блокировке Mac.",
                  "Settings → General: OhMyMoney locks after idle time and when the Mac locks."),
                symbol: "touchid"),
              card!(
                id: "new15.limits",
                title: t("Предложить лимиты", "Suggested limits"),
                body: t(
                  "«Планирование → Лимиты → Предложить лимиты…»: суммы по вашим обычным тратам.",
                  "Planning → Limits → Suggest Limits…: amounts from what you usually spend."),
                symbol: "gauge.with.dots.needle.50percent"),
              card!(
                id: "new15.line",
                title: t("Время и кэшбэк в строке", "Time and cashback in the line"),
                body: t(
                  "«груша вчера в 18:09 325 кэшбек 9.76» — со временем и кэшбэком.",
                  "«pear yesterday at 18:09 325 cashback 9.76» — with the time and the cashback."),
                symbol: "text.cursor"),
              card!(
                id: "new15.form",
                title: t("Форма справа", "The form at the side"),
                body: t(
                  "Сначала вид операции; выбранная в списке операция открывается в форме на правку; перевод — прямо в форме.",
                  "The kind comes first; an operation chosen in a list opens in the form; a transfer is written right there."
                ),
                symbol: "sidebar.right"),
            ])
        });
        &VALUE
    }

    pub fn whats_new_16() -> &'static GuideScenario {
        static VALUE: LazyLock<GuideScenario> = LazyLock::new(|| {
            scenario!(
            kind: GuideScenarioKind::WhatsNew(GuideVersion::new(1, 6)),
            cards: vec![
              card!(
                id: "new16.educationLoan",
                title: t("Образовательный кредит", "An education loan"),
                body: t(
                  "Новый долг → «Образовательный кредит (госпрограмма)»: 3 %, льготный период с 40 % → 60 % → 100 % процентов, затем 15 лет основного долга.",
                  "New debt → «Education loan (state programme)»: 3 %, a grace period paying 40 % → 60 % → 100 % of the interest, then 15 years of main debt."
                ),
                symbol: "graduationcap"),
              card!(
                id: "new16.tranche",
                title: t("Транши и проценты в платежах", "Tranches and the interest in payments"),
                body: t(
                  "«Добавить транш…» — расход в «Образовании», долг растёт. Платёж сначала гасит проценты: расходом считаются только они.",
                  "«Add Tranche…» is an expense in «Education» and grows the debt. A payment pays the interest first, and only the interest is spending."
                ),
                symbol: "banknote"),
              card!(
                id: "new16.deposits",
                title: t("Вклады и накопительные счета", "Deposits and savings accounts"),
                body: t(
                  "В редакторе счёта — «На остаток начисляются проценты»: ставка, выплата, капитализация. Экран счёта покажет начисленное и спросит, если выплата не пришла.",
                  "In the account editor, «The balance earns interest»: the rate, the payout, capitalisation. The account screen shows what was earned and asks when a payout does not come."
                ),
                symbol: "percent"),
              card!(
                id: "new16.forecast",
                title: t("Проценты в прогнозе счёта", "Interest in the account forecast"),
                body: t(
                  "Прогноз на конец месяца добавляет серую строку «Проценты ≈». «Записать…» — и они становятся доходом.",
                  "The forecast for the end of the month adds a grey «Interest ≈» line. «Record…» makes them income."
                ),
                symbol: "chart.line.uptrend.xyaxis"),
            ])
        });
        &VALUE
    }

    pub fn whats_new_17() -> &'static GuideScenario {
        static VALUE: LazyLock<GuideScenario> = LazyLock::new(|| {
            scenario!(
            kind: GuideScenarioKind::WhatsNew(GuideVersion::new(1, 7)),
            cards: vec![
              card!(
                id: "new17.capital",
                title: t("Капитал", "Capital"),
                body: t(
                  "Что есть минус что должен: счета, вклады, имущество и долги — и график по концам месяцев. ⌘5.",
                  "What you have minus what you owe: accounts, deposits, property and debts, with a chart of month ends. ⌘5."
                ),
                symbol: "building.columns", target: guide_targets::SIDEBAR_CAPITAL),
              card!(
                id: "new17.assets",
                title: t("Имущество", "Property"),
                body: t(
                  "Машина, брокерский счёт, квартира: «Добавить имущество…», потом «Новая оценка…» — стоимость на дату входит в капитал.",
                  "A car, a brokerage account, a flat: «Add property…», then «New valuation…» — the value on a day goes into the capital."
                ),
                symbol: "car"),
              card!(
                id: "new17.cushion",
                title: t("Подушка безопасности", "A safety cushion"),
                body: t(
                  "«Счета и категории…» — отметьте счета подушки и необходимые траты, и «Капитал» скажет: «Без дохода вы проживёте 3,5 месяца».",
                  "«Accounts and categories…»: mark the cushion accounts and the essential spending, and Capital says: «Without income you would last 3.5 months»."
                ),
                symbol: "lifepreserver"),
              card!(
                id: "new17.cushionGoal",
                title: t("Цель подушки", "A cushion goal"),
                body: t(
                  "«Цель…» — подушка на N месяцев и сколько откладывать в месяц. «Не считать подушку в свободной сумме» — в «Свободной сумме» и «Настройки → Планирование».",
                  "«Goal…» sets a cushion of N months and what to put aside each month. «Keep the cushion out of the free sum» is in «Free sum» and Settings → Planning."
                ),
                symbol: "target"),
            ])
        });
        &VALUE
    }

    pub fn whats_new_18() -> &'static GuideScenario {
        static VALUE: LazyLock<GuideScenario> = LazyLock::new(|| {
            scenario!(
            kind: GuideScenarioKind::WhatsNew(GuideVersion::new(1, 8)),
            cards: vec![
              card!(
                id: "new18.overview",
                title: t("Все плитки «Обзора» — по группам", "Every Overview tile, in groups"),
                body: t(
                  "Плитки разложены на «Деньги», «План» и «Анализ», группу можно свернуть. «Изменить» — перетащить плитку, перенести в другую группу, скрыть; то же — в «Настройки → Оформление».",
                  "Tiles sit in «Money», «Plan» and «Analysis», and a group folds away. «Edit» drags a tile, moves it to another group or hides it; the same is in Settings → Appearance."
                ),
                symbol: "square.grid.2x2", target: guide_targets::SIDEBAR_OVERVIEW),
              card!(
                id: "new18.why",
                title: t("«Почему так»", "«Why so»"),
                body: t(
                  "Щёлкните плитку: её число по строкам, правило одной фразой и «Открыть в …» — туда, где это живёт.",
                  "Click a tile: its figure line by line, the rule in one sentence, and «Open in …» where it lives."
                ),
                symbol: "questionmark.circle"),
              card!(
                id: "new18.planning",
                title: t("Планирование короче", "A shorter Planning"),
                body: t(
                  "Сверху — сколько ещё можно потратить, лента «Ближайшие 14 дней», блоки карточками, в длинных — ближайшие и «Показать все». Кнопка «+» добавляет платёж, подписку, цель…",
                  "On top: what you can still spend, the «Next 14 days» ribbon, blocks as cards with the nearest first and «Show all». The «+» button adds a payment, a subscription, a goal…"
                ),
                symbol: "calendar.badge.clock", target: guide_targets::SIDEBAR_PLANNING),
              card!(
                id: "new18.password",
                title: t("Пароль блокировки", "A lock password"),
                body: t(
                  "«Блокировать OhMyMoney» открывается своим паролем или Touch ID. Забыли пароль — сбросьте паролем Mac.",
                  "«Lock OhMyMoney» opens with its own password or Touch ID. Forgot it? Reset it with the Mac password."
                ),
                symbol: "lock"),
              card!(
                id: "new18.windows",
                title: t("Окна и подсказки", "Windows and hints"),
                body: t(
                  "Закрыли главное окно — приложение вышло. Аналитика, Операции и Отчёты — отдельные окна без вкладок, на полном экране — поверх. Учебный режим подсвечивает, куда нажать.",
                  "Closing the main window quits the app. Analytics, Transactions and Reports are separate windows with no tabs, over a full-screen window. The tutorial lights up where to click."
                ),
                symbol: "macwindow"),
            ])
        });
        &VALUE
    }

    pub fn whats_new_19() -> &'static GuideScenario {
        static VALUE: LazyLock<GuideScenario> = LazyLock::new(|| {
            scenario!(
            kind: GuideScenarioKind::WhatsNew(GuideVersion::new(1, 9)),
            cards: vec![
              card!(
                id: "new19.instalments",
                title: t("Рассрочки и честная стоимость", "Instalments and the true cost"),
                body: t(
                  "Рассрочка частями — например, 4 платежа раз в две недели, переплата видна в каждом платеже, а плитка «Рассрочки» — сколько висит. У кредита — комиссии и страховка и настоящая ставка.",
                  "An instalment plan in parts — say 4 payments every two weeks —, the markup seen in every payment, and the «Instalments» tile says how much is still owed. A loan has its fees, insurance and its real rate."
                ),
                symbol: "creditcard.and.123", target: guide_targets::SIDEBAR_DEBTS),
              card!(
                id: "new19.creditCard",
                title: t("Кредитка как в банке", "A credit card as the bank keeps it"),
                body: t(
                  "Лимит, выписка и 25 дней: «Внести до … без процентов» и минимальный платёж. Не успели — проценты ≈. Снятие наличных — без льготного периода и с комиссией.",
                  "A limit, a statement and 25 days: «Pay by … with no interest» and the minimum payment. Missed it — interest ≈. Cash comes with a fee and no grace period."
                ),
                symbol: "creditcard"),
              card!(
                id: "new19.prepay",
                title: t("Досрочка и лестница", "Early repayment and the ladder"),
                body: t(
                  "Платёж сверх срока спрашивает: уменьшить срок, платёж или это платёж вперёд. Плановая досрочка напомнит подать заявление. «Лестница погашения» — лавиной или снежным комом.",
                  "A payment above the due asks: a shorter term, a smaller payment, or a payment ahead. A planned early repayment reminds you to file the application. «Payoff ladder» — avalanche or snowball."
                ),
                symbol: "arrow.down.right.circle"),
              card!(
                id: "new19.allocation",
                title: t("Распределение зарплаты", "Allocating the salary"),
                body: t(
                  "Правила вроде «10 % в цель» — и после зарплаты «Распределить…»: взносы и переводы одним шагом, «Нераспределено» видно. «До 25-го» — на половину месяца, остаток месяца — в подушку.",
                  "Rules like «10 % to a goal», and after the salary «Allocate…»: contributions and transfers in one step, «Unallocated» in sight. «Until the 25th» for half a month, and the rest of the month into the cushion."
                ),
                symbol: "chart.pie"),
              card!(
                id: "new19.selfEmployed",
                title: t("Самозанятость", "Self-employment"),
                body: t(
                  "«Я самозанятый» — в «Настройки → Планирование». Налог считается сам: «≈ не ваши деньги», заплатить до 28-го, остаток вычета и лимит года.",
                  "«I am self-employed» is in Settings → Planning. The tax counts itself: «≈ not your money», pay by the 28th, the deduction left and the limit of the year."
                ),
                symbol: "person.text.rectangle"),
              card!(
                id: "new19.easier",
                title: t("Удобнее", "Easier"),
                body: t(
                  "«Операции» вместо «Трат». Настройки с поиском, размер шрифта и вид валюты — код, значок или название. Свои валюты с курсом, основная карта счёта, свёрнутые группы «Капитала».",
                  "«Transactions» instead of «Spending». Settings with a search, the text size and how a currency looks — a code, a symbol or a name. Your own currencies with a rate, the main card of an account, folded groups in Capital."
                ),
                symbol: "slider.horizontal.3", target: guide_targets::SIDEBAR_OPERATIONS),
            ])
        });
        &VALUE
    }

    pub fn whats_new_110() -> &'static GuideScenario {
        static VALUE: LazyLock<GuideScenario> = LazyLock::new(|| {
            scenario!(
            kind: GuideScenarioKind::WhatsNew(GuideVersion::new(1, 10)),
            cards: vec![
              card!(
                id: "new110.name",
                title: t("Теперь — OhMyMoney", "Now it is OhMyMoney"),
                body: t(
                  "Приложение называется OhMyMoney на обоих языках; сайт — OhMyMoney.ru. Данные, копии и обновления прежние, ничего делать не нужно.",
                  "The app is called OhMyMoney in both languages; the site is OhMyMoney.ru. Your data, copies and updates are the same, nothing to do."
                ),
                symbol: "sparkles"),
              card!(
                id: "new110.byDay",
                title: t("Операции по дням", "Transactions by day"),
                body: t(
                  "«Операции» делятся только по дням: доходы, расходы, возвраты и переводы — одним списком по времени, итог дня в заголовке. ⌃⌘F — полный экран.",
                  "«Transactions» is split by day only: incomes, expenses, refunds and transfers in one list by time, the day's total in the header. ⌃⌘F is full screen."
                ),
                symbol: "calendar", target: guide_targets::SIDEBAR_OPERATIONS),
              card!(
                id: "new110.forOthers",
                title: t("За другого", "Paying for others"),
                body: t(
                  "Выбрали другого человека — приложение спросит, вернёт ли он деньги. Присланное сверх частей — доход в «Для оплаты чего-либо». Вещь, возвращённую из рассрочки, можно списать с долга вместе с переплатой за оставшиеся части.",
                  "Pick another person and the app asks whether they will pay it back. What they send beyond the parts is income in «Paid for others». A thing returned from an instalment can take off the debt the overpayment of the parts still to pay."
                ),
                symbol: "person.2"),
              card!(
                id: "new110.fixes",
                title: t("Исправления", "Fixes"),
                body: t(
                  "«Настройки → Счета» больше не открывается пустым окном, у списка разделов нет лишней кнопки, у напоминания о кредитной истории нет ссылки, число в календаре Обзора в одну строку.",
                  "Settings → Accounts no longer opens an empty window, the list of sections has no stray button, the credit-history reminder has no link, and the day number in the Overview calendar stays on one line."
                ),
                symbol: "wrench.and.screwdriver"),
            ])
        });
        &VALUE
    }

    pub fn whats_new_111() -> &'static GuideScenario {
        static VALUE: LazyLock<GuideScenario> = LazyLock::new(|| {
            scenario!(
            kind: GuideScenarioKind::WhatsNew(GuideVersion::new(1, 11)),
            cards: vec![
              card!(
                id: "new111.whatIf",
                title: t("Что если…", "What if…"),
                body: t(
                  "Окно «Что если…» (меню «Окно» и кнопка в «Планировании»): впишите покупку, кредит, досрочку, откладывание или потерю дохода — и увидите по месяцам, сколько останется свободных денег и когда их не хватит. Ничего не записывается.",
                  "The «What if…» window (the Window menu and a button in Planning): type a purchase, a loan, an early repayment, a sum put aside or a loss of income — and see month by month how much free money is left and when it runs short. Nothing is written."
                ),
                symbol: "questionmark.circle", target: guide_targets::SIDEBAR_PLANNING),
              card!(
                id: "new111.scenarios",
                title: t("Сценарии", "Scenarios"),
                body: t(
                  "Сценарий можно назвать и сохранить, открыть из меню «Сохранённые» и удалить; сохранение — один шаг ⌘Z. Сценарий хранит только изменения и каждый раз считается от сегодняшних цифр.",
                  "A scenario can be named and saved, opened from the «Saved» menu and deleted; saving is one step of ⌘Z. A scenario keeps only the changes and is worked out from today's numbers every time."
                ),
                symbol: "tray.full"),
              card!(
                id: "new111.goalOrder",
                title: t("Порядок целей", "The order of the goals"),
                body: t(
                  "Цели в «Планировании» переставляются перетаскиванием. Пока вы ничего не двигали, ближайшая по сроку первой; после первого перетаскивания порядок ваш.",
                  "The goals in Planning are dragged into any order. Until you move one, the nearest by its day comes first; after the first drag the order is yours."
                ),
                symbol: "arrow.up.arrow.down", target: guide_targets::PLANNING_ADD_GOAL),
            ])
        });
        &VALUE
    }

    pub fn whats_new_112() -> &'static GuideScenario {
        static VALUE: LazyLock<GuideScenario> = LazyLock::new(|| {
            scenario!(
            kind: GuideScenarioKind::WhatsNew(GuideVersion::new(1, 12)),
            cards: vec![
              card!(
                id: "new112.names",
                title: t("Копии, которые понятны", "Backups you can read"),
                body: t(
                  "Имя копии говорит, что это: «2026-10-06 23.32 · 1.12.0 · после правки». В «Настройки → Бэкапы» у каждой копии видно, сколько в ней операций и когда была последняя; «Сравнить с текущей» показывает, что добавилось, пропало и изменилось.",
                  "A backup's name says what it is: «2026-10-06 23.32 · 1.12.0 · after a change». In Settings → Backups every copy shows how many operations it holds and when the last one was; «Compare with the current» shows what was added, what vanished and what changed."
                ),
                symbol: "externaldrive"),
              card!(
                id: "new112.readable",
                title: t(
                  "Копия дня и читаемая версия", "The copy of the day and a readable version"),
                body: t(
                  "Раз в день делается отдельная копия, и рядом с ней и с копией «перед обновлением» лежит папка с CSV и README: данные можно посмотреть без приложения. Папка остаётся на этом Mac; в iCloud уходит только база.",
                  "Once a day a copy of its own is made, and beside it and beside the copy before an update lies a folder of CSV files and a README: your data can be read without the app. The folder stays on this Mac; only the database goes to iCloud."
                ),
                symbol: "doc.text.magnifyingglass"),
              card!(
                id: "new112.thinning",
                title: t("Старые копии редеют сами", "Old copies thin out by themselves"),
                body: t(
                  "Сегодня хранится каждая копия, неделю — по одной в день, год — по одной в неделю, дальше — по одной в месяц. Копии «перед обновлением» не удаляются никогда. Мало места — «Освободить место…» покажет список и удалит его только после вашего «Да».",
                  "Today every copy is kept, for a week one a day, for a year one a week, then one a month. Copies made before an update are never deleted. Short of room, «Free up space…» shows the list and deletes it only after your Yes."
                ),
                symbol: "calendar.badge.clock"),
              card!(
                id: "new112.check",
                title: t("Проверка базы", "A check of the database"),
                body: t(
                  "Раз в неделю база проверяется сама, тихо; о проблеме скажет строка в «Стоит посмотреть». «Проверить сейчас» — по кнопке, «Исправить» сначала делает копию. Архив переноса тоже можно сравнить с текущей базой.",
                  "Once a week the database checks itself, quietly; a problem is told in «Worth a look». «Check now» is a button, and «Repair» makes a copy first. A transfer archive can also be compared with the current database."
                ),
                symbol: "stethoscope"),
            ])
        });
        &VALUE
    }

    pub fn whats_new_113() -> &'static GuideScenario {
        static VALUE: LazyLock<GuideScenario> = LazyLock::new(|| {
            scenario!(
            kind: GuideScenarioKind::WhatsNew(GuideVersion::new(1, 13)),
            cards: vec![
              card!(
                id: "new113.trip",
                title: t("Путешествия", "Trips"),
                body: t(
                  "Пока поездка идёт, над окном — её строка: куда, до какого дня, валюта и бюджет, а под ней «Сегодня потрачено / осталось на день». Новые траты берут валюту и событие поездки. Наутро после последнего дня — «С возвращением!» с итогом и кнопкой «Продлить».",
                  "While a trip is on, a strip over the window tells where, until which day, the currency and the budget, and under it «Spent today / left for the day». New spending takes the currency and the event of the trip. The morning after the last day there is «Welcome back!» with the summary and an «Extend» button."
                ),
                symbol: "airplane"),
              card!(
                id: "new113.summary",
                title: t("Итог поездки", "The trip summary"),
                body: t(
                  "Сколько поездка обошлась — по всем её операциям, и билетам, купленным за три месяца: по дням, по категориям, по валютам и против бюджета. Ниже — расчёт с компанией: что вам ещё должен каждый человек. День траты остаётся днём, в котором она записана, даже когда Mac вернулся в Москву.",
                  "What the trip cost over all of its operations, tickets bought three months ago included: by day, by category, by currency and against the budget. Below, settling up with the company: what each person still owes you. The day of a purchase stays the day it was recorded on, even after the Mac is back in Moscow."
                ),
                symbol: "list.bullet.rectangle"),
              card!(
                id: "new113.rate",
                title: t("Карты и курс", "Cards and the rate"),
                body: t(
                  "«Карты за границей…»: впишите комиссию конвертации и банкомата из тарифа — приложение покажет, какая карта теряет меньше. «Капитал» теперь называет курсовую разницу за месяц и за год: сколько рублей принёс курс валюты на ваших счетах. Это не доход и не расход.",
                  "«Cards abroad…»: type the conversion and ATM fees from the tariff and the app shows which card loses least. «Capital» now names the exchange-rate difference for the month and the year: how many rubles the rate brought on your accounts. It is neither income nor expense."
                ),
                symbol: "creditcard", target: guide_targets::SIDEBAR_CAPITAL),
            ])
        });
        &VALUE
    }

    pub fn whats_new_27() -> &'static GuideScenario {
        static VALUE: LazyLock<GuideScenario> = LazyLock::new(|| {
            scenario!(
            kind: GuideScenarioKind::WhatsNew(GuideVersion::new(2, 7)),
            cards: vec![
              card!(
                id: "new27.shortcuts",
                title: t("«Быстрые команды» и AppleScript", "Shortcuts and AppleScript"),
                body: t(
                  "В «Быстрых командах» у OhMyMoney есть действия: добавить операцию строкой, как в строке ввода, изменить, удалить, найти, сводка месяца и экспорт месяца в Markdown — его можно запускать по расписанию. Записи проходят те же проверки, отменяются ⌘Z и не работают при блокировке и в режиме «Только просмотр».",
                  "OhMyMoney has actions in Shortcuts: add an operation with a line, as in the entry line, change, delete, find, the summary of a month and the export of a month as Markdown, which can run on a schedule. Writes pass the same checks, are undone with ⌘Z and do nothing while the app is locked or read-only."
                ),
                symbol: "square.stack.3d.up"),
              card!(
                id: "new27.notifications",
                title: t("Уведомления", "Notifications"),
                body: t(
                  "Накануне платежа — «Платёж завтра» с кнопкой «Записать оплату» прямо в уведомлении; ещё — когда лимит почти исчерпан и когда готовы итоги. Что они говорят о суммах и скрытых счетах, выбирается в «Настройки → Приватность».",
                  "The day before a payment, «Payment due tomorrow» with «Record Payment» right in the notification; also when a limit is nearly spent and when a summary is ready. What they say about amounts and hidden accounts is chosen in Settings → Privacy."
                ),
                symbol: "bell.badge"),
              card!(
                id: "new27.spotlight",
                title: t("Spotlight и фокус", "Spotlight and Focus"),
                body: t(
                  "Включите в «Настройки → Приватность» — и операции находятся через ⌘Пробел: только описание и место, без сумм, без скрытых счетов. Фильтр фокуса «Скрыть суммы» прячет суммы, пока идёт, например, рабочий фокус.",
                  "Turn it on in Settings → Privacy and operations are found with ⌘Space: the description and the place only, no amounts, no hidden accounts. The Focus filter «Hide Amounts» hides the amounts while, say, a work Focus is on."
                ),
                symbol: "magnifyingglass"),
              card!(
                id: "new27.windows",
                title: t("Окна, Numbers, печать", "Windows, Numbers, printing"),
                body: t(
                  "⌥⌘N открывает раздел в отдельном окне — два счёта или два раздела рядом. Выделенные операции перетаскиваются в Numbers и Почту таблицей. ⌘P печатает «Операции» и «Отчёты», в «Итогах» — «Печать…» и «Markdown…». Кнопка «Компактно» уплотняет список.",
                  "⌥⌘N opens a section in a window of its own: two accounts or two sections side by side. Selected operations drag into Numbers and Mail as a table. ⌘P prints Operations and Reports; Summaries have «Print…» and «Markdown…». The «Compact» button packs a list tighter."
                ),
                symbol: "macwindow.on.rectangle"),
            ])
        });
        &VALUE
    }
}
