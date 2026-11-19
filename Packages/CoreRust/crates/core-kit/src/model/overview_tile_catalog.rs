//! Port of CoreKit/Model/OverviewTileCatalog.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// A function of the app a tile depends on. A tile that shows itself (`OverviewCatalogItem.showsItself`)
    /// appears on Overview as soon as its function has data, and stays out of the way before.
    pub enum OverviewFeature {
        /// Parts paid for others, deposits and pledges still owed to me.
        OwedToMe = "owedToMe",
        /// A debt of mine.
        IOwe = "iOwe",
        /// An income expected and not yet received.
        ExpectedIncome = "expectedIncome",
        /// A scheduled payment whose day has passed.
        Overdue = "overdue",
        /// A credit card.
        CreditCard = "creditCard",
        /// The trip mode is on.
        Trip = "trip",
        /// A deposit that pays interest.
        Deposit = "deposit",
        /// A salary is set up.
        Salary = "salary",
        /// An income waiting to be allocated.
        IncomeToAllocate = "incomeToAllocate",
        /// Money in more than one currency.
        MultiCurrency = "multiCurrency",
        /// The limit of a «small purchase» is set.
        SmallLimit = "smallLimit",
    }
}

/// What the app knows about the owner's books that decides which self-showing tiles appear.
/// Plain flags, filled from the books by the app, so the rule itself is tested without a window.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewFacts {
    pub features: BTreeSet<OverviewFeature>,
}

impl Default for OverviewFacts {
    fn default() -> Self {
        OverviewFacts { features: Default::default() }
    }
}

/// One tile of the owner's list of 2.0, by its number there. A tile that is not built yet has no
/// `tile`: the catalog lists it as «в работе» and nothing can put it on Overview.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewCatalogItem {
    /// The number in the list the owner chose from.
    pub number: i64,
    /// The tile on Overview; `nil` while the tile is not built.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tile: Option<OverviewTile>,
    /// The group it stands in until moved.
    pub group: OverviewTileGroup,
    /// It can be put in a pair: one figure and a caption.
    pub can_be_compact: bool,
    /// A chart or a list: always the whole width, never compact, never in a pair.
    pub is_wide: bool,
    /// The function it depends on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<OverviewFeature>,
    /// It appears by itself once `needs` has data.
    pub shows_itself: bool,
}

impl Default for OverviewCatalogItem {
    fn default() -> Self {
        OverviewCatalogItem {
            number: Default::default(),
            tile: Default::default(),
            group: Default::default(),
            can_be_compact: Default::default(),
            is_wide: Default::default(),
            needs: Default::default(),
            shows_itself: Default::default(),
        }
    }
}

/// Two tiles that are good side by side, by their numbers: «Можно ставить рядом».
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewPairSuggestion {
    pub first: i64,
    pub second: i64,
}

impl Default for OverviewPairSuggestion {
    fn default() -> Self {
        OverviewPairSuggestion { first: Default::default(), second: Default::default() }
    }
}

/// Every tile of the catalog the owner chose from, built or not, with what it may be.
pub struct OverviewCatalog;

fn row(
    number: i64,
    tile: Option<OverviewTile>,
    group: OverviewTileGroup,
    compact: bool,
    wide: bool,
    needs: Option<OverviewFeature>,
    itself: bool,
) -> OverviewCatalogItem {
    OverviewCatalogItem {
        number,
        tile,
        group,
        can_be_compact: compact && !wide,
        is_wide: wide,
        needs,
        shows_itself: itself,
    }
}

impl OverviewCatalog {
    pub fn items() -> Vec<OverviewCatalogItem> {
        use OverviewFeature as F;
        use OverviewTile as T;
        use OverviewTileGroup::{Analysis as A, Money as M, Plan as P};
        let (c, w, i) = (true, true, true);
        vec![
            row(1, Some(T::MonthToDate), M, false, false, None, false),
            row(2, Some(T::CanSave), M, false, false, None, false),
            row(3, Some(T::BalanceForecast), M, false, false, None, false),
            row(4, Some(T::OwedToMe), M, c, false, Some(F::OwedToMe), i),
            row(5, Some(T::IOwe), M, c, false, Some(F::IOwe), i),
            row(6, Some(T::LastCount), M, c, false, None, false),
            row(7, Some(T::LastRecord), M, c, false, None, false),
            row(8, Some(T::LastCountAndRecord), M, false, false, None, false),
            row(9, Some(T::FreeMoney), M, false, false, None, false),
            row(10, Some(T::Capital), M, false, false, None, false),
            row(11, Some(T::Cushion), M, false, false, None, false),
            row(12, Some(T::Limits), P, false, false, None, false),
            row(13, Some(T::Upcoming), P, c, false, None, false),
            row(14, Some(T::ExpectedIncome), P, false, false, Some(F::ExpectedIncome), i),
            row(15, Some(T::Event), P, false, false, None, false),
            row(16, Some(T::SpendingCalendar), P, false, false, None, false),
            row(17, Some(T::Installments), P, false, false, None, false),
            row(18, Some(T::SelfEmployment), P, false, false, None, false),
            row(19, Some(T::TopCategories), A, false, false, None, false),
            row(20, Some(T::Qualities), A, false, false, None, false),
            row(21, Some(T::SpendingForecast), A, false, false, None, false),
            row(22, Some(T::IncomeForecast), A, false, false, None, false),
            row(23, Some(T::WorthALook), A, false, false, None, false),
            row(24, Some(T::CurrencyChart), A, false, false, None, false),
            row(27, Some(T::CurrencyBalances), M, false, false, Some(F::MultiCurrency), i),
            row(31, Some(T::SpendToday), M, c, false, None, false),
            row(32, Some(T::WeekOverWeek), M, c, false, None, false),
            row(33, Some(T::AverageDaily), M, c, false, None, false),
            row(34, Some(T::MonthIncome), M, c, false, None, false),
            row(35, Some(T::SavingsRate), M, c, false, None, false),
            row(38, None, M, c, false, Some(F::Salary), i),
            row(39, None, M, false, false, Some(F::Salary), i),
            row(40, None, M, c, false, Some(F::Salary), i),
            row(48, None, M, false, false, Some(F::Deposit), i),
            row(51, None, P, c, false, None, false),
            row(52, None, P, false, false, None, false),
            row(55, None, P, false, false, Some(F::Overdue), i),
            row(58, None, P, false, false, Some(F::IOwe), i),
            row(62, None, P, false, false, Some(F::CreditCard), i),
            row(67, None, P, false, false, Some(F::Trip), i),
            row(68, None, P, false, false, Some(F::Trip), i),
            row(70, Some(T::MonthRest), P, c, false, None, false),
            row(71, None, P, false, false, Some(F::IncomeToAllocate), i),
            row(73, Some(T::WeekdaySpending), A, false, w, None, false),
            row(74, Some(T::MonthlySpending), A, false, w, None, false),
            row(75, Some(T::IncomeSources), A, false, w, None, false),
            row(76, Some(T::TopPlaces), A, false, w, None, false),
            row(77, Some(T::SpendingByPerson), A, false, w, None, false),
            row(79, Some(T::CategoryGrew), A, false, false, None, false),
            row(80, Some(T::CategoryShrank), A, false, false, None, false),
            row(88, Some(T::SmallPurchases), A, c, false, Some(F::SmallLimit), i),
            row(96, Some(T::Backups), A, c, false, None, false),
            row(97, Some(T::Integrity), A, c, false, None, false),
            row(98, Some(T::RatesStatus), A, c, false, Some(F::MultiCurrency), i),
            row(101, Some(T::WeekendPrice), A, c, false, None, false),
            row(102, Some(T::UsualDay), A, c, false, None, false),
            // Added after the owner's choice of 2.0: not one of the hundred, so in no list of
            // chosen numbers; so are the subscriptions and the challenges.
            row(103, Some(T::FinancialHealth), A, c, false, None, false),
            row(128, Some(T::Subscriptions), P, c, false, None, false),
            row(129, Some(T::Challenges), P, c, false, None, false),
        ]
    }

    pub const LATER_NUMBERS: [i64; 5] = [101, 102, 103, 128, 129];

    pub const CHOSEN_NUMBERS: [i64; 48] = [
        1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 13, 14, 16, 19, 20, 21, 22, 23, 27, 31, 32, 33, 34, 35, 38, 39, 40, 48, 51, 52,
        55, 58, 62, 67, 68, 70, 71, 73, 74, 75, 76, 77, 79, 80, 88, 96, 97, 98,
    ];

    pub fn item_number(number: i64) -> Option<OverviewCatalogItem> {
        Self::items().into_iter().find(|item| item.number == number)
    }

    pub fn item_of(tile: OverviewTile) -> Option<OverviewCatalogItem> {
        Self::items().into_iter().find(|item| item.tile == Some(tile))
    }

    pub fn unbuilt() -> Vec<OverviewCatalogItem> {
        Self::items().into_iter().filter(|item| !item.is_available()).collect()
    }

    pub fn built() -> Vec<OverviewCatalogItem> {
        Self::items().into_iter().filter(|item| item.is_available()).collect()
    }

    pub const SUGGESTED_PAIRS: [OverviewPairSuggestion; 7] = [
        OverviewPairSuggestion { first: 4, second: 5 },
        OverviewPairSuggestion { first: 31, second: 33 },
        OverviewPairSuggestion { first: 34, second: 35 },
        OverviewPairSuggestion { first: 38, second: 40 },
        OverviewPairSuggestion { first: 6, second: 7 },
        OverviewPairSuggestion { first: 13, second: 51 },
        OverviewPairSuggestion { first: 96, second: 97 },
    ];

    pub fn suggested_partner(tile: OverviewTile) -> Option<OverviewTile> {
        let number = Self::item_of(tile)?.number;
        for pair in Self::SUGGESTED_PAIRS {
            if pair.first == number {
                return Self::item_number(pair.second)?.tile;
            }
            if pair.second == number {
                return Self::item_number(pair.first)?.tile;
            }
        }
        None
    }

    pub fn can_be_compact(tile: OverviewTile) -> bool {
        Self::item_of(tile).is_some_and(|item| item.can_be_compact)
    }

    pub fn is_wide(tile: OverviewTile) -> bool {
        Self::item_of(tile).is_some_and(|item| item.is_wide)
    }

    pub fn shows_itself(tile: OverviewTile) -> bool {
        Self::item_of(tile).is_some_and(|item| item.shows_itself)
    }

    pub const FIRST_RUN_TILES: [OverviewTile; 10] = [
        OverviewTile::MonthToDate,
        OverviewTile::FreeMoney,
        OverviewTile::CanSave,
        OverviewTile::BalanceForecast,
        OverviewTile::Upcoming,
        OverviewTile::Limits,
        OverviewTile::MonthRest,
        OverviewTile::TopCategories,
        OverviewTile::Qualities,
        OverviewTile::WorthALook,
    ];
}

impl OverviewFacts {
    pub fn has(&self, feature: OverviewFeature) -> bool {
        self.features.contains(&feature)
    }

    pub fn none() -> Self {
        Self::default()
    }
}

impl OverviewCatalogItem {
    pub fn id(&self) -> i64 {
        self.number
    }

    pub fn is_available(&self) -> bool {
        self.tile.is_some()
    }

    pub fn name_key(&self) -> String {
        match self.tile {
            Some(tile) => format!("overview.tile.{}", tile.raw_value()),
            None => format!("overview.tile.stub.{}", self.number),
        }
    }

    /// A tile that shows itself appears only while there is something for it to show.
    pub fn is_visible_by_itself(&self, facts: &OverviewFacts) -> bool {
        match (self.shows_itself, self.needs) {
            (true, Some(needs)) => facts.has(needs),
            _ => true,
        }
    }
}

impl OverviewPairSuggestion {
    pub fn id(&self) -> String {
        format!("{}+{}", self.first, self.second)
    }

    pub fn tiles(&self) -> Option<(OverviewTile, OverviewTile)> {
        let a = OverviewCatalog::item_number(self.first)?.tile?;
        let b = OverviewCatalog::item_number(self.second)?.tile?;
        Some((a, b))
    }
}
