mod __attack {
    use std::time::{Duration, Instant};

    use crate::games::game_runtime::{GameFrameSource, GameModifierHost};
    use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerSnapshot};
    use crate::settings::ViolenceDistrictCombatSettings;

    use super::__action_status::Failure;
    use super::player_role::{ViolenceDistrictRole, detect_player_role};
    use super::{__targeting, Runtime, killer_facing_dot};

    const __player_max_age: Duration = Duration::from_millis(100);
    const __player_state_max_age: Duration = Duration::from_millis(500);
    const __view_max_age: Duration = Duration::from_millis(50);
    const __click_hold_ms: u16 = 15;

    impl Runtime {
        pub(super) fn update_attack(
            &mut self,
            host: &mut dyn GameModifierHost,
            settings: ViolenceDistrictCombatSettings,
            input_allowed: bool,
            now: Instant,
        ) -> Result<(), Failure> {
            let now = Instant::now().max(now);
            self.attack_note = settings
                .auto_attack
                .then_some("Waiting for the current Killer and target");
            if !settings.auto_attack {
                self.last_attack = None;
                self.last_attack_attempt = None;
                return Ok(());
            }
            if !input_allowed {
                self.attack_note =
                    Some("Paused: game input is not focused or another action owns it");
                return Ok(());
            }
            if !settings.attack_range.is_finite()
                || !(1.0..=50.0).contains(&settings.attack_range)
                || !(500..=5_000).contains(&settings.attack_interval_ms)
            {
                self.attack_note = Some("Paused: invalid attack range or input interval");
                return Ok(());
            }
            if self.last_attack.is_some_and(|last| {
                now.saturating_duration_since(last)
                    < Duration::from_millis(u64::from(settings.attack_interval_ms))
            }) {
                self.attack_note = Some("Click submitted; hit result is unconfirmed");
                return Ok(());
            }
            if self.last_attack_attempt.is_some_and(|last| {
                now.saturating_duration_since(last)
                    < Duration::from_millis(u64::from(settings.attack_interval_ms))
            }) {
                self.attack_note = Some("Input outcome is unknown; waiting before another attempt");
                return Ok(());
            }
            let Some(local) = host.local_snapshot() else {
                return Ok(());
            };
            if detect_player_role(&local) != ViolenceDistrictRole::Killer {
                self.attack_note = Some("Killer only");
                return Ok(());
            }
            let now_ms = crate::shared::time::unix_ms();
            let roster = host.player_roster();
            if !fresh(local.updated_at_ms, now_ms)
                || !fresh_state(local.state_updated_at_ms, now_ms)
                || !fresh(roster.updated_at_ms, now_ms)
            {
                return Ok(());
            }
            let Some((source, sampled_at)) = self.target_view.as_ref() else {
                return Ok(());
            };
            if Instant::now()
                .max(now)
                .checked_duration_since(*sampled_at)
                .is_none_or(|age| age > __view_max_age)
                || source.local_player.as_deref().is_none_or(|observed| {
                    observed.key != local.key
                        || observed.character_address != local.character_address
                })
            {
                return Ok(());
            }
            let target = select(&local, &roster, source, settings, now_ms);
            self.attack_note = Some("Waiting for an eligible survivor in range and facing");
            if target.is_some() {
                match host.click_primary(__click_hold_ms) {
                    Ok(true) => {
                        // this is a submitted click, not a confirmed hit or a server cooldown.
                        self.last_attack = Some(Instant::now().max(now));
                        self.last_attack_attempt = None;
                        self.attack_note = Some("Click submitted; hit result is unconfirmed");
                    }
                    Ok(false) => {
                        self.attack_note =
                            Some("Input was rejected or the primary button is already held")
                    }
                    Err(error) => {
                        self.last_attack_attempt = Some(Instant::now().max(now));
                        self.attack_note = Some(
                            "Input outcome is unknown; waiting for recovery before another attempt",
                        );
                        return Err(Failure::Input(error));
                    }
                }
            }
            Ok(())
        }
    }

    pub(super) fn select<'a>(
        local: &PlayerSnapshot,
        roster: &'a PlayerRosterSnapshot,
        source: &GameFrameSource,
        settings: ViolenceDistrictCombatSettings,
        now_ms: u64,
    ) -> Option<__targeting::Target<'a>> {
        select_range(local, roster, source, settings, 0.0, now_ms)
    }

    pub(super) fn select_range<'a>(
        local: &PlayerSnapshot,
        roster: &'a PlayerRosterSnapshot,
        source: &GameFrameSource,
        settings: ViolenceDistrictCombatSettings,
        minimum_distance: f32,
        now_ms: u64,
    ) -> Option<__targeting::Target<'a>> {
        if detect_player_role(local) != ViolenceDistrictRole::Killer
            || local.control.stunned == Some(true)
            || local.control.immobile == Some(true)
            || !matches!(
                local.life_state,
                PlayerLifeState::Alive | PlayerLifeState::Injured | PlayerLifeState::Unknown
            )
            || !fresh(local.updated_at_ms, now_ms)
            || !fresh_state(local.state_updated_at_ms, now_ms)
            || !fresh(roster.updated_at_ms, now_ms)
            || !settings.attack_range.is_finite()
            || !(1.0..=50.0).contains(&settings.attack_range)
            || !minimum_distance.is_finite()
            || minimum_distance < 0.0
            || minimum_distance >= settings.attack_range
        {
            return None;
        }
        let local_position = local.position?;
        __targeting::select_where(
            local,
            roster,
            source.view_projection,
            source.bounds,
            settings,
            now_ms,
            |player| {
                !player.bot
                    && fresh_state(player.state_updated_at_ms, now_ms)
                    && !player.forcefield
                    && player.visible != Some(false)
                    && matches!(
                        player.life_state,
                        PlayerLifeState::Alive | PlayerLifeState::Injured
                    )
                    && player.position.is_some_and(|position| {
                        let distance = local_position.distance(position);
                        distance > minimum_distance
                            && distance <= settings.attack_range
                            && killer_facing_dot(local, position)
                                .is_some_and(|dot| dot >= std::f32::consts::FRAC_1_SQRT_2)
                    })
            },
        )
    }

    fn fresh(timestamp: u64, now_ms: u64) -> bool {
        timestamp != 0
            && timestamp <= now_ms
            && now_ms - timestamp <= __player_max_age.as_millis() as u64
    }

    fn fresh_state(timestamp: u64, now_ms: u64) -> bool {
        timestamp != 0
            && timestamp <= now_ms
            && now_ms - timestamp <= __player_state_max_age.as_millis() as u64
    }
}

mod __attack_range {
    use crate::games::game_runtime::GameFrameSource;
    use crate::services::players::PlayerRosterStatus;
    use crate::settings::ViolenceDistrictCombatSettings;
    use crate::shared::frame::DrawCommand;
    use crate::shared::shared_math::{Vec3, world_to_screen};

    use super::__targeting;
    use super::player_role::{ViolenceDistrictRole, detect_player_role};

    const __segments: usize = 64;

    pub(super) fn draw(
        commands: &mut Vec<DrawCommand>,
        source: &GameFrameSource,
        settings: ViolenceDistrictCombatSettings,
        now_ms: u64,
    ) {
        let Some(local) = source.local_player.as_deref() else {
            return;
        };
        if !settings.attack_range_indicator
            || detect_player_role(local) != ViolenceDistrictRole::Killer
            || !__targeting::valid_player(local)
            || !__targeting::fresh(local.updated_at_ms, now_ms)
            || !__targeting::fresh(source.roster.updated_at_ms, now_ms)
            || source.roster.status != PlayerRosterStatus::Ready
            || !(1.0..=50.0).contains(&settings.attack_range)
            || !source
                .view_projection
                .data
                .iter()
                .all(|value| value.is_finite())
        {
            return;
        }
        let Some(root) = local.position.filter(|position| {
            position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
        }) else {
            return;
        };
        let ground = ["LeftFoot", "RightFoot", "Left Leg", "Right Leg"]
            .into_iter()
            .filter_map(|name| {
                let position = local.parts.get(name)?;
                let size = local.part_sizes.get(name)?;
                (position.y.is_finite() && size.y.is_finite() && size.y > 0.0)
                    .then_some(position.y - size.y * 0.5)
            })
            .filter(|height| height.is_finite())
            .min_by(f32::total_cmp);
        let Some(ground) = ground else { return };
        let point = |index: usize| {
            let angle = (index % __segments) as f32 * std::f32::consts::TAU / __segments as f32;
            let (sin, cos) = angle.sin_cos();
            world_to_screen(
                Vec3 {
                    x: root.x + cos * settings.attack_range,
                    y: ground + 0.05,
                    z: root.z + sin * settings.attack_range,
                },
                source.view_projection,
                source.bounds.width as f32,
                source.bounds.height as f32,
            )
            .filter(|position| position.x.is_finite() && position.y.is_finite())
        };
        let mut previous = point(0);
        for index in 1..=__segments {
            let current = point(index);
            if let (Some(start), Some(end)) = (previous, current) {
                commands.push(DrawCommand::Line {
                    start,
                    end,
                    color: [255, 255, 255, 180],
                    thickness: 1.0,
                });
            }
            previous = current;
        }
    }
}

#[cfg(test)]
mod __attack_tests {
    use crate::settings::ViolenceDistrictSettings;
    use std::cell::Cell;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use crate::games::game_runtime::{
        GameFrameHost, GameFrameSource, GameFrameSourceHost, GameModifierHost, GameRuntime,
    };
    use crate::process::{
        ProcessError, ProcessIo, ProcessMemory, ProcessWrite, TargetProcess, WindowBounds,
    };
    use crate::services::players::{
        PlayerKey, PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
    };
    use crate::settings::AppSettings;
    use crate::shared::frame::{DepthMesh, RenderFrame};
    use crate::shared::shared_math::{Mat3, Mat4, Vec3};
    use crate::state::GameProfile;

    use super::Runtime;

    mod lunge {
        use super::*;

        #[test]
        fn lunge_rejects_expired_and_future_views_even_with_an_old_control_tick() {
            for future in [false, true] {
                let mut runtime = Runtime::default();
                let mut host = host();
                let mut settings = settings();
                settings.violence_district.combat.auto_attack = false;
                settings.violence_district.combat.lunge_assist = true;
                Arc::make_mut(&mut host.source.roster.players)[0]
                    .position
                    .as_mut()
                    .unwrap()
                    .z = -14.0;
                let bounds = host.source.bounds;
                runtime.render(&mut host, &settings, bounds).unwrap();
                observe_interaction(&mut runtime, &host);
                let now = Instant::now();
                let expired = now - Duration::from_millis(60);
                runtime.target_view.as_mut().unwrap().1 = if future {
                    now + Duration::from_secs(60)
                } else {
                    expired
                };
                runtime
                    .update_modifiers(&mut host, &settings, true, expired)
                    .unwrap();
                assert!(host.holds.is_empty());
                assert!(host.clicks.is_empty());
            }
        }

        #[test]
        fn an_active_lunge_releases_when_its_view_is_no_longer_current() {
            for future in [false, true] {
                let mut runtime = Runtime::default();
                let mut host = host();
                let mut settings = settings();
                settings.violence_district.combat.auto_attack = false;
                settings.violence_district.combat.lunge_assist = true;
                Arc::make_mut(&mut host.source.roster.players)[0]
                    .position
                    .as_mut()
                    .unwrap()
                    .z = -14.0;
                tick(&mut runtime, &mut host, &settings, true);
                assert_eq!(host.holds, [(1, 0x01)]);
                let now = Instant::now();
                let expired = now - Duration::from_millis(60);
                runtime.target_view.as_mut().unwrap().1 = if future {
                    now + Duration::from_secs(60)
                } else {
                    expired
                };
                runtime
                    .update_modifiers(&mut host, &settings, true, expired)
                    .unwrap();
                assert_eq!(host.released, [1]);
                assert_eq!(host.holds, [(1, 0x01)]);
            }
        }

        #[test]
        fn lunge_ranks_only_targets_outside_the_melee_range() {
            for mode in [
                crate::settings::ViolenceDistrictTargetMode::Nearest,
                crate::settings::ViolenceDistrictTargetMode::ClosestToCrosshair,
            ] {
                let mut runtime = Runtime::default();
                let mut host = host();
                let mut settings = settings();
                settings.violence_district.combat.auto_attack = false;
                settings.violence_district.combat.lunge_assist = true;
                settings.violence_district.combat.attack_range = 8.0;
                settings.violence_district.combat.lunge_distance = 16.0;
                settings.violence_district.combat.target_mode = mode;
                let timestamp = host.source.roster.updated_at_ms;
                let near = player(2, "Survivors", -5.0, timestamp);
                let mut lunge = player(3, "Survivors", -12.0, timestamp);
                lunge.position.as_mut().unwrap().x = 2.0;
                host.source.roster.players = Arc::from([near, lunge]);
                tick(&mut runtime, &mut host, &settings, true);
                assert_eq!(host.holds, [(1, 0x01)]);
            }
        }

        #[test]
        fn lunge_excludes_the_lower_boundary_and_includes_the_upper_boundary() {
            for (distance, expected) in [(8.0, false), (16.0, true)] {
                let mut runtime = Runtime::default();
                let mut host = host();
                let mut settings = settings();
                settings.violence_district.combat.auto_attack = false;
                settings.violence_district.combat.lunge_assist = true;
                settings.violence_district.combat.attack_range = 8.0;
                settings.violence_district.combat.lunge_distance = 16.0;
                Arc::make_mut(&mut host.source.roster.players)[0]
                    .position
                    .as_mut()
                    .unwrap()
                    .z = -distance;
                tick(&mut runtime, &mut host, &settings, true);
                assert_eq!(!host.holds.is_empty(), expected);
            }
        }

        #[test]
        fn invalid_closer_player_does_not_hide_a_valid_lunge_or_replace_an_active_hold() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.combat.auto_attack = false;
            settings.violence_district.combat.lunge_assist = true;
            settings.violence_district.combat.attack_range = 8.0;
            settings.violence_district.combat.lunge_distance = 16.0;
            let timestamp = host.source.roster.updated_at_ms;
            let mut invalid = player(2, "Survivors", -10.0, timestamp);
            invalid.forcefield = true;
            let valid = player(3, "Survivors", -12.0, timestamp);
            host.source.roster.players = Arc::from([invalid, valid]);
            tick(&mut runtime, &mut host, &settings, true);
            assert_eq!(host.holds, [(1, 0x01)]);
            host.source.roster.players = Arc::from([
                player(3, "Survivors", -12.0, timestamp),
                player(4, "Survivors", -14.0, timestamp),
            ]);
            tick(&mut runtime, &mut host, &settings, true);
            assert_eq!(host.holds, [(1, 0x01)]);
            assert!(host.released.is_empty());
        }
    }

    mod parry_runtime {
        use super::*;
        use crate::games::violence_district::__parry::{
            AttackAnimation, ParryDecision, ParryFrame,
        };
        use crate::games::violence_district::__parry_observer::ParryObserver;

        #[test]
        fn a_new_local_actor_does_not_inherit_the_previous_parry_interval() {
            for changed in 0..3 {
                let mut runtime = Runtime::default();
                let mut host = host();
                let mut settings = settings();
                settings.violence_district.combat.auto_parry = true;
                let local = host.source.local_player.as_ref().unwrap();
                let mut previous = (
                    local.key,
                    local.character_address,
                    settings.violence_district.combat.parry_key,
                );
                match changed {
                    0 => previous.0.player_address += 1,
                    1 => previous.0.generation += 1,
                    _ => previous.1 += 1,
                }
                runtime.parry_local = Some(previous);
                runtime.last_parry = Some(Instant::now());
                runtime
                    .update_parry(
                        &mut host,
                        settings.violence_district.combat,
                        true,
                        Instant::now(),
                    )
                    .unwrap();
                assert!(runtime.last_parry.is_none());
                assert!(host.clicks.is_empty());
                assert!(host.holds.is_empty());
            }
        }

        #[test]
        fn rebinding_or_temporarily_losing_the_same_actor_does_not_bypass_input_spacing() {
            for changed in 0..4 {
                let mut runtime = Runtime::default();
                let mut host = host();
                let mut settings = settings();
                settings.violence_district.combat.auto_parry = true;
                let local = host.source.local_player.as_ref().unwrap();
                runtime.parry_local = Some((
                    local.key,
                    local.character_address,
                    settings.violence_district.combat.parry_key,
                ));
                let submitted_at = Instant::now();
                runtime.last_parry = Some(submitted_at);
                match changed {
                    0 => settings.violence_district.combat.parry_key = 0x46,
                    1 => host.source.local_player = None,
                    2 => settings.violence_district.combat.auto_parry = false,
                    _ => {}
                }
                runtime
                    .update_parry(
                        &mut host,
                        settings.violence_district.combat,
                        changed != 3,
                        Instant::now(),
                    )
                    .unwrap();
                assert_eq!(runtime.last_parry, Some(submitted_at));
                assert!(host.clicks.is_empty());
                assert!(host.holds.is_empty());
            }
        }

        #[test]
        fn clearing_an_old_parry_clock_does_not_claim_input_ownership_for_the_new_actor() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.combat.auto_attack = false;
            settings.violence_district.combat.auto_parry = true;
            settings.violence_district.combat.lunge_assist = true;
            Arc::make_mut(&mut host.source.roster.players)[0]
                .position
                .as_mut()
                .unwrap()
                .z = -14.0;
            let local = host.source.local_player.as_ref().unwrap();
            runtime.parry_local = Some((
                local.key,
                local.character_address + 1,
                settings.violence_district.combat.parry_key,
            ));
            runtime.last_parry = Some(Instant::now());
            tick(&mut runtime, &mut host, &settings, true);
            assert!(runtime.last_parry.is_none());
            assert_eq!(host.holds, [(1, 0x01)]);
            assert!(host.clicks.is_empty());
        }

        #[test]
        fn replacing_a_stopped_observer_resets_parry_generation_history() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.combat.auto_parry = true;
            let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
            local.team_name = Some("Survivors".into());
            local.equipped_tool = Some("Parrying Dagger".into());
            Arc::make_mut(&mut host.source.roster.players)[0].team_name = Some("Killer".into());
            runtime.target_view = Some((host.source.clone(), Instant::now()));
            observe_interaction(&mut runtime, &host);

            let historical = parry_frame(7);
            assert_eq!(runtime.parry.update(historical), ParryDecision::Fire);
            runtime
                .parry
                .commit(historical.threat, historical.animation.unwrap());
            runtime.parry_observer = Some(ParryObserver::stopped_for_test());

            assert!(
                runtime
                    .update_parry(
                        &mut host,
                        settings.violence_district.combat,
                        true,
                        Instant::now(),
                    )
                    .is_err()
            );
            assert_eq!(runtime.parry.update(parry_frame(1)), ParryDecision::Fire);
        }

        fn parry_frame(started_generation: u64) -> ParryFrame {
            ParryFrame {
                animation: Some(AttackAnimation {
                    id: 91,
                    playing: true,
                    time_position: 0.02,
                    speed: 1.0,
                    started_generation,
                }),
                closing_speed: 4.0,
                contact_time: None,
                dagger_equipped: true,
                distance: 7.0,
                facing_dot: 0.95,
                input_allowed: true,
                local_is_survivor: true,
                max_distance: 18.0,
                network_lead_ms: 0.0,
                now: Instant::now(),
                reaction_delay_ms: 0.0,
                threat: 0xBEEF,
            }
        }
    }

    mod runtime {
        use super::*;

        fn target_view(runtime: &mut Runtime, host: &Host) {
            runtime.target_view = Some((host.source.clone(), Instant::now()));
            observe_interaction(runtime, host);
        }

        #[test]
        fn vd_aim_waits_for_owned_actions_without_blocking_on_armed_features() {
            let mut runtime = Runtime::default();
            let mut settings = settings();
            settings.violence_district.combat.auto_parry = true;
            settings.violence_district.player.auto_crouch = true;
            settings.violence_district.combat.auto_attack = true;
            let demand = runtime.demand(&settings);
            assert!(demand.input_busy);
            assert!(!demand.camera_busy);
            runtime.input_pending = true;
            assert!(runtime.demand(&settings).camera_busy);
        }

        #[test]
        fn flashlight_save_owns_primary_input_through_the_runtime_and_pause_releases_it() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.combat.auto_attack = false;
            settings.violence_district.combat.flashlight_assist = true;
            settings.violence_district.combat.flashlight_key = 0x02;
            host.key_pressed = true;
            let now_ms = crate::shared::time::unix_ms();
            let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
            local.team_name = Some("Survivors".into());
            local.equipped_tool = Some("Flashlight".into());
            local.position = Some(crate::shared::shared_math::Vec3::default());
            local.updated_at_ms = now_ms;
            local.state_updated_at_ms = now_ms;
            let killer = &mut Arc::make_mut(&mut host.source.roster.players)[0];
            killer.team_name = Some("Killer".into());
            killer.position = Some(crate::shared::shared_math::Vec3 {
                x: 0.0,
                y: 0.0,
                z: -10.0,
            });
            killer.parts.insert(
                "Head".into(),
                crate::shared::shared_math::Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: -10.0,
                },
            );
            killer.part_addresses.insert("Head".into(), 0x5000);
            killer.part_visibility.insert("Head".into(), true);
            killer.control.carrying = Some(true);
            killer.control.carried_user_id = Some(3);
            killer.updated_at_ms = now_ms;
            killer.state_updated_at_ms = now_ms;
            host.source.roster.updated_at_ms = now_ms;
            target_view(&mut runtime, &host);

            runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap();

            assert_eq!(host.holds, [(1, 0x01)]);
            assert!(
                runtime
                    .action_note()
                    .unwrap()
                    .contains("Flashlight: Shining; save result pending")
            );
            let demand = runtime.demand(&settings);
            assert!(demand.input_busy);
            assert!(demand.full_skeleton);
            assert!(demand.full_rate_control);

            runtime
                .pause_input(&mut host, &settings, Instant::now())
                .unwrap();
            assert_eq!(host.released, [1]);
            assert!(
                runtime
                    .action_note()
                    .unwrap()
                    .contains("Flashlight: Paused:")
            );
        }

        #[test]
        fn input_pause_releases_the_owned_action_without_reads_or_resetting_the_world() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.combat.auto_attack = false;
            settings.violence_district.combat.lunge_assist = true;
            Arc::make_mut(&mut host.source.roster.players)[0]
                .position
                .as_mut()
                .unwrap()
                .z = -14.0;
            tick(&mut runtime, &mut host, &settings, true);
            assert_eq!(host.holds, [(1, 0x01)]);
            runtime.latest_world = Some(crate::services::world::WorldSnapshot::default());
            let last_attack = Instant::now();
            runtime.last_attack = Some(last_attack);
            settings.violence_district.combat.auto_attack = true;
            settings.violence_district.world.auto_skill_check = true;
            let reads = host.reader_calls.get();
            let depth = host.depth_requests;

            runtime
                .pause_input(&mut host, &settings, Instant::now())
                .unwrap();

            assert_eq!(host.released, [1]);
            assert!(!runtime.actions.busy());
            assert!(runtime.latest_world.is_some());
            assert!(runtime.target_view.is_none());
            assert_eq!(runtime.last_attack, Some(last_attack));
            assert_eq!(host.reader_calls.get(), reads);
            assert_eq!(host.depth_requests, depth);
            assert!(host.clicks.is_empty());
            assert!(runtime.action_note().unwrap().contains("Actions: Paused:"));
            assert!(
                runtime
                    .action_note()
                    .unwrap()
                    .contains("Skill check: Paused:")
            );
        }

        #[test]
        fn failed_window_pause_retains_action_ownership_for_the_existing_recovery_path() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.combat.auto_attack = false;
            settings.violence_district.combat.lunge_assist = true;
            Arc::make_mut(&mut host.source.roster.players)[0]
                .position
                .as_mut()
                .unwrap()
                .z = -14.0;
            tick(&mut runtime, &mut host, &settings, true);
            host.fail_release = true;

            let error = runtime
                .pause_input(&mut host, &settings, Instant::now())
                .unwrap_err();
            assert!(error.contains("release failed"));
            assert!(runtime.actions.busy());
            assert!(runtime.input_pending);
            assert!(host.released.is_empty());

            host.fail_release = false;
            settings.violence_district.combat.lunge_assist = false;
            settings.violence_district.combat.auto_attack = true;
            Arc::make_mut(&mut host.source.roster.players)[0]
                .position
                .as_mut()
                .unwrap()
                .z = -6.0;
            target_view(&mut runtime, &host);
            runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap();
            assert!(!runtime.actions.busy());
            assert!(!runtime.input_pending);
            assert_eq!(host.released, [1]);
            assert!(
                host.clicks.is_empty(),
                "recovery cannot submit an attack in the same pass"
            );
        }

        #[test]
        fn independent_observer_failures_do_not_skip_later_features_or_their_notes() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
            local.team_name = Some("Survivors".into());
            local.equipped_tool = Some("Parrying Dagger".into());
            Arc::make_mut(&mut host.source.roster.players)[0].team_name = Some("Killer".into());
            settings.violence_district.combat.auto_parry = true;
            settings.violence_district.world.auto_self_heal = true;
            settings.violence_district.world.auto_heal_skill_check = true;
            settings.violence_district.visuals.generators = true;
            host.interaction_readable = false;
            target_view(&mut runtime, &host);

            runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap();

            assert_eq!(host.reader_calls.get(), 2);
            assert_eq!(host.depth_requests, 1);
            assert!(host.clicks.is_empty());
            assert!(host.holds.is_empty());
            let note = runtime.action_note().unwrap();
            for label in ["Actions", "Skill check"] {
                assert!(note.contains(&format!(
                    "{label}: Observer unavailable: no process reader in this fixture"
                )));
            }
            assert!(note.contains("Parry: Waiting for current VD interaction state"));
            assert!(note.contains("Attack: Paused:"));
        }

        #[test]
        fn an_action_observer_failure_blocks_attack_without_skipping_visuals() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.world.auto_self_heal = true;
            settings.violence_district.visuals.generators = true;
            host.interaction_readable = false;
            target_view(&mut runtime, &host);

            runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap();

            assert!(host.clicks.is_empty());
            assert_eq!(host.depth_requests, 1);
            let note = runtime.action_note().unwrap();
            assert!(note.contains("Actions: Observer unavailable:"));
            assert!(!note.contains("Attack: Click submitted"));
        }

        #[test]
        fn failed_owned_release_blocks_later_input_but_keeps_cleanup_and_visuals_running() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.combat.auto_attack = false;
            settings.violence_district.combat.lunge_assist = true;
            Arc::make_mut(&mut host.source.roster.players)[0]
                .position
                .as_mut()
                .unwrap()
                .z = -14.0;
            tick(&mut runtime, &mut host, &settings, true);
            assert_eq!(host.holds, [(1, 0x01)]);

            settings.violence_district.combat.auto_attack = true;
            settings.violence_district.world.auto_skill_check = true;
            settings.violence_district.visuals.generators = true;
            Arc::make_mut(&mut host.source.roster.players)[0]
                .position
                .as_mut()
                .unwrap()
                .z = -6.0;
            host.fail_release = true;
            target_view(&mut runtime, &host);
            for attempts in 1..=2 {
                let error = runtime
                    .update_modifiers(&mut host, &settings, true, Instant::now())
                    .unwrap_err();
                assert!(error.starts_with(if attempts == 1 {
                    "Actions input failed:"
                } else {
                    "Input recovery failed:"
                }));
                assert!(error.contains("release failed"));
                assert_eq!(host.release_attempts.len(), attempts);
                assert_eq!(host.depth_requests, attempts);
                assert_eq!(
                    host.reader_calls.get(),
                    0,
                    "skill checks must not request new input after release failure"
                );
                assert!(runtime.actions.busy());
                assert!(host.released.is_empty());
                assert!(host.clicks.is_empty());
                let note = runtime.action_note().unwrap();
                assert!(note.contains("Actions: Input failed:"));
                assert!(note.contains("Skill check: Paused:"));
            }

            host.fail_release = false;
            settings.violence_district.combat.lunge_assist = false;
            settings.violence_district.world.auto_skill_check = false;
            target_view(&mut runtime, &host);
            runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap();
            assert!(!runtime.actions.busy());
            assert_eq!(host.released, [1]);
            assert!(
                host.clicks.is_empty(),
                "the recovery pass must not dispatch input"
            );
            assert!(!runtime.action_note().unwrap().contains("Input failed:"));
            assert!(!runtime.input_pending);
            target_view(&mut runtime, &host);
            runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap();
            assert_eq!(host.clicks, [15]);
        }

        #[test]
        fn an_observer_failure_releases_an_existing_hold_before_other_input() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.combat.auto_attack = false;
            settings.violence_district.combat.lunge_assist = true;
            Arc::make_mut(&mut host.source.roster.players)[0]
                .position
                .as_mut()
                .unwrap()
                .z = -14.0;
            tick(&mut runtime, &mut host, &settings, true);

            settings.violence_district.combat.auto_attack = true;
            settings.violence_district.world.auto_self_heal = true;
            host.interaction_readable = false;
            Arc::make_mut(&mut host.source.roster.players)[0]
                .position
                .as_mut()
                .unwrap()
                .z = -6.0;
            target_view(&mut runtime, &host);
            runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap();

            assert_eq!(host.release_attempts, [1]);
            assert_eq!(host.released, [1]);
            assert!(!runtime.actions.busy());
            assert!(host.clicks.is_empty());
            assert!(
                runtime
                    .action_note()
                    .unwrap()
                    .contains("Actions: Observer unavailable:")
            );
        }

        #[test]
        fn attack_input_failure_pauses_skill_checks_without_skipping_depth_or_status() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.world.auto_skill_check = true;
            settings.violence_district.visuals.generators = true;
            host.fail_click = true;
            target_view(&mut runtime, &host);

            let error = runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap_err();

            assert_eq!(error, "Attack input failed: click receipt failed");
            assert_eq!(host.reader_calls.get(), 0);
            assert_eq!(host.depth_requests, 1);
            assert!(host.clicks.is_empty());
            assert!(runtime.last_attack.is_none());
            assert!(runtime.last_attack_attempt.is_some());
            let note = runtime.action_note().unwrap();
            assert!(note.contains("Attack: Input failed: click receipt failed"));
            assert!(note.contains("Skill check: Paused:"));
            assert!(!note.contains("Actions: Observer unavailable:"));
        }

        #[test]
        fn avatar_and_depth_errors_do_not_hide_gameplay_status_and_clear_when_disabled() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.visuals.esp = true;
            settings.violence_district.visuals.survivor_esp = true;
            settings.violence_district.visuals.generators = true;
            host.fail_depth = true;
            target_view(&mut runtime, &host);
            let now = Instant::now();

            runtime
                .update_modifiers(&mut host, &settings, true, now)
                .unwrap();

            assert_eq!(host.clicks, [15]);
            assert_eq!(host.reader_calls.get(), 1);
            assert_eq!(host.depth_requests, 1);
            let note = runtime.action_note().unwrap();
            assert!(note.contains("Attack: Click submitted; hit result is unconfirmed"));
            assert!(note.contains("Avatar: no process reader in this fixture"));
            assert!(note.contains("World depth: depth reader failed"));

            settings.violence_district.visuals.esp = false;
            settings.violence_district.visuals.generators = false;
            runtime
                .update_modifiers(&mut host, &settings, true, now)
                .unwrap();
            let note = runtime.action_note().unwrap();
            assert!(note.contains("Attack:"));
            assert!(!note.contains("Avatar:"));
            assert!(!note.contains("World depth:"));
        }

        #[test]
        fn killer_only_silhouettes_still_request_world_depth_with_world_markers_disabled() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = AppSettings::default();
            settings.violence_district.visuals.esp = true;
            settings.violence_district.visuals.survivor_esp = false;
            settings.violence_district.visuals.killer_esp = true;
            settings.violence_district.visuals.killer_avatar = false;
            runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap();
            assert_eq!(host.depth_requests, 1);
            settings.violence_district.visuals.killer_esp = false;
            runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap();
            assert_eq!(host.depth_requests, 1);
        }

        #[test]
        fn an_input_fault_blocks_later_passes_until_owned_input_is_confirmed_released() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.visuals.generators = true;
            host.fail_click = true;
            target_view(&mut runtime, &host);
            assert!(
                runtime
                    .update_modifiers(&mut host, &settings, true, Instant::now())
                    .is_err()
            );
            assert!(runtime.input_pending);
            host.fail_click = false;
            host.fail_recovery = true;
            for attempt in 1..=2 {
                target_view(&mut runtime, &host);
                let error = runtime
                    .update_modifiers(&mut host, &settings, true, Instant::now())
                    .unwrap_err();
                assert_eq!(error, "Input recovery failed: release failed");
                assert_eq!(host.recovery_calls, attempt);
                assert_eq!(host.depth_requests, attempt + 1);
                assert!(host.clicks.is_empty());
                assert!(
                    runtime
                        .action_note()
                        .unwrap()
                        .contains("Input recovery: release failed")
                );
            }
            host.fail_recovery = false;
            target_view(&mut runtime, &host);
            runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap();
            assert!(!runtime.input_pending);
            assert!(
                host.clicks.is_empty(),
                "successful recovery does not dispatch in the same pass"
            );
            assert!(!runtime.action_note().unwrap().contains("Input recovery:"));
            target_view(&mut runtime, &host);
            runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap();
            assert!(
                host.clicks.is_empty(),
                "an unknown click still consumes the configured attempt interval"
            );
            runtime.last_attack_attempt = Some(
                Instant::now()
                    - Duration::from_millis(u64::from(
                        settings.violence_district.combat.attack_interval_ms,
                    )),
            );
            target_view(&mut runtime, &host);
            runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap();
            assert_eq!(host.clicks, [15]);
        }

        #[test]
        fn a_prompt_observer_failure_releases_lunge_and_blocks_further_input() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.combat.auto_attack = false;
            settings.violence_district.combat.lunge_assist = true;
            settings.violence_district.world.auto_self_heal = true;
            Arc::make_mut(&mut host.source.roster.players)[0]
                .position
                .as_mut()
                .unwrap()
                .z = -14.0;
            tick(&mut runtime, &mut host, &settings, true);
            assert_eq!(host.holds, [(1, 0x01)]);
            host.interaction_readable = false;
            for _ in 0..2 {
                target_view(&mut runtime, &host);
                runtime
                    .update_modifiers(&mut host, &settings, true, Instant::now())
                    .unwrap();
                assert_eq!(host.holds, [(1, 0x01)]);
                assert_eq!(host.released, [1]);
                assert!(!runtime.actions.busy());
                assert!(!runtime.input_pending);
                assert!(
                    runtime
                        .action_note()
                        .unwrap()
                        .contains("Actions: Observer unavailable:")
                );
            }
            settings.violence_district.combat.lunge_assist = false;
            target_view(&mut runtime, &host);
            runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap();
            assert_eq!(host.released, [1]);
            assert!(!runtime.actions.busy());
        }

        #[test]
        fn an_unknown_lunge_is_not_retried_immediately_after_input_recovery() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.combat.auto_attack = false;
            settings.violence_district.combat.lunge_assist = true;
            Arc::make_mut(&mut host.source.roster.players)[0]
                .position
                .as_mut()
                .unwrap()
                .z = -14.0;
            host.lose_hold_receipt = true;
            target_view(&mut runtime, &host);
            assert!(
                runtime
                    .update_modifiers(&mut host, &settings, true, Instant::now())
                    .is_err()
            );
            assert_eq!(host.holds, [(1, 0x01)]);
            host.lose_hold_receipt = false;
            for _ in 0..2 {
                target_view(&mut runtime, &host);
                runtime
                    .update_modifiers(&mut host, &settings, true, Instant::now())
                    .unwrap();
                assert_eq!(host.holds, [(1, 0x01)]);
                assert_eq!(host.released, [1]);
                assert!(!runtime.actions.busy());
                assert!(!runtime.input_pending);
            }
        }

        #[test]
        fn recovery_drains_a_hold_even_when_its_dispatch_receipt_never_reached_the_action() {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            settings.violence_district.combat.auto_attack = false;
            settings.violence_district.combat.lunge_assist = true;
            Arc::make_mut(&mut host.source.roster.players)[0]
                .position
                .as_mut()
                .unwrap()
                .z = -14.0;
            host.lose_hold_receipt = true;
            target_view(&mut runtime, &host);
            let error = runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap_err();
            assert!(error.contains("hold receipt lost"));
            assert_eq!(host.holds, [(1, 0x01)]);
            assert!(!runtime.actions.busy());
            assert!(runtime.input_pending);

            host.lose_hold_receipt = false;
            host.fail_recovery = true;
            settings.violence_district.combat.lunge_assist = false;
            assert!(
                runtime
                    .update_modifiers(&mut host, &settings, true, Instant::now())
                    .is_err()
            );
            assert_eq!(host.holds, [(1, 0x01)]);
            assert!(host.released.is_empty());
            host.fail_recovery = false;
            runtime
                .update_modifiers(&mut host, &settings, true, Instant::now())
                .unwrap();
            assert_eq!(host.released, [1]);
            assert!(!runtime.input_pending);
        }

        #[test]
        fn restoration_keeps_the_input_barrier_until_cleanup_is_confirmed() {
            let mut runtime = Runtime::default();
            let mut host = host();
            runtime.input_pending = true;
            host.fail_recovery = true;
            assert!(runtime.restore_modifiers(&mut host).is_err());
            assert!(runtime.input_pending);
            host.fail_recovery = false;
            runtime.restore_modifiers(&mut host).unwrap();
            assert!(!runtime.input_pending);
            assert_eq!(host.recovery_calls, 2);
        }
    }

    struct NoMemory;

    impl ProcessIo for NoMemory {
        fn read_bytes(&self, _address: usize, _buffer: &mut [u8]) -> Result<(), ProcessError> {
            panic!("attack decisions must use the shared snapshot, not synchronous discovery")
        }
    }

    impl ProcessWrite for NoMemory {
        fn write_bytes(&self, _address: usize, _buffer: &[u8]) -> Result<(), ProcessError> {
            panic!("normal attacks must not modify process memory")
        }
    }

    struct Host {
        source: GameFrameSource,
        clicks: Vec<u16>,
        last_click_at: Option<Instant>,
        depth_requests: usize,
        holds: Vec<(u64, u16)>,
        released: Vec<u64>,
        accepts_input: bool,
        reader_calls: Cell<usize>,
        interaction_readable: bool,
        fail_click: bool,
        fail_release: bool,
        fail_depth: bool,
        release_attempts: Vec<u64>,
        recovery_calls: usize,
        fail_recovery: bool,
        lose_hold_receipt: bool,
        key_pressed: bool,
        mouse_moves: Vec<(i32, i32)>,
        process: NoMemory,
    }

    impl GameFrameSourceHost for Host {
        fn frame_source(
            &self,
            _profile: GameProfile,
            _bounds: WindowBounds,
        ) -> Result<Option<GameFrameSource>, String> {
            Ok(Some(self.source.clone()))
        }
    }

    impl GameFrameHost for Host {
        fn build_universal_frame(
            &mut self,
            _settings: &AppSettings,
            _bounds: WindowBounds,
        ) -> Result<RenderFrame, String> {
            panic!("attack targeting must reuse the shared frame source")
        }
    }

    impl GameModifierHost for Host {
        fn process(&self) -> &dyn ProcessMemory {
            &self.process
        }
        fn data_model(&self) -> usize {
            0
        }
        fn workspace(&self) -> usize {
            0
        }
        fn clone_reader(&self) -> Result<TargetProcess, String> {
            self.reader_calls.set(self.reader_calls.get() + 1);
            Err("no process reader in this fixture".to_string())
        }
        fn local_player(&self) -> Option<PlayerSnapshot> {
            self.source.local_player.as_deref().cloned()
        }
        fn player_roster(&self) -> PlayerRosterSnapshot {
            self.source.roster.clone()
        }

        fn click_primary(&mut self, release_ms: u16) -> Result<bool, String> {
            if self.fail_click {
                return Err("click receipt failed".into());
            }
            if self.accepts_input {
                self.clicks.push(release_ms);
                self.last_click_at = Some(Instant::now());
            }
            Ok(self.accepts_input)
        }

        fn key_pressed(&self, _key: u16) -> bool {
            self.key_pressed
        }

        fn move_mouse(&mut self, x: i32, y: i32) -> Result<bool, String> {
            self.mouse_moves.push((x, y));
            Ok(self.accepts_input)
        }

        fn begin_hold(&mut self, key: u16) -> Result<Option<u64>, String> {
            if !self.accepts_input {
                return Ok(None);
            }
            let token = self.holds.len() as u64 + 1;
            self.holds.push((token, key));
            if self.lose_hold_receipt {
                return Err("hold receipt lost".into());
            }
            Ok(Some(token))
        }

        fn renew_hold(&mut self, token: u64) -> Result<bool, String> {
            Ok(self.accepts_input
                && self.holds.iter().any(|(id, _)| *id == token)
                && !self.released.contains(&token))
        }

        fn end_hold(&mut self, token: u64) -> Result<(), String> {
            self.release_attempts.push(token);
            if self.fail_release {
                return Err("release failed".into());
            }
            if !self.released.contains(&token) {
                self.released.push(token);
            }
            Ok(())
        }

        fn release_input(&mut self) -> Result<(), String> {
            self.recovery_calls += 1;
            if self.fail_recovery || self.fail_release {
                return Err("release failed".into());
            }
            for (token, _) in &self.holds {
                if !self.released.contains(token) {
                    self.released.push(*token);
                }
            }
            Ok(())
        }

        fn refresh_world_depth(
            &mut self,
            _ignored_parts: Arc<[usize]>,
            _now: Instant,
        ) -> Result<Arc<[DepthMesh]>, String> {
            self.depth_requests += 1;
            if self.fail_depth {
                return Err("depth reader failed".into());
            }
            Ok(Arc::from([]))
        }
    }

    fn player(id: usize, team: &str, z: f32, timestamp: u64) -> PlayerSnapshot {
        PlayerSnapshot {
            key: PlayerKey {
                player_address: id,
                generation: 1,
            },
            character_address: id + 0x1000,
            team_name: Some(team.to_string()),
            health: 100.0,
            max_health: 100.0,
            life_state: PlayerLifeState::Alive,
            position: Some(Vec3 { x: 0.0, y: 0.0, z }),
            part_rotations: [(
                "HumanoidRootPart".to_string(),
                Mat3 {
                    data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                },
            )]
            .into(),
            sequence: 1,
            state_updated_at_ms: timestamp,
            updated_at_ms: timestamp,
            ..Default::default()
        }
    }

    fn host() -> Host {
        let timestamp = crate::shared::time::unix_ms();
        Host {
            source: GameFrameSource {
                profile: GameProfile::ViolenceDistrict,
                roster_sequence: 1,
                local_player: Some(Arc::new(player(1, "Killer", 0.0, timestamp))),
                place_id: None,
                camera_forward: None,
                roster: PlayerRosterSnapshot {
                    sequence: 1,
                    updated_at_ms: timestamp,
                    status: PlayerRosterStatus::Ready,
                    players: Arc::from([player(2, "Survivors", -6.0, timestamp)]),
                    ..Default::default()
                },
                view_projection: Mat4 {
                    data: [
                        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0, -0.2, 0.0, 0.0,
                        -1.0, 0.0,
                    ],
                },
                bounds: WindowBounds {
                    x: 0,
                    y: 0,
                    width: 1000,
                    height: 1000,
                },
            },
            clicks: Vec::new(),
            last_click_at: None,
            depth_requests: 0,
            holds: Vec::new(),
            released: Vec::new(),
            accepts_input: true,
            reader_calls: Cell::new(0),
            interaction_readable: true,
            fail_click: false,
            fail_release: false,
            fail_depth: false,
            release_attempts: Vec::new(),
            recovery_calls: 0,
            fail_recovery: false,
            lose_hold_receipt: false,
            key_pressed: false,
            mouse_moves: Vec::new(),
            process: NoMemory,
        }
    }

    fn settings() -> AppSettings {
        let mut settings = AppSettings::default();
        settings.violence_district.combat.auto_attack = true;
        settings.violence_district.visuals.esp = false;
        settings.violence_district.bindings.lunge = crate::settings::ViolenceDistrictBinding {
            key: 0x01,
            mode: crate::settings::ViolenceDistrictInputMode::Timed,
            hold_ms: 500,
        };
        settings
    }

    fn tick(runtime: &mut Runtime, host: &mut Host, settings: &AppSettings, input_allowed: bool) {
        let bounds = host.source.bounds;
        runtime.render(host, settings, bounds).unwrap();
        observe_interaction(runtime, host);
        runtime
            .update_modifiers(host, settings, input_allowed, Instant::now())
            .unwrap();
    }

    fn observe_interaction(runtime: &mut Runtime, host: &Host) {
        let sample = host
            .source
            .local_player
            .as_ref()
            .filter(|_| host.interaction_readable)
            .map(|local| super::__action_observer::Observation {
                player: local.key,
                character: local.character_address,
                offers: Arc::from([]),
                issues: Arc::from([]),
                progress: None,
                progress_visible: false,
                skill_check_visible: false,
                reliable: true,
                ui_readable: true,
                sprint: Default::default(),
                observed_at: Instant::now(),
                observed_at_ms: crate::shared::time::unix_ms(),
                read_span: Duration::ZERO,
                gates: Arc::from([]),
            });
        runtime.actions.observe_for_test(sample);
    }

    #[test]
    fn killer_clicks_at_an_eligible_survivor_with_esp_off_without_repeating_each_frame() {
        let mut runtime = Runtime::default();
        let mut host = host();
        let settings = settings();
        tick(&mut runtime, &mut host, &settings, true);
        assert_eq!(host.clicks, [15]);
        for _ in 0..8 {
            tick(&mut runtime, &mut host, &settings, true);
        }
        assert_eq!(host.clicks, [15]);
    }

    #[test]
    fn an_old_control_tick_cannot_make_an_expired_target_view_fresh() {
        let mut runtime = Runtime::default();
        let mut host = host();
        let settings = settings();
        let bounds = host.source.bounds;
        runtime.render(&mut host, &settings, bounds).unwrap();
        let expired = Instant::now() - Duration::from_millis(60);
        runtime.target_view.as_mut().unwrap().1 = expired;
        runtime
            .update_attack(&mut host, settings.violence_district.combat, true, expired)
            .unwrap();
        assert!(host.clicks.is_empty());
        assert!(runtime.last_attack.is_none());
    }

    #[test]
    fn world_depth_requests_do_not_wait_for_a_four_millisecond_tick() {
        let mut runtime = Runtime::default();
        let mut host = host();
        let mut settings = settings();
        settings.violence_district.combat.auto_attack = false;
        let now = Instant::now();
        runtime
            .update_modifiers(&mut host, &settings, false, now)
            .unwrap();
        assert_eq!(
            host.depth_requests, 0,
            "disabled world visuals do not need depth scanning"
        );
        settings.violence_district.visuals.generators = true;
        for count in 1..=3 {
            runtime
                .update_modifiers(&mut host, &settings, false, now)
                .unwrap();
            assert_eq!(host.depth_requests, count);
        }
    }

    #[test]
    fn attack_interval_starts_at_submission_not_the_control_tick() {
        let mut runtime = Runtime::default();
        let mut host = host();
        let settings = settings();
        let bounds = host.source.bounds;
        runtime.render(&mut host, &settings, bounds).unwrap();
        let control_tick = Instant::now() - Duration::from_millis(10);
        runtime
            .update_attack(
                &mut host,
                settings.violence_district.combat,
                true,
                control_tick,
            )
            .unwrap();
        let submitted_at = host.last_click_at.expect("fixture input must be submitted");
        assert!(
            runtime
                .last_attack
                .is_some_and(|timestamp| timestamp >= submitted_at)
        );
    }

    #[test]
    fn lunge_uses_observed_idle_input_and_releases_when_disabled() {
        let mut runtime = Runtime::default();
        let mut host = host();
        let mut settings = settings();
        settings.violence_district.combat.auto_attack = false;
        settings.violence_district.combat.lunge_assist = true;
        settings.violence_district.combat.auto_parry = false;
        settings.violence_district.combat.target_indicator = false;
        Arc::make_mut(&mut host.source.roster.players)[0]
            .position
            .as_mut()
            .unwrap()
            .z = -14.0;
        tick(&mut runtime, &mut host, &settings, true);
        assert_eq!(host.holds, [(1, 0x01)]);
        assert!(host.clicks.is_empty());
        tick(&mut runtime, &mut host, &settings, true);
        assert_eq!(host.holds, [(1, 0x01)]);
        assert!(host.released.is_empty());
        settings.violence_district.combat.lunge_assist = false;
        tick(&mut runtime, &mut host, &settings, true);
        assert_eq!(host.released, [1]);
    }

    #[test]
    fn attack_rejects_wrong_roles_blocked_targets_stale_frames_and_missing_facing() {
        for case in 0..20 {
            let mut runtime = Runtime::default();
            let mut host = host();
            let mut settings = settings();
            match case {
                0 => settings.violence_district.combat.auto_attack = false,
                1 => {
                    Arc::make_mut(host.source.local_player.as_mut().unwrap()).team_name =
                        Some("Survivors".to_string())
                }
                2 => {
                    Arc::make_mut(host.source.local_player.as_mut().unwrap()).team_name =
                        Some("Spectator".to_string())
                }
                3 => {
                    Arc::make_mut(&mut host.source.roster.players)[0].team_name =
                        Some("Killer".to_string())
                }
                4 => {
                    Arc::make_mut(&mut host.source.roster.players)[0].life_state =
                        PlayerLifeState::Downed
                }
                5 => {
                    Arc::make_mut(&mut host.source.roster.players)[0].life_state =
                        PlayerLifeState::Hooked
                }
                6 => {
                    Arc::make_mut(&mut host.source.roster.players)[0].life_state =
                        PlayerLifeState::Carried
                }
                7 => Arc::make_mut(&mut host.source.roster.players)[0].forcefield = true,
                8 => Arc::make_mut(&mut host.source.roster.players)[0].visible = Some(false),
                9 => settings.violence_district.combat.attack_range = 5.0,
                10 => Arc::make_mut(host.source.local_player.as_mut().unwrap())
                    .part_rotations
                    .clear(),
                11 => Arc::make_mut(host.source.local_player.as_mut().unwrap()).health = 0.0,
                12 => {
                    host.source.roster.updated_at_ms =
                        host.source.roster.updated_at_ms.saturating_sub(101)
                }
                13 => Arc::make_mut(host.source.local_player.as_mut().unwrap()).updated_at_ms = 0,
                15 => {
                    Arc::make_mut(&mut host.source.roster.players)[0].health = f32::NAN;
                }
                16 => {
                    Arc::make_mut(host.source.local_player.as_mut().unwrap()).state_updated_at_ms =
                        0;
                }
                17 => {
                    let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
                    local.state_updated_at_ms = local.updated_at_ms.saturating_sub(501);
                }
                18 => {
                    Arc::make_mut(&mut host.source.roster.players)[0].state_updated_at_ms = 0;
                }
                19 => {
                    let player = &mut Arc::make_mut(&mut host.source.roster.players)[0];
                    player.state_updated_at_ms = player.updated_at_ms.saturating_sub(501);
                }
                _ => (),
            }
            tick(&mut runtime, &mut host, &settings, case != 14);
            assert!(
                host.clicks.is_empty(),
                "case {case} submitted an unexpected click"
            );
        }
    }

    #[test]
    fn attack_rejects_an_unknown_survivor_without_relabeling_the_snapshot() {
        let mut runtime = Runtime::default();
        let mut host = host();
        Arc::make_mut(&mut host.source.roster.players)[0].life_state = PlayerLifeState::Unknown;
        tick(&mut runtime, &mut host, &settings(), true);
        assert!(host.clicks.is_empty());
        assert_eq!(
            host.source.roster.players[0].life_state,
            PlayerLifeState::Unknown
        );
    }

    #[test]
    fn attack_ignores_protected_nearest_player_without_losing_the_next_eligible_survivor() {
        let mut runtime = Runtime::default();
        let mut host = host();
        let mut protected = player(3, "Survivors", -3.0, host.source.roster.updated_at_ms);
        protected.forcefield = true;
        host.source.roster.players = Arc::from([protected, host.source.roster.players[0].clone()]);
        tick(&mut runtime, &mut host, &settings(), true);
        assert_eq!(host.clicks, [15]);
    }

    #[test]
    fn attack_indicator_matches_the_survivor_that_can_be_attacked() {
        let mut runtime = Runtime::default();
        let mut host = host();
        let mut protected = player(3, "Survivors", -3.0, host.source.roster.updated_at_ms);
        protected.forcefield = true;
        protected.position.as_mut().unwrap().x = -0.6;
        let mut eligible = host.source.roster.players[0].clone();
        eligible.position.as_mut().unwrap().x = 1.8;
        host.source.roster.players = Arc::from([protected, eligible]);
        let mut settings = settings();
        settings.violence_district.combat.target_indicator = true;
        let bounds = host.source.bounds;
        let frame = runtime.render(&mut host, &settings, bounds).unwrap();
        let center = frame.commands.iter().find_map(|command| match command {
            crate::shared::frame::DrawCommand::Circle {
                center,
                color: [255, 255, 255, 255],
                ..
            } => Some(*center),
            _ => None,
        });
        assert_eq!(
            center,
            Some(crate::shared::shared_math::Vec2 { x: 650.0, y: 500.0 })
        );
    }

    #[test]
    fn rejected_click_does_not_consume_the_attack_interval_and_restore_clears_pending_state() {
        let mut runtime = Runtime::default();
        let mut host = host();
        host.accepts_input = false;
        tick(&mut runtime, &mut host, &settings(), true);
        assert!(host.clicks.is_empty());
        host.accepts_input = true;
        tick(&mut runtime, &mut host, &settings(), true);
        assert_eq!(host.clicks, [15]);
        runtime.restore_modifiers(&mut host).unwrap();
        runtime
            .update_modifiers(&mut host, &settings(), true, Instant::now())
            .unwrap();
        assert_eq!(
            host.clicks,
            [15],
            "restoring must discard the old projected target"
        );
        tick(&mut runtime, &mut host, &settings(), true);
        assert_eq!(host.clicks, [15, 15]);
    }

    #[test]
    fn killer_attack_defaults_are_opt_in_and_invalid_patches_do_not_apply_partially() {
        let mut settings: ViolenceDistrictSettings = serde_json::from_str("{}").unwrap();
        assert!(!settings.combat.auto_attack);
        assert!(!settings.combat.attack_range_indicator);
        let before = settings.clone();
        for value in [0.0, 51.0, f32::NAN, f32::INFINITY] {
            assert!(
                settings
                    .apply(crate::settings::ViolenceDistrictPatch {
                        combat: Some(crate::settings::ViolenceDistrictCombatPatch {
                            auto_attack: Some(true),
                            attack_range: Some(value),
                            ..Default::default()
                        }),
                        ..Default::default()
                    })
                    .is_err()
            );
            assert_eq!(settings, before);
        }
        for value in [0, 499, 5001] {
            assert!(
                settings
                    .apply(crate::settings::ViolenceDistrictPatch {
                        combat: Some(crate::settings::ViolenceDistrictCombatPatch {
                            auto_attack: Some(true),
                            attack_interval_ms: Some(value),
                            ..Default::default()
                        }),
                        ..Default::default()
                    })
                    .is_err()
            );
            assert_eq!(settings, before);
        }
    }

    #[test]
    fn killer_attack_controls_survive_native_settings_roundtrip() {
        let mut settings = ViolenceDistrictSettings::default();
        settings
        .apply(
            serde_json::from_value(serde_json::json!({
        "combat": { "auto_attack": true, "attack_range": 9.0, "attack_range_indicator": true, "attack_interval_ms": 2000 }
            }))
            .unwrap(),
        )
        .unwrap();
        let saved = serde_json::to_value(&settings).unwrap();
        assert_eq!(saved["combat"]["auto_attack"], true);
        assert_eq!(saved["combat"]["attack_range"], 9.0);
        assert_eq!(saved["combat"]["attack_range_indicator"], true);
        assert_eq!(saved["combat"]["attack_interval_ms"], 2000);
        let restored: ViolenceDistrictSettings = serde_json::from_value(saved).unwrap();
        assert_eq!(restored, settings);
    }

    #[test]
    fn attack_range_is_a_ground_projected_outline_independent_of_esp() {
        let mut runtime = Runtime::default();
        let mut host = host();
        host.source.view_projection.data[15] = 10.0;
        let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
        local.parts.insert(
            "LeftFoot".to_string(),
            Vec3 {
                x: 0.0,
                y: -2.5,
                z: 0.0,
            },
        );
        local.part_sizes.insert(
            "LeftFoot".to_string(),
            Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
        );
        let mut settings = settings();
        settings.violence_district.combat.auto_attack = false;
        settings.violence_district.combat.attack_range_indicator = true;
        settings.violence_district.combat.attack_range = 3.0;
        let bounds = host.source.bounds;
        let frame = runtime.render(&mut host, &settings, bounds).unwrap();
        assert_eq!(frame.commands.len(), 64);
        assert!(
            frame
                .commands
                .iter()
                .all(|command| matches!(command, crate::shared::frame::DrawCommand::Line { .. }))
        );
        let crate::shared::frame::DrawCommand::Line { start, .. } = &frame.commands[0] else {
            unreachable!()
        };
        assert_eq!(
            *start,
            crate::shared::shared_math::Vec2 { x: 650.0, y: 647.5 }
        );

        settings.violence_district.combat.attack_range = 6.0;
        let larger = runtime.render(&mut host, &settings, bounds).unwrap();
        let crate::shared::frame::DrawCommand::Line { start, .. } = &larger.commands[0] else {
            unreachable!()
        };
        assert_eq!(
            *start,
            crate::shared::shared_math::Vec2 { x: 800.0, y: 647.5 }
        );

        Arc::make_mut(host.source.local_player.as_mut().unwrap()).team_name =
            Some("Survivors".to_string());
        assert!(
            runtime
                .render(&mut host, &settings, bounds)
                .unwrap()
                .commands
                .is_empty()
        );
    }

    #[test]
    fn attack_range_discards_missing_ground_and_invalid_snapshots() {
        for case in 0..11 {
            let mut runtime = Runtime::default();
            let mut host = host();
            host.source.view_projection.data[15] = 10.0;
            let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
            local.parts.insert(
                "LeftFoot".to_string(),
                Vec3 {
                    x: 0.0,
                    y: -2.5,
                    z: 0.0,
                },
            );
            local.part_sizes.insert(
                "LeftFoot".to_string(),
                Vec3 {
                    x: 1.0,
                    y: 1.0,
                    z: 1.0,
                },
            );
            let mut settings = settings();
            settings.violence_district.combat.auto_attack = false;
            settings.violence_district.combat.attack_range_indicator = true;
            match case {
                0 => settings.violence_district.combat.attack_range_indicator = false,
                1 => local.parts.clear(),
                2 => local.part_sizes.clear(),
                3 => local.updated_at_ms = 0,
                4 => local.health = 0.0,
                5 => local.key.generation = 0,
                6 => host.source.roster.status = PlayerRosterStatus::Stale,
                7 => host.source.view_projection.data[0] = f32::NAN,
                8 => settings.violence_district.combat.attack_range = f32::NAN,
                9 => local.position.as_mut().unwrap().x = f32::INFINITY,
                _ => local.part_sizes.get_mut("LeftFoot").unwrap().y = f32::INFINITY,
            }
            let bounds = host.source.bounds;
            assert!(
                runtime
                    .render(&mut host, &settings, bounds)
                    .unwrap()
                    .commands
                    .is_empty(),
                "case {case}"
            );
            assert!(host.clicks.is_empty());
        }
    }
}
