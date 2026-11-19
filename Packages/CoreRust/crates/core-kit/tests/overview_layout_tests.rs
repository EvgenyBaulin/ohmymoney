//! Port of OverviewLayoutTests.swift.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_kit::model::{Cell, OverviewFacts, OverviewLayout, OverviewTile, OverviewTileGroup};

use OverviewTile::*;
use OverviewTileGroup::{Analysis, Money, Plan};

fn all() -> BTreeSet<OverviewTile> {
    OverviewTile::ALL.iter().copied().collect()
}

fn set(tiles: &[OverviewTile]) -> BTreeSet<OverviewTile> {
    tiles.iter().copied().collect()
}

fn unnamed_hidden() -> BTreeSet<OverviewTile> {
    OverviewTile::ALL.iter().copied().filter(|t| !t.is_shown_unnamed()).collect()
}

fn is_whole(layout: &OverviewLayout) -> bool {
    let placed: Vec<OverviewTile> = layout.sections.iter().flat_map(|s| s.tiles.clone()).collect();
    let groups: BTreeSet<OverviewTileGroup> = layout.groups().into_iter().collect();
    placed.len() == OverviewTile::ALL.len()
        && set(&placed) == all()
        && groups == OverviewTileGroup::ALL.iter().copied().collect()
        && layout.groups().len() == 3
        && !layout.shown().is_empty()
        && layout.hidden.is_subset(&all())
}

fn decode(text: &str) -> OverviewLayout {
    OverviewLayout::decode(Some(text)).unwrap_or_else(|| panic!("«{text}» is a layout"))
}

#[test]
fn macDefaultHasExactlyTheTilesAndDebtPairOfTheFrame() {
    let layout = OverviewLayout::mac_default();
    assert!(is_whole(&layout));
    assert_eq!(layout.groups(), [Money, Plan, Analysis]);
    assert_eq!(
        layout.cells(Money, &OverviewFacts::none()),
        [Cell::Single(MonthToDate), Cell::Single(FreeMoney), Cell::Single(CanSave), Cell::Pair(OwedToMe, IOwe)]
    );
    assert_eq!(layout.shown_tiles(Plan), [Upcoming, Limits, MonthRest]);
    assert_eq!(layout.shown_tiles(Analysis), [TopCategories, Qualities]);
    assert_eq!(layout.shown().len(), 10);
    assert!(layout.auto.is_empty());
    assert_eq!(layout.partner(IOwe), Some(OwedToMe));
    assert_eq!(OverviewLayout::decode(Some(&layout.encode())), Some(layout.clone()));
    assert_eq!(layout.hidden, all().difference(&set(&layout.shown())).copied().collect());
}

#[test]
fn threeGroupsWithStableNames() {
    assert_eq!(OverviewTileGroup::ALL.iter().map(|g| g.raw_value()).collect::<Vec<_>>(), ["money", "plan", "analysis"]);
}

#[test]
fn everyTileHasADefaultGroup() {
    let of = |group| OverviewTile::ALL.iter().copied().filter(|t| t.default_group() == group).collect::<Vec<_>>();
    assert_eq!(
        of(Money),
        [
            MonthToDate,
            CanSave,
            BalanceForecast,
            OwedToMe,
            IOwe,
            LastCount,
            LastRecord,
            LastCountAndRecord,
            FreeMoney,
            Capital,
            Cushion,
            CurrencyBalances,
            SpendToday,
            WeekOverWeek,
            AverageDaily,
            MonthIncome,
            SavingsRate,
        ]
    );
    assert_eq!(
        of(Plan),
        [
            Limits,
            Upcoming,
            ExpectedIncome,
            Event,
            SpendingCalendar,
            Installments,
            SelfEmployment,
            MonthRest,
            Subscriptions,
            Challenges
        ]
    );
    assert_eq!(
        of(Analysis),
        [
            TopCategories,
            Qualities,
            SpendingForecast,
            IncomeForecast,
            WorthALook,
            CurrencyChart,
            WeekdaySpending,
            MonthlySpending,
            IncomeSources,
            TopPlaces,
            SpendingByPerson,
            CategoryGrew,
            CategoryShrank,
            SmallPurchases,
            Backups,
            Integrity,
            RatesStatus,
            WeekendPrice,
            UsualDay,
            FinancialHealth,
        ]
    );
}

#[test]
fn theStandardLayoutShowsEveryTile() {
    let layout = OverviewLayout::standard();
    assert!(is_whole(&layout));
    assert_eq!(layout.hidden, unnamed_hidden());
    assert_eq!(layout.shown().len(), 22);
    assert_eq!(layout.groups(), [Money, Plan, Analysis]);
    assert_eq!(
        layout.tiles(Money),
        [
            MonthToDate,
            CanSave,
            OwedToMe,
            LastCount,
            BalanceForecast,
            IOwe,
            LastRecord,
            LastCountAndRecord,
            FreeMoney,
            Capital,
            Cushion,
            CurrencyBalances,
            SpendToday,
            WeekOverWeek,
            AverageDaily,
            MonthIncome,
            SavingsRate,
        ]
    );
    assert_eq!(
        layout.tiles(Plan),
        [
            Limits,
            Upcoming,
            ExpectedIncome,
            Event,
            SpendingCalendar,
            Installments,
            SelfEmployment,
            MonthRest,
            Subscriptions,
            Challenges
        ]
    );
    assert_eq!(
        layout.tiles(Analysis),
        [
            TopCategories,
            Qualities,
            SpendingForecast,
            WorthALook,
            IncomeForecast,
            CurrencyChart,
            WeekdaySpending,
            MonthlySpending,
            IncomeSources,
            TopPlaces,
            SpendingByPerson,
            CategoryGrew,
            CategoryShrank,
            SmallPurchases,
            Backups,
            Integrity,
            RatesStatus,
            WeekendPrice,
            UsualDay,
            FinancialHealth,
        ]
    );
    assert!(layout.is_standard());
}

#[test]
fn aFlatListKeepsItsOrderAndGetsTheRestAtTheEnd() {
    let layout = OverviewLayout::from_tiles(&[FreeMoney, Limits, MonthToDate, Qualities]);
    assert!(is_whole(&layout));
    assert_eq!(layout.hidden, unnamed_hidden());
    assert_eq!(layout.tiles(Money)[..2], [FreeMoney, MonthToDate]);
    assert_eq!(layout.tiles(Money).len(), 17);
    assert_eq!(layout.tiles(Plan).first(), Some(&Limits));
    assert_eq!(layout.tiles(Analysis).first(), Some(&Qualities));
    assert_eq!(
        layout.tiles(Analysis)[1..],
        [
            TopCategories,
            SpendingForecast,
            IncomeForecast,
            WorthALook,
            CurrencyChart,
            WeekdaySpending,
            MonthlySpending,
            IncomeSources,
            TopPlaces,
            SpendingByPerson,
            CategoryGrew,
            CategoryShrank,
            SmallPurchases,
            Backups,
            Integrity,
            RatesStatus,
            WeekendPrice,
            UsualDay,
            FinancialHealth,
        ]
    );
    let unnamed: Vec<OverviewTile> = OverviewTile::ALL.iter().copied().filter(|t| t.is_shown_unnamed()).collect();
    assert_eq!(OverviewLayout::from_tiles(&[]), OverviewLayout::from_tiles(&unnamed));
    assert!(!OverviewLayout::from_tiles(&[Installments]).is_hidden(Installments));
    assert!(OverviewLayout::from_tiles(&[Installments]).is_hidden(SelfEmployment));
}

#[test]
fn aTileTheTextDoesNotNameWaitsHiddenWhenItWaitsToBeAdded() {
    let layout = decode("money:monthToDate;plan:limits");
    assert!(is_whole(&layout));
    assert!(layout.is_hidden(Installments) && layout.is_hidden(SelfEmployment));
    assert!(layout.is_hidden(MonthRest), "a tile of 2.0 the text does not name waits too");
    let plan = layout.tiles(Plan);
    assert_eq!(plan[plan.len() - 5..], [Installments, SelfEmployment, MonthRest, Subscriptions, Challenges]);
    assert!(!layout.is_hidden(Capital), "an older tile not named is still shown");
    let added = layout.showing(SelfEmployment).unwrap();
    assert_eq!(OverviewLayout::decode(Some(&added.encode())), Some(added.clone()));
    assert!(!decode(&added.encode()).is_hidden(SelfEmployment));
}

#[test]
fn theTextRoundTrips() {
    let mut layout = OverviewLayout::standard();
    layout = layout.hiding(LastRecord).unwrap();
    layout = layout.moving_group(Analysis, -1).unwrap();
    layout = layout.moving_to(CurrencyChart, Money, Some(0));
    let text = layout.encode();
    assert!(text.starts_with("money:currencyChart,monthToDate,"), "{text}");
    assert!(text.contains(",-lastRecord,"));
    assert!(text.contains(";analysis:topCategories,"));
    assert!(text.ends_with(
        ";plan:limits,upcoming,expectedIncome,event,spendingCalendar,-installments,-selfEmployment,-monthRest,-subscriptions,-challenges"
    ));
    assert_eq!(OverviewLayout::decode(Some(&text)), Some(layout));
    assert_eq!(OverviewLayout::decode(Some(&OverviewLayout::standard().encode())), Some(OverviewLayout::standard()));
}

#[test]
fn aTextWithoutGroupsIsNoLayout() {
    assert_eq!(OverviewLayout::decode(None), None);
    for text in ["", "monthToDate,limits", "tomorrow:limits;;"] {
        assert_eq!(OverviewLayout::decode(Some(text)), None, "«{text}»");
    }
}

#[test]
fn aTextFromAnywhereReadsAsAWholeLayout() {
    let layout = decode(
        " plan : -limits, tilesOfTomorrow ,monthToDate,limits;tomorrow:iOwe;plan:event;analysis:-qualities,event",
    );
    assert!(is_whole(&layout));
    assert_eq!(layout.groups(), [Plan, Analysis, Money]);
    assert_eq!(layout.tiles(Plan)[..2], [Limits, MonthToDate]);
    assert!(layout.is_hidden(Limits));
    assert!(layout.is_hidden(Qualities));
    assert_eq!(layout.tiles(Analysis).first(), Some(&Qualities));
    assert_eq!(layout.group_of(Event), Analysis, "the first mention of a tile wins");
    assert_eq!(layout.group_of(IOwe), Money, "a tile of an unknown group goes to its own");
    assert!(!layout.is_hidden(IOwe));
    assert_eq!(layout.tiles(Money).last(), Some(&SavingsRate));
    assert!(!layout.tiles(Money).contains(&MonthToDate));
}

#[test]
fn aRepeatedTileKeepsTheVisibilityOfItsFirstMention() {
    let same = decode("money:monthToDate,-monthToDate;plan:limits");
    assert!(!same.is_hidden(MonthToDate), "the second mention hid the tile");
    assert_eq!(same.group_of(MonthToDate), Money);

    let across = decode("money:monthToDate;plan:-monthToDate,limits");
    assert!(!across.is_hidden(MonthToDate), "a mention in another group hid the tile");
    assert_eq!(across.group_of(MonthToDate), Money);

    let hidden_first = decode("money:-limits,monthToDate;plan:limits");
    assert!(hidden_first.is_hidden(Limits), "the second mention showed the tile");
    assert_eq!(hidden_first.group_of(Limits), Money);
    assert_eq!(OverviewLayout::decode(Some(&same.encode())), Some(same));
}

#[test]
fn aTextHidingEverythingShowsTheFirstTile() {
    let text = OverviewTileGroup::ALL
        .iter()
        .map(|&group| {
            let tiles: Vec<String> = OverviewTile::ALL
                .iter()
                .filter(|t| t.default_group() == group)
                .map(|t| format!("-{}", t.raw_value()))
                .collect();
            format!("{}:{}", group.raw_value(), tiles.join(","))
        })
        .collect::<Vec<_>>()
        .join(";");
    let layout = decode(&text);
    assert_eq!(layout.shown(), [MonthToDate]);
    assert_eq!(layout.hidden.len(), OverviewTile::ALL.len() - 1);
}

#[test]
fn hidingAndShowing() {
    let mut layout = OverviewLayout::standard();
    layout = layout.hiding(CanSave).unwrap();
    assert!(!layout.shown().contains(&CanSave));
    assert_eq!(layout.tiles(Money)[1], CanSave);
    assert_eq!(layout.hidden_in_order().first(), Some(&CanSave));
    let mut expected = unnamed_hidden();
    expected.insert(CanSave);
    assert_eq!(set(&layout.hidden_in_order()), expected);
    assert_eq!(layout.hiding(CanSave), None, "hidden already");
    assert_eq!(layout.showing(Limits), None, "shown already");
    layout = layout.showing(CanSave).unwrap();
    assert_eq!(layout, OverviewLayout::standard());

    let mut one = OverviewLayout::standard().showing_only(&[Event]);
    assert_eq!(one.shown(), [Event]);
    assert!(!one.can_hide(Event));
    assert_eq!(one.hiding(Event), None);
    one = one.showing(Capital).unwrap();
    assert!(one.can_hide(Event));
}

#[test]
fn showingOnlyAFlatList() {
    let layout = OverviewLayout::standard().showing_only(&[SpendingCalendar, Limits, MonthToDate]);
    assert!(is_whole(&layout));
    assert_eq!(layout.shown(), [MonthToDate, SpendingCalendar, Limits]);
    assert_eq!(layout.tiles(Plan)[..2], [SpendingCalendar, Limits]);
    assert_eq!(OverviewLayout::standard().showing_only(&[]), OverviewLayout::standard());
}

#[test]
fn movingATileBetweenGroups() {
    let layout = OverviewLayout::standard();
    let moved = layout.moving_to(Limits, Money, Some(1));
    assert!(is_whole(&moved));
    assert_eq!(moved.tiles(Money)[..3], [MonthToDate, Limits, CanSave]);
    assert!(!moved.tiles(Plan).contains(&Limits));
    let at_end = layout.moving_to(Limits, Analysis, None);
    assert_eq!(at_end.tiles(Analysis).last(), Some(&Limits));
    let in_place = layout.moving_to(MonthToDate, Money, Some(3));
    assert_eq!(in_place.tiles(Money)[..4], [CanSave, OwedToMe, MonthToDate, LastCount]);
    assert_eq!(layout.moving_to(MonthToDate, Money, Some(0)), layout);
    assert_eq!(layout.moving_to(MonthToDate, Money, Some(1)), layout);
}

#[test]
fn aHiddenTileMovedStaysHidden() {
    let layout = OverviewLayout::standard().hiding(Limits).unwrap();
    let moved = layout.moving_to(Limits, Money, Some(0));
    assert!(moved.is_hidden(Limits));
    assert_eq!(moved.group_of(Limits), Money);
}

#[test]
fn droppingATileOntoAnother() {
    let layout = OverviewLayout::standard();
    assert_eq!(layout.dropping(MonthToDate, OwedToMe).tiles(Money)[..3], [CanSave, OwedToMe, MonthToDate]);
    assert_eq!(layout.dropping(OwedToMe, MonthToDate).tiles(Money)[..3], [OwedToMe, MonthToDate, CanSave]);
    assert_eq!(layout.dropping(Limits, CanSave).tiles(Money)[..3], [MonthToDate, Limits, CanSave]);
    assert_eq!(layout.dropping(Limits, Limits), layout);
    for &tile in OverviewTile::ALL {
        for &target in OverviewTile::ALL {
            let dropped = layout.dropping(tile, target);
            assert!(is_whole(&dropped));
            if tile != target {
                assert_eq!(dropped.group_of(tile), layout.group_of(target));
                let position =
                    |l: &OverviewLayout, t: OverviewTile| l.tiles(l.group_of(t)).iter().position(|x| *x == t);
                assert_eq!(position(&dropped, tile), position(&layout, target), "{tile} onto {target}");
            }
        }
    }
}

#[test]
fn oneStepUpAndDown() {
    let layout = OverviewLayout::standard();
    let down = layout.moving_by(MonthToDate, 1, false).unwrap();
    assert_eq!(down.tiles(Money)[..2], [CanSave, MonthToDate]);
    let up = down.moving_by(MonthToDate, -1, false).unwrap();
    assert_eq!(up, layout);
    assert_eq!(layout.moving_by(MonthToDate, -1, true), None);
    assert_eq!(layout.moving_by(Cushion, 1, true), None);

    let hidden = layout.hiding(CanSave).unwrap();
    let skipping = hidden.moving_by(MonthToDate, 1, true).unwrap();
    assert_eq!(skipping.tiles(Money)[..3], [CanSave, OwedToMe, MonthToDate]);
    assert_eq!(hidden.neighbour(MonthToDate, 1, false), Some(CanSave));
}

#[test]
fn reorderingGroups() {
    let layout = OverviewLayout::standard();
    let up = layout.moving_group(Analysis, -1).unwrap();
    assert_eq!(up.groups(), [Money, Analysis, Plan]);
    assert_eq!(up.tiles(Analysis), layout.tiles(Analysis));
    assert_eq!(layout.moving_group(Money, -1), None);
    assert_eq!(layout.moving_group(Analysis, 1), None);
    assert_eq!(layout.dropping_group(Analysis, Money).groups(), [Analysis, Money, Plan]);
    assert_eq!(layout.dropping_group(Money, Analysis).groups(), [Plan, Analysis, Money]);
    assert_eq!(layout.dropping_group(Plan, Plan), layout);
}

#[test]
fn collapsedGroups() {
    assert_eq!(OverviewLayout::encode_collapsed(&BTreeSet::from([Analysis, Money])), "money,analysis");
    assert_eq!(OverviewLayout::decode_collapsed(Some("analysis, tomorrow,money")), BTreeSet::from([Analysis, Money]));
    assert!(OverviewLayout::decode_collapsed(None).is_empty());
    assert!(OverviewLayout::decode_collapsed(Some("")).is_empty());
}

#[test]
fn randomEditsKeepTheLayoutWhole() {
    let mut state: u64 = 0x6C61_796F;
    let mut next = |bound: usize| -> usize {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) % bound as u64) as usize
    };
    let tiles = OverviewTile::ALL;
    let groups = OverviewTileGroup::ALL;
    let mut layout = OverviewLayout::standard();
    for _ in 0..3_000 {
        let tile = tiles[next(tiles.len())];
        layout = match next(7) {
            0 => layout.hiding(tile).unwrap_or(layout),
            1 => layout.showing(tile).unwrap_or(layout),
            2 => {
                let group = groups[next(3)];
                let at = next(25) as i64 - 2;
                layout.moving_to(tile, group, Some(at))
            }
            3 => layout.dropping(tile, tiles[next(tiles.len())]),
            4 => {
                let step = if next(2) == 0 { -1 } else { 1 };
                let among = next(2) == 0;
                layout.moving_by(tile, step, among).unwrap_or(layout)
            }
            5 => {
                let (a, b) = (groups[next(3)], groups[next(3)]);
                layout.dropping_group(a, b)
            }
            _ => {
                let group = groups[next(3)];
                let step = if next(2) == 0 { -1 } else { 1 };
                layout.moving_group(group, step).unwrap_or(layout)
            }
        };
        assert!(is_whole(&layout));
        assert_eq!(OverviewLayout::decode(Some(&layout.encode())).as_ref(), Some(&layout));
    }
}
