pub(crate) fn scan_signal_tree(
    process: &dyn ProcessIo,
    root: usize,
    max_nodes: usize,
    max_depth: u16,
    signals: &mut SpecialSignals,
) {
    if root == 0 {
        return;
    }
    let Ok(nodes) = Instance::new(process, root).descendants(max_nodes, max_depth) else {
        return;
    };
    for (node, _) in nodes {
        if let Ok(name) = node.name() {
            mark_signal(&name, signals);
        }
    }
}

pub(crate) fn mark_signal(name: &str, signals: &mut SpecialSignals) {
    let normalized = name
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect::<String>();
    signals.singularity |= normalized.contains("singularity");
    signals.dribble |= normalized.contains("combocounter") || normalized.contains("dribble");
    signals.bounty |= normalized.contains("bounty");
    signals.aerodynamic_slash |= normalized.contains("aerodynamicslash")
        || (normalized.contains("aerodynamic") && normalized.contains("slash"));
    signals.telekinesis |= normalized.contains("telekinesis");
    signals.freeze |= normalized.contains("frozen") || normalized.contains("freeze");
    signals.martyrdom |= normalized.contains("martyrdom");
    signals.phantom |= normalized.contains("phantom");
    signals.pulse |= normalized.contains("pulse");
}

pub(crate) fn build_player_cache(
    process: &dyn ProcessIo,
    player: Instance<'_>,
    model: Instance<'_>,
    now: Instant,
) -> Result<CachedPlayer, String> {
    let name = player.name().map_err(|error| error.to_string())?;
    let parent = model.parent().map_err(|error| error.to_string())?;
    let alive_parent = parent
        .filter(|parent| parent.name().unwrap_or_default() == "Alive")
        .map(|parent| parent.address);
    let root = model
        .find_child("HumanoidRootPart")
        .map_err(|error| error.to_string())?;
    let parry = model
        .find_child("Colliders")
        .ok()
        .flatten()
        .and_then(|colliders| colliders.find_child("Parry").ok().flatten());
    let root_primitive = root
        .and_then(|part| part.primitive().ok().flatten())
        .filter(|address| *address != 0);
    let parry_primitive = parry
        .and_then(|part| part.primitive().ok().flatten())
        .filter(|address| *address != 0);
    let collider_size = root_primitive.and_then(|primitive| {
        read_primitive_vec(process, primitive, offsets::primitive::SIZE).filter(valid_collider_size)
    });
    Ok(CachedPlayer {
        local_player: player.address,
        model: model.address,
        alive_parent,
        name,
        root_primitive,
        parry_primitive,
        collider_size,
        validated_at: now,
    })
}

pub(crate) fn model_alive_parent(model: Instance<'_>) -> Option<usize> {
    let parent = model.parent().ok().flatten()?;
    (parent.name().ok()?.as_str() == "Alive").then_some(parent.address)
}

pub(crate) fn scan_ball(
    process: &dyn ProcessIo,
    folder: usize,
    local_name: Option<&str>,
    now: Instant,
) -> Result<Option<CachedBall>, String> {
    let folder_instance = Instance::new(process, folder);
    let mut selected: Option<(CachedBall, String, f32)> = None;
    for child in folder_instance
        .children()
        .map_err(|error| error.to_string())?
    {
        let class = child.class().unwrap_or_default();
        if !matches!(class.as_str(), "Part" | "MeshPart" | "UnionOperation") {
            continue;
        }
        let real_attribute = child.attribute_address("realBall").ok().flatten();
        let highlighted_attribute = child.attribute_address("highlighted").ok().flatten();
        let marked_real = real_attribute
            .and_then(|address| child.attribute_bool_at(address).ok())
            .unwrap_or(false);
        let Some(primitive) = child.primitive().ok().flatten() else {
            continue;
        };
        let Some(position) = read_primitive_vec(process, primitive, offsets::primitive::POSITION)
        else {
            continue;
        };
        if !valid_vec(position) {
            continue;
        }
        let linear_velocity = find_linear_velocity(process, child);
        if !marked_real
            && !fallback_ball_marker(real_attribute, highlighted_attribute, linear_velocity)
        {
            continue;
        }
        let target_attribute = child.attribute_address("target").ok().flatten();
        let target = read_ball_target(
            child,
            target_attribute,
            highlighted_attribute,
            local_name,
            allow_highlight_target(real_attribute),
        );
        let speed = read_primitive_vec(
            process,
            primitive,
            offsets::primitive::ASSEMBLY_LINEAR_VELOCITY,
        )
        .map(length)
        .unwrap_or_default();
        let command_speed = linear_velocity
            .and_then(|address| read_command_velocity(process, address))
            .map(length)
            .unwrap_or_default();
        let speed = speed.max(command_speed);
        let radius = read_primitive_vec(process, primitive, offsets::primitive::SIZE)
            .filter(valid_ball_size)
            .map(effective_ball_radius)
            .unwrap_or(__FALLBACK_BALL_RADIUS);
        let cached = CachedBall {
            folder,
            address: child.address,
            primitive,
            real_attribute,
            highlighted_attribute,
            target_attribute,
            target_resolved_at: now,
            linear_velocity,
            linear_velocity_scanned_at: now,
            name: child.name().unwrap_or_default(),
            radius,
            validated_at: now,
        };
        let candidate_local = local_name.is_some_and(|name| target == name);
        let selected_local = selected.as_ref().is_some_and(|(_, current_target, _)| {
            local_name.is_some_and(|name| current_target == name)
        });
        if selected.is_none()
            || (candidate_local && !selected_local)
            || (candidate_local == selected_local
                && selected
                    .as_ref()
                    .is_some_and(|(_, _, current_speed)| speed > *current_speed))
        {
            selected = Some((cached, target, speed));
        }
    }
    Ok(selected.map(|(cached, _, _)| cached))
}

pub(crate) fn read_cached_ball(
    process: &dyn ProcessIo,
    cached: &mut CachedBall,
    local_name: Option<&str>,
    now: Instant,
) -> Result<Option<BallState>, String> {
    let instance = Instance::new(process, cached.address);
    if now
        .checked_duration_since(cached.validated_at)
        .is_some_and(|elapsed| elapsed >= __CACHE_VALIDATION)
    {
        let class = instance.class().map_err(|error| error.to_string())?;
        let real_attribute = instance
            .attribute_address("realBall")
            .map_err(|error| error.to_string())?;
        let highlighted_attribute = instance
            .attribute_address("highlighted")
            .map_err(|error| error.to_string())?;
        let marked_real = real_attribute
            .and_then(|address| instance.attribute_bool_at(address).ok())
            .unwrap_or(false);
        let parent = instance
            .parent()
            .map_err(|error| error.to_string())?
            .map(|parent| parent.address);
        if (!marked_real
            && !fallback_ball_marker(
                real_attribute,
                highlighted_attribute,
                cached.linear_velocity,
            ))
            || parent != Some(cached.folder)
            || !matches!(class.as_str(), "Part" | "MeshPart" | "UnionOperation")
        {
            return Ok(None);
        }
        cached.real_attribute = real_attribute;
        cached.highlighted_attribute = highlighted_attribute;
        cached.target_attribute = instance
            .attribute_address("target")
            .map_err(|error| error.to_string())?;
        cached.target_resolved_at = now;
        if cached
            .linear_velocity
            .is_some_and(|address| !valid_linear_velocity(process, address, cached.address))
        {
            cached.linear_velocity = None;
        }
        cached.validated_at = now;
    }
    if cached.linear_velocity.is_none()
        && now
            .checked_duration_since(cached.linear_velocity_scanned_at)
            .is_some_and(|elapsed| elapsed >= __VELOCITY_SCAN)
    {
        cached.linear_velocity = find_linear_velocity(process, instance);
        cached.linear_velocity_scanned_at = now;
    }
    let target_address_changed = refresh_cached_target(instance, cached, now, false);
    let target_before = read_cached_target_value(instance, cached, local_name);
    let reported_velocity = read_primitive_vec(
        process,
        cached.primitive,
        offsets::primitive::ASSEMBLY_LINEAR_VELOCITY,
    )
    .filter(|value| valid_vec(*value))
    .unwrap_or_default();
    let command_velocity = cached
        .linear_velocity
        .and_then(|address| read_command_velocity(process, address));
    let Some(position) =
        read_primitive_vec(process, cached.primitive, offsets::primitive::POSITION)
    else {
        return Ok(None);
    };
    if !valid_vec(position) {
        return Ok(None);
    }
    let mut target_after = read_cached_target_value(instance, cached, local_name);
    let mut snapshot_consistent = target_before
        .as_deref()
        .zip(target_after.as_deref())
        .is_some_and(|(before, after)| ball_snapshot_consistent(before, after));
    if target_address_changed || !snapshot_consistent {
        if !snapshot_consistent {
            refresh_cached_target(instance, cached, now, true);
            target_after = read_cached_target_value(instance, cached, local_name);
        }
        let confirmed = read_cached_target_value(instance, cached, local_name);
        snapshot_consistent = target_after
            .as_deref()
            .zip(confirmed.as_deref())
            .is_some_and(|(after, confirmed)| ball_snapshot_consistent(after, confirmed));
        target_after = confirmed;
    }
    let target = target_after.unwrap_or_default();
    Ok(Some(BallState {
        address: cached.address,
        name: cached.name.clone(),
        target,
        position,
        reported_velocity,
        command_velocity,
        radius: cached.radius,
        snapshot_consistent,
    }))
}

pub(crate) fn find_linear_velocity(process: &dyn ProcessIo, ball: Instance<'_>) -> Option<usize> {
    let mut fallback = None;
    for child in ball.children().ok()? {
        if child.class().unwrap_or_default() != "LinearVelocity" {
            continue;
        }
        if child.name().unwrap_or_default() == "zoomies" {
            return valid_linear_velocity(process, child.address, ball.address)
                .then_some(child.address);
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
    instance
        .class()
        .is_ok_and(|class| class == "LinearVelocity")
        && instance
            .parent()
            .ok()
            .flatten()
            .is_some_and(|parent| parent.address == ball)
}

pub(crate) fn read_command_velocity(process: &dyn ProcessIo, address: usize) -> Option<Vec3> {
    (address != 0)
        .then(|| {
            read_value::<Vec3>(process, address + offsets::linear_velocity::VECTOR_VELOCITY).ok()
        })
        .flatten()
        .filter(|value| valid_vec(*value) && length(*value) <= __MAX_COMMAND_SPEED)
}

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
    cached.target_attribute = instance.attribute_address("target").ok().flatten();
    cached.target_resolved_at = now;
    previous != cached.target_attribute
}

pub(crate) fn target_refresh_due(
    address: Option<usize>,
    resolved_at: Instant,
    now: Instant,
) -> bool {
    address.is_none()
        || now
            .checked_duration_since(resolved_at)
            .is_some_and(|elapsed| elapsed >= __TARGET_ATTRIBUTE_REFRESH)
}

pub(crate) fn read_cached_target_value(
    instance: Instance<'_>,
    cached: &CachedBall,
    local_name: Option<&str>,
) -> Option<String> {
    Some(read_ball_target(
        instance,
        cached.target_attribute,
        cached.highlighted_attribute,
        local_name,
        allow_highlight_target(cached.real_attribute),
    ))
}

pub(crate) fn read_ball_target(
    instance: Instance<'_>,
    target_attribute: Option<usize>,
    highlighted_attribute: Option<usize>,
    local_name: Option<&str>,
    allow_highlight_fallback: bool,
) -> String {
    if let Some(target) = target_attribute
        .and_then(|address| instance.attribute_string_at(address).ok())
        .filter(|target| !target.is_empty())
    {
        return target;
    }
    let local_highlight = allow_highlight_fallback
        && highlighted_attribute
            .and_then(|address| instance.attribute_bool_at(address).ok())
            .unwrap_or(false);
    if local_highlight {
        return local_name.unwrap_or_default().to_string();
    }
    String::new()
}

#[path = "validation.rs"]
mod validation;
use super::*;
pub(crate) use validation::*;
