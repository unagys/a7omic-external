use std::time::{Duration, Instant};

use crate::games::game_runtime::GameModifierHost;
use crate::offsets;
use crate::process::{ProcessMemory, read_value};
use crate::sdk::Instance;
use crate::services::players::PlayerLifeState;
use crate::services::value_lease::ValueLease;
use crate::settings::ViolenceDistrictPlayerSettings;
use crate::shared::shared_math::Vec3;

use super::player_state::ViolenceDistrictPlayerState;

const __REFRESH_INTERVAL: Duration = Duration::from_millis(500);
const __THIRD_PERSON_MIN_ZOOM: f32 = 8.0;
const __THIRD_PERSON_MAX_ZOOM: f32 = 30.0;
const __CLASSIC_CAMERA_MODE: i32 = 0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct PlayerCameraPlan {
    pub(super) min_zoom: Option<f32>,
    pub(super) max_zoom: Option<f32>,
    pub(super) camera_mode: Option<i32>,
    pub(super) camera_offset: Option<Vec3>,
}

pub(super) fn camera_plan(settings: ViolenceDistrictPlayerSettings) -> PlayerCameraPlan {
    PlayerCameraPlan {
        min_zoom: settings.third_person.then_some(__THIRD_PERSON_MIN_ZOOM),
        max_zoom: settings.third_person.then_some(__THIRD_PERSON_MAX_ZOOM),
        camera_mode: settings.third_person.then_some(__CLASSIC_CAMERA_MODE),
        camera_offset: settings.no_camera_shake.then_some(Vec3::default()),
    }
}

pub(super) fn clear_stun_allowed(enabled: bool, state: ViolenceDistrictPlayerState) -> bool {
    enabled
        && matches!(
            state,
            ViolenceDistrictPlayerState::Alive
                | ViolenceDistrictPlayerState::Injured
                | ViolenceDistrictPlayerState::Unknown
        )
}

#[derive(Default)]
pub(super) struct PlayerCamera {
    local_player: usize,
    character: usize,
    humanoid: usize,
    min_zoom: ValueLease<f32>,
    max_zoom: ValueLease<f32>,
    camera_mode: ValueLease<i32>,
    camera_offset: ValueLease<Vec3>,
    requested: Option<PlayerCameraPlan>,
    requested_no_stun: Option<bool>,
    last_refresh: Option<Instant>,
    stun_allowed: bool,
}

impl PlayerCamera {
    pub(super) fn stun_allowed(&self) -> bool {
        self.stun_allowed
    }

    pub(super) fn update(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: ViolenceDistrictPlayerSettings,
        now: Instant,
    ) -> Result<bool, String> {
        self.refresh_stun(host, settings.no_stun);
        let plan = camera_plan(settings);
        let changed = self.requested != Some(plan);
        let no_stun_changed = self.requested_no_stun != Some(settings.no_stun);
        let character_changed = host.local_snapshot().is_some_and(|local| {
            local.character_address != 0 && local.character_address != self.character
        });
        let refresh_due = self
            .last_refresh
            .is_none_or(|last| now.saturating_duration_since(last) >= __REFRESH_INTERVAL);
        if plan == PlayerCameraPlan::default() && !settings.no_stun {
            self.stun_allowed = false;
            let leased = self.min_zoom.active()
                || self.max_zoom.active()
                || self.camera_mode.active()
                || self.camera_offset.active();
            if !changed && !no_stun_changed && (!leased || !refresh_due) {
                return Ok(false);
            }
            let result = self.restore(host.process());
            self.requested = Some(plan);
            self.requested_no_stun = Some(false);
            self.last_refresh = Some(now);
            return result.map(|()| true);
        }
        if !changed && !no_stun_changed && !refresh_due {
            if plan.camera_offset.is_none() {
                return Ok(false);
            }
            if !character_changed && self.humanoid != 0 {
                self.camera_offset.apply(
                    host.process(),
                    self.humanoid + offsets::humanoid::CAMERA_OFFSET,
                    Vec3::default(),
                )?;
                return Ok(true);
            }
        }

        let result = (|| {
            self.refresh(host)?;
            self.apply(host.process(), plan)?;
            Ok(())
        })();
        if result.is_err() {
            self.stun_allowed = false;
        }
        self.requested = Some(plan);
        self.requested_no_stun = Some(settings.no_stun);
        self.last_refresh = Some(now);
        result.map(|()| true)
    }

    pub(super) fn restore(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {
        let results = [
            self.min_zoom.restore(process),
            self.max_zoom.restore(process),
            self.camera_mode.restore(process),
            self.camera_offset.restore(process),
        ];
        let error = results.into_iter().find_map(Result::err);
        if error.is_none() {
            self.local_player = 0;
            self.character = 0;
            self.humanoid = 0;
            self.requested = None;
            self.requested_no_stun = None;
            self.last_refresh = None;
            self.stun_allowed = false;
        }
        error.map_or(Ok(()), Err)
    }

    fn apply(&mut self, process: &dyn ProcessMemory, plan: PlayerCameraPlan) -> Result<(), String> {
        let result = (|| {
            apply_or_restore(
                &mut self.min_zoom,
                process,
                self.local_player + offsets::player::MIN_ZOOM_DISTANCE,
                plan.min_zoom,
            )?;
            apply_or_restore(
                &mut self.max_zoom,
                process,
                self.local_player + offsets::player::MAX_ZOOM_DISTANCE,
                plan.max_zoom,
            )?;
            apply_or_restore(
                &mut self.camera_mode,
                process,
                self.local_player + offsets::player::CAMERA_MODE,
                plan.camera_mode,
            )?;
            if let Some(value) = plan.camera_offset.filter(|_| self.humanoid != 0) {
                self.camera_offset.apply(
                    process,
                    self.humanoid + offsets::humanoid::CAMERA_OFFSET,
                    value,
                )?;
            } else {
                self.camera_offset.restore(process)?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            return match self.restore(process) {
                Ok(()) => Err(error),
                Err(rollback) => Err(format!("{error}; rollback failed: {rollback}")),
            };
        }
        Ok(())
    }

    fn refresh(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
        let process = host.process();
        let players = Instance::new(process, host.data_model())
            .find_class("Players")
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "Players service is unavailable".to_string())?;
        let local_player =
            read_value::<usize>(process, players.address + offsets::player::LOCAL_PLAYER)
                .map_err(|error| error.to_string())?;
        if local_player == 0 {
            return Err("local player is unavailable".to_string());
        }
        if self.local_player != 0 && self.local_player != local_player {
            self.restore_player(process)?;
            self.stun_allowed = false;
        }
        self.local_player = local_player;

        let character = Instance::new(process, local_player)
            .model()
            .map_err(|error| error.to_string())?;
        let humanoid = match character {
            Some(character) => character
                .find_child("Humanoid")
                .map_err(|error| error.to_string())?
                .map(|humanoid| (character.address, humanoid.address)),
            None => None,
        };
        let (character, humanoid) = humanoid.unwrap_or_default();
        if self.character != character {
            self.camera_offset.restore(process)?;
            self.stun_allowed = false;
        }
        self.character = character;
        self.humanoid = humanoid;
        Ok(())
    }

    fn refresh_stun(&mut self, host: &dyn GameModifierHost, enabled: bool) {
        let now_ms = crate::shared::time::unix_ms();
        self.stun_allowed = enabled
            && host.local_snapshot().is_some_and(|local| {
                let state = match local.life_state {
                    PlayerLifeState::Alive => ViolenceDistrictPlayerState::Alive,
                    PlayerLifeState::Injured => ViolenceDistrictPlayerState::Injured,
                    PlayerLifeState::Downed => ViolenceDistrictPlayerState::Downed,
                    PlayerLifeState::Carried => ViolenceDistrictPlayerState::Carried,
                    PlayerLifeState::Hooked => ViolenceDistrictPlayerState::Hooked,
                    PlayerLifeState::Unknown => ViolenceDistrictPlayerState::Unknown,
                };
                super::player_role::detect_player_role(&local)
                    == super::player_role::ViolenceDistrictRole::Survivor
                    && local.character_address != 0
                    && local.health.is_finite()
                    && local.health > 0.0
                    && super::__action_types::fresh_state(local.state_updated_at_ms, now_ms)
                    && clear_stun_allowed(enabled, state)
            });
    }

    fn restore_player(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {
        let results = [
            self.min_zoom.restore(process),
            self.max_zoom.restore(process),
            self.camera_mode.restore(process),
            self.camera_offset.restore(process),
        ];
        results
            .into_iter()
            .find_map(Result::err)
            .map_or(Ok(()), Err)
    }
}

fn apply_or_restore<T: bytemuck::Pod + Copy + PartialEq>(
    lease: &mut ValueLease<T>,
    process: &dyn ProcessMemory,
    address: usize,
    requested: Option<T>,
) -> Result<(), String> {
    if let Some(value) = requested {
        lease.apply(process, address, value)?;
    } else {
        lease.restore(process)?;
    }
    Ok(())
}
