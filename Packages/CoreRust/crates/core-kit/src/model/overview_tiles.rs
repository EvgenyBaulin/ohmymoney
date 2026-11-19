//! Port of CoreKit/Model/OverviewTiles.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// A tile of Overview the owner can show. The raw value is what the setting `overview.tiles` and
    /// the archive keep: a case is never renamed. The cases are in the order the settings list them.
    pub enum OverviewTile {
        /// «С начала месяца»: spending, income and their difference from the 1st to today.
        MonthToDate = "monthToDate",
        /// «Топ категорий»: the largest categories of my spending this month, «Сверка» left out.
        TopCategories = "topCategories",
        /// «Хорошие и плохие».
        Qualities = "qualities",
        /// «Можно отложить».
        CanSave = "canSave",
        /// «Прогноз расхода до конца месяца».
        SpendingForecast = "spendingForecast",
        /// «Прогноз дохода до конца месяца».
        IncomeForecast = "incomeForecast",
        /// «Прогноз остатка до конца месяца»: the money of the accounts in the summary at the end of
        /// the month.
        BalanceForecast = "balanceForecast",
        /// «Лимиты».
        Limits = "limits",
        /// «Платежи на 7 дней».
        Upcoming = "upcoming",
        /// «Ожидаемые поступления».
        ExpectedIncome = "expectedIncome",
        /// «Мне должны».
        OwedToMe = "owedToMe",
        /// «Я должен».
        IOwe = "iOwe",
        /// «Событие».
        Event = "event",
        /// «Последняя сверка».
        LastCount = "lastCount",
        /// «Последняя операция».
        LastRecord = "lastRecord",
        /// «Последняя сверка и операция», one tile for both.
        LastCountAndRecord = "lastCountAndRecord",
        /// «Стоит посмотреть».
        WorthALook = "worthALook",
        /// «Свободные средства».
        FreeMoney = "freeMoney",
        /// «График валюты»: a pair of currencies over a week, a month or a year.
        CurrencyChart = "currencyChart",
        /// «Календарь»: the days of this week with my spending of each, and what is planned ahead.
        SpendingCalendar = "spendingCalendar",
        /// «Капитал»: what I have minus what I owe, and how it changed this month.
        Capital = "capital",
        /// «Подушка безопасности»: how many months the cushion money lasts without income.
        Cushion = "cushion",
        /// «Рассрочки»: what the instalment plans and purchases on credit still ask, and the next
        /// payments.
        Installments = "installments",
        /// «Самозанятость»: the income of the month, the tax to pay and the limit of the year.
        SelfEmployment = "selfEmployment",
        /// «Деньги по валютам» (27): the money of the accounts in the summary, by currency, in rubles.
        CurrencyBalances = "currencyBalances",
        /// «Расход сегодня» (31): today's spending against an ordinary day.
        SpendToday = "spendToday",
        /// «Неделя к неделе» (32): the spending of this week against the same days of the last one.
        WeekOverWeek = "weekOverWeek",
        /// «Средний расход в день» (33): the month so far per day.
        AverageDaily = "averageDaily",
        /// «Доход месяца» (34): what came this month and what is still expected.
        MonthIncome = "monthIncome",
        /// «Норма сбережений» (35): the share of the income put aside this month.
        SavingsRate = "savingsRate",
        /// «Остаток месяца» (70): what is left of the month just past and where to put it.
        MonthRest = "monthRest",
        /// «Расходы по дням недели» (73).
        WeekdaySpending = "weekdaySpending",
        /// «Расходы по месяцам» (74): the last twelve months.
        MonthlySpending = "monthlySpending",
        /// «Доходы по источникам» (75).
        IncomeSources = "incomeSources",
        /// «Топ мест» (76).
        TopPlaces = "topPlaces",
        /// «Траты по людям» (77): my spending by «на кого».
        SpendingByPerson = "spendingByPerson",
        /// «Категория выросла сильнее всего» (79).
        CategoryGrew = "categoryGrew",
        /// «Категория сократилась» (80).
        CategoryShrank = "categoryShrank",
        /// «Мелкие покупки» (88): the small purchases of the month, up to a limit the owner sets.
        SmallPurchases = "smallPurchases",
        /// «Резервные копии» (96): when the last copy of the database was made.
        Backups = "backups",
        /// «Проверка базы» (97): the result of the last check.
        Integrity = "integrity",
        /// «Курсы ЦБ» (98): how fresh the rates are.
        RatesStatus = "ratesStatus",
        /// «Цена выходных» (101): what the weekend of the settings cost this month.
        WeekendPrice = "weekendPrice",
        /// «Обычный день» (102): the usual day of spending, weekdays and weekends told apart.
        UsualDay = "usualDay",
        /// «Финансовое здоровье»: one number 0–100 and what it is made of.
        FinancialHealth = "financialHealth",
        /// «Подписки»: what the running subscriptions cost a month, and a year and a day beneath.
        Subscriptions = "subscriptions",
        /// «Челленджи»: the one running now with its day, streak and what is left, or what the last
        /// finished one saved.
        Challenges = "challenges",
    }
}

string_enum! {
    /// A group of tiles on Overview: «Деньги», «План», «Анализ». The groups are fixed — the owner
    /// orders them and moves tiles between them, never renames, adds or removes one. The raw value
    /// is what the layout keeps: a case is never renamed.
    pub enum OverviewTileGroup {
        Money = "money",
        Plan = "plan",
        Analysis = "analysis",
    }
}

/// The old flat list of Overview tiles, kept for the settings written before the groups.
pub struct OverviewTiles;

impl OverviewTiles {
    pub fn maximum() -> usize {
        OverviewTile::ALL.len()
    }

    pub const STANDARD: [OverviewTile; 12] = [
        OverviewTile::MonthToDate,
        OverviewTile::TopCategories,
        OverviewTile::Qualities,
        OverviewTile::CanSave,
        OverviewTile::SpendingForecast,
        OverviewTile::Limits,
        OverviewTile::Upcoming,
        OverviewTile::ExpectedIncome,
        OverviewTile::OwedToMe,
        OverviewTile::Event,
        OverviewTile::LastCount,
        OverviewTile::WorthALook,
    ];

    pub fn decode(stored: Option<&str>) -> Vec<OverviewTile> {
        let Some(stored) = stored else { return Self::STANDARD.to_vec() };
        let tiles: Vec<OverviewTile> = stored
            .split(',')
            .filter(|p| !p.is_empty())
            .filter_map(|p| OverviewTile::from_raw_value(text::trimmed_spaces(p)))
            .collect();
        Self::sanitized(&tiles)
    }

    pub fn encode(tiles: &[OverviewTile]) -> String {
        tiles.iter().map(|t| t.raw_value()).collect::<Vec<_>>().join(",")
    }

    pub fn sanitized(tiles: &[OverviewTile]) -> Vec<OverviewTile> {
        let mut result: Vec<OverviewTile> = Vec::new();
        for tile in tiles {
            if !result.contains(tile) && result.len() < Self::maximum() {
                result.push(*tile);
            }
        }
        if result.is_empty() { Self::STANDARD.to_vec() } else { result }
    }

    pub fn can_add(tile: OverviewTile, tiles: &[OverviewTile]) -> bool {
        !tiles.contains(&tile) && tiles.len() < Self::maximum()
    }

    pub fn can_remove(tile: OverviewTile, tiles: &[OverviewTile]) -> bool {
        tiles.contains(&tile) && tiles.len() > 1
    }

    pub fn adding(tile: OverviewTile, tiles: &[OverviewTile]) -> Option<Vec<OverviewTile>> {
        Self::can_add(tile, tiles).then(|| {
            let mut all = tiles.to_vec();
            all.push(tile);
            all
        })
    }

    pub fn removing(tile: OverviewTile, tiles: &[OverviewTile]) -> Option<Vec<OverviewTile>> {
        Self::can_remove(tile, tiles).then(|| tiles.iter().copied().filter(|t| *t != tile).collect())
    }

    pub fn moving(tiles: &[OverviewTile], source: &BTreeSet<usize>, destination: i64) -> Vec<OverviewTile> {
        let moved: Vec<usize> = source.iter().copied().filter(|i| *i < tiles.len()).collect();
        if moved.is_empty() {
            return tiles.to_vec();
        }
        let target = usize::try_from(destination.max(0)).unwrap_or(0).min(tiles.len());
        let taken: Vec<OverviewTile> = moved.iter().map(|i| tiles[*i]).collect();
        let mut rest = Vec::new();
        let mut insertion = 0;
        for (index, tile) in tiles.iter().enumerate() {
            if index == target {
                insertion = rest.len();
            }
            if !moved.contains(&index) {
                rest.push(*tile);
            }
        }
        if target == tiles.len() {
            insertion = rest.len();
        }
        rest.splice(insertion..insertion, taken);
        rest
    }

    pub fn dropping(tile: OverviewTile, target: OverviewTile, tiles: &[OverviewTile]) -> Vec<OverviewTile> {
        let (Some(from), Some(to)) = (tiles.iter().position(|t| *t == tile), tiles.iter().position(|t| *t == target))
        else {
            return tiles.to_vec();
        };
        if tile == target {
            return tiles.to_vec();
        }
        let destination = if from < to { to + 1 } else { to };
        Self::moving(tiles, &BTreeSet::from([from]), destination as i64)
    }

    pub fn is_standard(tiles: &[OverviewTile]) -> bool {
        tiles == Self::STANDARD
    }
}

impl OverviewTile {
    pub fn default_group(self) -> OverviewTileGroup {
        use OverviewTile::*;
        match self {
            MonthToDate | CanSave | BalanceForecast | OwedToMe | IOwe | LastCount | LastRecord | LastCountAndRecord
            | FreeMoney | Capital | Cushion | CurrencyBalances | SpendToday | WeekOverWeek | AverageDaily
            | MonthIncome | SavingsRate => OverviewTileGroup::Money,
            Limits | Upcoming | ExpectedIncome | Event | SpendingCalendar | Installments | SelfEmployment
            | MonthRest | Subscriptions | Challenges => OverviewTileGroup::Plan,
            _ => OverviewTileGroup::Analysis,
        }
    }

    /// Whether a tile a stored layout does not name is shown: the tiles of the first versions
    /// are, the optional ones added later are not.
    pub fn is_shown_unnamed(self) -> bool {
        use OverviewTile::*;
        !matches!(
            self,
            Installments
                | SelfEmployment
                | CurrencyBalances
                | SpendToday
                | WeekOverWeek
                | AverageDaily
                | MonthIncome
                | SavingsRate
                | MonthRest
                | WeekdaySpending
                | MonthlySpending
                | IncomeSources
                | TopPlaces
                | SpendingByPerson
                | CategoryGrew
                | CategoryShrank
                | SmallPurchases
                | Backups
                | Integrity
                | RatesStatus
                | WeekendPrice
                | UsualDay
                | FinancialHealth
                | Subscriptions
                | Challenges
        )
    }
}
