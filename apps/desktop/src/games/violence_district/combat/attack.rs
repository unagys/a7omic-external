use std::time::{Duration, Instant};

pub(crate) fn ready(last: Option<Instant>, now: Instant) -> bool {

    last.is_none_or(|last| now.duration_since(last) >= Duration::from_millis(350))

}
