#![allow(non_upper_case_globals)]

use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static started_at: OnceLock<Instant> = OnceLock::new();

pub(crate) fn started() -> Instant {

    *started_at.get_or_init(Instant::now)

}

pub(crate) fn unix_ms() -> u64 {

    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64

}
