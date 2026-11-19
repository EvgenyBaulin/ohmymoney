//! Port of CoreKit/Model/OverviewLayout.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// How Overview lays its tiles out: the three groups in the owner's order, every tile in one of
/// them in the owner's order, and which tiles are hidden. Every tile of the catalog is always in
/// the layout — a hidden one keeps its place in its group and comes back there when it is shown
/// again — and at least one tile is shown.
///
/// Kept as text (`encode`, `decode`) in the setting `overview.layout` and in the transfer
/// archive: `money:monthToDate,-limits,upcoming;plan:event;analysis:topCategories` — the groups
/// in their order, each with its tiles in theirs, a hidden tile marked by «-». Whatever the text
/// says — written by another build, carried from another Mac, edited by hand — it reads as a
/// layout the screen can show: unknown groups and tiles go, a group or a tile named twice keeps
/// its first place, a group not named comes after the named ones, a tile not named is put at
/// the end of its default group — shown, unless it waits to be added (`isShownUnnamed`) —, and a
/// text that hides every tile shows the first one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OverviewLayout {
    /// The groups in their order, each with every tile it holds.
    pub sections: Vec<OverviewSection>,
    /// The tiles the owner hid, and the self-showing ones waiting for their data (`auto`).
    pub hidden: BTreeSet<OverviewTile>,
    /// The tiles that are compact: one figure and a caption, two to a cell when paired.
    pub compact: BTreeSet<OverviewTile>,
    /// Who stands beside whom: every pair twice, once from each side. Both are compact, in one
    /// group, next to each other.
    pub partners: BTreeMap<OverviewTile, OverviewTile>,
    /// Hidden tiles that show themselves as soon as their function has data
    /// (`OverviewCatalogItem.showsItself`) — hidden for an older build, which does not know them.
    /// A tile the owner hides or adds by hand leaves this set.
    pub auto: BTreeSet<OverviewTile>,
}

/// One group and its tiles, the hidden ones among them.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OverviewSection {
    pub group: OverviewTileGroup,
    pub tiles: Vec<OverviewTile>,
}

impl Default for OverviewSection {
    fn default() -> Self {
        OverviewSection { group: Default::default(), tiles: Default::default() }
    }
}

/// A place in a group of Overview: one tile, or two compact tiles side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cell {
    Single(OverviewTile),
    Pair(OverviewTile, OverviewTile),
}

impl Cell {
    pub fn tiles(&self) -> Vec<OverviewTile> {
        match self {
            Self::Single(tile) => vec![*tile],
            Self::Pair(a, b) => vec![*a, *b],
        }
    }
}

impl OverviewSection {
    pub fn new(group: OverviewTileGroup, tiles: Vec<OverviewTile>) -> Self {
        OverviewSection { group, tiles }
    }
}

const COMPACT_PART: &str = "compact";
const PAIRS_PART: &str = "pairs";
const AUTO_PART: &str = "auto";

fn all_tiles() -> BTreeSet<OverviewTile> {
    OverviewTile::ALL.iter().copied().collect()
}

impl Default for OverviewLayout {
    fn default() -> Self {
        Self::standard()
    }
}

impl OverviewLayout {
    /// A layout made whole: every group once, every tile once, the tiles a layout does not name
    /// placed at the end of their own group, sizes and pairs that cannot be dropped.
    pub fn new(
        sections: Vec<OverviewSection>,
        hidden: BTreeSet<OverviewTile>,
        compact: BTreeSet<OverviewTile>,
        partners: BTreeMap<OverviewTile, OverviewTile>,
        auto: BTreeSet<OverviewTile>,
    ) -> Self {
        let mut layout = OverviewLayout { sections, hidden, compact, partners, auto };
        layout.normalize();
        layout
    }

    fn rebuilt(&self, sections: Vec<OverviewSection>, hidden: Option<BTreeSet<OverviewTile>>) -> Self {
        Self::new(
            sections,
            hidden.unwrap_or_else(|| self.hidden.clone()),
            self.compact.clone(),
            self.partners.clone(),
            self.auto.clone(),
        )
    }

    /// The layout of a flat list of tiles: each in its own group, in the order of the list.
    pub fn from_tiles(tiles: &[OverviewTile]) -> Self {
        let mut ordered: Vec<OverviewTile> = Vec::new();
        for tile in tiles.iter().chain(OverviewTile::ALL.iter()) {
            if !ordered.contains(tile) {
                ordered.push(*tile);
            }
        }
        let sections = OverviewTileGroup::ALL
            .iter()
            .map(|group| {
                OverviewSection::new(*group, ordered.iter().copied().filter(|t| t.default_group() == *group).collect())
            })
            .collect();
        let hidden =
            OverviewTile::ALL.iter().copied().filter(|t| !t.is_shown_unnamed() && !tiles.contains(t)).collect();
        Self::new(sections, hidden, BTreeSet::new(), BTreeMap::new(), BTreeSet::new())
    }

    pub fn standard() -> Self {
        Self::from_tiles(&OverviewTiles::STANDARD)
    }

    /// What a new install starts with: the tiles of the first run, the rest hidden, those that
    /// show themselves waiting to.
    pub fn first_run() -> Self {
        let chosen = OverviewCatalog::FIRST_RUN_TILES;
        let sections = OverviewTileGroup::ALL
            .iter()
            .map(|group| {
                let mut tiles: Vec<OverviewTile> =
                    chosen.iter().copied().filter(|t| t.default_group() == *group).collect();
                let rest: Vec<OverviewTile> = OverviewTile::ALL
                    .iter()
                    .copied()
                    .filter(|t| t.default_group() == *group && !tiles.contains(t))
                    .collect();
                tiles.extend(rest);
                OverviewSection::new(*group, tiles)
            })
            .collect();
        let chosen_set: BTreeSet<OverviewTile> = chosen.iter().copied().collect();
        Self::new(
            sections,
            all_tiles().difference(&chosen_set).copied().collect(),
            BTreeSet::new(),
            BTreeMap::new(),
            OverviewTile::ALL.iter().copied().filter(|t| OverviewCatalog::shows_itself(*t)).collect(),
        )
    }

    /// The layout of the Mac: money, plan and analysis with their own first tiles.
    pub fn mac_default() -> Self {
        use OverviewTile as T;
        let sections = [
            (OverviewTileGroup::Money, vec![T::MonthToDate, T::FreeMoney, T::CanSave, T::OwedToMe, T::IOwe]),
            (OverviewTileGroup::Plan, vec![T::Upcoming, T::Limits, T::MonthRest]),
            (OverviewTileGroup::Analysis, vec![T::TopCategories, T::Qualities]),
        ];
        let chosen: BTreeSet<OverviewTile> = sections.iter().flat_map(|s| s.1.iter().copied()).collect();
        let whole = sections
            .iter()
            .map(|(group, tiles)| {
                let mut all = tiles.clone();
                all.extend(
                    OverviewTile::ALL.iter().copied().filter(|t| t.default_group() == *group && !chosen.contains(t)),
                );
                OverviewSection::new(*group, all)
            })
            .collect();
        Self::new(
            whole,
            all_tiles().difference(&chosen).copied().collect(),
            BTreeSet::new(),
            BTreeMap::from([(T::OwedToMe, T::IOwe), (T::IOwe, T::OwedToMe)]),
            BTreeSet::new(),
        )
    }

    pub fn is_standard(&self) -> bool {
        *self == Self::standard()
    }

    pub fn groups(&self) -> Vec<OverviewTileGroup> {
        self.sections.iter().map(|s| s.group).collect()
    }

    pub fn tiles(&self, group: OverviewTileGroup) -> Vec<OverviewTile> {
        self.sections.iter().find(|s| s.group == group).map(|s| s.tiles.clone()).unwrap_or_default()
    }

    pub fn shown_tiles(&self, group: OverviewTileGroup) -> Vec<OverviewTile> {
        self.tiles(group).into_iter().filter(|t| !self.hidden.contains(t)).collect()
    }

    pub fn shown(&self) -> Vec<OverviewTile> {
        self.sections.iter().flat_map(|s| s.tiles.iter().copied().filter(|t| !self.hidden.contains(t))).collect()
    }

    pub fn hidden_in_order(&self) -> Vec<OverviewTile> {
        self.sections.iter().flat_map(|s| s.tiles.iter().copied().filter(|t| self.hidden.contains(t))).collect()
    }

    pub fn group_of(&self, tile: OverviewTile) -> OverviewTileGroup {
        self.sections.iter().find(|s| s.tiles.contains(&tile)).map(|s| s.group).unwrap_or_else(|| tile.default_group())
    }

    pub fn is_hidden(&self, tile: OverviewTile) -> bool {
        self.hidden.contains(&tile)
    }

    /// A tile is on the screen when it is not hidden, or when it shows itself and has something
    /// to show.
    pub fn is_visible(&self, tile: OverviewTile, facts: &OverviewFacts) -> bool {
        if !self.hidden.contains(&tile) {
            return true;
        }
        self.auto.contains(&tile) && OverviewCatalog::item_of(tile).is_some_and(|item| item.is_visible_by_itself(facts))
    }

    pub fn visible_tiles(&self, group: OverviewTileGroup, facts: &OverviewFacts) -> Vec<OverviewTile> {
        self.tiles(group).into_iter().filter(|t| self.is_visible(*t, facts)).collect()
    }

    pub fn addable(&self, facts: &OverviewFacts) -> Vec<OverviewTile> {
        self.sections.iter().flat_map(|s| s.tiles.iter().copied().filter(|t| !self.is_visible(*t, facts))).collect()
    }

    pub fn shows_itself(&self, tile: OverviewTile) -> bool {
        self.auto.contains(&tile)
    }

    pub fn is_compact(&self, tile: OverviewTile) -> bool {
        self.compact.contains(&tile)
    }

    pub fn partner(&self, tile: OverviewTile) -> Option<OverviewTile> {
        self.partners.get(&tile).copied()
    }

    pub fn setting_compact(&self, tile: OverviewTile, make_compact: bool) -> Option<Self> {
        if make_compact {
            if !OverviewCatalog::can_be_compact(tile) {
                return None;
            }
            if self.compact.contains(&tile) {
                return Some(self.clone());
            }
            let mut layout = self.clone();
            layout.compact.insert(tile);
            return Some(layout);
        }
        if !self.compact.contains(&tile) {
            return Some(self.clone());
        }
        Some(self.unpairing(tile))
    }

    /// Two compact tiles side by side as one pair; `None` when they cannot be one.
    pub fn pairing(&self, tile: OverviewTile, target: OverviewTile) -> Option<Self> {
        if tile == target || !OverviewCatalog::can_be_compact(tile) || !OverviewCatalog::can_be_compact(target) {
            return None;
        }
        let mut layout = self.clone();
        layout.compact.extend([tile, target]);
        layout.unlink(tile);
        layout.unlink(target);
        let group = layout.group_of(target);
        let at = layout.tiles(group).iter().position(|t| *t == target).unwrap_or(0) as i64;
        layout = layout.moving_to(tile, group, Some(at + 1));
        layout.compact.extend([tile, target]);
        layout.partners.insert(tile, target);
        layout.partners.insert(target, tile);
        layout.normalize();
        (layout.partners.get(&tile) == Some(&target)).then_some(layout)
    }

    pub fn unpairing(&self, tile: OverviewTile) -> Self {
        let mut layout = self.clone();
        let other = layout.partners.get(&tile).copied();
        layout.unlink(tile);
        layout.compact.remove(&tile);
        if let Some(other) = other {
            layout.compact.remove(&other);
        }
        layout.normalize();
        layout
    }

    fn unlink(&mut self, tile: OverviewTile) {
        if let Some(other) = self.partners.get(&tile).copied() {
            self.partners.remove(&other);
        }
        self.partners.remove(&tile);
    }

    pub fn cells(&self, group: OverviewTileGroup, facts: &OverviewFacts) -> Vec<Cell> {
        let mut cells = Vec::new();
        let mut taken: BTreeSet<OverviewTile> = BTreeSet::new();
        for tile in self.visible_tiles(group, facts) {
            if taken.contains(&tile) {
                continue;
            }
            taken.insert(tile);
            match self.partners.get(&tile).copied() {
                Some(other) if self.is_visible(other, facts) && !taken.contains(&other) => {
                    taken.insert(other);
                    cells.push(Cell::Pair(tile, other));
                }
                _ => cells.push(Cell::Single(tile)),
            }
        }
        cells
    }

    pub fn can_hide(&self, tile: OverviewTile) -> bool {
        if self.auto.contains(&tile) {
            return true;
        }
        !self.hidden.contains(&tile) && self.shown().len() > 1
    }

    pub fn hiding(&self, tile: OverviewTile) -> Option<Self> {
        if !self.can_hide(tile) {
            return None;
        }
        let mut layout = self.clone();
        layout.hidden.insert(tile);
        layout.auto.remove(&tile);
        Some(layout)
    }

    pub fn showing(&self, tile: OverviewTile) -> Option<Self> {
        if !self.hidden.contains(&tile) {
            return None;
        }
        let mut layout = self.clone();
        layout.hidden.remove(&tile);
        layout.auto.remove(&tile);
        Some(layout)
    }

    /// Only `tiles` shown, first in their groups, in the order given.
    pub fn showing_only(&self, tiles: &[OverviewTile]) -> Self {
        let mut listed: Vec<OverviewTile> = Vec::new();
        for tile in tiles {
            if !listed.contains(tile) {
                listed.push(*tile);
            }
        }
        if listed.is_empty() {
            return self.clone();
        }
        let sections = self
            .sections
            .iter()
            .map(|section| {
                let mut all: Vec<OverviewTile> = listed.iter().copied().filter(|t| section.tiles.contains(t)).collect();
                all.extend(section.tiles.iter().copied().filter(|t| !listed.contains(t)));
                OverviewSection::new(section.group, all)
            })
            .collect();
        let listed_set: BTreeSet<OverviewTile> = listed.iter().copied().collect();
        self.rebuilt(sections, Some(all_tiles().difference(&listed_set).copied().collect()))
    }

    /// The tile moved to `group`, before position `index` there (the end without one).
    pub fn moving_to(&self, tile: OverviewTile, group: OverviewTileGroup, index: Option<i64>) -> Self {
        let Some(mut target) = self.sections.iter().position(|s| s.group == group) else { return self.clone() };
        let mut sections = self.sections.clone();
        let length = sections[target].tiles.len() as i64;
        let mut position = index.map(|i| i.clamp(0, length));
        if let (Some(from), Some(wanted)) = (sections[target].tiles.iter().position(|t| *t == tile), position)
            && (from as i64) < wanted
        {
            position = Some(wanted - 1);
        }
        for section in sections.iter_mut() {
            section.tiles.retain(|t| *t != tile);
        }
        target = sections.iter().position(|s| s.group == group).unwrap_or(target);
        let length = sections[target].tiles.len() as i64;
        let at = position.unwrap_or(length).min(length);
        sections[target].tiles.insert(at as usize, tile);
        self.rebuilt(sections, None)
    }

    /// The tile dropped on another: next to it, or paired with it when both are compact.
    pub fn dropping(&self, tile: OverviewTile, target: OverviewTile) -> Self {
        if tile == target {
            return self.clone();
        }
        if self.compact.contains(&tile)
            && self.compact.contains(&target)
            && let Some(paired) = self.pairing(tile, target)
        {
            return paired;
        }
        let group = self.group_of(target);
        let tiles = self.tiles(group);
        let Some(to) = tiles.iter().position(|t| *t == target) else { return self.clone() };
        if let Some(from) = tiles.iter().position(|t| *t == tile)
            && from < to
        {
            return self.moving_to(tile, group, Some(to as i64 + 1));
        }
        self.moving_to(tile, group, Some(to as i64))
    }

    pub fn neighbour(&self, tile: OverviewTile, step: i64, among_shown: bool) -> Option<OverviewTile> {
        let tiles = self.tiles(self.group_of(tile));
        if step == 0 {
            return None;
        }
        let mut index = tiles.iter().position(|t| *t == tile)? as i64;
        let direction = if step < 0 { -1 } else { 1 };
        loop {
            index += direction;
            if index < 0 || index >= tiles.len() as i64 {
                return None;
            }
            if !(among_shown && self.hidden.contains(&tiles[index as usize])) {
                return Some(tiles[index as usize]);
            }
        }
    }

    pub fn moving_by(&self, tile: OverviewTile, step: i64, among_shown: bool) -> Option<Self> {
        let neighbour = self.neighbour(tile, step, among_shown)?;
        let group = self.group_of(tile);
        let at = self.tiles(group).iter().position(|t| *t == neighbour)? as i64;
        Some(self.moving_to(tile, group, Some(if step < 0 { at } else { at + 1 })))
    }

    pub fn moving_group(&self, group: OverviewTileGroup, step: i64) -> Option<Self> {
        let from = self.groups().iter().position(|g| *g == group)? as i64;
        let to = from + if step < 0 { -1 } else { 1 };
        if step == 0 || to < 0 || to >= self.sections.len() as i64 {
            return None;
        }
        let mut sections = self.sections.clone();
        sections.swap(from as usize, to as usize);
        Some(self.rebuilt(sections, None))
    }

    pub fn dropping_group(&self, group: OverviewTileGroup, target: OverviewTileGroup) -> Self {
        let groups = self.groups();
        let (Some(from), Some(to)) =
            (groups.iter().position(|g| *g == group), groups.iter().position(|g| *g == target))
        else {
            return self.clone();
        };
        if group == target {
            return self.clone();
        }
        let mut sections = self.sections.clone();
        let section = sections.remove(from);
        sections.insert(to, section);
        self.rebuilt(sections, None)
    }

    /// The layout as the settings keep it:
    /// `money:monthToDate,-capital;plan:…;compact:…;pairs:a+b;auto:…`.
    pub fn encode(&self) -> String {
        let mut parts: Vec<String> = self
            .sections
            .iter()
            .map(|section| {
                let tiles: Vec<String> = section
                    .tiles
                    .iter()
                    .map(|t| format!("{}{}", if self.hidden.contains(t) { "-" } else { "" }, t.raw_value()))
                    .collect();
                format!("{}:{}", section.group.raw_value(), tiles.join(","))
            })
            .collect();
        let order: Vec<OverviewTile> = self.sections.iter().flat_map(|s| s.tiles.iter().copied()).collect();
        let single: Vec<&str> = order
            .iter()
            .filter(|t| self.compact.contains(t) && !self.partners.contains_key(t))
            .map(|t| t.raw_value())
            .collect();
        if !single.is_empty() {
            parts.push(format!("{COMPACT_PART}:{}", single.join(",")));
        }
        let mut pairs: Vec<String> = Vec::new();
        let mut seen: BTreeSet<OverviewTile> = BTreeSet::new();
        for tile in &order {
            if seen.contains(tile) {
                continue;
            }
            let Some(other) = self.partners.get(tile) else { continue };
            seen.extend([*tile, *other]);
            pairs.push(format!("{}+{}", tile.raw_value(), other.raw_value()));
        }
        if !pairs.is_empty() {
            parts.push(format!("{PAIRS_PART}:{}", pairs.join(",")));
        }
        let waiting: Vec<&str> = order.iter().filter(|t| self.auto.contains(t)).map(|t| t.raw_value()).collect();
        if !waiting.is_empty() {
            parts.push(format!("{AUTO_PART}:{}", waiting.join(",")));
        }
        parts.join(";")
    }

    pub fn decode(stored: Option<&str>) -> Option<Self> {
        let stored = stored?;
        let mut sections: Vec<OverviewSection> = Vec::new();
        let mut hidden = BTreeSet::new();
        // A tile named again — in its group or another — is passed over whole: the first
        // mention gives both its place and whether it is hidden.
        let mut named = BTreeSet::new();
        let mut compact = BTreeSet::new();
        let mut partners: BTreeMap<OverviewTile, OverviewTile> = BTreeMap::new();
        let mut auto = BTreeSet::new();
        for part in stored.split(';').filter(|p| !p.is_empty()) {
            let (head_raw, tail) = match part.split_once(':') {
                Some((head, tail)) => (head, Some(tail)),
                None => (part, None),
            };
            let head = text::trimmed_spaces(head_raw);
            let words: Vec<&str> = tail.map(|t| t.split(',').filter(|w| !w.is_empty()).collect()).unwrap_or_default();
            if [COMPACT_PART, PAIRS_PART, AUTO_PART].contains(&head) {
                for word in words {
                    let names: Vec<Option<OverviewTile>> = word
                        .split('+')
                        .filter(|n| !n.is_empty())
                        .map(|n| OverviewTile::from_raw_value(text::trimmed_spaces(n)))
                        .collect();
                    match head {
                        COMPACT_PART => {
                            if let Some(Some(tile)) = names.first() {
                                compact.insert(*tile);
                            }
                        }
                        AUTO_PART => {
                            if let Some(Some(tile)) = names.first() {
                                auto.insert(*tile);
                            }
                        }
                        _ => {
                            if names.len() == 2
                                && let (Some(a), Some(b)) = (names[0], names[1])
                                && a != b
                                && !partners.contains_key(&a)
                                && !partners.contains_key(&b)
                            {
                                partners.insert(a, b);
                                partners.insert(b, a);
                            }
                        }
                    }
                }
                continue;
            }
            let Some(group) = OverviewTileGroup::from_raw_value(head) else { continue };
            if sections.iter().any(|s| s.group == group) {
                continue;
            }
            let mut tiles = Vec::new();
            for word in words {
                let mut name = text::trimmed_spaces(word);
                let is_hidden = name.starts_with('-');
                if is_hidden {
                    name = &name[1..];
                }
                let Some(tile) = OverviewTile::from_raw_value(text::trimmed_spaces(name)) else { continue };
                if !named.insert(tile) {
                    continue;
                }
                tiles.push(tile);
                if is_hidden {
                    hidden.insert(tile);
                }
            }
            sections.push(OverviewSection::new(group, tiles));
        }
        if sections.is_empty() {
            return None;
        }
        Some(Self::new(sections, hidden, compact, partners, auto))
    }

    fn normalize(&mut self) {
        let mut seen_groups: BTreeSet<OverviewTileGroup> = BTreeSet::new();
        let mut seen_tiles: BTreeSet<OverviewTile> = BTreeSet::new();
        let mut whole: Vec<OverviewSection> = Vec::new();
        for section in &self.sections {
            if seen_groups.contains(&section.group) {
                continue;
            }
            seen_groups.insert(section.group);
            let mut tiles = Vec::new();
            for tile in &section.tiles {
                if seen_tiles.insert(*tile) {
                    tiles.push(*tile);
                }
            }
            whole.push(OverviewSection::new(section.group, tiles));
        }
        for group in OverviewTileGroup::ALL {
            if !seen_groups.contains(group) {
                whole.push(OverviewSection::new(*group, Vec::new()));
            }
        }
        let mut placed_late: BTreeSet<OverviewTile> = BTreeSet::new();
        for tile in OverviewTile::ALL {
            if seen_tiles.contains(tile) {
                continue;
            }
            if let Some(index) = whole.iter().position(|s| s.group == tile.default_group()) {
                whole[index].tiles.push(*tile);
                placed_late.insert(*tile);
            }
        }
        self.sections = whole;
        let kept: BTreeSet<OverviewTile> =
            self.hidden.intersection(&seen_tiles).copied().filter(|t| !placed_late.contains(t)).collect();
        self.hidden = kept.into_iter().chain(placed_late.iter().copied().filter(|t| !t.is_shown_unnamed())).collect();
        if self.shown().is_empty()
            && let Some(first) = self.sections.iter().flat_map(|s| s.tiles.iter()).next().copied()
        {
            self.hidden.remove(&first);
        }
        self.normalize_sizes();
    }

    fn normalize_sizes(&mut self) {
        self.compact.retain(|t| OverviewCatalog::can_be_compact(*t));
        let mut kept: BTreeMap<OverviewTile, OverviewTile> = BTreeMap::new();
        for section in &self.sections {
            for pair in section.tiles.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if self.partners.get(&a) == Some(&b)
                    && self.partners.get(&b) == Some(&a)
                    && OverviewCatalog::can_be_compact(a)
                    && OverviewCatalog::can_be_compact(b)
                    && !kept.contains_key(&a)
                    && !kept.contains_key(&b)
                {
                    kept.insert(a, b);
                    kept.insert(b, a);
                }
            }
        }
        self.compact.extend(kept.keys().copied());
        self.partners = kept;
        let hidden = self.hidden.clone();
        self.auto.retain(|t| hidden.contains(t) && OverviewCatalog::shows_itself(*t));
    }

    pub fn encode_collapsed(groups: &BTreeSet<OverviewTileGroup>) -> String {
        OverviewTileGroup::ALL
            .iter()
            .filter(|g| groups.contains(g))
            .map(|g| g.raw_value())
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn decode_collapsed(stored: Option<&str>) -> BTreeSet<OverviewTileGroup> {
        let Some(stored) = stored else { return BTreeSet::new() };
        stored
            .split(',')
            .filter(|p| !p.is_empty())
            .filter_map(|p| OverviewTileGroup::from_raw_value(text::trimmed_spaces(p)))
            .collect()
    }
}
