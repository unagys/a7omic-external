use super::*;

pub(crate) fn refresh_cached_target(
    instance: Instance<'_>,
    cached: &mut CachedBall,
    now: Instant,
    force: bool,
) -> bool {

    let due = target_refresh_due(cached.target_attribute, cached.target_resolved_at, now);
    if !force && !due {
        return false;
    }
    let previous = cached.target_attribute;
    if force {
        cached.target_cache = None;
    }
    cached.target_attribute = instance.cached_attribute_address("target", &mut cached.target_cache).ok().flatten();
    cached.target_resolved_at = now;
    refresh_ball_from(instance, cached);
    previous != cached.target_attribute

}

pub(crate) fn target_refresh_due(address: Option<usize>, resolved_at: Instant, now: Instant) -> bool {

    address.is_none()
        || now.checked_duration_since(resolved_at).is_some_and(|elapsed| elapsed >= target_attribute_refresh)

}

pub(crate) fn read_cached_target_value(instance: Instance<'_>, cached: &CachedBall) -> Option<String> {

    Some(read_ball_target(instance, cached.target_attribute))

}

pub(crate) fn read_ball_target(instance: Instance<'_>, target_attribute: Option<usize>) -> String {

    target_attribute
        .and_then(|address| instance.attribute_string_at(address).ok())
        .filter(|target| !target.is_empty())
        .unwrap_or_default()

}

pub(super) fn refresh_ball_from(instance: Instance<'_>, cached: &mut CachedBall) {

    cached.from_attribute = instance.cached_attribute_address("from", &mut cached.from_cache).ok().flatten();

}

pub(super) fn read_ball_from(instance: Instance<'_>, cached: &CachedBall) -> Option<String> {

    cached
        .from_attribute
        .and_then(|address| instance.attribute_string_at(address).ok())
        .filter(|value| !value.is_empty())

}
