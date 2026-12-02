//! How an instant reads to a person: the wall clock of the system time zone,
//! the zone a `YYYY-MM-DD` argument is read in. Text output shows every
//! instant this way. JSON keeps instants in `rfc3339`, apart from a message's
//! computed `date`, which is this reading with its offset.
//!
//! `clippy.toml` rejects `jiff::Timestamp::strftime`, which formats in UTC
//! without saying so.

use jiff::{Timestamp, ZonedDateTime, tz::TimeZone};

/// The instant on the system time zone's wall clock, for a form other than
/// `datetime`.
pub fn zoned(time: Timestamp) -> ZonedDateTime {
    time.to_zoned_datetime(TimeZone::system())
}

/// `2026-12-02 09:08:41`, the form text output shows.
pub fn datetime(time: Timestamp) -> String {
    zoned(time).strftime("%Y-%m-%d %H:%M:%S").to_string()
}

/// `2026-12-02T09:08:41+09:00`: the same reading with its offset, so a
/// program can tell which instant it names wherever it reads it.
pub fn rfc3339(time: Timestamp) -> String {
    zoned(time).strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}
