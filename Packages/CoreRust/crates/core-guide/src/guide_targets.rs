//! The ids the places of the app mark themselves with, as the steps of the guide name them. A
//! view marks its place with the same string; a place missing from the window gets the words
//! alone.

pub const ENTRY_LINE: &str = "entry.line";
pub const ENTRY_DETAILS: &str = "entry.details.toggle";
pub const ENTRY_FOR_WHOM: &str = "entry.forWhom";
pub const ENTRY_QUICK: &str = "entry.quick";

pub const SIDEBAR_OVERVIEW: &str = "sidebar.overview";
pub const SIDEBAR_PLANNING: &str = "sidebar.planning";
pub const SIDEBAR_DEBTS: &str = "sidebar.debts";
pub const SIDEBAR_OPERATIONS: &str = "sidebar.operations";
pub const SIDEBAR_CALENDAR: &str = "sidebar.calendar";
pub const SIDEBAR_CAPITAL: &str = "sidebar.capital";
pub const SIDEBAR_PURCHASES: &str = "sidebar.purchases";
pub const SIDEBAR_ANALYTICS: &str = "sidebar.analytics";
pub const SIDEBAR_REPORTS: &str = "sidebar.reports";

pub const OPERATIONS_SEARCH: &str = "transactions.search";
pub const OPERATIONS_LIST: &str = "operations.list";
pub const PLANNING_ADD_PAYMENT: &str = "planning.addPayment";
pub const PLANNING_ADD_GOAL: &str = "planning.addGoal";
pub const PLANNING_FREE_TO_SPEND: &str = "planning.freeToSpend";
pub const DEBTS_ADD: &str = "debts.add";

/// Drawn by the system or in another window: never framed, the words say where they are.
pub const TOOLBAR_TRANSACTIONS: &str = "toolbar.transactions";
pub const TOOLBAR_RECONCILE: &str = "toolbar.reconcile";
pub const TOOLBAR_SETTINGS: &str = "toolbar.settings";
pub const SETTINGS_ACCOUNTS: &str = "settings.accounts";
pub const SETTINGS_OVERVIEW_TILES: &str = "settings.overviewTiles";

/// The places that are not in the main window's content: no step expects a frame there.
pub const OUTSIDE_THE_CONTENT: [&str; 5] =
    [TOOLBAR_TRANSACTIONS, TOOLBAR_RECONCILE, TOOLBAR_SETTINGS, SETTINGS_ACCOUNTS, SETTINGS_OVERVIEW_TILES];
