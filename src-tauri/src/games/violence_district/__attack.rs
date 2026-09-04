use std::time::{Duration, Instant};

use crate::games::game_runtime::{GameFrameSource, GameModifierHost};
use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerSnapshot};
use crate::settings::ViolenceDistrictCombatSettings;

use super::__action_status::Failure;
use super::player_role::{ViolenceDistrictRole, detect_player_role};
use super::{__targeting, Runtime, killer_facing_dot};

const __PLAYER_MAX_AGE: Duration = Duration::from_millis(100);
const __PLAYER_STATE_MAX_AGE: Duration = Duration::from_millis(500);
const __VIEW_MAX_AGE: Duration = Duration::from_millis(50);
const __CLICK_HOLD_MS: u16 = 15;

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
            .is_none_or(|age| age > __VIEW_MAX_AGE)
            || source.local_player.as_deref().is_none_or(|observed| {
                observed.key != local.key || observed.character_address != local.character_address
            })
        {
            return Ok(());
        }
        let target = select(&local, &roster, source, settings, now_ms);
        self.attack_note = Some("Waiting for an eligible survivor in range and facing");
        if target.is_some() {
            match host.click_primary(__CLICK_HOLD_MS) {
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
    if detect_player_role(local) != ViolenceDistrictRole::Killer
        || !matches!(
            local.life_state,
            PlayerLifeState::Alive | PlayerLifeState::Injured | PlayerLifeState::Unknown
        )
        || !fresh(local.updated_at_ms, now_ms)
        || !fresh_state(local.state_updated_at_ms, now_ms)
        || !fresh(roster.updated_at_ms, now_ms)
        || !settings.attack_range.is_finite()
        || !(1.0..=50.0).contains(&settings.attack_range)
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
                    PlayerLifeState::Alive | PlayerLifeState::Injured | PlayerLifeState::Unknown
                )
                && player.position.is_some_and(|position| {
                    local_position.distance(position) <= settings.attack_range
                        && killer_facing_dot(local, position)
                            .is_some_and(|dot| dot >= std::f32::consts::FRAC_1_SQRT_2)
                })
        },
    )
}

fn fresh(timestamp: u64, now_ms: u64) -> bool {
    timestamp != 0
        && timestamp <= now_ms
        && now_ms - timestamp <= __PLAYER_MAX_AGE.as_millis() as u64
}

fn fresh_state(timestamp: u64, now_ms: u64) -> bool {
    timestamp != 0
        && timestamp <= now_ms
        && now_ms - timestamp <= __PLAYER_STATE_MAX_AGE.as_millis() as u64
}
