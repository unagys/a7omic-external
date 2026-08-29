use super::*;

pub(crate) fn resolve_fov_anchor(frame: &CombatFrame, anchor: UniversalFovAnchor) -> Vec2 {
    match anchor {
        UniversalFovAnchor::Auto => frame.anchor,
        UniversalFovAnchor::Crosshair => frame.crosshair_anchor,
        UniversalFovAnchor::Cursor => frame
            .cursor_anchor
            .filter(|value| finite_vec2(*value))
            .unwrap_or(frame.crosshair_anchor),
    }
}

pub(crate) fn combat_fov_radius_pixels(
    frame: &CombatFrame,
    settings: &UniversalFovSettings,
) -> Option<f32> {
    if !settings.radius.is_finite() || settings.radius <= 0.0 {
        return None;
    }
    if settings.unit == UniversalFovUnit::Pixels {
        return Some(settings.radius);
    }
    let forward = normalize_vec3(frame.camera_forward)?;
    let right = normalize_vec3(Vec3 {
        x: frame.camera_rotation.data[0],
        y: frame.camera_rotation.data[3],
        z: frame.camera_rotation.data[6],
    })?;
    let radians = settings.radius.clamp(0.01, 89.0).to_radians();
    let distance = 100.0;
    let center_world = add_vec3(frame.camera_position, scale_vec3(forward, distance));
    let edge_direction = normalize_vec3(add_vec3(
        scale_vec3(forward, radians.cos()),
        scale_vec3(right, radians.sin()),
    ))?;
    let edge_world = add_vec3(frame.camera_position, scale_vec3(edge_direction, distance));
    let center = world_to_screen(
        center_world,
        frame.matrix,
        frame.bounds.width as f32,
        frame.bounds.height as f32,
    )?;
    let edge = world_to_screen(
        edge_world,
        frame.matrix,
        frame.bounds.width as f32,
        frame.bounds.height as f32,
    )?;
    screen_distance(center, edge)
        .is_finite()
        .then(|| screen_distance(center, edge))
}

pub(in super::super) fn aim_part_rank(part: UniversalAimPart) -> usize {
    __AIM_PARTS
        .iter()
        .position(|candidate| *candidate == part)
        .unwrap_or(usize::MAX)
}

pub(in super::super) fn debounce_ready(
    debounce: &mut Debounce,
    now: Duration,
    sequence: u64,
    dwell: Duration,
    samples: u8,
) -> bool {
    let started_at = debounce.started_at.get_or_insert(now);
    if debounce.last_sequence != sequence {
        debounce.samples = debounce.samples.saturating_add(1);
        debounce.last_sequence = sequence;
    }
    now.saturating_sub(*started_at) >= dwell || debounce.samples >= samples
}

#[derive(Clone, Copy, Debug, Default)]
pub(in super::super) struct PredictionTiming {
    pub(in super::super) capture_age_ms: f32,
    pub(in super::super) dispatch_ms: f32,
    pub(in super::super) network_ms: f32,
    pub(in super::super) effective_lead_ms: f32,
}

#[derive(Clone, Copy, Debug)]
pub(in super::super) enum TargetChannel {
    Aim,
    Silent,
    Trigger,
}

#[derive(Clone, Copy, Debug)]
pub(in super::super) struct FeatureEvaluation {
    pub(in super::super) candidate: Candidate,
    pub(in super::super) predicted_world: Vec3,
    pub(in super::super) predicted_screen: Vec2,
    pub(in super::super) estimate: MotionEstimate,
    pub(in super::super) timing: PredictionTiming,
    pub(in super::super) trajectory_screen: [Option<Vec2>; 17],
    pub(in super::super) lock_age_ms: Option<f32>,
    pub(in super::super) challenger_margin: Option<f32>,
    pub(in super::super) challenger_dwell_ms: Option<f32>,
    pub(in super::super) lock_event: Option<CombatLockEvent>,
    pub(in super::super) fov_unit: UniversalFovUnit,
    pub(in super::super) fov_anchor: UniversalFovAnchor,
}

impl FeatureEvaluation {
    pub(in super::super) fn telemetry(
        self,
        frame: &CombatFrame,
        output: Option<UniversalCombatOutputMode>,
    ) -> TargetingTelemetryDto {
        let selected_shape = frame
            .players
            .get(self.candidate.player_index)
            .and_then(|player| {
                let (name, _) = logical_part_entry(player, self.candidate.part)?;
                projected_part_bounds(
                    player,
                    &name,
                    self.predicted_world,
                    frame,
                    1.0,
                    UniversalTriggerPrecision::AllowApproximate,
                )
            });
        TargetingTelemetryDto {
            frame_id: frame.frame_id,
            target_player_address: Some(self.candidate.key.player_address),
            target_generation: Some(self.candidate.key.generation),
            target_part: Some(self.candidate.part),
            current_world_point: Some(self.candidate.current_world),
            predicted_world_point: Some(self.predicted_world),
            current_screen_point: Some(self.candidate.current_screen),
            predicted_screen_point: Some(self.predicted_screen),
            trajectory_screen_points: self.trajectory_screen.into_iter().flatten().collect(),
            selected_shape_min: selected_shape.map(|bounds| bounds.minimum),
            selected_shape_max: selected_shape.map(|bounds| bounds.maximum),
            selected_shape_points: selected_shape
                .map(|bounds| bounds.hull[..bounds.hull_len as usize].to_vec())
                .unwrap_or_default(),
            score: Some(self.candidate.score),
            fov_metric: Some(self.candidate.fov_metric),
            fov_unit: Some(self.fov_unit),
            fov_anchor: Some(self.fov_anchor),
            anchor_point: Some(self.candidate.anchor),
            capture_age_ms: Some(self.timing.capture_age_ms),
            dispatch_ms: Some(self.timing.dispatch_ms),
            network_ms: Some(self.timing.network_ms),
            effective_lead_ms: Some(self.timing.effective_lead_ms),
            raw_velocity: self.estimate.raw_velocity,
            history_velocity: self.estimate.history_velocity,
            acceleration: self.estimate.acceleration,
            motion_confidence: Some(self.estimate.confidence),
            raw_velocity_rejected: self.estimate.raw_velocity_rejected,
            lock_age_ms: self.lock_age_ms,
            challenger_margin: self.challenger_margin,
            challenger_dwell_ms: self.challenger_dwell_ms,
            lock_event: self.lock_event,
            visibility: self.candidate.visible,
            requested_output: output,
            approximate_shape: selected_shape.is_some_and(|bounds| bounds.approximate),
            ..Default::default()
        }
    }
}
