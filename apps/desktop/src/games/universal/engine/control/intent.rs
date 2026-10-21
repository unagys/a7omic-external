use super::*;

pub(super) fn pointer_intent_ready(process: Option<&TargetProcess>, created_at: Instant, max_age: Duration) -> bool {

    pointer_intent_fresh(created_at, max_age, Instant::now()) && process.is_none_or(TargetProcess::should_show_overlay)

}

fn pointer_intent_fresh(created_at: Instant, max_age: Duration, observed_at: Instant) -> bool {

    observed_at.saturating_duration_since(created_at) <= max_age

}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/universal/engine/control/intent/inline_tests.rs"]
mod tests;
