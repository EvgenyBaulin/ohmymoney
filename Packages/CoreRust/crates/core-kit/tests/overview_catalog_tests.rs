//! Port of OverviewCatalogTests.swift.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_kit::model::{
    OverviewCatalog, OverviewFacts, OverviewFeature, OverviewLayout, OverviewTile, OverviewTileGroup, OverviewTiles,
};

use OverviewTile::*;

fn facts(features: &[OverviewFeature]) -> OverviewFacts {
    OverviewFacts { features: features.iter().copied().collect() }
}

fn everything() -> OverviewFacts {
    facts(OverviewFeature::ALL)
}

fn numbers(values: &[i64]) -> BTreeSet<i64> {
    values.iter().copied().collect()
}

#[test]
fn theCatalogHoldsTheFortyEightChosenAndTheSixKept() {
    let all: Vec<i64> = OverviewCatalog::items().iter().map(|i| i.number).collect();
    let unique = numbers(&all);
    assert_eq!(unique.len(), all.len());
    let chosen = numbers(&OverviewCatalog::CHOSEN_NUMBERS);
    assert_eq!(chosen.len(), 48);
    assert!(chosen.is_subset(&unique));
    let kept: BTreeSet<i64> = unique.difference(&chosen).copied().collect();
    let later = numbers(&OverviewCatalog::LATER_NUMBERS);
    assert_eq!(kept.difference(&later).copied().collect::<BTreeSet<_>>(), numbers(&[10, 11, 15, 17, 18, 24]));
    assert_eq!(later, numbers(&[101, 102, 103, 128, 129]));
    assert_eq!(all.len(), 59);
    assert_eq!(kept, numbers(&[10, 11, 15, 17, 18, 24, 101, 102, 103, 128, 129]));
}

#[test]
fn everyTileOfTheEnumIsInTheCatalogOnce() {
    for &tile in OverviewTile::ALL {
        assert_eq!(OverviewCatalog::items().iter().filter(|i| i.tile == Some(tile)).count(), 1, "{tile}");
    }
    assert_eq!(OverviewCatalog::built().len(), OverviewTile::ALL.len());
}

#[test]
fn theFirstTwentyFourKeepTheirNumbers() {
    let expected = [
        (1, MonthToDate),
        (2, CanSave),
        (3, BalanceForecast),
        (4, OwedToMe),
        (5, IOwe),
        (6, LastCount),
        (7, LastRecord),
        (8, LastCountAndRecord),
        (9, FreeMoney),
        (10, Capital),
        (11, Cushion),
        (12, Limits),
        (13, Upcoming),
        (14, ExpectedIncome),
        (15, Event),
        (16, SpendingCalendar),
        (17, Installments),
        (18, SelfEmployment),
        (19, TopCategories),
        (20, Qualities),
        (21, SpendingForecast),
        (22, IncomeForecast),
        (23, WorthALook),
        (24, CurrencyChart),
    ];
    for (number, tile) in expected {
        assert_eq!(OverviewCatalog::item_number(number).and_then(|i| i.tile), Some(tile), "{number}");
    }
}

#[test]
fn theTilesNotBuiltAreListedWithoutATile() {
    let stubs: Vec<i64> = OverviewCatalog::unbuilt().iter().map(|i| i.number).collect();
    assert_eq!(stubs, [38, 39, 40, 48, 51, 52, 55, 58, 62, 67, 68, 71]);
    for item in OverviewCatalog::unbuilt() {
        assert_eq!(item.tile, None);
        assert!(!item.is_available());
        assert_eq!(item.name_key(), format!("overview.tile.stub.{}", item.number));
    }
}

#[test]
fn aChartOrAListIsNeverCompact() {
    for item in OverviewCatalog::items().iter().filter(|i| i.is_wide) {
        assert!(!item.can_be_compact, "{}", item.number);
    }
    for tile in [WeekdaySpending, MonthlySpending, IncomeSources, TopPlaces] {
        assert!(OverviewCatalog::is_wide(tile));
        assert!(!OverviewCatalog::can_be_compact(tile));
    }
}

#[test]
fn theSevenSuggestedPairsAreCompactAndInOneGroup() {
    assert_eq!(OverviewCatalog::SUGGESTED_PAIRS.len(), 7);
    for pair in &OverviewCatalog::SUGGESTED_PAIRS {
        let a = OverviewCatalog::item_number(pair.first);
        let b = OverviewCatalog::item_number(pair.second);
        assert_eq!(a.as_ref().map(|i| i.can_be_compact), Some(true), "{}", pair.id());
        assert_eq!(b.as_ref().map(|i| i.can_be_compact), Some(true), "{}", pair.id());
        assert_eq!(a.map(|i| i.group), b.map(|i| i.group), "{}", pair.id());
    }
    // Two of them wait for tiles that are not built.
    let waiting: Vec<String> =
        OverviewCatalog::SUGGESTED_PAIRS.iter().filter(|p| p.tiles().is_none()).map(|p| p.id()).collect();
    assert_eq!(waiting, ["38+40", "13+51"]);
}

#[test]
fn aSuggestedPartnerIsFoundFromEitherSide() {
    assert_eq!(OverviewCatalog::suggested_partner(OwedToMe), Some(IOwe));
    assert_eq!(OverviewCatalog::suggested_partner(IOwe), Some(OwedToMe));
    assert_eq!(OverviewCatalog::suggested_partner(Backups), Some(Integrity));
    assert_eq!(OverviewCatalog::suggested_partner(TopCategories), None);
}

// A new person

#[test]
fn aNewPersonSeesTheTenTilesOfTheAnswerInTheirOrder() {
    let layout = OverviewLayout::first_run();
    assert_eq!(
        layout.shown(),
        [
            MonthToDate,
            FreeMoney,
            CanSave,
            BalanceForecast,
            Upcoming,
            Limits,
            MonthRest,
            TopCategories,
            Qualities,
            WorthALook
        ]
    );
    assert_eq!(layout.shown().len(), 10);
    assert_eq!(layout.groups(), [OverviewTileGroup::Money, OverviewTileGroup::Plan, OverviewTileGroup::Analysis]);
}

const WAITING: [OverviewTile; 6] = [OwedToMe, IOwe, ExpectedIncome, CurrencyBalances, SmallPurchases, RatesStatus];

#[test]
fn theTilesThatShowThemselvesWaitHiddenForTheirData() {
    let layout = OverviewLayout::first_run();
    for tile in WAITING {
        assert!(layout.is_hidden(tile));
        assert!(layout.shows_itself(tile));
    }
    // Nothing else waits.
    for &tile in OverviewTile::ALL.iter().filter(|t| !WAITING.contains(t)) {
        assert!(!layout.shows_itself(tile), "{tile}");
    }
}

#[test]
fn aSelfShowingTileAppearsWhenItsFunctionHasData() {
    let layout = OverviewLayout::first_run();
    let none = OverviewFacts::none();
    assert!(!layout.is_visible(OwedToMe, &none));
    assert!(layout.is_visible(OwedToMe, &facts(&[OverviewFeature::OwedToMe])));
    assert!(!layout.is_visible(IOwe, &facts(&[OverviewFeature::OwedToMe])));
    assert!(layout.is_visible(IOwe, &facts(&[OverviewFeature::IOwe])));
    assert!(layout.is_visible(ExpectedIncome, &facts(&[OverviewFeature::ExpectedIncome])));
    // Two tiles hang on more than one currency, one on the limit of a small purchase.
    let currencies = facts(&[OverviewFeature::MultiCurrency]);
    assert!(layout.is_visible(CurrencyBalances, &currencies));
    assert!(layout.is_visible(RatesStatus, &currencies));
    assert!(!layout.is_visible(SmallPurchases, &currencies));
    assert!(layout.is_visible(SmallPurchases, &facts(&[OverviewFeature::SmallLimit])));
    // The ten are visible whatever the facts say.
    for tile in layout.shown() {
        assert!(layout.is_visible(tile, &none));
    }
}

#[test]
fn aTileThatDoesNotShowItselfNeedsTheOwner() {
    let layout = OverviewLayout::first_run();
    assert!(layout.is_hidden(WeekdaySpending));
    assert!(!layout.is_visible(WeekdaySpending, &everything()));
    assert!(!layout.is_visible(SpendToday, &everything()));
    // Nor does a tile of a build before: hidden stays hidden.
    assert!(!layout.is_visible(Capital, &everything()));
}

#[test]
fn addingASelfShowingTileMakesItAlwaysShownAndHidingItKeepsItAway() {
    let layout = OverviewLayout::first_run().showing(OwedToMe).unwrap();
    assert!(!layout.shows_itself(OwedToMe));
    assert!(layout.is_visible(OwedToMe, &OverviewFacts::none()));

    let hidden = OverviewLayout::first_run().hiding(IOwe).unwrap();
    assert!(hidden.is_hidden(IOwe));
    assert!(!hidden.shows_itself(IOwe));
    assert!(!hidden.is_visible(IOwe, &facts(&[OverviewFeature::IOwe])));
}

#[test]
fn theAddMenuOffersWhatTheScreenDoesNotShow() {
    let offered = OverviewLayout::first_run().addable(&facts(&[OverviewFeature::OwedToMe]));
    assert!(!offered.contains(&OwedToMe));
    assert!(offered.contains(&IOwe));
    assert!(!offered.contains(&MonthToDate));
    assert_eq!(offered.len(), OverviewTile::ALL.len() - 10 - 1);
}

// An owner's choice

const STORED_BEFORE: &str =
    "money:monthToDate,-canSave,balanceForecast,owedToMe;plan:limits,upcoming;analysis:topCategories,qualities";

#[test]
fn aLayoutKeptBeforeShowsTheSameTilesNowAndHidesTheNewOnes() {
    let layout = OverviewLayout::decode(Some(STORED_BEFORE)).unwrap();
    // The tiles the text names come first in their groups, as written, canSave hidden.
    assert_eq!(layout.shown()[..3], [MonthToDate, BalanceForecast, OwedToMe]);
    assert!(layout.is_hidden(CanSave));
    assert!(layout.shown().contains(&Limits));
    // Every tile of the builds before that the text did not name is still shown, as ever.
    for &tile in OverviewTile::ALL.iter().filter(|t| t.is_shown_unnamed() && **t != CanSave) {
        assert!(layout.shown().contains(&tile), "{tile}");
    }
    for tile in [
        CurrencyBalances,
        SpendToday,
        WeekOverWeek,
        AverageDaily,
        MonthIncome,
        SavingsRate,
        MonthRest,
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
    ] {
        assert!(layout.is_hidden(tile), "{tile}");
        assert!(!layout.shows_itself(tile), "{tile}");
        assert!(!layout.is_visible(tile, &everything()));
    }
}

#[test]
fn theFlatListOfTheOldestBuildsShowsTheSameTilesAsBefore() {
    let layout = OverviewLayout::from_tiles(&OverviewTiles::STANDARD);
    // The old behaviour: the twelve first, every other tile of those builds after them; the
    // tiles of 2.0 are not among them.
    assert_eq!(layout.shown().len(), 22);
    for &tile in OverviewTile::ALL.iter().filter(|t| !t.is_shown_unnamed()) {
        assert!(layout.is_hidden(tile), "{tile}");
    }
}

#[test]
fn aLayoutWithoutTheNewPartsEncodesAsItAlwaysDid() {
    let layout = OverviewLayout::decode(Some(STORED_BEFORE)).unwrap();
    let text = layout.encode();
    assert!(!text.contains("compact"));
    assert!(!text.contains("pairs"));
    assert!(!text.contains("auto"));
    assert_eq!(OverviewLayout::decode(Some(&text)), Some(layout));
}

#[test]
fn theStandardLayoutIsStillTheOldOne() {
    assert_eq!(OverviewLayout::standard().shown().len(), 22);
    assert_ne!(OverviewLayout::standard(), OverviewLayout::first_run());
    assert!(OverviewLayout::standard().is_standard());
    assert!(!OverviewLayout::first_run().is_standard());
}
