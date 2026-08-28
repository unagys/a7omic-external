use super::*;

pub(super) fn pointer_intent_ready(
    process: Option<&TargetProcess>,
    created_at: Instant,
    max_age: Duration,
) -> bool {
    pointer_intent_fresh(created_at, max_age, Instant::now())
        && process.is_none_or(TargetProcess::should_show_overlay)
}

fn pointer_intent_fresh(created_at: Instant, max_age: Duration, observed_at: Instant) -> bool {
    observed_at.saturating_duration_since(created_at) <= max_age
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuous_pointer_intents_expire_after_two_display_frames() {
        let created_at = Instant::now();
        let frame = Duration::from_nanos(1_000_000_000 / 479);

        assert!(pointer_intent_fresh(
            created_at,
            frame.saturating_mul(2),
            created_at + frame.saturating_mul(2),
        ));
        assert!(!pointer_intent_fresh(
            created_at,
            frame.saturating_mul(2),
            created_at + frame.saturating_mul(3),
        ));
    }
}
