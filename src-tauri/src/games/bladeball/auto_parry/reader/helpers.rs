pub(crate) fn find_runtime<'a>(
    process: &'a dyn ProcessIo,
    workspace: usize,
) -> Option<Instance<'a>> {
    let matches = Instance::new(process, workspace)
        .children()
        .ok()?
        .into_iter()
        .filter(|child| child.name().ok().as_deref() == Some("Runtime"))
        .collect::<Vec<_>>();

    (matches.len() == 1).then_some(matches[0])
}

pub(crate) fn singularity_active(process: &dyn ProcessIo, model: usize) -> bool {
    model != 0
        && Instance::new(process, model)
            .find_child("SingularityCape")
            .ok()
            .flatten()
            .is_some()
}

pub(crate) fn phantom_active(process: &dyn ProcessIo, runtime: Option<Instance<'_>>) -> bool {
    let Some(runtime) = runtime else {
        return false;
    };
    let Ok(children) = runtime.children() else {
        return false;
    };

    children.into_iter().any(|child| {
        phantom_name(child.name().ok().as_deref().unwrap_or_default())
            && child.find_class("WeldConstraint").ok().flatten().is_some()
    })
}

pub(crate) fn phantom_name(name: &str) -> bool {
    matches!(name, "maxTransmission" | "transmissionpart")
}

pub(crate) fn nearest_pulse_active(
    process: &dyn ProcessIo,
    alive: Option<usize>,
    local_model: usize,
    local_position: Vec3,
) -> bool {
    let Some(alive) = alive else {
        return false;
    };
    let Ok(characters) = Instance::new(process, alive).children() else {
        return false;
    };
    let mut nearest: Option<(f32, Instance<'_>)> = None;

    for character in characters {
        if character.address == local_model {
            continue;
        }
        let Some(position) = character
            .find_child("HumanoidRootPart")
            .ok()
            .flatten()
            .and_then(|root| root.position().ok().flatten())
        else {
            continue;
        };
        let distance = length(sub(position, local_position));
        if !distance.is_finite() {
            continue;
        }
        if nearest
            .as_ref()
            .is_none_or(|(current, _)| distance < *current)
        {
            nearest = Some((distance, character));
        }
    }

    nearest.is_some_and(|(_, character)| character.find_child("Pulsed").ok().flatten().is_some())
}

impl AerodynamicState {
    pub(crate) fn update(
        &mut self,
        process: &dyn ProcessIo,
        ball: usize,
        tornado: Option<usize>,
        enabled: bool,
        now: Instant,
    ) -> bool {
        if ball == 0 {
            return false;
        }

        let detected = self.detect(process, ball, tornado, enabled, now);
        self.protect(ball, detected, now)
    }

    fn detect(
        &mut self,
        process: &dyn ProcessIo,
        ball: usize,
        tornado: Option<usize>,
        enabled: bool,
        now: Instant,
    ) -> bool {
        if !enabled {
            self.checked_at = Some(now);
            self.detected = false;
            return false;
        }
        if self.ball == ball
            && self
                .checked_at
                .is_some_and(|checked| now.saturating_duration_since(checked) < __AERODYNAMIC_SCAN)
        {
            return self.detected;
        }

        self.ball = ball;
        self.checked_at = Some(now);
        self.detected = false;
        self.effect_seen_at.get_or_insert(now);
        let Ok(vfx) = Instance::new(process, ball).find_child("AeroDynamicSlashVFX") else {
            return false;
        };
        if vfx.is_some() {
            self.effect_seen_at = Some(now);
        }
        let Some(tornado) = tornado else {
            return false;
        };
        let Ok(tornado_time) = Instance::new(process, tornado).attribute_number("TornadoTime")
        else {
            return false;
        };
        let mut tornado_time = tornado_time.unwrap_or(1.0);
        if !tornado_time.is_finite() {
            return false;
        }
        if tornado_time == 0.0 {
            tornado_time = 1.0;
        }
        let elapsed = now
            .saturating_duration_since(self.effect_seen_at.unwrap_or(now))
            .as_millis() as f64
            / 1_000.0;

        self.detected = elapsed < tornado_time + __AERODYNAMIC_EXTRA_SECONDS;
        self.detected
    }

    pub(crate) fn protect(&mut self, ball: usize, detected: bool, now: Instant) -> bool {
        if self
            .recovery_started_at
            .is_some_and(|started| now.saturating_duration_since(started) < __AERODYNAMIC_RECOVERY)
        {
            return false;
        }
        if self.protected_ball != ball {
            self.protected_ball = ball;
            self.protected_since = None;
        }
        let Some(started) = self.protected_since else {
            if detected {
                self.protected_since = Some(now);
            }
            return detected;
        };
        if !detected || now.saturating_duration_since(started) > __AERODYNAMIC_ACTIVE_LIMIT {
            self.protected_since = None;
            self.recovery_started_at = Some(now);
            return false;
        }

        true
    }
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
        let marked_real = real_attribute
            .and_then(|address| child.attribute_bool_at(address).ok())
            .unwrap_or(false);
        if !valid_real_ball_marker(real_attribute, marked_real) {
            continue;
        }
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
        let target_attribute = child.attribute_address("target").ok().flatten();
        let target = read_ball_target(child, target_attribute);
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
    now: Instant,
) -> Result<Option<BallState>, String> {
    let instance = Instance::new(process, cached.address);
    let marked_real = cached
        .real_attribute
        .and_then(|address| instance.attribute_bool_at(address).ok())
        .unwrap_or(false);
    if !valid_real_ball_marker(cached.real_attribute, marked_real) {
        return Ok(None);
    }
    if now
        .checked_duration_since(cached.validated_at)
        .is_some_and(|elapsed| elapsed >= __CACHE_VALIDATION)
    {
        let class = instance.class().map_err(|error| error.to_string())?;
        let real_attribute = instance
            .attribute_address("realBall")
            .map_err(|error| error.to_string())?;
        let marked_real = real_attribute
            .and_then(|address| instance.attribute_bool_at(address).ok())
            .unwrap_or(false);
        let parent = instance
            .parent()
            .map_err(|error| error.to_string())?
            .map(|parent| parent.address);
        if !valid_real_ball_marker(real_attribute, marked_real)
            || parent != Some(cached.folder)
            || !matches!(class.as_str(), "Part" | "MeshPart" | "UnionOperation")
        {
            return Ok(None);
        }
        cached.real_attribute = real_attribute;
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
    let target_before = read_cached_target_value(instance, cached);
    let reported_velocity = read_primitive_vec(
        process,
        cached.primitive,
        offsets::primitive::ASSEMBLY_LINEAR_VELOCITY,
    )
    .filter(|value| valid_vec(*value));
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
        reported_velocity: reported_velocity.unwrap_or_default(),
        reported_velocity_valid: reported_velocity.is_some(),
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
) -> Option<String> {
    Some(read_ball_target(instance, cached.target_attribute))
}

pub(crate) fn read_ball_target(instance: Instance<'_>, target_attribute: Option<usize>) -> String {
    target_attribute
        .and_then(|address| instance.attribute_string_at(address).ok())
        .filter(|target| !target.is_empty())
        .unwrap_or_default()
}

#[path = "validation.rs"]
mod validation;
use super::*;
pub(crate) use validation::*;
