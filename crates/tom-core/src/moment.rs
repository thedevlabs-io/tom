use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// A point in time. In files, it is the number of seconds since the start of 2001, which is how the first versions of Tom,
/// written in Swift, saved it.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Moment(f64);

/// Between the start of 1970 and the start of 2001.
const SECONDS_UNTIL_2001: f64 = 978_307_200.0;
pub const DAY: f64 = 86_400.0;

impl Moment {
    pub fn now() -> Self {
        Self::from_unix(SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64())
    }

    pub fn from_unix(seconds: f64) -> Self {
        Self(seconds - SECONDS_UNTIL_2001)
    }

    /// Seconds since the start of 1970.
    pub fn unix(self) -> f64 {
        self.0 + SECONDS_UNTIL_2001
    }

    pub fn seconds_since(self, earlier: Self) -> f64 {
        self.0 - earlier.0
    }

    pub fn before(self, seconds: f64) -> Self {
        Self(self.0 - seconds)
    }
}
