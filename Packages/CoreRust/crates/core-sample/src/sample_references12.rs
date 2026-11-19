//! Port of CoreSample/SampleReferences12.swift.

use core_kit::model::{CategoryKind, Event, EventKind, PaymentMethodKind, Place};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Instant};

use crate::sample_data_set::SampleDataSet;
use crate::sample_feature_layers::{Purchase, SampleLayer};

impl SampleDataSet {
    /// The references a set with accounts adds:
    ///
    /// * a holiday fair that is over: a place in the archive with one purchase in cash ten days
    ///   before the last day — gone from the pickers, still in Analytics, Reports and the list;
    /// * a concert, an event of one day twelve days before the last day, with a budget and the
    ///   tickets bought with the travel card on that day.
    pub fn with_references_layer(
        &self,
        seed: u64,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
    ) -> SampleDataSet {
        let layer = SampleLayer::new(0x0012_2EF5_0000_0012, seed, self, calendar, language, now);
        let mut set = self.clone();

        if let Some(day) = layer.days_before_end(10)
            && let Some((gifts, gifts_parent)) = self.starter("Gifts", CategoryKind::Expense)
            && let Some(cash) =
                self.payment_methods.iter().find(|m| m.kind == PaymentMethodKind::Cash && !m.is_default && !m.archived)
        {
            let mut rng = layer.stream("holiday fair", Some(day));
            let fair = Place {
                id: rng.next_uuid(),
                name: layer.word("Holiday Fair", "Праздничная ярмарка"),
                archived: true,
                ..Default::default()
            };
            set.places.push(fair.clone());
            let amount = AmountE4::whole(rng.int(9, 15) * 100);
            let moment = layer.moment_on(day, &mut rng);
            let details = Purchase {
                note: Some(layer.word("Handmade candles", "Свечи ручной работы")),
                place_id: Some(fair.id),
                ..Default::default()
            };
            let entry = layer.purchase(amount, &gifts, gifts_parent.as_ref(), moment, cash.id, details, &mut rng);
            set.add(entry, calendar, true);
        }

        if let Some(day) = layer.days_before_end(12)
            && let Some((fun, fun_parent)) = self.starter("Entertainment", CategoryKind::Expense)
            && let Some(travel) = self.payment_methods.iter().find(|account| {
                account.kind == PaymentMethodKind::Card
                    && !account.is_default
                    && !account.archived
                    && account.holds(&CurrencyCode::rub())
            })
        {
            let mut rng = layer.stream("concert", Some(day));
            let concert = Event {
                id: rng.next_uuid(),
                name: layer.word("Concert", "Концерт"),
                kind: EventKind::Other,
                start_date: day,
                end_date: day,
                budget_e4: Some(AmountE4::whole(5_000)),
                ..Default::default()
            };
            set.events.push(concert.clone());
            set.events.sort_by(|l, r| l.start_date.cmp(&r.start_date).then(l.id.cmp(&r.id)));
            let amount = AmountE4::whole(rng.int(25, 40) * 100);
            let moment = layer.moment_on(day, &mut rng);
            let details = Purchase {
                note: Some(layer.word("Concert tickets", "Билеты на концерт")),
                event_id: Some(concert.id),
                ..Default::default()
            };
            let entry = layer.purchase(amount, &fun, fun_parent.as_ref(), moment, travel.id, details, &mut rng);
            set.add(entry, calendar, true);
        }
        set
    }
}
