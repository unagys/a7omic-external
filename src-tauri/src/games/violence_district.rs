#[path = "violence_district/__action_feedback.rs"]
mod __action_feedback;
#[path = "violence_district/__action_observer.rs"]
mod __action_observer;
#[path = "violence_district/__action_prompt.rs"]
mod __action_prompt;
#[path = "violence_district/__action_status.rs"]
mod __action_status;
#[path = "violence_district/__action_target.rs"]
mod __action_target;
#[path = "violence_district/__action_types.rs"]
mod __action_types;
#[path = "violence_district/__actions.rs"]
mod __actions;
#[path = "violence_district/__animations.rs"]
mod __animations;
#[path = "violence_district/__attack.rs"]
mod __attack;
#[path = "violence_district/__attack_range.rs"]
mod __attack_range;
#[path = "violence_district/__gate_power.rs"]
mod __gate_power;
#[path = "violence_district/__generator_skill_check.rs"]
mod __generator_skill_check;
#[path = "violence_district/__generator_skill_check_observer.rs"]
mod __generator_skill_check_observer;
#[path = "violence_district/__generator_skill_check_runtime.rs"]
mod __generator_skill_check_runtime;
#[path = "violence_district/__parry.rs"]
mod __parry;
#[path = "violence_district/__parry_observer.rs"]
mod __parry_observer;
#[path = "violence_district/__parry_runtime.rs"]
mod __parry_runtime;
#[path = "violence_district/__runtime.rs"]
mod __runtime;
#[path = "violence_district/__runtime_render.rs"]
mod __runtime_render;
#[path = "violence_district/__targeting.rs"]
mod __targeting;
#[path = "violence_district/__visibility.rs"]
mod __visibility;
#[path = "violence_district/alerts.rs"]
mod alerts;
#[path = "violence_district/player_camera.rs"]
mod player_camera;
#[path = "violence_district/player_esp.rs"]
mod player_esp;
#[allow(dead_code)]
#[path = "violence_district/player_role.rs"]
pub(crate) mod player_role;
#[allow(dead_code)]
#[path = "violence_district/player_state.rs"]
pub(crate) mod player_state;
#[allow(dead_code)]
#[path = "violence_district/status_reader.rs"]
pub(crate) mod status_reader;
#[allow(dead_code)]
#[path = "violence_district/visual_plan.rs"]
pub(crate) mod visual_plan;
#[allow(dead_code)]
#[path = "violence_district/visuals.rs"]
pub(crate) mod visuals;
#[allow(dead_code)]
#[path = "violence_district/world_observer.rs"]
mod world_observer;
#[path = "violence_district/world_overlay.rs"]
mod world_overlay;

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::games::game_runtime::{
    GameCapabilities, GameDemand, GameFrameHost, GameFrameSource, GameModifierHost,
    GameNotificationKind, GameNotificationRequest, GameRuntime, PlayerEnrichment,
};
use crate::platform::process_session::ResolvedAddresses;
use crate::process::{TargetProcess, WindowBounds};
use crate::sdk::Instance;
use crate::services::players::{
    PlayerKey, PlayerLifeState, PlayerRosterSnapshot, PlayerSnapshot, read_character_health,
};
use crate::services::world::{WorldEntityKind, WorldObservation, WorldSnapshot};
use crate::settings::{
    AppSettings, FastFlagSettings, PlayerJump, PlayerModsSettings, UniversalEspSettings,
    ViolenceDistrictCombatSettings, ViolenceDistrictJumpMode, ViolenceDistrictParryMode,
    ViolenceDistrictVisualSettings,
};
use crate::shared::frame::RenderFrame;
use crate::shared::render::{draw_crosshair, parse_color, with_alpha};
use crate::state::GameProfile;

use self::__generator_skill_check_runtime::GeneratorSkillCheckRuntime;
use self::__parry::{ParryDecision, ParryEngine, ParryFrame};
use self::__parry_observer::ParryObserver;
use self::alerts::AlertState;
use self::player_camera::PlayerCamera;
use self::visual_plan::{
    ViolenceDistrictVisualSettings as ViolenceDistrictVisualPlanSettings, settings_from_app,
};
use self::visuals::ViolenceDistrictVisuals;
use self::world_observer::WorldObserver;
use super::universal::engine::scene::ExactSceneCache;

const __VISUAL_REFRESH_INTERVAL: Duration = Duration::from_millis(500);
const __PARRY_PLAYER_MAX_AGE: Duration = Duration::from_millis(100);
const __PARRY_VIEW_MAX_AGE: Duration = Duration::from_millis(50);
const __PARRY_KEY_HOLD_MS: u16 = 30;

fn generator_in_range(
    world: Option<&WorldSnapshot>,
    max_distance: f32,
    local: Option<&PlayerSnapshot>,
    now_ms: u64,
) -> bool {
    if !max_distance.is_finite() {
        return false;
    }
    let Some(position) = local
        .filter(|local| __action_types::fresh(local.updated_at_ms, now_ms))
        .and_then(|local| local.position)
    else {
        return false;
    };
    let max_distance = max_distance.clamp(1.0, 50.0);
    world
        .filter(|snapshot| snapshot.sequence != 0 && alerts::snapshot_is_fresh(snapshot, now_ms))
        .is_some_and(|snapshot| {
            snapshot.entities.iter().any(|entity| {
                let distance = position.distance(entity.position);
                entity.kind == WorldEntityKind::Generator
                    && entity.key.address != 0
                    && entity.key.generation != 0
                    && entity.generator_progress.is_none_or(|progress| {
                        progress.is_finite() && (0.0..1.0).contains(&progress)
                    })
                    && distance.is_finite()
                    && distance <= max_distance
            })
        })
}

fn enrich_players(
    process: &TargetProcess,
    _addresses: &ResolvedAddresses,
    _settings: &AppSettings,
    players: &mut [PlayerSnapshot],
) -> Result<(), String> {
    for player in players {
        let health =
            read_character_health(process, Instance::new(process, player.character_address));
        match (health.current, health.maximum) {
            (Some(current), Some(maximum))
                if current.is_finite()
                    && maximum.is_finite()
                    && current >= 0.0
                    && maximum > 0.0
                    && current <= maximum =>
            {
                player.health = current;
                player.max_health = maximum;
            }
            _ => {
                player.health = f32::NAN;
                player.max_health = f32::NAN;
            }
        }
        player.life_state = if self::player_role::detect_player_role(player)
            == self::player_role::ViolenceDistrictRole::Survivor
        {
            match self::status_reader::read_survivor_state(
                process,
                player.character_address,
                health,
            ) {
                self::player_state::ViolenceDistrictPlayerState::Alive => PlayerLifeState::Alive,
                self::player_state::ViolenceDistrictPlayerState::Injured => {
                    PlayerLifeState::Injured
                }
                self::player_state::ViolenceDistrictPlayerState::Downed => PlayerLifeState::Downed,
                self::player_state::ViolenceDistrictPlayerState::Carried => {
                    PlayerLifeState::Carried
                }
                self::player_state::ViolenceDistrictPlayerState::Hooked => PlayerLifeState::Hooked,
                self::player_state::ViolenceDistrictPlayerState::Unknown => {
                    PlayerLifeState::Unknown
                }
            }
        } else {
            PlayerLifeState::Unknown
        };
    }
    Ok(())
}

fn exact_scene_settings(visuals: &ViolenceDistrictVisualSettings) -> UniversalEspSettings {
    UniversalEspSettings {
        enabled: visuals.esp && visuals.killer_esp,
        team_check: false,
        wallcheck: true,
        render_bots: true,
        max_distance: __visibility::player_limit(visuals),
        not_visible_color: visuals.killer_color.clone(),
        ..Default::default()
    }
}

fn avatar_cards_enabled(visuals: &ViolenceDistrictVisualSettings) -> bool {
    visuals.esp
        && (visuals.survivor_esp && visuals.survivor_avatar
            || visuals.killer_esp && visuals.killer_avatar)
}

fn game_demand(runtime: &Runtime, settings: &AppSettings) -> GameDemand {
    let district = &settings.violence_district;
    let visuals = &district.visuals;
    let input_busy = runtime.input_pending
        || runtime.actions.busy()
        || __actions::any_action(district)
        || district.combat.auto_attack
        || district.combat.auto_parry
        || district.world.auto_skill_check
        || district.world.auto_heal_skill_check;

    GameDemand {
        dynamic_world: true,
        full_skeleton: (visuals.esp && (visuals.survivor_esp || visuals.killer_esp))
            || district.combat.target_indicator
            || district.combat.attack_range_indicator
            || district.combat.auto_attack
            || district.combat.lunge_assist
            || district.combat.auto_parry,
        input_busy,
        full_rate_control: input_busy,
        ..Default::default()
    }
}

fn exact_scene_players(
    roster: &PlayerRosterSnapshot,
    local: Option<&PlayerSnapshot>,
    visuals: &ViolenceDistrictVisualSettings,
) -> Vec<PlayerSnapshot> {
    roster
        .players
        .iter()
        .filter(|player| match local {
            Some(local) => {
                player.key != local.key && player.character_address != local.character_address
            }
            None => player.distance > 1.0,
        })
        .filter(|player| {
            matches!(
                self::player_role::detect_player_role(player),
                self::player_role::ViolenceDistrictRole::Killer if visuals.killer_esp
            )
        })
        .filter(|player| {
            player.distance.is_finite()
                && player.distance >= 0.0
                && __visibility::distance_opacity(
                    player.distance,
                    __visibility::player_limit(visuals),
                    visuals.fade_by_distance,
                ) > 0.0
        })
        .cloned()
        .map(|mut player| {
            if !player.health.is_finite() || player.health <= 0.0 {
                player.health = 1.0;
            }
            if !player.max_health.is_finite() || player.max_health <= 0.0 {
                player.max_health = 1.0;
            }
            player
        })
        .collect()
}

#[derive(Default)]
pub(crate) struct Runtime {
    actions: __actions::ActionRuntime,
    action_notes: __action_status::Notes,
    input_pending: bool,
    attack_note: Option<&'static str>,
    parry_note: Option<&'static str>,
    alerts: AlertState,
    avatar_reader: Option<TargetProcess>,
    avatar_error: Option<String>,
    avatar_scene: ExactSceneCache,
    latest_players: PlayerRosterSnapshot,
    last_attack: Option<Instant>,
    last_attack_attempt: Option<Instant>,
    last_parry: Option<Instant>,
    parry: ParryEngine,
    parry_local: Option<(PlayerKey, usize, u16)>,
    parry_observer: Option<ParryObserver>,
    target_view: Option<(GameFrameSource, Instant)>,
    generator_skill_check: GeneratorSkillCheckRuntime,
    player_camera: PlayerCamera,
    camera_error: Option<String>,
    visual_error: Option<String>,
    latest_world: Option<WorldSnapshot>,
    world_error: Option<String>,
    world_scene: world_overlay::SceneCache,
    world_depth: Arc<[crate::shared::frame::DepthMesh]>,
    depth_error: Option<String>,
    world_depth_ignored: Arc<[usize]>,
    world_depth_sequence: u64,
    visuals: ViolenceDistrictVisuals,
    world_observer: Option<WorldObserver>,
    requested_visuals: Option<ViolenceDistrictVisualPlanSettings>,
    last_visual_attempt: Option<Instant>,
}

fn killer_facing_dot(
    player: &PlayerSnapshot,
    local_position: crate::shared::shared_math::Vec3,
) -> Option<f32> {
    let position = player.position?;
    let rotation = ["HumanoidRootPart", "LowerTorso", "Torso", "UpperTorso"]
        .iter()
        .find_map(|name| player.part_rotations.get(*name).copied())?;
    let forward_x = -rotation.data[2];
    let forward_z = -rotation.data[8];
    let direction_x = local_position.x - position.x;
    let direction_z = local_position.z - position.z;
    let forward_length = (forward_x * forward_x + forward_z * forward_z).sqrt();
    let direction_length = (direction_x * direction_x + direction_z * direction_z).sqrt();
    if !forward_length.is_finite()
        || !direction_length.is_finite()
        || forward_length <= 0.0001
        || direction_length <= 0.0001
    {
        return None;
    }

    Some(
        ((forward_x * direction_x + forward_z * direction_z) / (forward_length * direction_length))
            .clamp(-1.0, 1.0),
    )
}

fn killer_closing_speed(
    player: &PlayerSnapshot,
    local_position: crate::shared::shared_math::Vec3,
) -> Option<f32> {
    let position = player.position?;
    let velocity = player.root_velocity?;
    let direction_x = local_position.x - position.x;
    let direction_z = local_position.z - position.z;
    let length = (direction_x * direction_x + direction_z * direction_z).sqrt();
    if !length.is_finite() || length <= 0.0001 {
        return None;
    }

    Some((velocity.x * direction_x + velocity.z * direction_z) / length)
}

#[cfg(test)]
#[path = "violence_district/violence_district_tests.rs"]
mod violence_district_tests;

#[cfg(test)]
#[path = "violence_district/__targeting_tests.rs"]
mod __targeting_tests;

#[cfg(test)]
#[path = "violence_district/__attack_tests.rs"]
mod __attack_tests;
