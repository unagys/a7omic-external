pub(crate) fn find_runtime<'a>(process: &'a dyn ProcessIo, workspace: usize) -> Option<Instance<'a>> {

    let matches = Instance::new(process, workspace)
        .children()
        .ok()?
        .into_iter()
        .filter(|child| child.name().ok().as_deref() == Some("Runtime"))
        .collect::<Vec<_>>();

    (matches.len() == 1).then(|| matches[0])

}

pub(crate) fn singularity_active(process: &dyn ProcessIo, model: usize) -> bool {

    model != 0 && Instance::new(process, model).find_child("SingularityCape").ok().flatten().is_some()

}

pub(crate) fn phantom_active(
    process: &dyn ProcessIo,
    runtime: Option<Instance<'_>>,
    cache: &mut PhantomCache,
    now: Instant,
) -> bool {

    let Some(runtime) = runtime else {

        *cache = PhantomCache::default();
        return false;

    };
    if cache.runtime != runtime.address {
        *cache = PhantomCache { runtime: runtime.address, ..PhantomCache::default() };
    }
    let valid = !cache.markers.is_empty()
        && cache.markers.iter().any(|(marker, weld)| {

            let marker = Instance::new(process, *marker);
            let weld = Instance::new(process, *weld);
            marker.parent().ok().flatten().is_some_and(|parent| parent.address == runtime.address)
                && phantom_name(marker.name().ok().as_deref().unwrap_or_default())
                && weld.parent().ok().flatten().is_some_and(|parent| parent.address == marker.address)
                && weld.class().ok().as_deref() == Some("WeldConstraint")

        });
    if valid && cache.discovered_at.is_some_and(|at| now.saturating_duration_since(at) < cache_validation) {
        return true;
    }
    if !valid && !cache.markers.is_empty() {
        cache.discovered_at = None;
    }
    if cache.discovered_at.is_some_and(|at| now.saturating_duration_since(at) < cache_validation) {
        return false;
    }
    cache.discovered_at = Some(now);
    cache.markers.clear();
    let Ok(children) = runtime.children() else { return false };
    for marker in children {

        if !phantom_name(marker.name().ok().as_deref().unwrap_or_default()) {
            continue;
        }
        if let Some(weld) = marker.find_class("WeldConstraint").ok().flatten() {
            cache.markers.push((marker.address, weld.address));
        }

    }
    !cache.markers.is_empty()

}

pub(crate) fn phantom_name(name: &str) -> bool {

    matches!(name, "maxTransmission" | "transmissionpart")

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
            && self.checked_at.is_some_and(|checked| now.saturating_duration_since(checked) < aerodynamic_scan)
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
        let Ok(tornado_time) = Instance::new(process, tornado).attribute_number("TornadoTime") else {
            return false;
        };
        let mut tornado_time = tornado_time.unwrap_or(1.0);
        if !tornado_time.is_finite() {
            return false;
        }
        if tornado_time == 0.0 {
            tornado_time = 1.0;
        }
        let elapsed = now.saturating_duration_since(self.effect_seen_at.unwrap_or(now)).as_millis() as f64 / 1_000.0;

        self.detected = elapsed < tornado_time + aerodynamic_extra_seconds;
        self.detected

    }

    pub(crate) fn protect(&mut self, ball: usize, detected: bool, now: Instant) -> bool {

        if self
            .recovery_started_at
            .is_some_and(|started| now.saturating_duration_since(started) < aerodynamic_recovery)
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
        if !detected || now.saturating_duration_since(started) > aerodynamic_active_limit {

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
    let alive_parent =
        parent.filter(|parent| parent.name().unwrap_or_default() == "Alive").map(|parent| parent.address);
    let root = model.find_child("HumanoidRootPart").map_err(|error| error.to_string())?;
    let parry = model
        .find_child("Colliders")
        .ok()
        .flatten()
        .and_then(|colliders| colliders.find_child("Parry").ok().flatten());
    let root_primitive = root.and_then(|part| part.primitive().ok().flatten()).filter(|address| *address != 0);
    let parry_primitive = parry.and_then(|part| part.primitive().ok().flatten()).filter(|address| *address != 0);
    let collider_size = root_primitive.and_then(|primitive| {
        read_primitive_vec(process, primitive, offsets::primitive::size()).filter(valid_collider_size)
    });
    Ok(CachedPlayer {
        local_player: player.address,
        model: model.address,
        alive_parent,
        humanoid: None,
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

impl CachedChild {
    pub(crate) fn resolve<'a>(
        &mut self,
        process: &'a dyn ProcessIo,
        parent: usize,
        name: &str,
        now: Instant,
    ) -> Option<Instance<'a>> {

        if self.parent != parent {
            *self = Self { parent, ..Self::default() };
        }
        if parent == 0 {
            return None;
        }
        if let Some(address) = self.address {

            let child = Instance::new(process, address);
            let attached = child.parent().ok().flatten().is_some_and(|owner| owner.address == parent);
            let fresh =
                self.checked_at.is_some_and(|checked| now.saturating_duration_since(checked) < cache_validation);
            if attached && (fresh || child.name().ok().as_deref() == Some(name)) {

                if !fresh {
                    self.checked_at = Some(now);
                }
                return Some(child);

            }
            self.address = None;
            self.checked_at = None;

        }
        if self.checked_at.is_some_and(|checked| now.saturating_duration_since(checked) < cache_validation) {
            return None;
        }
        self.checked_at = Some(now);
        let child = if name == "Runtime" {
            find_runtime(process, parent)
        } else {
            Instance::new(process, parent).find_child(name).ok().flatten()
        };
        let child = child.filter(|child| {
            child
                .parent()
                .ok()
                .flatten()
                .is_some_and(|owner| owner.address == parent)
        });
        self.address = child.map(|child| child.address);
        child

    }
}
