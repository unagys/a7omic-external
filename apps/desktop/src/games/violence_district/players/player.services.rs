mod player_camera {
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

    const __refresh_interval: Duration = Duration::from_millis(500);
    const __third_person_min_zoom: f32 = 8.0;
    const __third_person_max_zoom: f32 = 30.0;
    const __classic_camera_mode: i32 = 0;

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub(super) struct PlayerCameraPlan {
        pub(super) min_zoom: Option<f32>,
        pub(super) max_zoom: Option<f32>,
        pub(super) camera_mode: Option<i32>,
        pub(super) camera_offset: Option<Vec3>,
    }

    pub(super) fn camera_plan(settings: ViolenceDistrictPlayerSettings) -> PlayerCameraPlan {

        PlayerCameraPlan {
            min_zoom: settings.third_person.then_some(__third_person_min_zoom),
            max_zoom: settings.third_person.then_some(__third_person_max_zoom),
            camera_mode: settings.third_person.then_some(__classic_camera_mode),
            camera_offset: settings.no_camera_shake.then_some(Vec3::default()),
        }

    }

    pub(super) fn clear_stun_allowed(enabled: bool, state: ViolenceDistrictPlayerState) -> bool {

        enabled && matches!(
                state,
                ViolenceDistrictPlayerState::Alive | ViolenceDistrictPlayerState::Injured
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
        pub(super) fn active(&self) -> bool {

            self.min_zoom.active() || self.max_zoom.active() || self.camera_mode.active() || self.camera_offset.active()

        }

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
                local.character_address != self.character || local.key.player_address != self.local_player
            });
            let refresh_due =
                self.last_refresh.is_none_or(|last| now.saturating_duration_since(last) >= __refresh_interval);
            if plan == PlayerCameraPlan::default() && !settings.no_stun {

                self.stun_allowed = false;
                if !changed && !no_stun_changed && !self.active() {
                    return Ok(false);
                }
                let result = self.restore(host.process());
                self.requested = Some(plan);
                self.requested_no_stun = Some(false);
                self.last_refresh = Some(now);
                return result.map(|()| true);

            }
            if !changed && !no_stun_changed && !refresh_due && !character_changed && self.local_player != 0 {

                let process = host.process();
                let character = read_value::<usize>(process, self.local_player + offsets::player::__model_instance)
                    .map_err(|error| error.to_string())?;
                let parent = if plan.camera_offset.is_some() && self.humanoid != 0 {
                    read_value::<usize>(process, self.humanoid + offsets::instance::__parent)
                        .map_err(|error| error.to_string())?
                } else {
                    self.character
                };
                if character == self.character && parent == self.character {
                    return self.apply(process, plan).map(|()| true);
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
                self.min_zoom.restore_if_value(process, __third_person_min_zoom),
                self.max_zoom.restore_if_value(process, __third_person_max_zoom),
                self.camera_mode.restore_if_value(process, __classic_camera_mode),
                self.camera_offset.restore_if_value(process, Vec3::default()),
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
                    self.local_player + offsets::player::__min_zoom_distance,
                    plan.min_zoom,
                    __third_person_min_zoom,
                )?;
                apply_or_restore(
                    &mut self.max_zoom,
                    process,
                    self.local_player + offsets::player::__max_zoom_distance,
                    plan.max_zoom,
                    __third_person_max_zoom,
                )?;
                apply_or_restore(
                    &mut self.camera_mode,
                    process,
                    self.local_player + offsets::player::__camera_mode,
                    plan.camera_mode,
                    __classic_camera_mode,
                )?;
                if let Some(value) = plan.camera_offset.filter(|_| self.humanoid != 0) {

                    let current = read_value::<Vec3>(process, self.humanoid + offsets::humanoid::__camera_offset)
                        .map_err(|error| error.to_string())?;
                    if !current.x.is_finite() || !current.y.is_finite() || !current.z.is_finite() {
                        return Err("Humanoid camera offset is invalid".into());
                    }
                    self.camera_offset.ensure(process, self.humanoid + offsets::humanoid::__camera_offset, value)?;

                } else {
                    self.camera_offset.restore_if_value(process, Vec3::default())?;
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
            let local_player = read_value::<usize>(process, players.address + offsets::player::__local_player)
                .map_err(|error| error.to_string())?;
            if local_player == 0 {
                return Err("local player is unavailable".to_string());
            }
            if self.local_player != 0 && self.local_player != local_player {

                self.restore_player(process)?;
                self.stun_allowed = false;

            }
            self.local_player = local_player;

            let character = Instance::new(process, local_player).model().map_err(|error| error.to_string())?;
            let humanoid = match character {

                Some(character) => character
                    .find_child("Humanoid")
                    .map_err(|error| error.to_string())?
                    .map(|humanoid| (character.address, humanoid.address)),
                None => None,

            };
            let (character, humanoid) = humanoid.unwrap_or_default();
            if self.character != character || self.humanoid != humanoid {

                self.camera_offset.restore_if_value(process, Vec3::default())?;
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
                    super::player_role::detect_player_role(&local) == super::player_role::ViolenceDistrictRole::Survivor
                        && super::player_role::can_act(&local)
                        && local.control.immobile != Some(true)
                        && super::action_types::fresh(local.updated_at_ms, now_ms)
                        && super::action_types::fresh_state(local.state_updated_at_ms, now_ms)
                        && clear_stun_allowed(enabled, state)

                });

        }

        fn restore_player(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {

            let results = [
                self.min_zoom.restore_if_value(process, __third_person_min_zoom),
                self.max_zoom.restore_if_value(process, __third_person_max_zoom),
                self.camera_mode.restore_if_value(process, __classic_camera_mode),
                self.camera_offset.restore_if_value(process, Vec3::default()),
            ];
            results.into_iter().find_map(Result::err).map_or(Ok(()), Err)

        }
    }

    fn apply_or_restore<T: bytemuck::Pod + Copy + PartialEq>(
        lease: &mut ValueLease<T>,
        process: &dyn ProcessMemory,
        address: usize,
        requested: Option<T>,
        owned: T,
    ) -> Result<(), String> {

        if let Some(value) = requested {
            lease.ensure(process, address, value)?;
        } else {
            lease.restore_if_value(process, owned)?;
        }
        Ok(())

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/players/player.services/player_camera/inline_tests.rs"]
    mod tests;
}

#[allow(dead_code)]
pub(crate) mod player_role {
    use serde::Serialize;

    use crate::services::players::{PlayerLifeState, PlayerSnapshot};

    use super::player_state::ViolenceDistrictPlayerState;

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub(crate) enum ViolenceDistrictRole {
        Survivor,
        Killer,
        #[default]
        Unknown,
    }

    pub(crate) fn detect_player_role(player: &PlayerSnapshot) -> ViolenceDistrictRole {

        detect_role(player.team_name.as_deref())

    }

    pub(crate) fn can_act(player: &PlayerSnapshot) -> bool {

        if player.key.player_address == 0
            || player.key.generation == 0
            || player.character_address == 0
            || !player.health.is_finite()
            || !player.max_health.is_finite()
            || player.health <= 0.0
            || player.health > player.max_health
        {
            return false;
        }
        match detect_player_role(player) {

            ViolenceDistrictRole::Survivor => matches!(
                player.life_state,
                PlayerLifeState::Alive | PlayerLifeState::Injured
            ),
            // killer snapshots do not consume survivor-only incapacity attributes.
            ViolenceDistrictRole::Killer => matches!(
                player.life_state,
                PlayerLifeState::Alive | PlayerLifeState::Injured | PlayerLifeState::Unknown
            ),
            ViolenceDistrictRole::Unknown => false,

        }

    }

    pub(crate) fn apply_survivor_evidence(player: &mut PlayerSnapshot, state: ViolenceDistrictPlayerState) {

        if player.team_name.as_deref().is_none_or(|team_name| team_name.trim().is_empty())
            && matches!(
                state,
                ViolenceDistrictPlayerState::Carried | ViolenceDistrictPlayerState::Hooked
            )
        {
            player.team_name = Some("Survivors".to_string());
        }
        player.life_state = if detect_player_role(player) == ViolenceDistrictRole::Survivor {
            match state {

                ViolenceDistrictPlayerState::Alive => PlayerLifeState::Alive,
                ViolenceDistrictPlayerState::Injured => PlayerLifeState::Injured,
                ViolenceDistrictPlayerState::Downed => PlayerLifeState::Downed,
                ViolenceDistrictPlayerState::Carried => PlayerLifeState::Carried,
                ViolenceDistrictPlayerState::Hooked => PlayerLifeState::Hooked,
                ViolenceDistrictPlayerState::Unknown => PlayerLifeState::Unknown,

            }
        } else {
            PlayerLifeState::Unknown
        };

    }

    fn detect_role(team_name: Option<&str>) -> ViolenceDistrictRole {

        let Some(team_name) = team_name.map(str::trim) else {
            return ViolenceDistrictRole::Unknown;
        };

        if team_name.eq_ignore_ascii_case("Survivors") {
            ViolenceDistrictRole::Survivor
        } else if team_name.eq_ignore_ascii_case("Killer") {
            ViolenceDistrictRole::Killer
        } else {
            ViolenceDistrictRole::Unknown
        }

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/players/player.services/player_role/inline_tests.rs"]
    mod tests;
}

#[allow(dead_code)]
pub(crate) mod player_state {
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub(crate) enum ViolenceDistrictPlayerState {
        Alive,
        Injured,
        Downed,
        Carried,
        Hooked,
        #[default]
        Unknown,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub(crate) struct ViolenceDistrictStateEvidence {
        pub health: Option<f32>,
        pub max_health: Option<f32>,
        pub knocked: Option<bool>,
        pub is_carried: Option<bool>,
        pub is_hooked: Option<bool>,
        pub hook_progress_depleting: Option<bool>,
    }

    pub(crate) fn detect_state(evidence: ViolenceDistrictStateEvidence) -> ViolenceDistrictPlayerState {

        // the hook timer can remain set after rescue; explicit attachment wins.
        if evidence.is_hooked == Some(true)
            || (evidence.is_hooked.is_none() && evidence.hook_progress_depleting == Some(true))
        {
            return ViolenceDistrictPlayerState::Hooked;
        }
        if evidence.is_carried == Some(true) {
            return ViolenceDistrictPlayerState::Carried;
        }
        if evidence.knocked == Some(true) {
            return ViolenceDistrictPlayerState::Downed;
        }

        if evidence.knocked.is_none()
            && evidence.is_carried.is_none()
            && evidence.is_hooked.is_none()
            && evidence.hook_progress_depleting.is_none()
        {
            return ViolenceDistrictPlayerState::Unknown;
        }

        let (Some(health), Some(max_health)) = (evidence.health, evidence.max_health) else {
            return ViolenceDistrictPlayerState::Unknown;
        };
        if !health.is_finite() || !max_health.is_finite() || health <= 0.0 || max_health <= 0.0 || health > max_health {
            return ViolenceDistrictPlayerState::Unknown;
        }
        if health < max_health {
            return ViolenceDistrictPlayerState::Injured;
        }

        ViolenceDistrictPlayerState::Alive

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/players/player.services/player_state/inline_tests.rs"]
    mod tests;
}

#[allow(dead_code)]
pub(crate) mod status_reader {
    use crate::process::ProcessIo;
    use crate::sdk::Instance;
    use crate::services::players::{CharacterHealth, PlayerControlState};

    use super::player_state::{ViolenceDistrictPlayerState, ViolenceDistrictStateEvidence, detect_state};

    pub(crate) fn read_actor_state(
        process: &dyn ProcessIo,
        character_address: usize,
        health: CharacterHealth,
    ) -> (ViolenceDistrictPlayerState, PlayerControlState) {

        if character_address == 0 {
            return (ViolenceDistrictPlayerState::Unknown, PlayerControlState::default());
        }

        let character = Instance::new(process, character_address);
        let Some(attributes) = character.typed_attributes().ok().flatten() else {
            return (ViolenceDistrictPlayerState::Unknown, PlayerControlState::default());
        };
        let read_bool = |name| attributes.boolean(name);
        let evidence = ViolenceDistrictStateEvidence {
            health: health.current,
            max_health: health.maximum,
            knocked: read_bool("Knocked"),
            is_carried: read_bool("IsCarried"),
            is_hooked: read_bool("IsHooked"),
            hook_progress_depleting: read_bool("HookProgressDepleting"),
        };

        let carrying = read_bool("IsCarrying");
        let control = PlayerControlState {
            profile_actor: false,
            friend: false,
            priority: false,
            ignored: false,
            custom_npc_id: None,
            custom_npc_name: None,
            custom_npc_hostile: false,
            custom_team_id: None,
            custom_team_name: None,
            custom_ally: false,
            in_lobby: None,
            hook_count: attributes
                .number("HookCount")
                .filter(|value| (0.0..=u32::MAX as f64).contains(value) && value.fract() == 0.0)
                .map(|value| value as u32),
            weapon_aiming: read_bool("spearmode"),
            spear_passive: read_bool("special"),
            spear_count: attributes
                .number("Spears")
                .filter(|value| (0.0..=u32::MAX as f64).contains(value) && value.fract() == 0.0)
                .map(|value| value as u32),
            stunned: read_bool("IsStunned"),
            immobile: read_bool("Immobile"),
            carrying,
            carried_user_id: attributes
                .number("CarriedSurvivorId")
                .filter(|value| {
                    carrying == Some(true) && (1.0..=9_007_199_254_740_992.0).contains(value) && value.fract() == 0.0
                })
                .map(|value| value as u64),
        };
        (detect_state(evidence), control)

    }

    #[cfg(test)]
    fn read_survivor_state(
        process: &dyn ProcessIo,
        character: usize,
        health: CharacterHealth,
    ) -> ViolenceDistrictPlayerState {

        read_actor_state(process, character, health).0

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/players/player.services/status_reader/inline_tests.rs"]
    mod tests;
}
