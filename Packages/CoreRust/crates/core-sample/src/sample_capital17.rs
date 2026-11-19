//! Port of CoreSample/SampleCapital17.swift.

use core_kit::model::{Asset, AssetKind, AssetValuation, CapitalSettings, CategoryKind};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Instant};

use crate::sample_data_set::{SampleDataSet, days_between};
use crate::sample_feature_layers::SampleLayer;
use crate::sample_planning::StarterCategories;

/// The starter categories the sample marks essential, by their English seed names.
pub const ESSENTIAL_STARTERS: [&str; 6] = ["Groceries", "Utilities", "Mobile", "Home internet", "Transport", "Health"];
/// The months of obligatory spending the sample's cushion goal asks for.
pub const CUSHION_GOAL_MONTHS: i64 = 6;
/// The shortest history that gets the car and the brokerage account.
pub const CAPITAL_MINIMUM_DAYS: i64 = 60;

impl SampleDataSet {
    /// The capital and the safety cushion, after the education loan and the savings account:
    ///
    /// * a car valued three times — a few days after the first day, halfway and ten days before
    ///   the last day —, each valuation below the one before;
    /// * a brokerage account valued at the end of every month of the history, its worth drifting a
    ///   few percent up or down each month;
    /// * the savings account the loan layer opened kept as the safety cushion;
    /// * the spending the owner cannot stop marked essential, with sport under health marked not
    ///   essential;
    /// * a cushion goal of six months, unless the set already says another.
    ///
    /// Nothing here moves money or adds an operation. A history shorter than two months gets no
    /// car and no brokerage account.
    pub fn with_capital_layer(
        &self,
        seed: u64,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
    ) -> SampleDataSet {
        let layer = SampleLayer::new(0x0017_CA91_7A15_0017, seed, self, calendar, language, now);
        let mut set = self.clone();

        // The cushion: the account that earns interest — the savings account of the loan layer.
        for account in &mut set.payment_methods {
            if account.interest.is_some() && !account.archived {
                account.cushion = true;
            }
        }

        // The spending that cannot stop, and one subcategory the owner says is not.
        let starters = StarterCategories::new(&self.categories);
        let marks = ESSENTIAL_STARTERS.iter().map(|e| (*e, true)).chain([("Sport", false)]);
        for (english, essential) in marks {
            let Some(id) = starters.id(english, CategoryKind::Expense) else { continue };
            let Some(category) = set.categories.iter_mut().find(|c| c.id == id) else { continue };
            category.essential = Some(essential);
        }

        set.settings
            .entry(CapitalSettings::TARGET_MONTHS_KEY.to_string())
            .or_insert_with(|| CUSHION_GOAL_MONTHS.to_string());

        let span = days_between(self.first_day, self.last_day, calendar);
        if span < CAPITAL_MINIMUM_DAYS {
            return set;
        }

        // The car: bought before the history, worth less at every valuation.
        let mut car_stream = layer.stream("car", None);
        let car = Asset {
            id: car_stream.next_uuid(),
            name: layer.word("Car", "Машина"),
            kind: AssetKind::Vehicle,
            currency: CurrencyCode::rub(),
            sort: 1,
            ..Default::default()
        };
        let car_days = [
            calendar.adding_days(3, self.first_day),
            calendar.adding_days(span / 2, self.first_day),
            calendar.adding_days(-10, self.last_day),
        ];
        let mut car_worth = car_stream.int(160, 240) * 10_000;
        let mut car_valuations: Vec<AssetValuation> = Vec::new();
        for day in car_days {
            let mut rng = layer.stream("car valuation", Some(day));
            if !car_valuations.is_empty() {
                let lost = rng.int(5, 12);
                car_worth = (car_worth * (100 - lost) / 100) / 10_000 * 10_000;
            }
            car_valuations.push(AssetValuation {
                id: rng.next_uuid(),
                asset_id: car.id,
                day,
                value_e4: AmountE4::whole(car_worth),
                ..Default::default()
            });
        }

        // The brokerage account: valued at the end of every month the history has.
        let mut brokerage_stream = layer.stream("brokerage account", None);
        let brokerage = Asset {
            id: brokerage_stream.next_uuid(),
            name: layer.word("Brokerage account", "Брокерский счёт"),
            kind: AssetKind::Investment,
            currency: CurrencyCode::rub(),
            sort: 2,
            ..Default::default()
        };
        let mut brokerage_worth = brokerage_stream.int(25, 40) * 10_000;
        let mut brokerage_valuations: Vec<AssetValuation> = Vec::new();
        let mut month = self.first_day.month_key();
        while month <= self.last_day.month_key() {
            let end = DateOnly::new(month.year, month.month, calendar.days_in_month(month));
            month = month.next();
            if end < self.first_day || end > self.last_day {
                continue;
            }
            let mut rng = layer.stream("brokerage valuation", Some(end));
            if !brokerage_valuations.is_empty() {
                let change = rng.int(-4, 6);
                brokerage_worth = (brokerage_worth * (100 + change) / 100) / 100 * 100;
            }
            brokerage_valuations.push(AssetValuation {
                id: rng.next_uuid(),
                asset_id: brokerage.id,
                day: end,
                value_e4: AmountE4::whole(brokerage_worth),
                ..Default::default()
            });
        }

        set.assets.extend([car, brokerage]);
        set.asset_valuations.extend(car_valuations);
        set.asset_valuations.extend(brokerage_valuations);
        set
    }
}
