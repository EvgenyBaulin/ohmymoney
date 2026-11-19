//! How much a line matters, and which part of the application it comes from.

use core_kit::string_enum;

string_enum! {
    /// How much a line matters. In Debug everything is written, in Release `info` and above.
    pub enum LogLevel {
        Debug = "debug",
        Info = "info",
        Warning = "warning",
        Error = "error",
    }
}

impl LogLevel {
    pub fn rank(self) -> i64 {
        match self {
            LogLevel::Debug => 0,
            LogLevel::Info => 1,
            LogLevel::Warning => 2,
            LogLevel::Error => 3,
        }
    }

    /// The lowest level a build writes.
    pub fn threshold(is_debug: bool) -> LogLevel {
        if is_debug { LogLevel::Debug } else { LogLevel::Info }
    }

    /// An `error` is put on disk at once: the thing worth reading is the last line before a
    /// crash, and a buffered line is the one that never arrives.
    pub fn is_flushed_at_once(self) -> bool {
        self == LogLevel::Error
    }
}

string_enum! {
    /// The parts of the application a line can come from — the categories of `os.Logger` as
    /// well (the subsystem is the bundle id, one category per part of the application).
    pub enum LogCategory {
        App = "app",
        Ui = "ui",
        Db = "db",
        Compute = "compute",
        Rates = "rates",
        Backup = "backup",
        Archive = "archive",
        Updates = "updates",
    }
}
