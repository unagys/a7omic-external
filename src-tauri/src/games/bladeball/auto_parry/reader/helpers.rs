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

    (matches.len() == 1).then(|| matches[0])
}

pub(crate) fn singularity_active(process: &dyn ProcessIo, model: usize) -> bool {
    model != 0
        && Instance::new(process, model)
            .find_child("SingularityCape")
            .ok()
            .flatten()
            .is_some()
}

pub(crate) fn phantom_active(_process: &dyn ProcessIo, runtime: Option<Instance<'_>>) -> bool {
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
        read_primitive_vec(process, primitive, offsets::primitive::size()).filter(valid_collider_size)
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

#[path = "validation.rs"]
mod validation;
use super::*;
pub(crate) use validation::*;
