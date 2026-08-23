pub(crate) fn fallback_ball_marker(
    real_attribute: Option<usize>,
    highlighted_attribute: Option<usize>,
    linear_velocity: Option<usize>,
) -> bool {
    real_attribute.is_none() && highlighted_attribute.is_some() && linear_velocity.is_some()
}

pub(crate) fn allow_highlight_target(real_attribute: Option<usize>) -> bool {
    real_attribute.is_none()
}

pub(crate) fn ball_snapshot_consistent(target_before: &str, target_after: &str) -> bool {
    target_before == target_after
}
