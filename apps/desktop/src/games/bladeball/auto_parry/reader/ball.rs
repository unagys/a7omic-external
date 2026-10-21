use super::*;

mod attributes;
pub(crate) use attributes::{read_ball_target, read_cached_target_value, refresh_cached_target, target_refresh_due};
use attributes::{read_ball_from, refresh_ball_from};

pub(crate) fn scan_ball_children(
    process: &dyn ProcessIo,
    folder: usize,
    children: Vec<Instance<'_>>,
    local_name: Option<&str>,
    now: Instant,
    candidates: &mut std::collections::HashMap<usize, CachedBall>,
    markers: &mut std::collections::HashMap<usize, Option<crate::sdk::AttributeCache>>,
) -> Option<CachedBall> {

    let mut selected: Option<(CachedBall, String, f32)> = None;
    candidates
        .retain(|address, cached| {
        cached.folder == folder && children.iter().any(|child| child.address == *address)
    });
    markers.retain(|address, _| children.iter().any(|child| child.address == *address));
    let mut choose = |cached: CachedBall, target: String, speed: f32| {

        let candidate_local = local_name.is_some_and(|name| target == name);
        let selected_local =
            selected.as_ref().is_some_and(|(_, target, _)| local_name.is_some_and(|name| target == name));
        if selected.is_none()
            || (candidate_local && !selected_local)
            || (candidate_local == selected_local && selected.as_ref().is_some_and(|(_, _, current)| speed > *current))
        {
            selected = Some((cached, target, speed));
        }

    };
    for child in children {

        if let Some(cached) = candidates.get_mut(&child.address)
            && let Some(ball) = read_ball_values(process, cached, now, true).ok().flatten()
        {

            let speed = length(ball.reported_velocity).max(ball.command_velocity.map(length).unwrap_or_default());
            choose(cached.clone(), ball.target, speed);
            continue;

        }
        candidates.remove(&child.address);
        let class = child.class().unwrap_or_default();
        if !matches!(class.as_str(), "Part" | "MeshPart" | "UnionOperation") {
            continue;
        }
        let real_cache = markers.entry(child.address).or_default();
        let real_attribute = child.cached_attribute_address("realBall", real_cache).ok().flatten();
        let real_cache = real_cache.clone();
        let marked_real = real_attribute.and_then(|address| child.attribute_bool_at(address).ok()).unwrap_or(false);
        if !valid_real_ball_marker(real_attribute, marked_real) {
            continue;
        }
        let Some(primitive) = child.primitive().ok().flatten() else {
            continue;
        };
        let Some(position) = read_primitive_vec(process, primitive, offsets::primitive::position()) else {
            continue;
        };
        if !valid_vec(position) {
            continue;
        }
        let linear_velocity = find_linear_velocity(process, child);
        let mut target_cache = None;
        let target_attribute = child.cached_attribute_address("target", &mut target_cache).ok().flatten();
        let target = read_ball_target(child, target_attribute);
        let mut from_cache = None;
        let from_attribute = child.cached_attribute_address("from", &mut from_cache).ok().flatten();
        let speed = read_primitive_vec(process, primitive, offsets::primitive::assembly_linear_velocity())
            .map(length)
            .unwrap_or_default();
        let command_speed = linear_velocity
            .and_then(|address| read_command_velocity(process, address))
            .map(length)
            .unwrap_or_default();
        let speed = speed.max(command_speed);
        let radius = read_primitive_vec(process, primitive, offsets::primitive::size())
            .filter(valid_ball_size)
            .map(effective_ball_radius)
            .unwrap_or(fallback_ball_radius);
        let cached = CachedBall {
            folder,
            address: child.address,
            primitive,
            real_attribute,
            real_cache,
            target_attribute,
            target_cache,
            from_attribute,
            from_cache,
            target_resolved_at: now,
            linear_velocity,
            linear_velocity_scanned_at: now,
            name: child.name().unwrap_or_default(),
            radius,
            validated_at: now,
        };
        candidates.insert(cached.address, cached.clone());
        choose(cached, target, speed);

    }
    selected.map(|(cached, _, _)| cached)

}

pub(crate) fn read_cached_ball(
    process: &dyn ProcessIo,
    cached: &mut CachedBall,
    now: Instant,
) -> Result<Option<BallState>, String> {

    read_ball_values(process, cached, now, false)

}

fn read_ball_values(
    process: &dyn ProcessIo,
    cached: &mut CachedBall,
    now: Instant,
    discover: bool,
) -> Result<Option<BallState>, String> {

    let instance = Instance::new(process, cached.address);
    if !ball_attached(process, cached) {
        return Ok(None);
    }
    let real_changed = cached
        .real_cache
        .as_ref()
        .is_some_and(|cache| {
            instance.current_attribute_address("realBall", cache) != cached.real_attribute
        });
    if real_changed {
        // a retired marker slot can stay readable after the attribute table moves.
        cached.real_attribute = instance
            .cached_attribute_address("realBall", &mut cached.real_cache)
            .map_err(|error| error.to_string())?;
    }
    let marked_real =
        cached.real_attribute.and_then(|address| instance.attribute_bool_at(address).ok()).unwrap_or(false);
    if !valid_real_ball_marker(cached.real_attribute, marked_real) {
        return Ok(None);
    }
    if now.checked_duration_since(cached.validated_at).is_some_and(|elapsed| elapsed >= cache_validation) {

        let class = instance.class().map_err(|error| error.to_string())?;
        let real_attribute = instance
            .cached_attribute_address("realBall", &mut cached.real_cache)
            .map_err(|error| error.to_string())?;
        let marked_real = real_attribute.and_then(|address| instance.attribute_bool_at(address).ok()).unwrap_or(false);
        let parent = instance.parent().map_err(|error| error.to_string())?.map(|parent| parent.address);
        if !valid_real_ball_marker(real_attribute, marked_real)
            || parent != Some(cached.folder)
            || !matches!(class.as_str(), "Part" | "MeshPart" | "UnionOperation")
        {
            return Ok(None);
        }
        cached.real_attribute = real_attribute;
        cached.target_attribute = instance
            .cached_attribute_address("target", &mut cached.target_cache)
            .map_err(|error| error.to_string())?;
        cached.target_resolved_at = now;
        refresh_ball_from(instance, cached);
        if cached
            .linear_velocity
            .is_some_and(|address| !valid_linear_velocity(process, address, cached.address))
        {
            cached.linear_velocity = None;
        }
        cached.validated_at = now;

    }
    if discover
        && cached.linear_velocity.is_none()
        && now
            .checked_duration_since(cached.linear_velocity_scanned_at)
            .is_some_and(|elapsed| elapsed >= velocity_scan)
    {

        cached.linear_velocity = find_linear_velocity(process, instance);
        cached.linear_velocity_scanned_at = now;

    }
    let target_changed = cached
        .target_cache
        .as_ref()
        .is_some_and(|cache| {
            instance.current_attribute_address("target", cache) != cached.target_attribute
        });
    let target_address_changed = refresh_cached_target(instance, cached, now, real_changed || target_changed);
    let target_before = read_cached_target_value(instance, cached);
    let from_before = read_ball_from(instance, cached);
    let reported_velocity =
        read_primitive_vec(process, cached.primitive, offsets::primitive::assembly_linear_velocity())
            .filter(|value| valid_vec(*value));
    let command_velocity = cached
        .linear_velocity
        .filter(|address| valid_linear_velocity(process, *address, cached.address))
        .and_then(|address| read_command_velocity(process, address));
    let Some(position) = read_primitive_vec(process, cached.primitive, offsets::primitive::position()) else {
        return Ok(None);
    };
    if !valid_vec(position) {
        return Ok(None);
    }
    let mut target_after = read_cached_target_value(instance, cached);
    let mut snapshot_consistent = target_before
        .as_deref()
        .zip(target_after.as_deref())
        .is_some_and(|(before, after)| ball_snapshot_consistent(before, after));
    if target_address_changed || !snapshot_consistent {

        if !snapshot_consistent {

            refresh_cached_target(instance, cached, now, true);
            target_after = read_cached_target_value(instance, cached);

        }
        let confirmed = read_cached_target_value(instance, cached);
        // a stable reread cannot repair motion sampled across a target change.
        snapshot_consistent &= target_after
            .as_deref()
            .zip(confirmed.as_deref())
            .is_some_and(|(after, confirmed)| ball_snapshot_consistent(after, confirmed));
        target_after = confirmed;

    }
    let target = target_after.unwrap_or_default();
    let from_after = read_ball_from(instance, cached);
    snapshot_consistent &= from_before == from_after;
    let from = (from_before == from_after).then_some(from_after).flatten();
    let real_current = cached
        .real_cache
        .as_ref()
        .is_none_or(|cache| {
            instance.current_attribute_address("realBall", cache) == cached.real_attribute
        });
    if !real_current
        || !ball_attached(process, cached)
        || !cached.real_attribute.is_some_and(|address| instance.attribute_bool_at(address).unwrap_or(false))
    {
        return Ok(None);
    }
    snapshot_consistent &= cached
        .target_cache
        .as_ref()
        .is_none_or(|cache| {
            instance.current_attribute_address("target", cache) == cached.target_attribute
        });
    Ok(Some(BallState {
        address: cached.address,
        name: cached.name.clone(),
        target,
        from,
        position,
        reported_velocity: reported_velocity.unwrap_or_default(),
        reported_velocity_valid: reported_velocity.is_some(),
        command_velocity,
        radius: cached.radius,
        snapshot_consistent,
    }))

}

fn ball_attached(process: &dyn ProcessIo, cached: &CachedBall) -> bool {

    let instance = Instance::new(process, cached.address);
    cached.folder != 0
        && cached.primitive != 0
        && instance.parent().ok().flatten().is_some_and(|parent| parent.address == cached.folder)
        && instance.primitive().ok().flatten() == Some(cached.primitive)

}

pub(crate) fn sample_cached_ball(process: &dyn ProcessIo, cached: &CachedBall) -> Option<BallState> {

    let instance = Instance::new(process, cached.address);
    if !ball_attached(process, cached) {
        return None;
    }
    let real = instance.current_attribute_address("realBall", cached.real_cache.as_ref()?)?;
    if !instance.attribute_bool_at(real).ok()? {
        return None;
    }
    let target = instance.current_attribute_address("target", cached.target_cache.as_ref()?)?;
    let before = instance.attribute_string_at(target).ok()?;
    let position = read_primitive_vec(process, cached.primitive, offsets::primitive::position())
        .filter(|value| valid_vec(*value))?;
    let velocity = read_primitive_vec(process, cached.primitive, offsets::primitive::assembly_linear_velocity())
        .filter(|value| valid_vec(*value))?;
    let after = instance.attribute_string_at(target).ok()?;
    if before != after
        || instance.current_attribute_address("target", cached.target_cache.as_ref()?)? != target
        || instance.current_attribute_address("realBall", cached.real_cache.as_ref()?)? != real
        || instance.parent().ok().flatten()?.address != cached.folder
    {
        return None;
    }
    Some(BallState {
        address: cached.address,
        name: cached.name.clone(),
        target: after,
        from: None,
        position,
        reported_velocity: velocity,
        reported_velocity_valid: true,
        command_velocity: None,
        radius: cached.radius,
        snapshot_consistent: true,
    })

}

pub(crate) fn find_linear_velocity(process: &dyn ProcessIo, ball: Instance<'_>) -> Option<usize> {

    let mut fallback = None;
    for child in ball.children().ok()? {

        if child.class().unwrap_or_default() != "LinearVelocity" {
            continue;
        }
        if child.name().unwrap_or_default() == "zoomies" {
            return valid_linear_velocity(process, child.address, ball.address).then_some(child.address);
        }
        fallback.get_or_insert(child.address);

    }
    fallback.filter(|address| valid_linear_velocity(process, *address, ball.address))

}

pub(crate) fn valid_linear_velocity(process: &dyn ProcessIo, address: usize, ball: usize) -> bool {

    if address == 0 || ball == 0 {
        return false;
    }
    let instance = Instance::new(process, address);
    instance.class().is_ok_and(|class| class == "LinearVelocity")
        && instance.parent().ok().flatten().is_some_and(|parent| parent.address == ball)

}

pub(crate) fn read_command_velocity(process: &dyn ProcessIo, address: usize) -> Option<Vec3> {

    (address != 0)
        .then(|| {
            read_value::<Vec3>(
                process,
                address + offsets::linear_velocity::vector_velocity(),
            )
            .ok()
        })
        .flatten()
        .filter(|value| valid_vec(*value) && length(*value) <= max_command_speed)

}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/bladeball/auto_parry/reader/ball/test_support.rs"]
mod test_support;
#[cfg(test)]
pub(crate) use test_support::scan_ball;

#[cfg(test)]
#[path = "../../../../../tests/unit/games/bladeball/auto_parry/reader/ball/inline_tests.rs"]
mod tests;
