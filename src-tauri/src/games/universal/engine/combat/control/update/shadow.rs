use super::*;

impl UniversalEngine {
    pub(super) fn shadow_diff(
        &self,
        frame_id: u64,
        decision: &CombatDecision,
    ) -> CombatShadowDiffDto {
        let v2_aim = decision.aim.map(|aim| (aim.key, aim.part));
        let legacy_aim = self.aim_lock.map(|aim| (aim.key, aim.bone));
        CombatShadowDiffDto {
            frame_id,
            aimbot: compare_shadow_target(v2_aim, legacy_aim, decision.drop_reason),
            trigger: compare_shadow_key(
                decision.trigger.map(|trigger| trigger.key.player_address),
                self.trigger_target,
                decision.drop_reason,
            ),
            silent: compare_shadow_key(
                decision.silent.map(|silent| silent.key),
                self.silent_target,
                decision.drop_reason,
            ),
            v2_drop_reason: decision.drop_reason,
        }
    }
}

fn compare_shadow_target(
    v2: Option<(PlayerKey, UniversalAimPart)>,
    legacy: Option<(PlayerKey, UniversalAimPart)>,
    drop_reason: Option<CombatDropReason>,
) -> CombatShadowReason {
    match (v2, legacy) {
        (None, None) => CombatShadowReason::BothIdle,
        (Some(_), None) => CombatShadowReason::V2Only,
        (None, Some(_)) if drop_reason.is_some() => CombatShadowReason::V2Dropped,
        (None, Some(_)) => CombatShadowReason::LegacyOnly,
        (Some((v2_key, _)), Some((legacy_key, _))) if v2_key != legacy_key => {
            CombatShadowReason::TargetMismatch
        }
        (Some((_, v2_part)), Some((_, legacy_part))) if v2_part != legacy_part => {
            CombatShadowReason::PartMismatch
        }
        (Some(_), Some(_)) => CombatShadowReason::Match,
    }
}

fn compare_shadow_key<T: PartialEq>(
    v2: Option<T>,
    legacy: Option<T>,
    drop_reason: Option<CombatDropReason>,
) -> CombatShadowReason {
    match (v2, legacy) {
        (None, None) => CombatShadowReason::BothIdle,
        (Some(_), None) => CombatShadowReason::V2Only,
        (None, Some(_)) if drop_reason.is_some() => CombatShadowReason::V2Dropped,
        (None, Some(_)) => CombatShadowReason::LegacyOnly,
        (Some(v2), Some(legacy)) if v2 == legacy => CombatShadowReason::Match,
        (Some(_), Some(_)) => CombatShadowReason::TargetMismatch,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_combat_frame(
    started: Instant,
    frame_id: u64,
    settings_revision: u64,
    players: &std::sync::Arc<[PlayerData]>,
    world_sequence: u64,
    world_updated_at_ms: u64,
    local_position: Vec3,
    matrix: Mat4,
    bounds: WindowBounds,
    anchor: Vec2,
    cursor_anchor: Option<Vec2>,
    process: &TargetProcess,
    camera: Option<CameraAccess<'_>>,
    viewport_generation: Option<u64>,
    viewport_anchor_mode: Option<ViewportAnchorMode>,
    viewport_captured_at: Option<Instant>,
    ping_ms: Option<f32>,
    ping_sampled_at: Option<Instant>,
    visibility: VisibilityStatus,
    render_interval: Duration,
    control_interval: Duration,
    physical_mouse_down: bool,
    physical_events: std::sync::Arc<[PhysicalButtonEvent]>,
    now: Instant,
) -> CombatFrame {
    let timestamp_qpc = now.saturating_duration_since(started);
    let world_age_ms = unix_ms().saturating_sub(world_updated_at_ms);
    let world_timestamp_qpc = timestamp_qpc.saturating_sub(Duration::from_millis(world_age_ms));
    let viewport_timestamp_qpc = viewport_captured_at
        .map(|captured| captured.saturating_duration_since(started))
        .unwrap_or_default();
    let visibility_timestamp_qpc = visibility
        .age_ms
        .map(|age| timestamp_qpc.saturating_sub(Duration::from_millis(age)))
        .unwrap_or_default();
    let camera_position = camera.and_then(|camera| {
        process
            .read::<Vec3>(camera.address + offsets::camera::POSITION)
            .ok()
            .filter(|position| finite_vec3(*position))
    });
    let camera_rotation = camera.and_then(|camera| {
        process
            .read::<Mat3>(camera.address + offsets::camera::ROTATION)
            .ok()
    });
    let camera_forward = camera_rotation
        .map(|rotation| Vec3 {
            x: -rotation.data[2],
            y: -rotation.data[5],
            z: -rotation.data[8],
        })
        .unwrap_or_default();
    let identity = process.identity_token();
    CombatFrame {
        frame_id,
        timestamp_qpc,
        process: CombatProcessIdentity {
            pid: process.pid,
            generation: identity,
            image_identity: identity
                ^ (process.module_base as u64).rotate_left(17)
                ^ process.module_size as u64,
        },
        settings_revision,
        world_sequence,
        world_timestamp_qpc,
        viewport_generation: viewport_generation.unwrap_or_default(),
        viewport_anchor_mode: viewport_anchor_mode.unwrap_or_default(),
        viewport_timestamp_qpc,
        visibility_generation: visibility.generation,
        visibility_timestamp_qpc,
        render_interval,
        control_interval,
        matrix,
        bounds,
        anchor,
        crosshair_anchor: screen_center(bounds),
        cursor_anchor,
        camera_position: camera_position.unwrap_or_default(),
        camera_forward,
        camera_address: camera.map(|camera| camera.address).unwrap_or_default(),
        camera_rotation: camera_rotation.unwrap_or_default(),
        local_position,
        ping_ms,
        ping_timestamp_qpc: ping_sampled_at
            .map(|sampled| sampled.saturating_duration_since(started)),
        physical_mouse_down,
        physical_events,
        capabilities: CombatCapabilities {
            relative_mouse: true,
            camera_read: camera_position.is_some() && camera_rotation.is_some(),
            camera_write: camera.is_some() && process.can_write(),
            primitive_read: process.is_alive(),
            primitive_write: process.can_write(),
            precise_parts: has_precise_parts(players),
            visibility: visibility.capability == VisibilityCapability::Ready,
            trajectory: false,
        },
        players: players.clone(),
    }
}

pub(super) fn silent_status(
    active: bool,
    hook_ready: bool,
    decision: &CombatDecision,
    receipt: &DispatchReceipt,
) -> &'static str {

    use crate::games::universal::engine::combat::dispatch::SilentDispatchPhase;

    if receipt.blocked {
        return "blocked";
    }
    if !active {
        return "disabled";
    }
    if receipt.error.is_some() {
        return "dispatch_error";
    }
    if receipt.silent_restored {
        return "restored";
    }
    if receipt.silent_redirected {
        return "redirected";
    }
    match decision.drop_reason {
        Some(CombatDropReason::Inactive) => "disabled",
        Some(CombatDropReason::VisibilityStale) => "wallcheck_unavailable",
        Some(CombatDropReason::MissingCapability) => "write_unavailable",
        Some(CombatDropReason::NoTarget) => "no_target",
        Some(
            CombatDropReason::AuthenticationLost
            | CombatDropReason::InputBlocked
            | CombatDropReason::MenuOpen,
        ) => "input_blocked",
        Some(
            CombatDropReason::InvalidPrediction
            | CombatDropReason::ProjectileUnavailable
            | CombatDropReason::ProjectileNoSolution
            | CombatDropReason::TrajectoryUnverified,
        ) => "prediction_unavailable",
        Some(_) => "stale_or_unfocused",
        None if receipt.silent_phase == SilentDispatchPhase::Restoring => "restoring",
        None if matches!(
            receipt.silent_phase,
            SilentDispatchPhase::Redirected | SilentDispatchPhase::ClickReplayed,
        ) => "redirecting",
        None if decision.silent.is_none() => "no_target",
        None if !hook_ready => "hook_starting",
        None => "armed",
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(address: usize) -> PlayerKey {
        PlayerKey {
            player_address: address,
            generation: 7,
        }
    }

    #[test]
    fn shadow_target_comparison_explains_every_difference() {
        assert_eq!(
            compare_shadow_target(None, None, None),
            CombatShadowReason::BothIdle
        );
        assert_eq!(
            compare_shadow_target(Some((key(1), UniversalAimPart::Head)), None, None),
            CombatShadowReason::V2Only
        );
        assert_eq!(
            compare_shadow_target(
                None,
                Some((key(1), UniversalAimPart::Head)),
                Some(CombatDropReason::WorldStale),
            ),
            CombatShadowReason::V2Dropped
        );
        assert_eq!(
            compare_shadow_target(
                Some((key(1), UniversalAimPart::Head)),
                Some((key(2), UniversalAimPart::Head)),
                None,
            ),
            CombatShadowReason::TargetMismatch
        );
        assert_eq!(
            compare_shadow_target(
                Some((key(1), UniversalAimPart::Head)),
                Some((key(1), UniversalAimPart::UpperTorso)),
                None,
            ),
            CombatShadowReason::PartMismatch
        );
        assert_eq!(
            compare_shadow_target(
                Some((key(1), UniversalAimPart::Head)),
                Some((key(1), UniversalAimPart::Head)),
                None,
            ),
            CombatShadowReason::Match
        );
    }

    #[test]
    fn shadow_key_comparison_never_uses_untyped_error_text() {
        assert_eq!(
            compare_shadow_key(Some(key(1)), Some(key(2)), None),
            CombatShadowReason::TargetMismatch
        );
        assert_eq!(
            compare_shadow_key(None, Some(key(1)), None),
            CombatShadowReason::LegacyOnly
        );
        assert_eq!(
            compare_shadow_key(Some(key(1)), Some(key(1)), None),
            CombatShadowReason::Match
        );
    }
}
