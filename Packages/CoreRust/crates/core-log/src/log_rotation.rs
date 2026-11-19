//! Five files of two megabytes, the oldest thrown away.
//!
//! The arithmetic lives here, apart from the writing: which file a line goes to, when the
//! files are rolled round, what each is renamed to and what is dropped. It is the part that
//! has to be the same on every platform, and the part worth testing without a disk.

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogRotation {
    pub maximum_bytes: i64,
    pub keep: i64,
    pub base: String,
}

impl Default for LogRotation {
    fn default() -> Self {
        LogRotation { maximum_bytes: 2 * 1024 * 1024, keep: 5, base: "ohmymoney.log".to_string() }
    }
}

impl LogRotation {
    pub fn new(maximum_bytes: i64, keep: i64, base: &str) -> Self {
        LogRotation { maximum_bytes, keep, base: base.to_string() }
    }

    /// `ohmymoney.log`, `ohmymoney.1.log`, … `ohmymoney.4.log`: the live one has no number,
    /// and the numbers grow with age.
    pub fn name(&self, index: i64) -> String {
        if index <= 0 {
            return self.base.clone();
        }
        match self.base.rfind('.') {
            Some(dot) => format!("{}.{index}{}", &self.base[..dot], &self.base[dot..]),
            None => format!("{}.{index}", self.base),
        }
    }

    /// All the names this rotation ever uses, newest first.
    pub fn names(&self) -> Vec<String> {
        (0..self.keep).map(|i| self.name(i)).collect()
    }

    pub fn should_roll(&self, current: i64, adding: i64) -> bool {
        current > 0 && current + adding > self.maximum_bytes
    }

    /// The renames one roll needs, in the order they must happen: the oldest first, so
    /// nothing is written over something that has not moved yet.
    pub fn renames(&self) -> Vec<(String, String)> {
        (1..self.keep).rev().map(|i| (self.name(i - 1), self.name(i))).collect()
    }

    /// What falls off the end and is deleted before the renames.
    pub fn dropped(&self) -> Vec<String> {
        vec![self.name(self.keep - 1)]
    }
}
