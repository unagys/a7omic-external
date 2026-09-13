mod __mechanics {
    pub(crate) const __fall_unavailable: &str =
        "Unavailable: VD fall-state prevention has no supported external implementation";
}
pub(crate) use __mechanics::__fall_unavailable;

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
    ViolenceDistrictCombatSettings, ViolenceDistrictExternalSettings, ViolenceDistrictJumpMode,
    ViolenceDistrictParryMode, ViolenceDistrictVisualSettings,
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

pub(crate) const __universe_id: u64 = 6_739_698_191;

const __visual_refresh_interval: Duration = Duration::from_millis(500);
const __parry_player_max_age: Duration = Duration::from_millis(100);
const __parry_view_max_age: Duration = Duration::from_millis(50);
const __parry_key_hold_ms: u16 = 30;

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
        if player.character_address == 0 {
            player.health = f32::NAN;
            player.max_health = f32::NAN;
            player.life_state = crate::services::players::PlayerLifeState::Unknown;
            player.equipped_tool = None;
            continue;
        }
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
        let (survivor_state, control) =
            self::status_reader::read_actor_state(process, player.character_address, health);
        player.control = control;
        player.equipped_tool =
            self::__item::read(process, player.key.player_address, player.character_address)
                .map(|item| item.name);
        self::player_role::apply_survivor_evidence(player, survivor_state);
    }
    Ok(())
}

fn exact_scene_settings(visuals: &ViolenceDistrictVisualSettings) -> UniversalEspSettings {
    UniversalEspSettings {
        enabled: visuals.esp && (visuals.survivor_esp || visuals.killer_esp),
        team_check: false,
        team_esp: true,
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

fn external_config(settings: ViolenceDistrictExternalSettings) -> __external_features::Config {
    __external_features::Config {
        round: settings.round_status,
        chase: settings.chase_assist,
        stalker: settings.stalker_assist,
        stalker_key: settings.stalker_key,
        cure: settings.cure_predictor,
        hidden: settings.hidden_assist,
        hidden_key: settings.hidden_key,
        ability_hazard: settings.ability_hazard_esp,
        npc: settings.scp_esp,
    }
}

fn game_demand(runtime: &Runtime, settings: &AppSettings) -> GameDemand {
    let district = &settings.violence_district;
    let visuals = &district.visuals;
    let external = external_config(district.external);
    let input_busy = runtime.input_pending
        || runtime.crouch.active()
        || runtime.flashlight.active()
        || runtime.sprint.active()
        || runtime.actions.busy()
        || __actions::any_action(district)
        || district.combat.auto_attack
        || district.combat.auto_parry
        || district.combat.flashlight_assist
        || district.player.auto_crouch
        || district.world.auto_skill_check
        || district.world.auto_heal_skill_check;

    GameDemand {
        silent_aim_only: true,
        dynamic_world: true,
        full_skeleton: (visuals.esp && (visuals.survivor_esp || visuals.killer_esp))
            || district.silent_aim.binding.enabled
            || district.aim.mode != crate::settings::ViolenceDistrictAimMode::Off
            || district.aim.show_prediction
            || district.combat.target_indicator
            || district.combat.attack_range_indicator
            || district.combat.auto_attack
            || district.combat.lunge_assist
            || district.combat.auto_parry
            || district.combat.flashlight_assist
            || district.player.auto_crouch
            || external.chase
            || runtime.external.killer_roster_needed(external),
        input_busy,
        camera_busy: runtime.input_pending
            || runtime.crouch.busy()
            || runtime.flashlight.busy()
            || runtime.actions.busy(),
        full_rate_control: input_busy
            || district.silent_aim.binding.enabled
            || district.aim.mode != crate::settings::ViolenceDistrictAimMode::Off
            || district.aim.show_prediction
            || district.combat.flashlight_assist
            || district.player.auto_sprint
            || district.player.auto_crouch
            || district.player.third_person
            || district.player.no_camera_shake
            || external.npc
            || external.round
            || external.chase
            || external.ability_hazard
            || runtime.external.killer_roster_needed(external)
            || (external.cure && runtime.external.cure_observed())
            || runtime.player_camera.active(),
        ..Default::default()
    }
}

#[cfg(test)]
fn exact_scene_players(
    roster: &PlayerRosterSnapshot,
    local: Option<&PlayerSnapshot>,
    visuals: &ViolenceDistrictVisualSettings,
) -> Vec<PlayerSnapshot> {
    outline_players(roster, local, visuals, None, None)
}

fn outline_players(
    roster: &PlayerRosterSnapshot,
    local: Option<&PlayerSnapshot>,
    visuals: &ViolenceDistrictVisualSettings,
    target: Option<crate::services::players::PlayerKey>,
    target_range: Option<f32>,
) -> Vec<PlayerSnapshot> {
    let selected = |player: &PlayerSnapshot| {
        target_range.is_some_and(|range| player.distance <= range)
            && target.is_none_or(|key| key == player.key)
            && self::player_role::can_act(player)
    };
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
            selected(player)
                || match self::player_role::detect_player_role(player) {
                    self::player_role::ViolenceDistrictRole::Survivor => {
                        visuals.esp && visuals.survivor_esp
                    }
                    self::player_role::ViolenceDistrictRole::Killer => {
                        visuals.esp && visuals.killer_esp
                    }
                    self::player_role::ViolenceDistrictRole::Unknown => false,
                }
        })
        .filter(|player| {
            player.distance.is_finite()
                && player.distance >= 0.0
                && (selected(player)
                    || __visibility::distance_opacity(
                        player.distance,
                        __visibility::player_limit(visuals),
                        visuals.fade_by_distance,
                    ) > 0.0)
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
    crouch: __crouch::Crouch,
    flashlight: __flashlight::Flashlight,
    sprint: __sprint::Sprint,
    actions: __actions::ActionRuntime,
    action_notes: __action_status::Notes,
    action_text: String,
    input_pending: bool,
    attack_note: Option<&'static str>,
    parry_note: Option<&'static str>,
    alerts: AlertState,
    avatar_reader: Option<TargetProcess>,
    avatar_error: Option<String>,
    avatar_scene: ExactSceneCache,
    muted_visuals: Option<(
        ViolenceDistrictVisualSettings,
        ViolenceDistrictVisualSettings,
    )>,
    character_depth: Arc<[crate::shared::frame::DepthMesh]>,
    radar_geometry: Option<crate::shared::frame::WorldGeometry>,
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
    external: __external_features::Features,
    visuals: ViolenceDistrictVisuals,
    world_observer: Option<WorldObserver>,
    requested_visuals: Option<ViolenceDistrictVisualPlanSettings>,
    last_visual_attempt: Option<Instant>,
}

impl Runtime {
    fn refresh_action_text(
        &mut self,
        flashlight_enabled: bool,
        flashlight_result: &Result<(), __action_status::Failure>,
        external: __external_features::Config,
    ) {
        self.action_text.clear();
        if flashlight_enabled {
            self.action_text.push_str("Flashlight: ");
            match flashlight_result {
                Err(__action_status::Failure::Observation(error)) => {
                    self.action_text.push_str("Observer unavailable: ");
                    self.action_text.push_str(error);
                }
                Err(__action_status::Failure::Input(error)) => {
                    self.action_text.push_str("Input failed: ");
                    self.action_text.push_str(error);
                }
                Ok(()) => self.action_text.push_str(self.flashlight.note()),
            }
        }
        let actions = self.action_notes.text();
        if actions != "Gameplay automation disabled" || !flashlight_enabled {
            if !self.action_text.is_empty() {
                self.action_text.push_str(" | ");
            }
            self.action_text.push_str(actions);
        }
        if external.any() {
            let state = self.external.state(external);
            let statuses = external_statuses(external, &state);
            if !self.action_text.is_empty() {
                self.action_text.push_str(" | ");
            }
            self.action_text.push_str("External: ");
            self.action_text.push_str(&statuses.join("; "));
        }
    }
}

fn external_statuses(
    external: __external_features::Config,
    state: &__external_features::State,
) -> Vec<String> {
    let mut statuses = Vec::new();
    if external.round {
        statuses.push(format!("Round: {}", state.round_status));
    }
    if external.chase {
        statuses.push(format!("Chase: {}", state.chase_assist));
    }
    if external.stalker {
        statuses.push(format!("Stalker: {}", state.stalker_assist));
    }
    if external.cure {
        statuses.push(format!("Cure: {}", state.cure_predictor));
    }
    if external.hidden {
        statuses.push(format!("Hidden: {}", state.hidden_assist));
    }
    if external.ability_hazard {
        statuses.push(format!("Ability/Hazard: {}", state.ability_hazard_esp));
    }
    if external.npc {
        statuses.push(format!("SCP: {}", state.scp_esp));
    }
    statuses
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
mod tests {
    use super::*;

    #[test]
    fn includes_scp_observer_status() {
        let external = __external_features::Config {
            npc: true,
            ..Default::default()
        };
        let state = __external_features::State {
            scp_esp: "2 current SCP models; allegiance is unknown".into(),
            ..Default::default()
        };

        assert_eq!(
            external_statuses(external, &state),
            ["SCP: 2 current SCP models; allegiance is unknown"]
        );
    }
}
