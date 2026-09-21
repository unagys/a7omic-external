mod __flashlight {
    use std::time::{Duration, Instant};

    use crate::games::esp::point_on_screen;
    use crate::games::game_runtime::GameFrameSource;
    use crate::games::game_runtime::GameModifierHost;
    use crate::process::WindowBounds;
    use crate::services::players::{
        PlayerKey, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
    };
    use crate::settings::ViolenceDistrictCombatSettings;
    use crate::shared::shared_math::{Vec2, world_to_screen};

    use super::__action_status::Failure;
    use super::player_role::{ViolenceDistrictRole, can_act, detect_player_role};

    mod target {
        use super::*;

        pub(super) fn select(
            local: &PlayerSnapshot,
            source: &GameFrameSource,
            now_ms: u64,
        ) -> Option<Target> {
            if source.profile != crate::state::GameProfile::ViolenceDistrict
                || source.roster_sequence == 0
                || source.roster_sequence != source.roster.sequence
                || source.roster.status != PlayerRosterStatus::Ready
                || !fresh(source.roster.updated_at_ms, now_ms)
                || !fresh(local.updated_at_ms, now_ms)
                || !fresh(local.state_updated_at_ms, now_ms)
                || !can_act(local)
                || detect_player_role(local) != ViolenceDistrictRole::Survivor
                || local.equipped_tool.as_deref() != Some("Flashlight")
                || source.local_player.as_deref().is_none_or(|observed| {
                    observed.key != local.key
                        || observed.character_address != local.character_address
                        || observed.sequence != local.sequence
                })
                || source.bounds.width == 0
                || source.bounds.height == 0
            {
                return None;
            }
            let local_position = local.position.filter(|value| finite(*value))?;
            let center = Vec2 {
                x: source.bounds.width as f32 * 0.5,
                y: source.bounds.height as f32 * 0.5,
            };
            source
                .roster
                .players
                .iter()
                .filter_map(|player| {
                    if player.key == local.key
                        || player.character_address == local.character_address
                        || player.sequence != source.roster.sequence
                        || player.updated_at_ms != source.roster.updated_at_ms
                        || !fresh(player.state_updated_at_ms, now_ms)
                        || !can_act(player)
                        || detect_player_role(player) != ViolenceDistrictRole::Killer
                        || player.control.carrying != Some(true)
                        || player
                            .control
                            .carried_user_id
                            .is_none_or(|value| value == 0)
                        || player
                            .part_addresses
                            .get("Head")
                            .copied()
                            .unwrap_or_default()
                            == 0
                        || player.part_visibility.get("Head") == Some(&false)
                    {
                        return None;
                    }
                    let head = player
                        .parts
                        .get("Head")
                        .copied()
                        .filter(|value| finite(*value))?;
                    let distance = local_position.distance(head);
                    if !distance.is_finite() || !(0.0..=__max_distance).contains(&distance) {
                        return None;
                    }
                    let screen = world_to_screen(
                        head,
                        source.view_projection,
                        source.bounds.width as f32,
                        source.bounds.height as f32,
                    )
                    .filter(|point| point_on_screen(*point, source.bounds))?;
                    let score = (screen.x - center.x).hypot(screen.y - center.y);
                    Some((
                        Target {
                            key: player.key,
                            carried_user_id: player.control.carried_user_id?,
                            state_updated_at_ms: player.state_updated_at_ms,
                            screen,
                        },
                        score,
                        distance,
                    ))
                })
                .min_by(|left, right| {
                    left.1
                        .total_cmp(&right.1)
                        .then_with(|| left.2.total_cmp(&right.2))
                        .then_with(|| left.0.key.player_address.cmp(&right.0.key.player_address))
                })
                .map(|selected| selected.0)
        }

        pub(super) fn aim_step(target: Vec2, bounds: WindowBounds) -> (i32, i32, bool) {
            if bounds.width == 0
                || bounds.height == 0
                || !target.x.is_finite()
                || !target.y.is_finite()
            {
                return (0, 0, false);
            }
            let error = Vec2 {
                x: target.x - bounds.width as f32 * 0.5,
                y: target.y - bounds.height as f32 * 0.5,
            };
            let aligned = error.x.hypot(error.y) <= __align_radius;
            if aligned {
                return (0, 0, true);
            }
            let x = (error.x * __aim_gain)
                .clamp(-__aim_limit, __aim_limit)
                .round() as i32;
            let y = (error.y * __aim_gain)
                .clamp(-__aim_limit, __aim_limit)
                .round() as i32;
            (x, y, false)
        }

        pub(super) fn fresh(updated_at_ms: u64, now_ms: u64) -> bool {
            updated_at_ms != 0 && updated_at_ms <= now_ms && now_ms - updated_at_ms <= __max_age_ms
        }

        fn finite(value: crate::shared::shared_math::Vec3) -> bool {
            value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
        }
    }
    use target::{aim_step, fresh, select};

    pub(super) const __max_distance: f32 = 27.0;
    const __max_age_ms: u64 = 100;
    const __aim_gain: f32 = 0.4;
    const __aim_limit: f32 = 96.0;
    const __align_radius: f32 = 6.0;
    const __result_window: Duration = Duration::from_secs(2);
    const __view_max_age: Duration = Duration::from_millis(50);
    const __primary_button: u16 = 0x01;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(super) enum Outcome {
        Idle,
        Submitted,
        Released,
        Unknown,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(super) struct Target {
        pub(super) key: PlayerKey,
        pub(super) carried_user_id: u64,
        pub(super) state_updated_at_ms: u64,
        pub(super) screen: Vec2,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub(super) struct Receipt {
        target: Option<(PlayerKey, u64)>,
        submitted_at: Option<Instant>,
        submitted_state_at_ms: u64,
        released_at: Option<Instant>,
        outcome: Outcome,
    }

    impl Default for Outcome {
        fn default() -> Self {
            Self::Idle
        }
    }

    impl Receipt {
        pub(super) fn submit(&mut self, target: Target, now: Instant) {
            let identity = (target.key, target.carried_user_id);
            self.target = Some(identity);
            self.submitted_at = Some(now);
            self.submitted_state_at_ms = target.state_updated_at_ms;
            self.released_at = None;
            self.outcome = Outcome::Submitted;
        }

        pub(super) fn release(&mut self, now: Instant) {
            if self.target.is_some() && self.outcome == Outcome::Submitted {
                self.released_at.get_or_insert(now);
            }
        }

        pub(super) fn observe(
            &mut self,
            roster: &PlayerRosterSnapshot,
            now: Instant,
            now_ms: u64,
        ) -> Outcome {
            self.advance(now);
            if matches!(self.outcome, Outcome::Released | Outcome::Unknown) {
                return self.outcome;
            }
            let Some((key, carried_user_id)) = self.target else {
                return self.outcome;
            };
            let carrier = (roster.status == PlayerRosterStatus::Ready
                && roster.sequence != 0
                && fresh(roster.updated_at_ms, now_ms))
            .then(|| {
                roster.players.iter().find(|player| {
                    player.key == key
                        && player.sequence == roster.sequence
                        && player.updated_at_ms == roster.updated_at_ms
                        && fresh(player.state_updated_at_ms, now_ms)
                })
            })
            .flatten();
            let changed =
                carrier.filter(|player| player.state_updated_at_ms > self.submitted_state_at_ms);
            if changed.is_some_and(|player| {
                player.control.carrying == Some(true)
                    && player
                        .control
                        .carried_user_id
                        .is_some_and(|current| current != 0 && current != carried_user_id)
            }) {
                self.target = None;
                self.outcome = Outcome::Unknown;
                return self.outcome;
            }
            let released = carried_user_id != 0
                && changed.is_some_and(|player| {
                    player.control.carrying == Some(false)
                        && player.control.carried_user_id.is_none()
                });
            if released {
                self.outcome = Outcome::Released;
                return self.outcome;
            }
            self.outcome
        }

        fn advance(&mut self, now: Instant) {
            if self.outcome == Outcome::Submitted
                && self.released_at.is_some_and(|released_at| {
                    now.saturating_duration_since(released_at) >= __result_window
                })
            {
                self.outcome = Outcome::Unknown;
            }
        }
    }

    #[derive(Default)]
    pub(super) struct Flashlight {
        token: Option<u64>,
        target: Option<(PlayerKey, u64)>,
        receipt: Receipt,
        note: Option<&'static str>,
        engaged: bool,
    }

    impl Flashlight {
        pub(super) fn active(&self) -> bool {
            self.token.is_some()
        }

        pub(super) fn busy(&self) -> bool {
            self.engaged
        }

        pub(super) fn note(&self) -> &str {
            self.note.unwrap_or("Waiting for activation")
        }

        pub(super) fn update(
            &mut self,
            host: &mut dyn GameModifierHost,
            settings: ViolenceDistrictCombatSettings,
            view: Option<&(GameFrameSource, Instant)>,
            input_allowed: bool,
            now: Instant,
        ) -> Result<(), Failure> {
            let now = Instant::now().max(now);
            let now_ms = crate::shared::time::unix_ms();
            let source = view
                .filter(|(_, sampled_at)| {
                    now.checked_duration_since(*sampled_at)
                        .is_some_and(|age| age <= __view_max_age)
                })
                .map(|(source, _)| source);
            self.receipt.advance(now);
            let outcome = source
                .map(|source| self.receipt.observe(&source.roster, now, now_ms))
                .unwrap_or(self.receipt.outcome);
            self.engaged = false;

            if !settings.flashlight_assist {
                self.stop(host, now).map_err(Failure::Input)?;
                self.receipt = Receipt::default();
                self.note = None;
                return Ok(());
            }
            if outcome == Outcome::Released {
                self.stop(host, now).map_err(Failure::Input)?;
                self.note = outcome_note(outcome);
                if !host.key_pressed(settings.flashlight_key) {
                    self.receipt = Receipt::default();
                    return Ok(());
                }
                let next = source
                    .and_then(|source| select(source.local_player.as_deref()?, source, now_ms));
                if next.is_none() {
                    return Ok(());
                }
                self.receipt = Receipt::default();
            }
            if !input_allowed {
                self.stop(host, now).map_err(Failure::Input)?;
                self.note = Some("Paused: game input is not focused or another action owns it");
                return Ok(());
            }
            if !host.key_pressed(settings.flashlight_key) {
                self.stop(host, now).map_err(Failure::Input)?;
                self.note = Some(outcome_note(outcome).unwrap_or("Hold the activation key"));
                return Ok(());
            }
            self.engaged = true;

            let Some(source) = source else {
                self.stop(host, now).map_err(Failure::Input)?;
                self.note =
                    Some(outcome_note(outcome).unwrap_or("Waiting for a fresh player frame"));
                return Ok(());
            };
            let Some(local) = source.local_player.as_deref() else {
                self.stop(host, now).map_err(Failure::Input)?;
                self.note = Some(outcome_note(outcome).unwrap_or("Waiting for the local Survivor"));
                return Ok(());
            };
            let Some(target) = select(local, source, now_ms) else {
                self.stop(host, now).map_err(Failure::Input)?;
                self.note = Some(
                    outcome_note(outcome).unwrap_or("No eligible carrier in flashlight range"),
                );
                return Ok(());
            };
            let identity = (target.key, target.carried_user_id);
            if self.token.is_some() && self.target != Some(identity) {
                self.stop(host, now).map_err(Failure::Input)?;
                self.note = Some("Carrier changed; reacquiring");
                return Ok(());
            }

            let (x, y, aligned) = aim_step(target.screen, source.bounds);
            if !aligned {
                match host.move_mouse(x, y) {
                    Ok(true) => self.note = Some("Centering on the current carrier"),
                    Ok(false) => {
                        self.stop(host, now).map_err(Failure::Input)?;
                        self.note = Some("Paused: mouse movement was rejected");
                        return Ok(());
                    }
                    Err(error) => {
                        let release = self.stop(host, now);
                        return Err(Failure::Input(match release {
                            Ok(()) => error,
                            Err(release) => format!("{error}; release failed: {release}"),
                        }));
                    }
                }
            }

            if let Some(token) = self.token {
                match host.renew_hold(token) {
                    Ok(true) => {
                        self.note = Some("Shining; save result pending");
                        return Ok(());
                    }
                    Ok(false) => {
                        self.token = None;
                        self.target = None;
                        self.receipt.release(now);
                        self.note = Some("Light submitted; waiting for carried survivor release");
                        return Ok(());
                    }
                    Err(error) => return Err(Failure::Input(error)),
                }
            }
            if !aligned {
                return Ok(());
            }
            match host.begin_hold(__primary_button) {
                Ok(Some(token)) => {
                    self.token = Some(token);
                    self.target = Some(identity);
                    self.receipt.submit(target, now);
                    self.note = Some("Shining; save result pending");
                }
                Ok(None) => self.note = Some("Waiting for the primary input owner"),
                Err(error) => return Err(Failure::Input(error)),
            }
            Ok(())
        }

        pub(super) fn reset(
            &mut self,
            host: &mut dyn GameModifierHost,
            now: Instant,
        ) -> Result<(), String> {
            self.stop(host, now)?;
            self.receipt = Receipt::default();
            self.note = None;
            self.engaged = false;
            Ok(())
        }

        fn stop(&mut self, host: &mut dyn GameModifierHost, now: Instant) -> Result<(), String> {
            let Some(token) = self.token else {
                self.target = None;
                return Ok(());
            };
            host.end_hold(token)?;
            self.token = None;
            self.target = None;
            self.receipt.release(now);
            Ok(())
        }
    }

    fn outcome_note(outcome: Outcome) -> Option<&'static str> {
        match outcome {
            Outcome::Idle => None,
            Outcome::Submitted => Some("Light submitted; waiting for carried survivor release"),
            Outcome::Released => Some("Carry release observed; flashlight save is unconfirmed"),
            Outcome::Unknown => Some("Light released; save result unconfirmed"),
        }
    }

    #[cfg(test)]
    mod tests {
        use std::collections::HashMap;
        use std::sync::Arc;
        use std::time::{Duration, Instant};

        use crate::games::game_runtime::{GameFrameSource, GameModifierHost};
        use crate::process::{
            ProcessError, ProcessIo, ProcessMemory, ProcessWrite, TargetProcess, WindowBounds,
        };
        use crate::services::players::{
            PlayerControlState, PlayerKey, PlayerLifeState, PlayerRosterSnapshot,
            PlayerRosterStatus, PlayerSnapshot,
        };
        use crate::settings::ViolenceDistrictCombatSettings;
        use crate::shared::frame::DepthMesh;
        use crate::shared::shared_math::{Mat4, Vec2, Vec3};
        use crate::state::GameProfile;

        use super::*;

        struct NoMemory;

        impl ProcessIo for NoMemory {
            fn read_bytes(&self, _address: usize, _buffer: &mut [u8]) -> Result<(), ProcessError> {
                panic!("flashlight assist must only use the committed player frame")
            }
        }

        impl ProcessWrite for NoMemory {
            fn write_bytes(&self, _address: usize, _buffer: &[u8]) -> Result<(), ProcessError> {
                panic!("flashlight assist must not write process memory")
            }
        }

        struct Host {
            pressed: bool,
            moves: Vec<(i32, i32)>,
            holds: Vec<(u64, u16)>,
            renewed: Vec<u64>,
            released: Vec<u64>,
            fail_release: bool,
            process: NoMemory,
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
                Err("flashlight fixture has no process reader".into())
            }

            fn key_pressed(&self, _key: u16) -> bool {
                self.pressed
            }

            fn move_mouse(&mut self, x: i32, y: i32) -> Result<bool, String> {
                self.moves.push((x, y));
                Ok(true)
            }

            fn begin_hold(&mut self, key: u16) -> Result<Option<u64>, String> {
                let token = self.holds.len() as u64 + 1;
                self.holds.push((token, key));
                Ok(Some(token))
            }

            fn renew_hold(&mut self, token: u64) -> Result<bool, String> {
                self.renewed.push(token);
                Ok(!self.released.contains(&token))
            }

            fn end_hold(&mut self, token: u64) -> Result<(), String> {
                if self.fail_release {
                    return Err("release failed".into());
                }
                self.released.push(token);
                Ok(())
            }

            fn refresh_world_depth(
                &mut self,
                _ignored_parts: Arc<[usize]>,
                _now: Instant,
            ) -> Result<Arc<[DepthMesh]>, String> {
                Ok(Arc::from([]))
            }
        }

        fn input_host() -> Host {
            Host {
                pressed: true,
                moves: Vec::new(),
                holds: Vec::new(),
                renewed: Vec::new(),
                released: Vec::new(),
                fail_release: false,
                process: NoMemory,
            }
        }

        fn flashlight_settings() -> ViolenceDistrictCombatSettings {
            ViolenceDistrictCombatSettings {
                flashlight_assist: true,
                flashlight_key: 0x02,
                ..Default::default()
            }
        }

        fn player(id: usize, team: &str, position: Vec3, now_ms: u64) -> PlayerSnapshot {
            PlayerSnapshot {
                key: PlayerKey {
                    player_address: id,
                    generation: 1,
                },
                user_id: Some(id as u64),
                character_address: id + 0x1000,
                team_name: Some(team.into()),
                health: 100.0,
                max_health: 100.0,
                life_state: PlayerLifeState::Alive,
                position: Some(position),
                sequence: 7,
                state_updated_at_ms: now_ms,
                updated_at_ms: now_ms,
                ..Default::default()
            }
        }

        fn fixture(now_ms: u64) -> (PlayerSnapshot, GameFrameSource) {
            let mut local = player(1, "Survivors", Vec3::default(), now_ms);
            local.equipped_tool = Some("Flashlight".into());
            let mut killer = player(
                2,
                "Killer",
                Vec3 {
                    x: 1.0,
                    y: 0.0,
                    z: -10.0,
                },
                now_ms,
            );
            killer.control = PlayerControlState {
                carrying: Some(true),
                carried_user_id: Some(3),
                ..Default::default()
            };
            killer.parts.insert(
                "Head".into(),
                Vec3 {
                    x: 1.0,
                    y: 2.0,
                    z: -10.0,
                },
            );
            killer.part_addresses.insert("Head".into(), 0x5000);
            killer.part_visibility.insert("Head".into(), true);
            let roster = PlayerRosterSnapshot {
                sequence: 7,
                updated_at_ms: now_ms,
                status: PlayerRosterStatus::Ready,
                players: Arc::from([killer]),
                ..Default::default()
            };
            let source = GameFrameSource {
                profile: GameProfile::ViolenceDistrict,
                roster_sequence: 7,
                roster,
                local_player: Some(Arc::new(local.clone())),
                place_id: None,
                camera_forward: None,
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
                    height: 800,
                },
            };
            (local, source)
        }

        #[test]
        fn selects_only_a_fresh_visible_killer_carrying_the_exact_survivor() {
            let now_ms = 10_000;
            let (local, mut source) = fixture(now_ms);
            let target =
                select(&local, &source, now_ms).expect("current carrier should be selected");
            assert_eq!(target.key.player_address, 2);
            assert_eq!(target.carried_user_id, 3);

            Arc::make_mut(&mut source.roster.players)[0]
                .control
                .carrying = None;
            assert!(select(&local, &source, now_ms).is_none());
            Arc::make_mut(&mut source.roster.players)[0]
                .control
                .carrying = Some(true);
            Arc::make_mut(&mut source.roster.players)[0]
                .part_visibility
                .insert("Head".into(), false);
            assert!(select(&local, &source, now_ms).is_none());
            Arc::make_mut(&mut source.roster.players)[0].part_visibility = HashMap::new();
            assert!(
                select(&local, &source, now_ms).is_some(),
                "unknown visibility stays usable while known occlusion is rejected"
            );
            Arc::make_mut(&mut source.roster.players)[0].updated_at_ms = now_ms - 101;
            assert!(select(&local, &source, now_ms).is_none());
        }

        #[test]
        fn independent_motion_updates_preserve_fresh_carry_state_without_renewing_it() {
            let now_ms = 10_000;
            let (local, mut source) = fixture(now_ms);
            Arc::make_mut(&mut source.roster.players)[0].state_updated_at_ms = now_ms - 25;
            let target =
                select(&local, &source, now_ms).expect("fresh carry state survives a newer pose");
            assert_eq!(target.carried_user_id, 3);
            for timestamp in [0, now_ms + 1, now_ms - 101] {
                Arc::make_mut(&mut source.roster.players)[0].state_updated_at_ms = timestamp;
                assert!(select(&local, &source, now_ms).is_none());
            }
        }

        #[test]
        fn selection_rejects_wrong_role_tool_identity_range_and_frame_identity() {
            let now_ms = 20_000;
            let (mut local, mut source) = fixture(now_ms);
            local.equipped_tool = Some("Phone".into());
            assert!(select(&local, &source, now_ms).is_none());
            local.equipped_tool = Some("Flashlight".into());
            Arc::make_mut(&mut source.roster.players)[0].team_name = Some("Survivors".into());
            assert!(select(&local, &source, now_ms).is_none());
            Arc::make_mut(&mut source.roster.players)[0].team_name = Some("Killer".into());
            Arc::make_mut(&mut source.roster.players)[0].parts.insert(
                "Head".into(),
                Vec3 {
                    x: 0.0,
                    y: 2.0,
                    z: -40.0,
                },
            );
            assert!(select(&local, &source, now_ms).is_none());
            Arc::make_mut(&mut source.roster.players)[0].parts.insert(
                "Head".into(),
                Vec3 {
                    x: 0.0,
                    y: 2.0,
                    z: -10.0,
                },
            );
            source.roster_sequence = 8;
            assert!(select(&local, &source, now_ms).is_none());
        }

        #[test]
        fn aim_step_tracks_the_face_and_only_arms_when_centered() {
            let bounds = WindowBounds {
                x: 0,
                y: 0,
                width: 1000,
                height: 800,
            };
            assert_eq!(aim_step(Vec2 { x: 500.0, y: 400.0 }, bounds), (0, 0, true));
            assert_eq!(
                aim_step(Vec2 { x: 900.0, y: 100.0 }, bounds),
                (96, -96, false)
            );
            assert_eq!(aim_step(Vec2 { x: 510.0, y: 400.0 }, bounds), (4, 0, false));
        }

        #[test]
        fn receipt_reports_carrier_release_without_claiming_its_cause() {
            let now = Instant::now();
            let now_ms = 30_000;
            let (_, mut source) = fixture(now_ms);
            let target = select(source.local_player.as_deref().unwrap(), &source, now_ms).unwrap();
            let mut receipt = Receipt::default();
            receipt.submit(target, now);
            assert_eq!(
                receipt.observe(&source.roster, now, now_ms),
                Outcome::Submitted
            );
            let killer = &mut Arc::make_mut(&mut source.roster.players)[0];
            killer.control.carrying = Some(false);
            killer.control.carried_user_id = None;
            killer.state_updated_at_ms = now_ms + 1;
            assert_eq!(
                receipt.observe(&source.roster, now + Duration::from_millis(1), now_ms + 1),
                Outcome::Released
            );
        }

        #[test]
        fn release_receipt_accepts_fresh_state_after_motion_but_rejects_expired_evidence() {
            let now = Instant::now();
            let now_ms = 30_000;
            let (local, original) = fixture(now_ms);
            let target = select(&local, &original, now_ms).unwrap();
            for age in [25, 101] {
                let mut source = original.clone();
                let carrier = &mut Arc::make_mut(&mut source.roster.players)[0];
                carrier.state_updated_at_ms = now_ms - age;
                carrier.control.carrying = Some(false);
                carrier.control.carried_user_id = None;
                let mut target = target;
                target.state_updated_at_ms = now_ms - age - 1;
                let mut receipt = Receipt::default();
                receipt.submit(target, now);
                let expected = if age == 25 {
                    Outcome::Released
                } else {
                    Outcome::Submitted
                };
                assert_eq!(receipt.observe(&source.roster, now, now_ms), expected);
            }
            let mut source = original;
            let carrier = &mut Arc::make_mut(&mut source.roster.players)[0];
            carrier.control.carrying = Some(false);
            carrier.control.carried_user_id = None;
            carrier.state_updated_at_ms = now_ms;
            let mut target = target;
            target.state_updated_at_ms = now_ms - 1;
            let mut receipt = Receipt::default();
            receipt.submit(target, now);
            assert_eq!(
                receipt.observe(&source.roster, now, now_ms + 101),
                Outcome::Submitted
            );
        }

        #[test]
        fn released_submission_times_out_as_unknown_without_inventing_a_save() {
            let now = Instant::now();
            let now_ms = 40_000;
            let (_, mut source) = fixture(now_ms);
            let mut target =
                select(source.local_player.as_deref().unwrap(), &source, now_ms).unwrap();
            let mut receipt = Receipt::default();
            receipt.submit(target, now);
            receipt.release(now + Duration::from_millis(100));
            assert_eq!(
                receipt.observe(&source.roster, now + Duration::from_secs(1), now_ms + 1_000),
                Outcome::Submitted
            );
            assert_eq!(
                receipt.observe(&source.roster, now + Duration::from_secs(3), now_ms + 3_000),
                Outcome::Unknown
            );
            let roster = &mut source.roster;
            roster.updated_at_ms = now_ms + 3_001;
            let carrier = &mut Arc::make_mut(&mut roster.players)[0];
            carrier.updated_at_ms = roster.updated_at_ms;
            carrier.state_updated_at_ms = roster.updated_at_ms;
            carrier.control.carrying = Some(false);
            carrier.control.carried_user_id = None;
            assert_eq!(
                receipt.observe(roster, now + Duration::from_millis(3_001), now_ms + 3_001),
                Outcome::Unknown,
                "evidence after the deadline cannot rewrite a terminal timeout"
            );

            target.state_updated_at_ms = now_ms + 4_000;
            receipt.submit(target, now + Duration::from_secs(4));
            assert_eq!(receipt.outcome, Outcome::Submitted);
            roster.updated_at_ms = now_ms + 4_001;
            let carrier = &mut Arc::make_mut(&mut roster.players)[0];
            carrier.updated_at_ms = roster.updated_at_ms;
            carrier.state_updated_at_ms = roster.updated_at_ms;
            assert_eq!(
                receipt.observe(roster, now + Duration::from_millis(4_001), now_ms + 4_001),
                Outcome::Released,
                "a distinct submission must open a new receipt window"
            );
        }

        #[test]
        fn receipt_timeout_advances_without_a_player_frame() {
            let now = Instant::now();
            let now_ms = 42_000;
            let (_, source) = fixture(now_ms);
            let target = select(source.local_player.as_deref().unwrap(), &source, now_ms).unwrap();
            let mut controller = Flashlight::default();
            controller.receipt.submit(target, now);
            controller.receipt.release(now);
            let mut host = input_host();

            controller
                .update(
                    &mut host,
                    flashlight_settings(),
                    None,
                    true,
                    now + Duration::from_secs(3),
                )
                .unwrap();

            assert_eq!(controller.receipt.outcome, Outcome::Unknown);
            assert_eq!(controller.note(), "Light released; save result unconfirmed");
        }

        #[test]
        fn receipt_rejects_a_different_survivor_on_the_same_carrier() {
            let now = Instant::now();
            let now_ms = 45_000;
            let (_, mut source) = fixture(now_ms);
            let target = select(source.local_player.as_deref().unwrap(), &source, now_ms).unwrap();
            let mut receipt = Receipt::default();
            receipt.submit(target, now);
            Arc::make_mut(&mut source.roster.players)[0]
                .control
                .carried_user_id = Some(4);
            Arc::make_mut(&mut source.roster.players)[0].state_updated_at_ms = now_ms + 1;
            assert_eq!(
                receipt.observe(&source.roster, now + Duration::from_millis(1), now_ms + 1),
                Outcome::Unknown
            );
        }

        #[test]
        fn controller_centers_then_holds_primary_once_and_renews_the_same_token() {
            let now_ms = crate::shared::time::unix_ms();
            let (_, mut source) = fixture(now_ms);
            let killer = &mut Arc::make_mut(&mut source.roster.players)[0];
            killer.state_updated_at_ms = now_ms - 1;
            killer.position = Some(Vec3 {
                x: 0.0,
                y: 0.0,
                z: -10.0,
            });
            killer.parts.insert(
                "Head".into(),
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: -10.0,
                },
            );
            let mut host = input_host();
            let mut controller = Flashlight::default();
            let now = Instant::now();

            controller
                .update(
                    &mut host,
                    flashlight_settings(),
                    Some(&(source.clone(), now)),
                    true,
                    now,
                )
                .unwrap();
            controller
                .update(
                    &mut host,
                    flashlight_settings(),
                    Some(&(source, now)),
                    true,
                    now,
                )
                .unwrap();

            assert_eq!(host.holds, [(1, 0x01)]);
            assert_eq!(host.renewed, [1]);
            assert!(controller.active());
            assert_eq!(controller.note(), "Shining; save result pending");
        }

        #[test]
        fn controller_moves_toward_the_face_without_clicking_before_alignment() {
            let now_ms = crate::shared::time::unix_ms();
            let (_, source) = fixture(now_ms);
            let mut host = input_host();
            let mut controller = Flashlight::default();
            let now = Instant::now();

            controller
                .update(
                    &mut host,
                    flashlight_settings(),
                    Some(&(source, now)),
                    true,
                    now,
                )
                .unwrap();

            assert_eq!(host.moves, [(20, -32)]);
            assert!(host.holds.is_empty());
            assert_eq!(controller.note(), "Centering on the current carrier");
        }

        #[test]
        fn controller_releases_on_activation_key_up_and_only_claims_an_observed_drop() {
            let now_ms = crate::shared::time::unix_ms();
            let (_, mut source) = fixture(now_ms);
            let killer = &mut Arc::make_mut(&mut source.roster.players)[0];
            killer.state_updated_at_ms = now_ms - 1;
            killer.position = Some(Vec3 {
                x: 0.0,
                y: 0.0,
                z: -10.0,
            });
            killer.parts.insert(
                "Head".into(),
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: -10.0,
                },
            );
            let mut host = input_host();
            let mut controller = Flashlight::default();
            let now = Instant::now();
            controller
                .update(
                    &mut host,
                    flashlight_settings(),
                    Some(&(source.clone(), now)),
                    true,
                    now,
                )
                .unwrap();

            host.pressed = false;
            controller
                .update(
                    &mut host,
                    flashlight_settings(),
                    Some(&(source.clone(), now)),
                    true,
                    now,
                )
                .unwrap();
            assert_eq!(host.released, [1]);
            assert_eq!(
                controller.note(),
                "Light submitted; waiting for carried survivor release"
            );

            let killer = &mut Arc::make_mut(&mut source.roster.players)[0];
            killer.control.carrying = Some(false);
            killer.control.carried_user_id = None;
            killer.state_updated_at_ms = now_ms;
            controller
                .update(
                    &mut host,
                    flashlight_settings(),
                    Some(&(source, now)),
                    true,
                    now,
                )
                .unwrap();
            assert_eq!(
                controller.note(),
                "Carry release observed; flashlight save is unconfirmed"
            );
        }

        #[test]
        fn controller_keeps_failed_release_owned_for_runtime_recovery() {
            let now_ms = crate::shared::time::unix_ms();
            let (_, mut source) = fixture(now_ms);
            let killer = &mut Arc::make_mut(&mut source.roster.players)[0];
            killer.position = Some(Vec3 {
                x: 0.0,
                y: 0.0,
                z: -10.0,
            });
            killer.parts.insert(
                "Head".into(),
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: -10.0,
                },
            );
            let mut host = input_host();
            let mut controller = Flashlight::default();
            let now = Instant::now();
            controller
                .update(
                    &mut host,
                    flashlight_settings(),
                    Some(&(source.clone(), now)),
                    true,
                    now,
                )
                .unwrap();
            host.pressed = false;
            host.fail_release = true;

            assert!(
                controller
                    .update(
                        &mut host,
                        flashlight_settings(),
                        Some(&(source, now)),
                        true,
                        now
                    )
                    .is_err()
            );
            assert!(controller.active());
            assert!(host.released.is_empty());
        }

        #[test]
        fn completed_carry_release_does_not_disable_the_next_flashlight_attempt() {
            let now_ms = crate::shared::time::unix_ms();
            let (_, mut source) = fixture(now_ms);
            let killer = &mut Arc::make_mut(&mut source.roster.players)[0];
            killer.state_updated_at_ms = now_ms - 1;
            killer.parts.insert(
                "Head".into(),
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: -10.0,
                },
            );
            let mut host = input_host();
            let mut controller = Flashlight::default();
            let now = Instant::now();
            controller
                .update(
                    &mut host,
                    flashlight_settings(),
                    Some(&(source.clone(), now)),
                    true,
                    now,
                )
                .unwrap();
            assert!(controller.active());

            let killer = &mut Arc::make_mut(&mut source.roster.players)[0];
            killer.control.carrying = Some(false);
            killer.control.carried_user_id = None;
            killer.state_updated_at_ms = now_ms;
            controller
                .update(
                    &mut host,
                    flashlight_settings(),
                    Some(&(source.clone(), now)),
                    true,
                    now,
                )
                .unwrap();
            assert!(!controller.active());
            assert_eq!(controller.receipt.outcome, Outcome::Released);
            assert!(!controller.note().contains("Save observed"));

            let killer = &mut Arc::make_mut(&mut source.roster.players)[0];
            killer.control.carrying = Some(true);
            killer.control.carried_user_id = Some(3);
            controller
                .update(
                    &mut host,
                    flashlight_settings(),
                    Some(&(source, now)),
                    true,
                    now,
                )
                .unwrap();
            assert!(controller.active());
            assert_eq!(host.holds.len(), 2);
            assert_eq!(controller.receipt.outcome, Outcome::Submitted);
        }

        #[test]
        fn disabling_flashlight_clears_the_previous_attempt_receipt() {
            let now_ms = crate::shared::time::unix_ms();
            let (_, source) = fixture(now_ms);
            let now = Instant::now();
            let target = select(source.local_player.as_deref().unwrap(), &source, now_ms).unwrap();
            let mut controller = Flashlight::default();
            controller.receipt.submit(target, now);
            let mut settings = flashlight_settings();
            settings.flashlight_assist = false;
            controller
                .update(&mut input_host(), settings, Some(&(source, now)), true, now)
                .unwrap();
            assert_eq!(controller.receipt, Receipt::default());
        }
    }
}
