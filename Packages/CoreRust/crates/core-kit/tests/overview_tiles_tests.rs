//! Port of OverviewTilesTests.swift.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_kit::model::{OverviewTile, OverviewTileGroup, OverviewTiles};

use OverviewTile::*;

fn decode(text: &str) -> Vec<OverviewTile> {
    OverviewTiles::decode(Some(text))
}

fn indexes(values: &[usize]) -> BTreeSet<usize> {
    values.iter().copied().collect()
}

fn set(tiles: &[OverviewTile]) -> BTreeSet<OverviewTile> {
    tiles.iter().copied().collect()
}

#[test]
fn fortyTwoKindsInTheOrderOfTheSettings() {
    let raw: Vec<&str> = OverviewTile::ALL.iter().map(|t| t.raw_value()).collect();
    assert_eq!(
        raw,
        [
            "monthToDate",
            "topCategories",
            "qualities",
            "canSave",
            "spendingForecast",
            "incomeForecast",
            "balanceForecast",
            "limits",
            "upcoming",
            "expectedIncome",
            "owedToMe",
            "iOwe",
            "event",
            "lastCount",
            "lastRecord",
            "lastCountAndRecord",
            "worthALook",
            "freeMoney",
            "currencyChart",
            "spendingCalendar",
            "capital",
            "cushion",
            "installments",
            "selfEmployment",
            "currencyBalances",
            "spendToday",
            "weekOverWeek",
            "averageDaily",
            "monthIncome",
            "savingsRate",
            "monthRest",
            "weekdaySpending",
            "monthlySpending",
            "incomeSources",
            "topPlaces",
            "spendingByPerson",
            "categoryGrew",
            "categoryShrank",
            "smallPurchases",
            "backups",
            "integrity",
            "ratesStatus",
            "weekendPrice",
            "usualDay",
            "financialHealth",
            "subscriptions",
            "challenges",
        ]
    );
}

#[test]
fn theInstalmentsAndTheSelfEmploymentAreChosenNotStandard() {
    assert!(!OverviewTiles::STANDARD.contains(&Installments));
    assert!(!OverviewTiles::STANDARD.contains(&SelfEmployment));
    assert_eq!(Installments.default_group(), OverviewTileGroup::Plan);
    assert_eq!(SelfEmployment.default_group(), OverviewTileGroup::Plan);
    assert!(!Installments.is_shown_unnamed() && !SelfEmployment.is_shown_unnamed());
    // Waiting with them: every tile of 2.0 and the health of 2.2, which no kept layout names.
    let waiting: Vec<OverviewTile> = OverviewTile::ALL.iter().copied().filter(|t| !t.is_shown_unnamed()).collect();
    let mut expected = vec![Installments, SelfEmployment];
    expected.extend_from_slice(&OverviewTile::ALL[OverviewTile::ALL.len() - 23..]);
    assert_eq!(waiting, expected);
    assert_eq!(decode("installments,selfEmployment,limits"), [Installments, SelfEmployment, Limits]);
}

#[test]
fn theCapitalAndTheCushionAreChosenNotStandard() {
    assert!(!OverviewTiles::STANDARD.contains(&Capital));
    assert!(!OverviewTiles::STANDARD.contains(&Cushion));
    assert_eq!(decode("capital,cushion,limits"), [Capital, Cushion, Limits]);
    assert_eq!(OverviewTiles::encode(&[Cushion, Capital]), "cushion,capital");
}

#[test]
fn standardIsTheTwelveCardsOfOnePointTwo() {
    assert_eq!(
        OverviewTiles::STANDARD,
        [
            MonthToDate,
            TopCategories,
            Qualities,
            CanSave,
            SpendingForecast,
            Limits,
            Upcoming,
            ExpectedIncome,
            OwedToMe,
            Event,
            LastCount,
            WorthALook
        ]
    );
    assert_eq!(OverviewTiles::maximum(), OverviewTile::ALL.len());
    assert_eq!(OverviewTiles::STANDARD.len(), 12);
    assert!(OverviewTiles::is_standard(&OverviewTiles::STANDARD));
}

#[test]
fn encodeDecodeRoundTrip() {
    let chosen = [FreeMoney, LastCountAndRecord, IOwe, MonthToDate];
    assert_eq!(decode(&OverviewTiles::encode(&chosen)), chosen);
    assert_eq!(OverviewTiles::encode(&chosen), "freeMoney,lastCountAndRecord,iOwe,monthToDate");
    assert_eq!(decode(&OverviewTiles::encode(&OverviewTiles::STANDARD)), OverviewTiles::STANDARD);
}

#[test]
fn unknownAndRepeatedTilesAreSkipped() {
    assert_eq!(decode("iOwe, tilesOfTomorrow ,limits,iOwe,,"), [IOwe, Limits]);
    assert_eq!(OverviewTiles::decode(None), OverviewTiles::STANDARD);
    assert_eq!(decode(""), OverviewTiles::STANDARD);
    assert_eq!(decode("tilesOfTomorrow"), OverviewTiles::STANDARD);
}

#[test]
fn aLineOfEveryTileKeepsThemAll() {
    assert_eq!(decode(&OverviewTiles::encode(OverviewTile::ALL)), OverviewTile::ALL);
}

#[test]
fn aThirteenthTileIsAdded() {
    let full = OverviewTiles::STANDARD;
    assert!(OverviewTiles::can_add(FreeMoney, &full));
    let mut more = full.to_vec();
    more.push(FreeMoney);
    assert_eq!(OverviewTiles::adding(FreeMoney, &full), Some(more));
    assert_eq!(OverviewTiles::adding(Limits, &full), None);
    assert!(!OverviewTiles::can_add(Limits, OverviewTile::ALL));
}

#[test]
fn theLastTileStays() {
    assert_eq!(OverviewTiles::removing(Qualities, &[MonthToDate, Qualities, Limits]), Some(vec![MonthToDate, Limits]));
    assert_eq!(OverviewTiles::removing(Limits, &[Limits]), None);
    assert!(!OverviewTiles::can_remove(Limits, &[Limits]));
    assert_eq!(OverviewTiles::removing(IOwe, &[Limits, Event]), None);
}

const FOUR: [OverviewTile; 4] = [MonthToDate, Limits, Event, FreeMoney];

#[test]
fn dragMovesTheRows() {
    assert_eq!(OverviewTiles::moving(&FOUR, &indexes(&[3]), 0), [FreeMoney, MonthToDate, Limits, Event]);
    assert_eq!(OverviewTiles::moving(&FOUR, &indexes(&[0]), 4), [Limits, Event, FreeMoney, MonthToDate]);
    assert_eq!(OverviewTiles::moving(&FOUR, &indexes(&[1]), 3), [MonthToDate, Event, Limits, FreeMoney]);
    assert_eq!(OverviewTiles::moving(&FOUR, &indexes(&[9]), 0), FOUR);
}

#[test]
fn aDragOfTheSettingsListKeepsTheChoiceWhole() {
    for index in 0..FOUR.len() {
        assert_eq!(OverviewTiles::moving(&FOUR, &indexes(&[index]), index as i64), FOUR);
        assert_eq!(OverviewTiles::moving(&FOUR, &indexes(&[index]), index as i64 + 1), FOUR);
    }
    assert_eq!(OverviewTiles::moving(&FOUR, &indexes(&[1]), 99), [MonthToDate, Event, FreeMoney, Limits]);
    assert_eq!(OverviewTiles::moving(&FOUR, &indexes(&[2]), -3), [Event, MonthToDate, Limits, FreeMoney]);
    assert_eq!(OverviewTiles::moving(&FOUR, &indexes(&[0, 2]), 4), [Limits, FreeMoney, MonthToDate, Event]);
}

#[test]
fn aTileDroppedOnARowTakesItsPlace() {
    assert_eq!(OverviewTiles::dropping(MonthToDate, Event, &FOUR), [Limits, Event, MonthToDate, FreeMoney]);
    assert_eq!(OverviewTiles::dropping(FreeMoney, Limits, &FOUR), [MonthToDate, FreeMoney, Limits, Event]);
    assert_eq!(OverviewTiles::dropping(MonthToDate, FreeMoney, &FOUR), [Limits, Event, FreeMoney, MonthToDate]);
    assert_eq!(OverviewTiles::dropping(FreeMoney, MonthToDate, &FOUR), [FreeMoney, MonthToDate, Limits, Event]);
    assert_eq!(OverviewTiles::dropping(Limits, Limits, &FOUR), FOUR);
    assert_eq!(OverviewTiles::dropping(IOwe, Limits, &FOUR), FOUR);
    assert_eq!(OverviewTiles::dropping(Limits, IOwe, &FOUR), FOUR);
    // Every drop keeps the tiles, and the tile ends where the target was.
    for tile in FOUR {
        for target in FOUR {
            let dropped = OverviewTiles::dropping(tile, target, &FOUR);
            assert!(set(&dropped) == set(&FOUR) && dropped.len() == FOUR.len());
            assert_eq!(dropped.iter().position(|t| *t == tile), FOUR.iter().position(|t| *t == target));
        }
    }
}

#[test]
fn randomDragsMoveAsAListMoves() {
    let mut state: u64 = 0x7469_6C65;
    let mut next = |bound: usize| -> usize {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) % bound as u64) as usize
    };
    for _ in 0..2_000 {
        let mut pool = OverviewTile::ALL.to_vec();
        let mut tiles = Vec::new();
        for _ in 0..(1 + next(OverviewTiles::maximum())) {
            let at = next(pool.len());
            tiles.push(pool.remove(at));
        }
        let mut source = BTreeSet::new();
        for _ in 0..(1 + next(3)) {
            source.insert(next(tiles.len()));
        }
        let destination = next(tiles.len() + 1);
        // A list's move: the rows leave, and go in before the row that was at `destination`.
        let taken: Vec<OverviewTile> = source.iter().map(|i| tiles[*i]).collect();
        let mut rest: Vec<OverviewTile> =
            tiles.iter().enumerate().filter(|(i, _)| !source.contains(i)).map(|(_, t)| *t).collect();
        let before = source.iter().filter(|i| **i < destination).count();
        let at = destination - before;
        rest.splice(at..at, taken);
        let moved = OverviewTiles::moving(&tiles, &source, destination as i64);
        assert_eq!(moved, rest, "{tiles:?} {source:?} → {destination}");
        assert!(set(&moved) == set(&tiles) && moved.len() == tiles.len());
    }
}
