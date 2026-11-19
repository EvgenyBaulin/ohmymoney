//! What the owner told the starter set, as the tutorial reads it.

use std::collections::BTreeSet;

/// A way of living as the starter set asks it. The raw values are the starter set's own, so the
/// app hands its choice over by name; a name the guide does not know is left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GuideLifestyle {
    Student,
    Working,
    Freelance,
    Family,
    Alone,
    Partner,
    Kids,
}

impl GuideLifestyle {
    pub const ALL_CASES: [GuideLifestyle; 7] = [
        GuideLifestyle::Student,
        GuideLifestyle::Working,
        GuideLifestyle::Freelance,
        GuideLifestyle::Family,
        GuideLifestyle::Alone,
        GuideLifestyle::Partner,
        GuideLifestyle::Kids,
    ];

    pub fn raw_value(self) -> &'static str {
        match self {
            GuideLifestyle::Student => "student",
            GuideLifestyle::Working => "working",
            GuideLifestyle::Freelance => "freelance",
            GuideLifestyle::Family => "family",
            GuideLifestyle::Alone => "alone",
            GuideLifestyle::Partner => "partner",
            GuideLifestyle::Kids => "kids",
        }
    }

    pub fn from_raw(name: &str) -> Option<GuideLifestyle> {
        Self::ALL_CASES.into_iter().find(|lifestyle| lifestyle.raw_value() == name)
    }
}

/// What the owner told the starter set, as the tutorial reads it: the ways of living and the four
/// questions after them. Kept in the guide's memory on the device, never in the database.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct GuideProfile {
    pub lifestyles: BTreeSet<GuideLifestyle>,
    pub has_loans: bool,
    pub has_subscriptions: bool,
    pub tracks_cashback: bool,
    pub wants_a_cushion: bool,
}

impl GuideProfile {
    /// The ways of living by the starter set's names; unknown names are dropped.
    pub fn with_names<'a>(
        lifestyle_names: impl IntoIterator<Item = &'a str>,
        has_loans: bool,
        has_subscriptions: bool,
        tracks_cashback: bool,
        wants_a_cushion: bool,
    ) -> GuideProfile {
        GuideProfile {
            lifestyles: lifestyle_names.into_iter().filter_map(GuideLifestyle::from_raw).collect(),
            has_loans,
            has_subscriptions,
            tracks_cashback,
            wants_a_cushion,
        }
    }

    /// Whether the answers say this about the owner.
    pub fn has(&self, trait_: GuideTrait) -> bool {
        match trait_ {
            GuideTrait::Lifestyle(lifestyle) => self.lifestyles.contains(&lifestyle),
            GuideTrait::Loans => self.has_loans,
            GuideTrait::Subscriptions => self.has_subscriptions,
            GuideTrait::Cashback => self.tracks_cashback,
            GuideTrait::Cushion => self.wants_a_cushion,
        }
    }
}

/// One thing the starter set may say about the owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GuideTrait {
    Lifestyle(GuideLifestyle),
    Loans,
    Subscriptions,
    Cashback,
    Cushion,
}

/// Whose tutorial a task is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GuideAudience {
    /// Everyone's.
    Everyone,
    /// Only an owner whose starter set says so: without a set the task is not asked — the guide
    /// does not know it is his.
    Only(GuideTrait),
    /// Everyone's, except an owner whose starter set says it is not about him: without a set the
    /// task stays, as it was before the set was remembered.
    UnlessNot(GuideTrait),
}

impl GuideAudience {
    /// Whether the tutorial of `profile` has the task; `None` is an owner who chose no set.
    pub fn includes(&self, profile: Option<&GuideProfile>) -> bool {
        match self {
            GuideAudience::Everyone => true,
            GuideAudience::Only(trait_) => profile.is_some_and(|p| p.has(*trait_)),
            GuideAudience::UnlessNot(trait_) => profile.is_none_or(|p| p.has(*trait_)),
        }
    }
}
