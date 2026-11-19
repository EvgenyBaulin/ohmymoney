//! Port of DraftRublesPropertyTests.swift — rubles of an operation and its parts, on random drafts.
#![allow(non_snake_case)]

use std::cell::Cell;

use core_kit::kit::decimal_math as DecimalMath;
use core_kit::model::{PartDraft, Rate, RateSource, TransactionDraft, TransactionEntry, TransactionKind};
use core_kit::{AmountE4, CoreError, CurrencyCode, DateOnly, Decimal, Instant, Uuid, Zone};

const DAY: DateOnly = DateOnly::new(2026, 9, 26);

struct DraftDice(u64);

impl DraftDice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

fn part(amount: AmountE4) -> PartDraft {
    PartDraft { amount, ..Default::default() }
}

fn materialize(
    draft: &TransactionDraft,
    converter: &dyn Fn(AmountE4) -> Result<AmountE4, CoreError>,
) -> TransactionEntry {
    draft.materialize(Uuid::new_v4(), Instant::now(), &Zone::moscow(), converter).unwrap()
}

fn rubles_of(entry: &TransactionEntry) -> Vec<AmountE4> {
    entry.parts.iter().map(|p| p.amount_rub_e4).collect()
}

/// A rate quoted in ten-thousandths of a ruble.
fn quoted_rate(currency: &str, quoted: i64, nominal: i64) -> Rate {
    Rate::new(DAY, CurrencyCode::new(currency), Decimal::new(quoted, 4), nominal)
}

fn rounded_half_away(numerator: i128, denominator: i128) -> i128 {
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    if remainder == 0 || remainder.unsigned_abs() * 2 < denominator.unsigned_abs() {
        return quotient;
    }
    if (numerator < 0) != (denominator < 0) { quotient - 1 } else { quotient + 1 }
}

#[test]
fn partsShareTheRublesExactly() {
    let mut random = DraftDice(11);
    for _ in 0..5_000 {
        let count = 1 + random.below(6);
        let parts: Vec<PartDraft> = (0..count)
            .map(|_| {
                let size = if random.below(2) == 0 { 100 } else { 50_000_000 };
                part(AmountE4::new(1 + random.below(size) as i64))
            })
            .collect();
        let total = AmountE4::sum(parts.iter().map(|p| p.amount).collect::<Vec<_>>());
        let draft = TransactionDraft { currency: CurrencyCode::new("KZT"), amount: total, parts, ..Default::default() };
        let quoted = 1 + random.below(2_000_000) as i64;
        let nominal = [1, 10, 100][random.below(3)];
        let rate = quoted_rate("KZT", quoted, nominal);
        let entry = materialize(&draft, &|a| rate.to_rubles(a));
        let rubles = rate.to_rubles(total).unwrap();
        let described: Vec<i64> = draft.parts.iter().map(|p| p.amount.raw).collect();
        assert_eq!(entry.transaction.amount_rub_e4, rubles);
        assert_eq!(AmountE4::sum(rubles_of(&entry)), rubles, "{described:?}");
        assert!(entry.is_balanced());
        for part in &entry.parts {
            assert!(part.amount_rub_e4.raw >= 0, "{described:?} at {}", rate.per_unit());
            // In proportion to its amount, to within one unit per part.
            let exact = Decimal::from(part.amount_e4.raw) * Decimal::from(rubles.raw) / Decimal::from(total.raw);
            assert!(
                (Decimal::from(part.amount_rub_e4.raw) - exact).abs() <= Decimal::from(entry.parts.len()),
                "{described:?} at {}",
                rate.per_unit()
            );
        }
    }
}

#[test]
fn aRubleLegSetsTheRubles() {
    let mut random = DraftDice(12);
    for _ in 0..5_000 {
        let amount = AmountE4::new(1 + random.below(100_000_000) as i64);
        let bank_rate = Decimal::new(1 + random.below(1_500_000) as i64, 4);
        let prefill = AmountE4::from_decimal(amount.decimal() * bank_rate).unwrap();
        let off_by = (if random.below(3) == 0 { 0 } else { random.below(20_000) as i64 }) - 10_000;
        let leg = AmountE4::new((prefill.raw + off_by).max(1));
        let parts: Vec<PartDraft> = [AmountE4::new(amount.raw / 2), AmountE4::new(amount.raw - amount.raw / 2)]
            .into_iter()
            .filter(|a| !a.is_zero())
            .map(part)
            .collect();
        let draft = TransactionDraft {
            currency: CurrencyCode::usd(),
            amount,
            rate: Some(bank_rate),
            rate_date: Some(DAY),
            rate_source: Some(RateSource::Cbr),
            rate_provisional: true,
            account_currency: Some(CurrencyCode::rub()),
            account_amount: Some(leg),
            parts,
            ..Default::default()
        };
        let asked = Cell::new(false);
        let entry = materialize(&draft, &|_| {
            asked.set(true);
            Ok(AmountE4::ZERO)
        });
        assert!(!asked.get(), "a ruble leg is the rubles; the rate is not asked");
        assert_eq!(entry.transaction.amount_rub_e4, leg);
        assert_eq!(AmountE4::sum(rubles_of(&entry)), leg);
        if leg == prefill {
            assert_eq!(entry.transaction.rate, Some(bank_rate));
            assert_eq!(entry.transaction.rate_source, Some(RateSource::Cbr));
            assert!(entry.transaction.rate_provisional);
        } else {
            assert_eq!(entry.transaction.rate, Some(DecimalMath::round(leg.decimal() / amount.decimal(), 6)));
            assert_eq!(entry.transaction.rate_source, Some(RateSource::Manual));
            assert!(!entry.transaction.rate_provisional);
        }
    }
}

#[test]
fn aRefundKeepsThePurchaseRate() {
    let draft = TransactionDraft {
        kind: TransactionKind::Refund,
        currency: CurrencyCode::usd(),
        amount: AmountE4::whole(10),
        rate: Some(Decimal::from(80)),
        rate_date: Some(DAY),
        rate_source: Some(RateSource::Cbr),
        account_currency: Some(CurrencyCode::rub()),
        account_amount: Some(AmountE4::whole(950)),
        parts: vec![PartDraft {
            amount: AmountE4::whole(10),
            refund_of_part_id: Some(Uuid::new_v4()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let entry = materialize(&draft, &|a| AmountE4::from_decimal(a.decimal() * Decimal::from(80)));
    assert_eq!(entry.transaction.amount_rub_e4, AmountE4::whole(800));
    assert_eq!(entry.transaction.rate, Some(Decimal::from(80)));
    assert_eq!(entry.transaction.rate_source, Some(RateSource::Cbr));
    assert_eq!(rubles_of(&entry), [AmountE4::whole(800)]);
}

#[test]
fn anEqualSplitInRublesBalances() {
    let mut random = DraftDice(13);
    for _ in 0..5_000 {
        let total = AmountE4::new(1 + random.below(1_000_000_000) as i64);
        let count = 1 + random.below(12) as i64;
        let parts: Vec<PartDraft> = total.split(count).into_iter().filter(|a| !a.is_zero()).map(part).collect();
        let draft = TransactionDraft { amount: total, parts, ..Default::default() };
        assert!(draft.is_balanced());
        assert!(draft.unallocated().is_zero());
        let entry = materialize(&draft, &Ok);
        let rubles: Vec<i64> = entry.parts.iter().map(|p| p.amount_rub_e4.raw).collect();
        let amounts: Vec<i64> = draft.parts.iter().map(|p| p.amount.raw).collect();
        assert_eq!(rubles, amounts, "rubles of a ruble split are its parts");
    }
}

#[test]
fn anEqualSplitInAnotherCurrency() {
    let mut random = DraftDice(14);
    for _ in 0..5_000 {
        let bound = if random.below(2) == 0 { 50 } else { 1_000_000_000 };
        let total = AmountE4::new(1 + random.below(bound) as i64);
        let count = 1 + random.below(12) as i64;
        let parts: Vec<PartDraft> = total.split(count).into_iter().filter(|a| !a.is_zero()).map(part).collect();
        let draft = TransactionDraft { currency: CurrencyCode::new("AMD"), amount: total, parts, ..Default::default() };
        let quoted = 1 + random.below(3_000_000) as i64;
        let rate = quoted_rate("AMD", quoted, [1, 10, 100][random.below(3)]);
        let entry = materialize(&draft, &|a| rate.to_rubles(a));
        let rubles = i128::from(entry.transaction.amount_rub_e4.raw);
        let shares: Vec<i128> = entry.parts.iter().map(|p| i128::from(p.amount_rub_e4.raw)).collect();
        let amounts: Vec<i64> = draft.parts.iter().map(|p| p.amount.raw).collect();
        let described = format!("{amounts:?} at {quoted}/{}", rate.nominal);
        assert_eq!(shares.iter().sum::<i128>(), rubles, "{described}");
        assert!(shares.iter().all(|s| *s >= 0), "{described} → {shares:?}");
        for (part, share) in draft.parts.iter().take(draft.parts.len() - 1).zip(&shares) {
            let exact = rounded_half_away(i128::from(part.amount.raw) * rubles, i128::from(total.raw));
            assert!(*share == exact || *share == exact - 1, "{described} → {shares:?}");
        }
    }
}
