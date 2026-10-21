mod attack {
    use std::time::{Duration, Instant};

    use crate::games::game_runtime::{GameFrameSource, GameModifierHost};
    use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerSnapshot};
    use crate::settings::ViolenceDistrictCombatSettings;

    use super::action_status::Failure;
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
            self.attack_note = settings.auto_attack.then_some("Waiting for the current Killer and target");
            if !settings.auto_attack {

                self.last_attack = None;
                self.last_attack_attempt = None;
                return Ok(());

            }
            if !input_allowed {

                self.attack_note = Some("Paused: game input is not focused or another action owns it");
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
                now.saturating_duration_since(last) < Duration::from_millis(u64::from(settings.attack_interval_ms))
            }) {

                self.attack_note = Some("Click submitted; hit result is unconfirmed");
                return Ok(());

            }
            if self.last_attack_attempt.is_some_and(|last| {
                now.saturating_duration_since(last) < Duration::from_millis(u64::from(settings.attack_interval_ms))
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
            if Instant::now().max(now).checked_duration_since(*sampled_at).is_none_or(|age| age > __view_max_age)
                || source.local_player.as_deref().is_none_or(|observed| {
                    observed.key != local.key || observed.character_address != local.character_address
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
                        self.attack_note =
                            Some("Input outcome is unknown; waiting for recovery before another attempt");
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
    ) -> Option<targeting::Target<'a>> {

        select_range(local, roster, source, settings, 0.0, now_ms)

    }

    pub(super) fn select_range<'a>(
        local: &PlayerSnapshot,
        roster: &'a PlayerRosterSnapshot,
        source: &GameFrameSource,
        settings: ViolenceDistrictCombatSettings,
        minimum_distance: f32,
        now_ms: u64,
    ) -> Option<targeting::Target<'a>> {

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
        targeting::select_where(local, roster, source.view_projection, source.bounds, settings, now_ms, |player| {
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
                        && killer_facing_dot(local, position).is_some_and(|dot| dot >= std::f32::consts::FRAC_1_SQRT_2)

                })
        })

    }

    fn fresh(timestamp: u64, now_ms: u64) -> bool {

        timestamp != 0 && timestamp <= now_ms && now_ms - timestamp <= __player_max_age.as_millis() as u64

    }

    fn fresh_state(timestamp: u64, now_ms: u64) -> bool {

        timestamp != 0 && timestamp <= now_ms && now_ms - timestamp <= __player_state_max_age.as_millis() as u64

    }
}

mod attack_range {
    use crate::games::game_runtime::GameFrameSource;
    use crate::services::players::PlayerRosterStatus;
    use crate::settings::ViolenceDistrictCombatSettings;
    use crate::shared::frame::DrawCommand;
    use crate::shared::shared_math::{Vec3, world_to_screen};

    use super::targeting;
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
            || !targeting::valid_player(local)
            || !targeting::fresh(local.updated_at_ms, now_ms)
            || !targeting::fresh(source.roster.updated_at_ms, now_ms)
            || source.roster.status != PlayerRosterStatus::Ready
            || !(1.0..=50.0).contains(&settings.attack_range)
            || !source.view_projection.data.iter().all(|value| value.is_finite())
        {
            return;
        }
        let Some(root) = local
            .position
            .filter(|position| {
                position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
            })
        else {
            return;
        };
        let ground = ["LeftFoot", "RightFoot", "Left Leg", "Right Leg"]
            .into_iter()
            .filter_map(|name| {

                let position = local.parts.get(name)?;
                let size = local.part_sizes.get(name)?;
                (position.y.is_finite() && size.y.is_finite() && size.y > 0.0).then_some(position.y - size.y * 0.5)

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
                commands.push(DrawCommand::Line { start, end, color: [255, 255, 255, 180], thickness: 1.0 });
            }
            previous = current;

        }

    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/games/violence_district/combat/attack.services/inline___attack_tests.rs"]
mod attack_tests;
