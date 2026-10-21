pub(crate) fn valid_real_ball_marker(real_attribute: Option<usize>, marked_real: bool) -> bool {

    real_attribute.is_some() && marked_real

}

pub(crate) fn ball_snapshot_consistent(target_before: &str, target_after: &str) -> bool {

    target_before == target_after

}
