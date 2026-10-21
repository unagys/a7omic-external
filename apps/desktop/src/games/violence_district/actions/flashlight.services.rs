mod flashlight {
    use std::time::{Duration, Instant};

    use crate::games::esp::point_on_screen;
    use crate::games::game_runtime::GameFrameSource;
    use crate::games::game_runtime::GameModifierHost;
    use crate::process::WindowBounds;
    use crate::services::players::{PlayerKey, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot};
    use crate::settings::ViolenceDistrictCombatSettings;
    use crate::shared::shared_math::{Vec2, world_to_screen};

    use super::action_status::Failure;
    use super::player_role::{ViolenceDistrictRole, can_act, detect_player_role};

    mod target {
        use super::*;

        pub(super) fn select(local: &PlayerSnapshot, source: &GameFrameSource, now_ms: u64) -> Option<Target> {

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
                        || player.control.carried_user_id.is_none_or(|value| value == 0)
                        || player.part_addresses.get("Head").copied().unwrap_or_default() == 0
                        || player.part_visibility.get("Head") == Some(&false)
                    {
                        return None;
                    }
                    let head = player.parts.get("Head").copied().filter(|value| finite(*value))?;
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

            if bounds.width == 0 || bounds.height == 0 || !target.x.is_finite() || !target.y.is_finite() {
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
            let x = (error.x * __aim_gain).clamp(-__aim_limit, __aim_limit).round() as i32;
            let y = (error.y * __aim_gain).clamp(-__aim_limit, __aim_limit).round() as i32;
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

        pub(super) fn observe(&mut self, roster: &PlayerRosterSnapshot, now: Instant, now_ms: u64) -> Outcome {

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
            let changed = carrier.filter(|player| player.state_updated_at_ms > self.submitted_state_at_ms);
            if changed.is_some_and(|player| {
                player.control.carrying == Some(true)
                    && player.control.carried_user_id.is_some_and(|current| current != 0 && current != carried_user_id)
            }) {

                self.target = None;
                self.outcome = Outcome::Unknown;
                return self.outcome;

            }
            let released = carried_user_id != 0
                && changed.is_some_and(|player| {
                    player.control.carrying == Some(false) && player.control.carried_user_id.is_none()
                });
            if released {

                self.outcome = Outcome::Released;
                return self.outcome;

            }
            self.outcome

        }

        fn advance(&mut self, now: Instant) {

            if self.outcome == Outcome::Submitted
                && self
                    .released_at
                    .is_some_and(|released_at| {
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
                    now.checked_duration_since(*sampled_at).is_some_and(|age| age <= __view_max_age)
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
                let next = source.and_then(|source| select(source.local_player.as_deref()?, source, now_ms));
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
                self.note = Some(outcome_note(outcome).unwrap_or("Waiting for a fresh player frame"));
                return Ok(());

            };
            let Some(local) = source.local_player.as_deref() else {

                self.stop(host, now).map_err(Failure::Input)?;
                self.note = Some(outcome_note(outcome).unwrap_or("Waiting for the local Survivor"));
                return Ok(());

            };
            let Some(target) = select(local, source, now_ms) else {

                self.stop(host, now).map_err(Failure::Input)?;
                self.note = Some(outcome_note(outcome).unwrap_or("No eligible carrier in flashlight range"));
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

        pub(super) fn reset(&mut self, host: &mut dyn GameModifierHost, now: Instant) -> Result<(), String> {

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
    #[path = "../../../../../tests/unit/games/violence_district/actions/flashlight.services/flashlight/inline_tests.rs"]
    mod tests;
}
