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
        enabled
            && matches!(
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
            self.min_zoom.active()
                || self.max_zoom.active()
                || self.camera_mode.active()
                || self.camera_offset.active()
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
                local.character_address != self.character
                    || local.key.player_address != self.local_player
            });
            let refresh_due = self
                .last_refresh
                .is_none_or(|last| now.saturating_duration_since(last) >= __refresh_interval);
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
            if !changed
                && !no_stun_changed
                && !refresh_due
                && !character_changed
                && self.local_player != 0
            {
                let process = host.process();
                let character = read_value::<usize>(
                    process,
                    self.local_player + offsets::player::__model_instance,
                )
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
                self.min_zoom
                    .restore_if_value(process, __third_person_min_zoom),
                self.max_zoom
                    .restore_if_value(process, __third_person_max_zoom),
                self.camera_mode
                    .restore_if_value(process, __classic_camera_mode),
                self.camera_offset
                    .restore_if_value(process, Vec3::default()),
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

        fn apply(
            &mut self,
            process: &dyn ProcessMemory,
            plan: PlayerCameraPlan,
        ) -> Result<(), String> {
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
                    let current = read_value::<Vec3>(
                        process,
                        self.humanoid + offsets::humanoid::__camera_offset,
                    )
                    .map_err(|error| error.to_string())?;
                    if !current.x.is_finite() || !current.y.is_finite() || !current.z.is_finite() {
                        return Err("Humanoid camera offset is invalid".into());
                    }
                    self.camera_offset.ensure(
                        process,
                        self.humanoid + offsets::humanoid::__camera_offset,
                        value,
                    )?;
                } else {
                    self.camera_offset
                        .restore_if_value(process, Vec3::default())?;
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
                read_value::<usize>(process, players.address + offsets::player::__local_player)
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
            if self.character != character || self.humanoid != humanoid {
                self.camera_offset
                    .restore_if_value(process, Vec3::default())?;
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
                        && super::player_role::can_act(&local)
                        && local.control.immobile != Some(true)
                        && super::__action_types::fresh(local.updated_at_ms, now_ms)
                        && super::__action_types::fresh_state(local.state_updated_at_ms, now_ms)
                        && clear_stun_allowed(enabled, state)
                });
        }

        fn restore_player(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {
            let results = [
                self.min_zoom
                    .restore_if_value(process, __third_person_min_zoom),
                self.max_zoom
                    .restore_if_value(process, __third_person_max_zoom),
                self.camera_mode
                    .restore_if_value(process, __classic_camera_mode),
                self.camera_offset
                    .restore_if_value(process, Vec3::default()),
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
    mod tests {
        use super::*;
        use crate::process::{ProcessError, ProcessIo, ProcessWrite, TargetProcess, write_value};
        use crate::shared::frame::DepthMesh;
        use std::sync::{Arc, Mutex};

        struct Host {
            bytes: Mutex<Vec<u8>>,
            writes: Mutex<usize>,
            local: Option<Arc<crate::services::players::PlayerSnapshot>>,
        }

        impl ProcessIo for Host {
            fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
                buffer
                    .copy_from_slice(&self.bytes.lock().unwrap()[address..address + buffer.len()]);
                Ok(())
            }
        }

        impl ProcessWrite for Host {
            fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {
                self.bytes.lock().unwrap()[address..address + buffer.len()].copy_from_slice(buffer);
                *self.writes.lock().unwrap() += 1;
                Ok(())
            }
        }

        impl GameModifierHost for Host {
            fn local_snapshot(&self) -> Option<Arc<crate::services::players::PlayerSnapshot>> {
                self.local.clone()
            }

            fn process(&self) -> &dyn ProcessMemory {
                self
            }
            fn data_model(&self) -> usize {
                panic!("stable camera updates must not rediscover services")
            }
            fn workspace(&self) -> usize {
                0
            }
            fn clone_reader(&self) -> Result<TargetProcess, String> {
                Err("fixture has no native process".into())
            }
            fn refresh_world_depth(
                &mut self,
                _: Arc<[usize]>,
                _: Instant,
            ) -> Result<Arc<[DepthMesh]>, String> {
                Ok(Arc::from([]))
            }
        }

        #[test]
        fn camera_reasserts_between_discovery_and_restores_on_disable() {
            let mut host = Host {
                bytes: Mutex::new(vec![0; 0x4000]),
                writes: Mutex::new(0),
                local: None,
            };
            let now = Instant::now();
            let settings = ViolenceDistrictPlayerSettings {
                third_person: true,
                ..Default::default()
            };
            let mut camera = PlayerCamera {
                local_player: 0x1000,
                requested: Some(camera_plan(settings)),
                requested_no_stun: Some(false),
                last_refresh: Some(now),
                ..Default::default()
            };
            let zoom = 0x1000 + offsets::player::__min_zoom_distance;
            write_value(&host, zoom, &0.5_f32).unwrap();
            camera
                .update(&mut host, settings, now + Duration::from_millis(1))
                .unwrap();
            assert_eq!(read_value::<f32>(&host, zoom).unwrap(), 8.0);
            let writes = *host.writes.lock().unwrap();
            camera
                .update(&mut host, settings, now + Duration::from_millis(2))
                .unwrap();
            assert_eq!(*host.writes.lock().unwrap(), writes);
            write_value(&host, zoom, &1.0_f32).unwrap();
            camera
                .update(&mut host, settings, now + Duration::from_millis(3))
                .unwrap();
            assert_eq!(read_value::<f32>(&host, zoom).unwrap(), 8.0);
            camera
                .update(
                    &mut host,
                    ViolenceDistrictPlayerSettings::default(),
                    now + Duration::from_millis(4),
                )
                .unwrap();
            assert_eq!(read_value::<f32>(&host, zoom).unwrap(), 0.5);
            assert!(!camera.active());
        }

        #[test]
        fn camera_disable_preserves_a_new_game_value() {
            let host = Host {
                bytes: Mutex::new(vec![0; 0x4000]),
                writes: Mutex::new(0),
                local: None,
            };
            let mut camera = PlayerCamera {
                local_player: 0x1000,
                humanoid: 0x2000,
                ..Default::default()
            };
            let zoom = camera.local_player + offsets::player::__min_zoom_distance;
            let offset = camera.humanoid + offsets::humanoid::__camera_offset;
            write_value(&host, zoom, &0.5_f32).unwrap();
            camera
                .apply(
                    &host,
                    camera_plan(ViolenceDistrictPlayerSettings {
                        third_person: true,
                        no_camera_shake: true,
                        ..Default::default()
                    }),
                )
                .unwrap();
            let newer_offset = Vec3 {
                x: 0.0,
                y: 2.0,
                z: 0.0,
            };
            write_value(&host, zoom, &12.0_f32).unwrap();
            write_value(&host, offset, &newer_offset).unwrap();
            camera.restore(&host).unwrap();
            assert_eq!(read_value::<f32>(&host, zoom).unwrap(), 12.0);
            assert_eq!(read_value::<Vec3>(&host, offset).unwrap(), newer_offset);
            assert!(!camera.active());
        }

        #[test]
        fn stun_assist_excludes_vault_locks_and_invalid_character_state() {
            use crate::services::players::{PlayerKey, PlayerSnapshot};
            let now = crate::shared::time::unix_ms();
            let local = PlayerSnapshot {
                key: PlayerKey {
                    player_address: 0x1000,
                    generation: 1,
                },
                character_address: 0x2000,
                team_name: Some("Survivors".into()),
                life_state: PlayerLifeState::Alive,
                health: 100.0,
                max_health: 100.0,
                updated_at_ms: now,
                state_updated_at_ms: now,
                ..Default::default()
            };
            let mut camera = PlayerCamera::default();
            let mut host = Host {
                bytes: Mutex::new(vec![]),
                writes: Mutex::new(0),
                local: Some(Arc::new(local.clone())),
            };
            camera.refresh_stun(&host, true);
            assert!(camera.stun_allowed());
            for case in 0..5 {
                let mut next = local.clone();
                match case {
                    0 => next.control.immobile = Some(true),
                    1 => next.life_state = PlayerLifeState::Carried,
                    2 => next.team_name = Some("Killer".into()),
                    3 => next.max_health = f32::NAN,
                    _ => next.state_updated_at_ms = 1,
                }
                host.local = Some(Arc::new(next));
                camera.refresh_stun(&host, true);
                assert!(!camera.stun_allowed(), "case {case}");
            }
        }

        #[test]
        fn invalid_camera_offset_is_rejected_without_taking_a_lease() {
            let host = Host {
                bytes: Mutex::new(vec![0; 0x4000]),
                writes: Mutex::new(0),
                local: None,
            };
            let mut camera = PlayerCamera {
                local_player: 0x1000,
                humanoid: 0x2000,
                ..Default::default()
            };
            let offset = camera.humanoid + offsets::humanoid::__camera_offset;
            write_value(
                &host,
                offset,
                &Vec3 {
                    x: f32::NAN,
                    y: 0.0,
                    z: 0.0,
                },
            )
            .unwrap();
            assert!(
                camera
                    .apply(
                        &host,
                        camera_plan(ViolenceDistrictPlayerSettings {
                            no_camera_shake: true,
                            ..Default::default()
                        })
                    )
                    .is_err()
            );
            assert!(!camera.active());
            assert_eq!(*host.writes.lock().unwrap(), 1);
            assert!(read_value::<Vec3>(&host, offset).unwrap().x.is_nan());
        }
    }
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

    pub(crate) fn apply_survivor_evidence(
        player: &mut PlayerSnapshot,
        state: ViolenceDistrictPlayerState,
    ) {
        if player
            .team_name
            .as_deref()
            .is_none_or(|team_name| team_name.trim().is_empty())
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
    mod tests {
        use super::*;
        use crate::games::violence_district::player_state::{
            ViolenceDistrictStateEvidence, detect_state,
        };

        fn complete_survivor() -> ViolenceDistrictStateEvidence {
            ViolenceDistrictStateEvidence {
                health: Some(100.0),
                max_health: Some(100.0),
                knocked: Some(false),
                is_carried: Some(false),
                is_hooked: Some(false),
                hook_progress_depleting: Some(false),
            }
        }

        #[test]
        fn inactive_flags_do_not_identify_a_missing_team() {
            let mut player = PlayerSnapshot::default();

            apply_survivor_evidence(&mut player, detect_state(complete_survivor()));

            assert_eq!(player.team_name, None);
            assert_eq!(player.life_state, PlayerLifeState::Unknown);
            apply_survivor_evidence(&mut player, ViolenceDistrictPlayerState::Hooked);
            assert_eq!(player.team_name.as_deref(), Some("Survivors"));
            assert_eq!(player.life_state, PlayerLifeState::Hooked);
        }

        #[test]
        fn incomplete_survivor_evidence_keeps_role_unknown() {
            let mut player = PlayerSnapshot::default();
            let mut evidence = complete_survivor();
            evidence.knocked = None;
            evidence.is_carried = None;
            evidence.is_hooked = None;
            evidence.hook_progress_depleting = None;

            apply_survivor_evidence(&mut player, detect_state(evidence));

            assert_eq!(player.team_name, None);
            assert_eq!(player.life_state, PlayerLifeState::Unknown);
        }

        #[test]
        fn survivor_evidence_never_overwrites_a_known_other_team() {
            for team_name in ["Killer", "Spectator"] {
                let mut player = PlayerSnapshot {
                    team_name: Some(team_name.to_string()),
                    ..Default::default()
                };

                apply_survivor_evidence(&mut player, detect_state(complete_survivor()));

                assert_eq!(player.team_name.as_deref(), Some(team_name));
                assert_eq!(player.life_state, PlayerLifeState::Unknown);
            }
        }

        #[test]
        fn action_eligibility_respects_the_role_specific_reader() {
            let mut player = PlayerSnapshot {
                key: crate::services::players::PlayerKey {
                    player_address: 1,
                    generation: 1,
                },
                character_address: 2,
                team_name: Some("Killer".into()),
                health: 100.0,
                max_health: 100.0,
                ..Default::default()
            };
            apply_survivor_evidence(&mut player, ViolenceDistrictPlayerState::Unknown);
            assert_eq!(player.life_state, PlayerLifeState::Unknown);
            assert!(can_act(&player));
            player.team_name = Some("Survivors".into());
            assert!(!can_act(&player));
            player.life_state = PlayerLifeState::Alive;
            assert!(can_act(&player));
            for role in ["Survivors", "Killer"] {
                player.team_name = Some(role.into());
                for state in [
                    PlayerLifeState::Downed,
                    PlayerLifeState::Carried,
                    PlayerLifeState::Hooked,
                ] {
                    player.life_state = state;
                    assert!(!can_act(&player));
                }
            }
            player.life_state = PlayerLifeState::Alive;
            player.health = f32::NAN;
            assert!(!can_act(&player));
            player.health = 100.0;
            player.max_health = 50.0;
            assert!(!can_act(&player));
            player.max_health = 100.0;
            player.key.generation = 0;
            assert!(!can_act(&player));
        }
    }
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

    pub(crate) fn detect_state(
        evidence: ViolenceDistrictStateEvidence,
    ) -> ViolenceDistrictPlayerState {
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
        if !health.is_finite()
            || !max_health.is_finite()
            || health <= 0.0
            || max_health <= 0.0
            || health > max_health
        {
            return ViolenceDistrictPlayerState::Unknown;
        }
        if health < max_health {
            return ViolenceDistrictPlayerState::Injured;
        }

        ViolenceDistrictPlayerState::Alive
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn survivor() -> ViolenceDistrictStateEvidence {
            ViolenceDistrictStateEvidence {
                health: Some(100.0),
                max_health: Some(100.0),
                knocked: Some(false),
                is_carried: Some(false),
                is_hooked: Some(false),
                hook_progress_depleting: Some(false),
            }
        }

        #[test]
        fn resolves_status_and_health_in_precedence_order() {
            assert_eq!(detect_state(survivor()), ViolenceDistrictPlayerState::Alive);

            let mut injured = survivor();
            injured.health = Some(60.0);
            assert_eq!(detect_state(injured), ViolenceDistrictPlayerState::Injured);

            let mut downed = survivor();
            downed.knocked = Some(true);
            assert_eq!(detect_state(downed), ViolenceDistrictPlayerState::Downed);

            let mut carried_by_timer = downed;
            carried_by_timer.is_carried = Some(true);
            assert_eq!(
                detect_state(carried_by_timer),
                ViolenceDistrictPlayerState::Carried
            );

            let mut hook_progress = carried_by_timer;
            hook_progress.is_hooked = None;
            hook_progress.hook_progress_depleting = Some(true);
            assert_eq!(
                detect_state(hook_progress),
                ViolenceDistrictPlayerState::Hooked
            );

            let mut paused_hook = survivor();
            paused_hook.is_hooked = Some(true);
            assert_eq!(
                detect_state(paused_hook),
                ViolenceDistrictPlayerState::Hooked
            );
        }

        #[test]
        fn unreadable_or_invalid_evidence_fails_closed() {
            let mut missing_signal = survivor();
            missing_signal.knocked = None;
            missing_signal.is_carried = None;
            missing_signal.is_hooked = None;
            missing_signal.hook_progress_depleting = None;
            assert_eq!(
                detect_state(missing_signal),
                ViolenceDistrictPlayerState::Unknown
            );

            let mut downed_with_missing_higher_state = survivor();
            downed_with_missing_higher_state.knocked = Some(true);
            assert_eq!(
                detect_state(downed_with_missing_higher_state),
                ViolenceDistrictPlayerState::Downed
            );

            let mut carried_with_missing_hook = downed_with_missing_higher_state;
            carried_with_missing_hook.is_carried = Some(true);
            assert_eq!(
                detect_state(carried_with_missing_hook),
                ViolenceDistrictPlayerState::Carried
            );

            let mut invalid_health = survivor();
            invalid_health.health = Some(f32::NAN);
            assert_eq!(
                detect_state(invalid_health),
                ViolenceDistrictPlayerState::Unknown
            );
        }

        #[test]
        fn released_hook_timer_does_not_hide_a_downed_or_carried_survivor() {
            let mut evidence = survivor();
            evidence.health = Some(20.0);
            evidence.knocked = Some(true);
            evidence.is_hooked = Some(false);
            evidence.hook_progress_depleting = Some(true);
            assert_eq!(detect_state(evidence), ViolenceDistrictPlayerState::Downed);
            evidence.is_carried = Some(true);
            assert_eq!(detect_state(evidence), ViolenceDistrictPlayerState::Carried);
            evidence.is_hooked = Some(true);
            assert_eq!(detect_state(evidence), ViolenceDistrictPlayerState::Hooked);
        }
    }
}

#[allow(dead_code)]
pub(crate) mod status_reader {
    use crate::process::ProcessIo;
    use crate::sdk::Instance;
    use crate::services::players::{CharacterHealth, PlayerControlState};

    use super::player_state::{
        ViolenceDistrictPlayerState, ViolenceDistrictStateEvidence, detect_state,
    };

    pub(crate) fn read_actor_state(
        process: &dyn ProcessIo,
        character_address: usize,
        health: CharacterHealth,
    ) -> (ViolenceDistrictPlayerState, PlayerControlState) {
        if character_address == 0 {
            return (
                ViolenceDistrictPlayerState::Unknown,
                PlayerControlState::default(),
            );
        }

        let character = Instance::new(process, character_address);
        let Some(attributes) = character.typed_attributes().ok().flatten() else {
            return (
                ViolenceDistrictPlayerState::Unknown,
                PlayerControlState::default(),
            );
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
                    carrying == Some(true)
                        && (1.0..=9_007_199_254_740_992.0).contains(value)
                        && value.fract() == 0.0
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
    mod tests {
        use super::*;
        use crate::offsets;
        use crate::process::ProcessError;
        use bytemuck::{Pod, bytes_of};

        struct Memory(Vec<u8>);

        impl Memory {
            fn set<T: Pod>(&mut self, address: usize, value: T) {
                let bytes = bytes_of(&value);
                self.0[address..address + bytes.len()].copy_from_slice(bytes);
            }

            fn string(&mut self, address: usize, value: &str) {
                self.0[address..address + value.len()].copy_from_slice(value.as_bytes());
                self.set(address + offsets::misc::__string_length, value.len() as u64);
            }
        }

        impl ProcessIo for Memory {
            fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
                for (index, byte) in buffer.iter_mut().enumerate() {
                    *byte = self.0.get(address + index).copied().unwrap_or(0);
                }
                Ok(())
            }
        }

        fn attribute(kind: &str) -> Memory {
            let mut memory = Memory(vec![0; 0x10000]);
            memory.set(0x1038, 0x2000_usize);
            memory.set(0x2000, [0x2100_usize, 0x2120]);
            memory.set(0x2100, [0x3100_usize, 15]);
            memory.set(0x2110, [0x3000_usize, 10]);
            memory.set(0x3000, [0_u64, 0x4000, 0x100000001, 0, 0, 0]);
            memory.set(0x4000, [0x5000_usize, 0x6000, 0]);
            memory.string(0x5008, "IsHooked");
            memory.set(0x6008, 0x7000_usize);
            memory.string(0x7000, kind);
            memory.set(0x4018, 1_u64);
            memory
        }

        fn state(memory: &Memory) -> ViolenceDistrictPlayerState {
            read_survivor_state(
                memory,
                0x1000,
                CharacterHealth {
                    current: Some(60.0),
                    maximum: Some(100.0),
                },
            )
        }

        #[test]
        fn typed_hooked_state_overrides_health() {
            assert_eq!(
                state(&attribute("bool")),
                ViolenceDistrictPlayerState::Hooked
            );
        }

        #[test]
        fn hook_count_requires_current_whole_typed_number() {
            let mut memory = attribute("double");
            memory.string(0x5008, "HookCount");
            let health = CharacterHealth {
                current: Some(100.0),
                maximum: Some(100.0),
            };
            for (value, expected) in [
                (0.0, Some(0)),
                (2.0, Some(2)),
                (-1.0, None),
                (1.5, None),
                (f64::NAN, None),
                (f64::INFINITY, None),
                (u32::MAX as f64 + 1.0, None),
            ] {
                memory.set(0x4018, value);
                assert_eq!(
                    read_actor_state(&memory, 0x1000, health).1.hook_count,
                    expected
                );
            }
            memory.string(0x7000, "bool");
            memory.set(0x4018, 1_u64);
            assert_eq!(read_actor_state(&memory, 0x1000, health).1.hook_count, None);
            memory.string(0x5008, "PreviousHooks");
            memory.string(0x7000, "double");
            memory.set(0x4018, 2.0_f64);
            assert_eq!(read_actor_state(&memory, 0x1000, health).1.hook_count, None);
        }

        #[test]
        fn typed_item_strings_require_the_string_descriptor_and_support_both_storage_sizes() {
            let mut memory = attribute("string");
            memory.string(0x5008, "EquippedItem");
            memory.string(0x4018, "Twist of Fate");
            let attributes = Instance::new(&memory, 0x1000)
                .typed_attributes()
                .unwrap()
                .unwrap();
            assert_eq!(attributes.string("EquippedItem"), Some("Twist of Fate"));
            assert_eq!(attributes.boolean("EquippedItem"), None);
            memory.string(0x4018, "");
            assert_eq!(
                Instance::new(&memory, 0x1000)
                    .typed_attributes()
                    .unwrap()
                    .unwrap()
                    .string("EquippedItem"),
                Some("")
            );
            let long = "A longer item identity";
            memory.set(0x4018, 0x8000_usize);
            memory.set(0x4018 + offsets::misc::__string_length, long.len() as u64);
            memory.0[0x8000..0x8000 + long.len()].copy_from_slice(long.as_bytes());
            assert_eq!(
                Instance::new(&memory, 0x1000)
                    .typed_attributes()
                    .unwrap()
                    .unwrap()
                    .string("EquippedItem"),
                Some(long)
            );
            memory.string(0x7000, "double");
            assert_eq!(
                Instance::new(&memory, 0x1000)
                    .typed_attributes()
                    .unwrap()
                    .unwrap()
                    .string("EquippedItem"),
                None
            );
        }

        #[test]
        fn invalid_string_length_does_not_invent_an_item_identity() {
            let mut memory = attribute("string");
            memory.string(0x5008, "EquippedItem");
            memory.set(0x4018 + offsets::misc::__string_length, 256_u64);
            assert_eq!(
                Instance::new(&memory, 0x1000)
                    .typed_attributes()
                    .unwrap()
                    .unwrap()
                    .string("EquippedItem"),
                None
            );
        }

        #[test]
        fn spear_aim_mode_requires_the_current_typed_boolean() {
            let mut memory = attribute("bool");
            memory.string(0x5008, "spearmode");
            let health = CharacterHealth {
                current: Some(100.0),
                maximum: Some(100.0),
            };
            assert_eq!(
                read_actor_state(&memory, 0x1000, health).1.weapon_aiming,
                Some(true)
            );
            memory.set(0x4018, 0_u64);
            assert_eq!(
                read_actor_state(&memory, 0x1000, health).1.weapon_aiming,
                Some(false)
            );
            memory.string(0x7000, "double");
            assert_eq!(
                read_actor_state(&memory, 0x1000, health).1.weapon_aiming,
                None
            );
            memory.string(0x5008, "IsChasing");
            memory.string(0x7000, "bool");
            memory.set(0x4018, 1_u64);
            assert_eq!(
                read_actor_state(&memory, 0x1000, health).1.weapon_aiming,
                None
            );
        }

        #[test]
        fn spear_resources_require_whole_nonnegative_typed_numbers() {
            let mut memory = attribute("double");
            memory.string(0x5008, "Spears");
            let health = CharacterHealth {
                current: Some(100.0),
                maximum: Some(100.0),
            };
            for (value, expected) in [
                (0.0, Some(0)),
                (3.0, Some(3)),
                (-1.0, None),
                (2.5, None),
                (f64::NAN, None),
                (f64::INFINITY, None),
                (u32::MAX as f64 + 1.0, None),
            ] {
                memory.set(0x4018, value);
                assert_eq!(
                    read_actor_state(&memory, 0x1000, health).1.spear_count,
                    expected
                );
            }
            memory.string(0x7000, "bool");
            memory.set(0x4018, 1_u64);
            assert_eq!(
                read_actor_state(&memory, 0x1000, health).1.spear_count,
                None
            );
        }

        #[test]
        fn numeric_payload_cannot_become_a_hooked_flag() {
            let memory = attribute("double");
            assert_eq!(
                Instance::new(&memory, 0x1000)
                    .attribute_bool("IsHooked")
                    .unwrap(),
                Some(true)
            );
            assert_eq!(state(&memory), ViolenceDistrictPlayerState::Unknown);
        }

        #[test]
        fn spear_passive_tracks_true_false_and_missing_without_numeric_coercion() {
            let mut memory = attribute("bool");
            memory.string(0x5008, "special");
            let health = CharacterHealth {
                current: Some(100.0),
                maximum: Some(100.0),
            };
            assert_eq!(
                read_actor_state(&memory, 0x1000, health).1.spear_passive,
                Some(true)
            );
            memory.set(0x4018, 0_u64);
            assert_eq!(
                read_actor_state(&memory, 0x1000, health).1.spear_passive,
                Some(false)
            );
            memory.string(0x7000, "double");
            assert_eq!(
                read_actor_state(&memory, 0x1000, health).1.spear_passive,
                None
            );
            memory.string(0x5008, "IsChasing");
            memory.string(0x7000, "bool");
            memory.set(0x4018, 1_u64);
            assert_eq!(
                read_actor_state(&memory, 0x1000, health).1.spear_passive,
                None
            );
        }

        #[test]
        fn unsupported_layout_cannot_fall_back_to_untyped_flags() {
            let mut memory = attribute("bool");
            memory.set(0x3000, 2_u64);
            assert!(
                Instance::new(&memory, 0x1000)
                    .typed_attributes()
                    .unwrap()
                    .is_none()
            );
            assert_eq!(
                Instance::new(&memory, 0x1000)
                    .attribute_bool("IsHooked")
                    .unwrap(),
                Some(true)
            );
            assert_eq!(state(&memory), ViolenceDistrictPlayerState::Unknown);
        }
    }
}
