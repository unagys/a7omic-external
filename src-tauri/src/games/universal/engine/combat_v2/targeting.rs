use super::*;

pub(super) fn validate_frame(
    frame: &CombatFrame,
    settings: &UniversalCombatSettingsV2,
    activation: ActivationState,
) -> Option<CombatDropReason> {
    if !activation.focused {
        return Some(CombatDropReason::FocusLost);
    }
    if !activation.authenticated {
        return Some(CombatDropReason::AuthenticationLost);
    }
    if !activation.input_allowed {
        return Some(CombatDropReason::InputBlocked);
    }
    if activation.menu_open {
        return Some(CombatDropReason::MenuOpen);
    }
    if !activation.aimbot_active && !activation.trigger_active && !activation.silent_active {
        return Some(CombatDropReason::Inactive);
    }
    if frame.process.pid == 0 || frame.process.generation == 0 || frame.process.image_identity == 0
    {
        return Some(CombatDropReason::InvalidProcess);
    }
    if frame.viewport_generation == 0
        || frame.bounds.width == 0
        || frame.bounds.height == 0
        || !frame.matrix.data.iter().all(|value| value.is_finite())
        || !finite_vec2(frame.anchor)
        || !finite_vec2(frame.crosshair_anchor)
        || frame.cursor_anchor.is_some_and(|value| !finite_vec2(value))
        || !finite_vec3(frame.camera_position)
        || !finite_vec3(frame.camera_forward)
        || !frame
            .camera_rotation
            .data
            .iter()
            .all(|value| value.is_finite())
    {
        return Some(CombatDropReason::InvalidViewport);
    }
    let viewport_limit = frame
        .render_interval
        .saturating_mul(2)
        .max(Duration::from_millis(8))
        .min(Duration::from_millis(50));
    if frame
        .timestamp_qpc
        .saturating_sub(frame.viewport_timestamp_qpc)
        > viewport_limit
    {
        return Some(CombatDropReason::ViewportStale);
    }
    let world_limit = frame
        .control_interval
        .saturating_mul(2)
        .max(Duration::from_millis(20))
        .min(Duration::from_millis(50));
    if frame
        .timestamp_qpc
        .saturating_sub(frame.world_timestamp_qpc)
        > world_limit
    {
        return Some(CombatDropReason::WorldStale);
    }
    if duration_abs_diff(frame.world_timestamp_qpc, frame.viewport_timestamp_qpc)
        > Duration::from_millis(16)
    {
        return Some(CombatDropReason::FrameSkew);
    }
    let visibility_required = (activation.aimbot_active && settings.aimbot.targeting.wallcheck)
        || (activation.trigger_active && settings.trigger.targeting.wallcheck)
        || (activation.silent_active && settings.silent.targeting.wallcheck);
    if visibility_required
        && (!frame.capabilities.visibility
            || frame.visibility_generation == 0
            || frame
                .timestamp_qpc
                .saturating_sub(frame.visibility_timestamp_qpc)
                > Duration::from_millis(50))
    {
        return Some(CombatDropReason::VisibilityStale);
    }
    let aim_available =
        activation.aimbot_active && output_capability(frame, settings.aimbot.output.mode);
    let trigger_available = activation.trigger_active
        && frame.capabilities.relative_mouse
        && (settings.trigger.precision == UniversalTriggerPrecision::AllowApproximate
            || frame.capabilities.precise_parts);
    let silent_available = activation.silent_active
        && frame.capabilities.camera_read
        && frame.capabilities.primitive_read
        && frame.capabilities.primitive_write;
    (!(aim_available || trigger_available || silent_available))
        .then_some(CombatDropReason::MissingCapability)
}

pub(super) fn best_candidate(
    frame: &CombatFrame,
    settings: &UniversalTargetingSettings,
    activation_epoch: u64,
    enforce_fov: bool,
    enforce_visibility: bool,
    air_states: &HashMap<PlayerKey, AirFallbackState>,
    closest_shape_point: bool,
) -> Option<Candidate> {
    frame
        .players
        .iter()
        .enumerate()
        .filter_map(|(index, player)| {
            build_candidate(
                frame,
                settings,
                activation_epoch,
                index,
                player,
                None,
                enforce_fov,
                enforce_visibility,
                air_states,
                closest_shape_point,
            )
        })
        .min_by(compare_candidates)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn candidate_for_key(
    frame: &CombatFrame,
    settings: &UniversalTargetingSettings,
    activation_epoch: u64,
    key: PlayerKey,
    locked_part: Option<UniversalAimPart>,
    enforce_fov: bool,
    enforce_visibility: bool,
    air_states: &HashMap<PlayerKey, AirFallbackState>,
    closest_shape_point: bool,
) -> Option<Candidate> {
    frame
        .players
        .iter()
        .enumerate()
        .find(|(_, player)| player.key == key)
        .and_then(|(index, player)| {
            build_candidate(
                frame,
                settings,
                activation_epoch,
                index,
                player,
                locked_part,
                enforce_fov,
                enforce_visibility,
                air_states,
                closest_shape_point,
            )
        })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_candidate(
    frame: &CombatFrame,
    settings: &UniversalTargetingSettings,
    activation_epoch: u64,
    player_index: usize,
    player: &PlayerData,
    locked_part: Option<UniversalAimPart>,
    enforce_fov: bool,
    enforce_visibility: bool,
    air_states: &HashMap<PlayerKey, AirFallbackState>,
    closest_shape_point: bool,
) -> Option<Candidate> {
    if player.address == 0
        || player.character_address == 0
        || player.key.player_address == 0
        || player.key.generation == 0
        || !player.health.is_finite()
        || !player.max_health.is_finite()
        || player.health <= 0.0
        || (settings.team_check && player.teammate)
        || (!settings.render_bots && player.bot)
        || (settings.forcefield_check && player.forcefield)
    {
        return None;
    }
    let root = root_position(player).filter(|value| finite_vec3(*value))?;
    let world_distance = root.distance(frame.local_position);
    if !world_distance.is_finite() || world_distance > settings.range {
        return None;
    }
    let airborne = air_states
        .get(&player.key)
        .is_some_and(|state| state.airborne);
    let anchor = resolve_fov_anchor(frame, settings.fov.anchor);
    let mut selected = select_current_part(
        player,
        frame,
        settings,
        activation_epoch,
        locked_part,
        airborne,
        anchor,
    )?;
    if closest_shape_point && settings.fov.unit == UniversalFovUnit::Pixels {
        let (name, _) = logical_part_entry(player, selected.part)?;
        selected.screen = projected_shape_point(player, &name, selected.world, frame, anchor)
            .unwrap_or(selected.screen);
    }
    let direction = sub_vec3(selected.world, frame.camera_position);
    if dot_vec3(frame.camera_forward, direction) <= 0.0 {
        return None;
    }
    if enforce_visibility && settings.wallcheck && selected.visible != Some(true) {
        return None;
    }
    let fov_metric = fov_metric(
        frame,
        selected.world,
        selected.screen,
        settings.fov.unit,
        anchor,
    )?;
    if enforce_fov && settings.fov.gate_enabled && fov_metric > settings.fov.radius {
        return None;
    }
    let health_ratio = if player.max_health > f32::EPSILON {
        (player.health / player.max_health).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let fov_normalized = if settings.fov.radius > f32::EPSILON {
        (fov_metric / settings.fov.radius).max(0.0)
    } else {
        f32::MAX
    };
    let distance_normalized = if settings.range > f32::EPSILON {
        (world_distance / settings.range).max(0.0)
    } else {
        f32::MAX
    };
    let score = match settings.priority {
        UniversalTargetPriority::ClosestToCrosshair => TargetScoreDto {
            total: fov_metric,
            fov: fov_normalized,
            distance: distance_normalized,
            health: health_ratio,
        },
        UniversalTargetPriority::ClosestDistance => TargetScoreDto {
            total: world_distance,
            fov: fov_normalized,
            distance: distance_normalized,
            health: health_ratio,
        },
        UniversalTargetPriority::LowestHealth => TargetScoreDto {
            total: health_ratio,
            fov: fov_normalized,
            distance: distance_normalized,
            health: health_ratio,
        },
        UniversalTargetPriority::Composite => TargetScoreDto {
            total: settings.weights.fov * fov_normalized
                + settings.weights.distance * distance_normalized
                + settings.weights.health * health_ratio,
            fov: fov_normalized,
            distance: distance_normalized,
            health: health_ratio,
        },
    };
    score.total.is_finite().then_some(Candidate {
        player_index,
        key: player.key,
        part: selected.part,
        current_world: selected.world,
        current_screen: selected.screen,
        anchor,
        fov_metric,
        visible: selected.visible,
        score,
    })
}

pub(super) fn compare_candidates(left: &Candidate, right: &Candidate) -> std::cmp::Ordering {
    left.score
        .total
        .total_cmp(&right.score.total)
        .then_with(|| left.key.player_address.cmp(&right.key.player_address))
        .then_with(|| left.key.generation.cmp(&right.key.generation))
        .then_with(|| aim_part_rank(left.part).cmp(&aim_part_rank(right.part)))
}

pub(super) fn output_capability(frame: &CombatFrame, mode: UniversalCombatOutputMode) -> bool {
    match mode {
        UniversalCombatOutputMode::MouseRelative => frame.capabilities.relative_mouse,
        UniversalCombatOutputMode::CameraSmooth | UniversalCombatOutputMode::CameraSnap => {
            frame.capabilities.camera_read && frame.capabilities.camera_write
        }
    }
}

pub(super) fn build_silent_decision(
    frame: &CombatFrame,
    evaluation: FeatureEvaluation,
    settings_revision: u64,
) -> Option<SilentDecision> {
    let player = &frame.players[evaluation.candidate.player_index];
    let (_, _, part_address) = fixed_part_entry(player, evaluation.candidate.part)?;
    (player.character_address != 0 && part_address != 0).then_some(SilentDecision {
        key: evaluation.candidate.key,
        part: evaluation.candidate.part,
        character_address: player.character_address,
        part_address,
        settings_revision,
        world_point: evaluation.predicted_world,
    })
}

pub(super) fn trigger_delay_ms(
    settings: &crate::settings::UniversalTriggerSettings,
    key: PlayerKey,
    settings_revision: u64,
    acquisition: u64,
) -> u16 {
    if settings.delay_mode == UniversalTriggerDelayMode::Fixed
        || settings.delay_min_ms >= settings.delay_max_ms
    {
        return settings.delay_min_ms;
    }
    let span = u64::from(settings.delay_max_ms - settings.delay_min_ms) + 1;
    settings.delay_min_ms
        + (deterministic_hash(
            key,
            settings_revision ^ acquisition.rotate_left(23),
            0xD3_1A,
        ) % span) as u16
}

pub(super) fn deterministic_roll(key: PlayerKey, revision: u64, salt: u64) -> u8 {
    (deterministic_hash(key, revision, salt) % 100 + 1) as u8
}

pub(super) fn deterministic_hash(key: PlayerKey, revision: u64, salt: u64) -> u64 {
    let mut value = key.player_address as u64
        ^ key.generation.rotate_left(17)
        ^ revision.rotate_left(31)
        ^ salt;
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}
