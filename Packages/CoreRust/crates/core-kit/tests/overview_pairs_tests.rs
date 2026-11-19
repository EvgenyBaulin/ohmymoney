//! Port of OverviewPairsTests.swift — compact tiles and pairs.
#![allow(non_snake_case)]

use core_kit::model::{Cell, OverviewCatalog, OverviewFacts, OverviewLayout, OverviewTile, OverviewTileGroup};

use OverviewTile::*;
use OverviewTileGroup::Money;

/// Every tile shown, so the pairs are seen without any facts.
fn shown_all() -> OverviewLayout {
    OverviewLayout::standard()
}

fn cell_tiles(cells: &[Cell]) -> Vec<OverviewTile> {
    cells.iter().flat_map(|c| c.tiles()).collect()
}

/// The parts of a text an older build knows: the groups.
fn groups_only(text: &str) -> String {
    text.split(';')
        .filter(|part| OverviewTileGroup::from_raw_value(part.split(':').next().unwrap_or_default()).is_some())
        .collect::<Vec<_>>()
        .join(";")
}

#[test]
fn onlyATileThatCanBeCompactBecomesOne() {
    let layout = shown_all();
    let compact = layout.setting_compact(OwedToMe, true).unwrap();
    assert!(compact.is_compact(OwedToMe));
    assert_eq!(layout.setting_compact(TopCategories, true), None);
    assert_eq!(layout.setting_compact(WeekdaySpending, true), None);
}

#[test]
fn aCompactTileDroppedOnAnotherMakesAPairNextToIt() {
    let mut layout = shown_all();
    layout = layout.setting_compact(OwedToMe, true).unwrap();
    layout = layout.setting_compact(IOwe, true).unwrap();
    layout = layout.dropping(IOwe, OwedToMe);
    assert_eq!(layout.partner(OwedToMe), Some(IOwe));
    assert_eq!(layout.partner(IOwe), Some(OwedToMe));
    let tiles = layout.tiles(Money);
    let first = tiles.iter().position(|t| *t == OwedToMe).unwrap();
    assert_eq!(tiles[first + 1], IOwe);
}

#[test]
fn aPairIsOneCellOfTheGrid() {
    let layout = shown_all().pairing(IOwe, OwedToMe).unwrap();
    let cells = layout.cells(Money, &OverviewFacts::none());
    assert!(cells.contains(&Cell::Pair(OwedToMe, IOwe)));
    assert_eq!(cell_tiles(&cells).len(), layout.visible_tiles(Money, &OverviewFacts::none()).len());
    // Both are compact because they are a pair.
    assert!(layout.is_compact(OwedToMe));
    assert!(layout.is_compact(IOwe));
}

#[test]
fn aTileThatCannotBeCompactCannotBePaired() {
    let layout = shown_all();
    assert_eq!(layout.pairing(TopCategories, Qualities), None);
    assert_eq!(layout.pairing(OwedToMe, SpendingCalendar), None);
    assert_eq!(layout.pairing(OwedToMe, OwedToMe), None);
}

#[test]
fn unpairingReturnsBothToRegular() {
    let layout = shown_all().pairing(IOwe, OwedToMe).unwrap().unpairing(OwedToMe);
    assert_eq!(layout.partner(OwedToMe), None);
    assert_eq!(layout.partner(IOwe), None);
    assert!(!layout.is_compact(OwedToMe));
    assert!(!layout.is_compact(IOwe));
    // Taken apart from either side.
    let again = shown_all().pairing(IOwe, OwedToMe).unwrap().unpairing(IOwe);
    assert!(!again.is_compact(OwedToMe));
}

#[test]
fn makingATileRegularPartsItsPair() {
    let layout = shown_all().pairing(IOwe, OwedToMe).unwrap().setting_compact(IOwe, false).unwrap();
    assert_eq!(layout.partner(OwedToMe), None);
    assert!(!layout.is_compact(OwedToMe));
}

#[test]
fn aTileTakenFromItsPairLeavesThePairApart() {
    // Dragged onto a regular tile elsewhere: no longer beside its partner.
    let layout = shown_all().pairing(IOwe, OwedToMe).unwrap().dropping(IOwe, Capital);
    assert_eq!(layout.partner(OwedToMe), None);
    assert_eq!(layout.partner(IOwe), None);
}

#[test]
fn aTileInAPairCanBePairedAgainAndLeavesTheOldPartnerCompact() {
    let mut layout = shown_all().pairing(IOwe, OwedToMe).unwrap();
    layout = layout.setting_compact(LastCount, true).unwrap();
    layout = layout.pairing(LastCount, IOwe).unwrap();
    assert_eq!(layout.partner(IOwe), Some(LastCount));
    assert_eq!(layout.partner(OwedToMe), None);
    assert!(layout.is_compact(OwedToMe));
}

#[test]
fn aPairWithAHiddenMemberLeavesTheOtherAlone() {
    let mut layout = shown_all().pairing(IOwe, OwedToMe).unwrap();
    layout = layout.hiding(IOwe).unwrap();
    let cells = layout.cells(Money, &OverviewFacts::none());
    assert!(cells.contains(&Cell::Single(OwedToMe)));
    assert!(!cell_tiles(&cells).contains(&IOwe));
    // Shown again, the pair is back.
    layout = layout.showing(IOwe).unwrap();
    assert!(layout.cells(Money, &OverviewFacts::none()).contains(&Cell::Pair(OwedToMe, IOwe)));
}

#[test]
fn theSuggestedPairsCanBeMadeFromTheCatalog() {
    let mut layout = shown_all();
    for suggestion in &OverviewCatalog::SUGGESTED_PAIRS {
        let Some((a, b)) = suggestion.tiles() else { continue };
        layout = layout.pairing(a, b).unwrap_or_else(|| panic!("{}", suggestion.id()));
        assert_eq!(layout.partner(a), Some(b));
    }
}

// Kept in the setting

#[test]
fn sizesPairsAndWaitingTilesRoundTripThroughTheText() {
    let mut layout = OverviewLayout::first_run();
    layout = layout.pairing(Backups, Integrity).unwrap();
    layout = layout.showing(Backups).unwrap();
    layout = layout.showing(Integrity).unwrap();
    layout = layout.setting_compact(SpendToday, true).unwrap();
    let text = layout.encode();
    assert!(text.contains("pairs:"));
    assert!(text.contains("compact:"));
    assert!(text.contains("auto:"));
    let read = OverviewLayout::decode(Some(&text)).unwrap();
    assert_eq!(read, layout);
    assert_eq!(read.partner(Backups), Some(Integrity));
    assert!(read.is_compact(SpendToday));
    assert!(read.shows_itself(OwedToMe));
}

#[test]
fn aBuildThatKnowsNoPairsReadsTheGroupsAsBefore() {
    let mut layout = shown_all().pairing(IOwe, OwedToMe).unwrap();
    layout = layout.setting_compact(LastCount, true).unwrap();
    let text = layout.encode();
    // What an older build sees: the parts it does not know are skipped, the groups stay. The
    // tile lists name every tile plainly, with no mark inside a tile's name.
    let old = groups_only(&text);
    for part in old.split(';') {
        assert!(!part.contains('+'));
        assert!(!part.contains('?'));
    }
    let older = OverviewLayout::decode(Some(&old)).unwrap();
    assert_eq!(older.shown(), layout.shown());
    assert_eq!(older.groups(), layout.groups());
    for group in layout.groups() {
        assert_eq!(older.tiles(group), layout.tiles(group));
    }
}

#[test]
fn aSelfShowingTileIsHiddenForABuildThatDoesNotKnowIt() {
    let older = OverviewLayout::decode(Some(&groups_only(&OverviewLayout::first_run().encode()))).unwrap();
    assert!(older.is_hidden(OwedToMe));
    assert_eq!(older.shown(), OverviewLayout::first_run().shown());
}

#[test]
fn damagedPartsAreMadeWhole() {
    let text = "money:monthToDate,owedToMe,iOwe;pairs:owedToMe+iOwe,owedToMe+topCategories,nonsense+iOwe,\
                monthToDate+owedToMe;compact:topCategories,unknown,lastCount;auto:capital,iOwe";
    let layout = OverviewLayout::decode(Some(text)).unwrap();
    // The first pair holds; the rest name a tile twice, a tile that cannot be compact or none.
    assert_eq!(layout.partner(OwedToMe), Some(IOwe));
    assert_eq!(layout.partner(MonthToDate), None);
    assert!(!layout.is_compact(TopCategories));
    assert!(layout.is_compact(LastCount));
    // A tile that is shown does not wait; one that does not show itself never does.
    assert!(!layout.shows_itself(IOwe));
    assert!(!layout.shows_itself(Capital));
}

#[test]
fn aPairWhoseMembersAreNotNeighboursIsDropped() {
    let layout = OverviewLayout::decode(Some("money:owedToMe,monthToDate,iOwe;pairs:owedToMe+iOwe")).unwrap();
    assert_eq!(layout.partner(OwedToMe), None);
}

#[test]
fn showingOnlyKeepsTheSizesAndTheWaitingTiles() {
    let layout = OverviewLayout::first_run().setting_compact(SpendToday, true).unwrap();
    let mut wanted = layout.shown();
    wanted.push(SpendToday);
    let chosen = layout.showing_only(&wanted);
    assert!(chosen.is_compact(SpendToday));
    assert!(chosen.shows_itself(OwedToMe));
}
