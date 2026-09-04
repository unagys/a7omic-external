use super::__action_status::Failure;
use super::*;

impl Runtime {
    pub(super) fn update_parry(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: ViolenceDistrictCombatSettings,
        input_allowed: bool,
        now: Instant,
    ) -> Result<(), Failure> {
        let now = Instant::now().max(now);
        self.parry_note = settings
            .auto_parry
            .then_some("Waiting for the current survivor");
        if !settings.auto_parry {
            self.parry.cancel();
            return Ok(());
        }
        if !input_allowed {
            self.parry_note = Some("Paused: game input is not focused or is disabled");
            self.parry.cancel();
            return Ok(());
        }
        let Some(local) = host.local_snapshot() else {
            self.parry.cancel();
            return Ok(());
        };
        let identity = (local.key, local.character_address, settings.parry_key);
        if self.parry_local != Some(identity) {
            if self
                .parry_local
                .is_none_or(|previous| previous.0 != identity.0 || previous.1 != identity.1)
            {
                self.last_parry = None;
            }
            self.parry.cancel();
            self.parry_local = Some(identity);
        }
        let local_is_survivor = self::player_role::detect_player_role(&local)
            == self::player_role::ViolenceDistrictRole::Survivor;
        let now_ms = crate::shared::time::unix_ms();
        if !local_is_survivor || !local_state_fresh(&local, now_ms) {
            self.parry_note = Some("Waiting for a fresh survivor without known incapacity");
            self.parry.cancel();
            return Ok(());
        }
        let Some(local_position) = local.position else {
            self.parry_note = Some("Waiting for the current player position");
            self.parry.cancel();
            return Ok(());
        };
        let dagger_equipped = local.equipped_tool.as_deref() == Some("Parrying Dagger");
        if !dagger_equipped {
            self.parry_note = Some("Equip Parrying Dagger; item cooldown is not observed");
            self.parry.cancel();
            return Ok(());
        }
        let roster = host.player_roster();
        self.parry_note = Some("Waiting for the current Killer snapshot and target");
        if roster.updated_at_ms > now_ms
            || now_ms - roster.updated_at_ms > __PARRY_PLAYER_MAX_AGE.as_millis() as u64
        {
            self.parry.cancel();
            return Ok(());
        }
        let Some((source, sampled_at)) = self.target_view.as_ref() else {
            self.parry.cancel();
            return Ok(());
        };
        if Instant::now()
            .max(now)
            .checked_duration_since(*sampled_at)
            .is_none_or(|age| age > __PARRY_VIEW_MAX_AGE)
            || source.local_player.as_deref().is_none_or(|observed| {
                observed.key != local.key || observed.character_address != local.character_address
            })
        {
            self.parry.cancel();
            return Ok(());
        }
        let Some(target) = __targeting::select(
            &local,
            &roster,
            source.view_projection,
            source.bounds,
            settings,
            now_ms,
        ) else {
            self.parry.cancel();
            return Ok(());
        };
        let threat = target.player;
        let cooling_down = self.last_parry.is_some_and(|last| {
            now.saturating_duration_since(last)
                < Duration::from_millis(u64::from(settings.parry_cooldown_ms))
        });
        self.parry_note = Some(if cooling_down {
            "Input submitted; game result is unconfirmed"
        } else {
            "Waiting for a supported Killer swing"
        });
        if self
            .parry_observer
            .as_ref()
            .is_some_and(ParryObserver::stopped)
        {
            self.parry_observer = None;
            self.parry.reset();
        }
        if self.parry_observer.is_none() {
            self.parry_observer = Some(
                host.clone_reader()
                    .and_then(ParryObserver::spawn)
                    .map_err(|error| {
                        self.parry.cancel();
                        Failure::Observation(error.into())
                    })?,
            );
        }
        let Some(observation) = self
            .parry_observer
            .as_ref()
            .and_then(|observer| observer.refresh(threat.key, threat.character_address))
        else {
            return Ok(());
        };
        let sampled_at = Instant::now();
        if !observation.fresh(sampled_at) {
            self.parry.cancel();
            return Ok(());
        }
        if cooling_down {
            return Ok(());
        }
        let facing_dot = if settings.require_facing {
            killer_facing_dot(threat, local_position).unwrap_or(-1.0)
        } else {
            1.0
        };
        let closing_speed = if settings.prediction {
            killer_closing_speed(threat, local_position).unwrap_or(0.0)
        } else {
            1.0
        };
        let network_lead_ms = input_lead(settings, host.ping_ms());
        let decision = self.parry.update(ParryFrame {
            animation: Some(observation.animation),
            closing_speed,
            contact_time: observation.contact_time,
            dagger_equipped,
            distance: target.distance,
            facing_dot,
            input_allowed,
            local_is_survivor,
            max_distance: settings.parry_distance,
            network_lead_ms,
            now: sampled_at,
            reaction_delay_ms: f32::from(settings.reaction_delay_ms),
            threat: threat.character_address,
        });
        if decision == ParryDecision::Fire {
            self.actions.cancel(host)?;
            if !observation.fresh(Instant::now().max(now)) {
                self.parry.cancel();
                self.parry_note = Some("Waiting for a fresh Killer swing after input release");
                return Ok(());
            }
            match host.press_key(settings.parry_key, __PARRY_KEY_HOLD_MS) {
                Ok(true) => {
                    self.parry
                        .commit(threat.character_address, observation.animation);
                    // local submission spacing, not the item's server cooldown.
                    self.last_parry = Some(Instant::now().max(now));
                    self.parry_note = Some("Input submitted; game result is unconfirmed");
                }
                Ok(false) => {
                    self.parry.cancel();
                    self.parry_note = Some("Input was rejected or its key is already held");
                }
                Err(error) => {
                    self.parry.cancel();
                    return Err(Failure::Input(error));
                }
            }
        }

        Ok(())
    }
}

fn input_lead(settings: ViolenceDistrictCombatSettings, ping_ms: Option<f32>) -> f32 {
    let prediction = if settings.prediction {
        let ping_ms = ping_ms
            .filter(|ping| ping.is_finite())
            .unwrap_or(0.0)
            .clamp(0.0, 1_000.0);
        (settings.prediction_strength.clamp(0.0, 100.0) / 100.0) * ping_ms * 0.5
    } else {
        0.0
    };
    let mode_lead = match settings.parry_mode {
        ViolenceDistrictParryMode::Legit => 5.0,
        ViolenceDistrictParryMode::Normal => 18.0,
        ViolenceDistrictParryMode::Aggressive => 35.0,
    };
    8.0 + prediction + mode_lead
}

fn local_state_fresh(local: &PlayerSnapshot, now_ms: u64) -> bool {
    matches!(
        local.life_state,
        PlayerLifeState::Alive | PlayerLifeState::Injured | PlayerLifeState::Unknown
    ) && local.state_updated_at_ms != 0
        && local.state_updated_at_ms <= now_ms
        && now_ms - local.state_updated_at_ms <= __PARRY_PLAYER_MAX_AGE.as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timing_controls_change_input_lead_and_prediction_off_really_removes_ping() {
        let mut settings = ViolenceDistrictCombatSettings::default();
        settings.prediction = false;
        settings.parry_mode = ViolenceDistrictParryMode::Legit;
        assert_eq!(input_lead(settings, Some(80.0)), 13.0);
        settings.parry_mode = ViolenceDistrictParryMode::Normal;
        assert_eq!(input_lead(settings, Some(80.0)), 26.0);
        settings.parry_mode = ViolenceDistrictParryMode::Aggressive;
        assert_eq!(input_lead(settings, Some(80.0)), 43.0);
        settings.prediction = true;
        settings.prediction_strength = 50.0;
        assert_eq!(input_lead(settings, Some(80.0)), 63.0);
        assert_eq!(input_lead(settings, Some(f32::NAN)), 43.0);
    }

    #[test]
    fn parry_keeps_unknown_state_and_rejects_known_incapacity_or_stale_state() {
        let now_ms = 1_000;
        for life_state in [
            PlayerLifeState::Alive,
            PlayerLifeState::Injured,
            PlayerLifeState::Downed,
            PlayerLifeState::Carried,
            PlayerLifeState::Hooked,
            PlayerLifeState::Unknown,
        ] {
            let local = PlayerSnapshot {
                life_state,
                state_updated_at_ms: now_ms,
                ..Default::default()
            };
            assert_eq!(
                local_state_fresh(&local, now_ms),
                matches!(
                    life_state,
                    PlayerLifeState::Alive | PlayerLifeState::Injured | PlayerLifeState::Unknown
                )
            );
        }
        for state_updated_at_ms in [0, 899, 1_001] {
            let local = PlayerSnapshot {
                life_state: PlayerLifeState::Alive,
                state_updated_at_ms,
                updated_at_ms: now_ms,
                ..Default::default()
            };
            assert!(!local_state_fresh(&local, now_ms));
        }
    }
}
