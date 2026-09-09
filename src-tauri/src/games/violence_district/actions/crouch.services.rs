mod __crouch {
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::games::game_runtime::GameModifierHost;
use crate::services::players::{PlayerKey, PlayerSnapshot};
use crate::settings::ViolenceDistrictPlayerSettings;

use super::__action_status::Failure;
use super::__crouch_observer::{Attack, CrouchObserver, Observation, State};
mod target {
use std::sync::Arc;

use crate::services::players::{PlayerRosterSnapshot, PlayerSnapshot};

use super::super::__crouch_observer::ThreatRequest;
use super::super::player_role::{self, ViolenceDistrictRole};

pub(super) fn local_ready(local: &PlayerSnapshot, now_ms: u64) -> bool {

    local.sequence != 0
        && super::super::__action_types::fresh(local.updated_at_ms, now_ms)
        && player_role::detect_player_role(local) == ViolenceDistrictRole::Survivor
        && player_role::can_act(local)
        && local.control.stunned != Some(true)
        && local.control.immobile != Some(true)
        && super::super::__action_types::fresh_state(local.state_updated_at_ms, now_ms)

}

pub(super) fn threats(
    local: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    distance: f32,
    now_ms: u64,
) -> Arc<[ThreatRequest]> {

    if !distance.is_finite() || !(1.0..=50.0).contains(&distance) {
        return Arc::from([]);
    }
    let Some(local_position) = local.position.filter(|position| {
        position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
    }) else {
        return Arc::from([]);
    };
    let mut threats = roster
        .players
        .iter()
        .filter(|player| {
            player.key != local.key && player.character_address != local.character_address
        })
        .filter(|player| {
            super::super::__action_types::current_player(roster, player, now_ms)
                && super::super::__action_types::fresh_state(player.state_updated_at_ms, now_ms)
                && player_role::detect_player_role(player) == ViolenceDistrictRole::Killer
                && player_role::can_act(player)
        })
        .filter_map(|player| {
            let position = player.position.filter(|position| {
                position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
            })?;
            let actual_distance = local_position.distance(position);
            (actual_distance.is_finite() && actual_distance > 0.0 && actual_distance <= distance)
                .then_some(ThreatRequest {
                    player: player.key,
                    character: player.character_address,
                    distance: actual_distance,
                })
        })
        .collect::<Vec<_>>();
    threats.sort_by(|left, right| left.distance.total_cmp(&right.distance));
    threats.into()

}
}
mod response {
use super::{Attack, Crouch, GameModifierHost, PlayerSnapshot, State};

impl Crouch {
    pub(super) fn respond(
        &mut self,
        host: &mut dyn GameModifierHost,
        local: &PlayerSnapshot,
        key: u16,
        attack: Option<Attack>,
        state: State,
    ) -> Result<(), String> {

        // hold mode cannot toggle a manual crouch off; its result still needs observation.
        if state.toggle.is_none() || (state.toggle == Some(true) && state.crouching.is_none()) {
            self.note = Some("Waiting for VD crouch mode and Crouchingserver state");
            self.release_hold(host)?;
            return Ok(());
        }
        let Some(attack) = attack else {
            self.note = Some("Waiting for the supported nearby Abyss attack");
            return self.stop(host, Some(state), true);
        };
        self.threat_active = true;
        if state.toggle == Some(true) {
            self.update_toggle(host, local, key, attack, state)
        } else {
            self.update_hold(host, local, key, state)
        }

    }
}
}
use target::{local_ready, threats};

const __toggle_press_ms: u16 = 24;
const __toggle_ack_timeout: Duration = Duration::from_millis(500);

#[derive(Clone, Copy)]
struct Hold {
    token: u64,
    player: PlayerKey,
    character: usize,
    key: u16,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum TogglePhase {
    Starting,
    Active,
    Releasing,
}

#[derive(Clone, Copy)]
struct Toggle {
    player: PlayerKey,
    character: usize,
    key: u16,
    phase: TogglePhase,
    submitted_at: Instant,
}

#[derive(Default)]
pub(super) struct Crouch {
    observer: Option<CrouchObserver>,
    observed: Option<Observation>,
    identity: Option<(PlayerKey, usize)>,
    hold: Option<Hold>,
    toggle: Option<Toggle>,
    consumed: Option<Attack>,
    threat_active: bool,
    note: Option<&'static str>,
}

impl Crouch {
    pub(super) fn note(&self) -> Option<&'static str> {
        self.note
    }

    pub(super) fn active(&self) -> bool {
        self.hold.is_some() || self.toggle.is_some()
    }

    pub(super) fn busy(&self) -> bool {
        self.threat_active && self.active()
    }

    pub(super) fn update(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: ViolenceDistrictPlayerSettings,
        input_allowed: bool,
        now: Instant,
    ) -> Result<(), Failure> {
        self.threat_active = false;
        let Some(local) = host.local_snapshot() else {
            self.note = settings
                .auto_crouch
                .then_some("Waiting for a current active Survivor");
            self.identity = None;
            self.observed = None;
            self.toggle = None;
            self.consumed = None;
            return self.release_hold(host).map_err(Failure::Input);
        };
        let identity = (local.key, local.character_address);
        if self.identity != Some(identity) {
            self.release_hold(host).map_err(Failure::Input)?;
            self.identity = Some(identity);
            self.observed = None;
            self.toggle = None;
            self.consumed = None;
        }
        if !settings.auto_crouch && !self.active() {
            self.observer = None;
            self.observed = None;
            self.note = None;
            return Ok(());
        }
        if self.observer.as_ref().is_some_and(CrouchObserver::stopped) {
            self.observer = None;
            self.observed = None;
        }
        if self.observer.is_none() {
            self.observer = Some(
                host.clone_reader()
                    .and_then(CrouchObserver::spawn)
                    .map_err(|error| Failure::Observation(error.into()))?,
            );
        }
        let roster = host.player_roster();
        let now_ms = crate::shared::time::unix_ms();
        let local_ready = local_ready(&local, now_ms);
        let threats = if settings.auto_crouch && local_ready {
            threats(&local, &roster, settings.crouch_distance, now_ms)
        } else {
            Arc::from([])
        };
        let requested_threats = Arc::clone(&threats);
        if let Some(sample) = self
            .observer
            .as_ref()
            .and_then(|observer| observer.refresh(local.key, local.character_address, threats))
        {
            self.observed = Some(sample);
        }
        let sampled_at = Instant::now().max(now);
        let sample = self.observed.as_ref().filter(|sample| {
            sample.player == local.key
                && sample.character == local.character_address
                && sample.fresh(sampled_at)
        });
        if !settings.auto_crouch {
            self.note = Some("Disabled; releasing owned crouch input");
            let result = self.stop(host, sample.map(|sample| sample.state), input_allowed);
            if !self.active() {
                self.observer = None;
                self.observed = None;
                self.note = None;
            }
            return result.map_err(Failure::Input);
        }
        if !input_allowed {
            self.note = Some("Paused: another action or game focus owns input");
            self.release_hold(host).map_err(Failure::Input)?;
            return Ok(());
        }
        if !(8..=254).contains(&settings.crouch_key) {
            self.note = Some("Crouch key is invalid; match the in-game keyboard binding");
            return self
                .stop(host, sample.map(|sample| sample.state), true)
                .map_err(Failure::Input);
        }
        if !local_ready {
            self.note = Some("Waiting for a current active Survivor");
            return self
                .stop(host, sample.map(|sample| sample.state), true)
                .map_err(Failure::Input);
        }
        let Some(sample) = sample else {
            self.note = Some("Waiting for fresh crouch and Abyss animation state");
            self.release_hold(host).map_err(Failure::Input)?;
            return Ok(());
        };
        if !sample.reliable {
            self.note = Some("Waiting for readable nearby Killer animation state");
            self.release_hold(host).map_err(Failure::Input)?;
            return Ok(());
        }
        let attack = sample.attack.filter(|attack| {
            requested_threats.iter().any(|threat| {
                threat.player == attack.player && threat.character == attack.character
            })
        });
        self.respond(host, &local, settings.crouch_key, attack, sample.state)
            .map_err(Failure::Input)
    }

    pub(super) fn reset(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
        let state = self
            .observed
            .as_ref()
            .and_then(|sample| sample.fresh(Instant::now()).then_some(sample.state));
        let result = self.stop(host, state, true);
        self.observer = None;
        self.observed = None;
        self.identity = None;
        self.hold = None;
        self.toggle = None;
        self.consumed = None;
        self.threat_active = false;
        self.note = None;
        result
    }

    fn update_hold(
        &mut self,
        host: &mut dyn GameModifierHost,
        local: &PlayerSnapshot,
        key: u16,
        state: State,
    ) -> Result<(), String> {
        if self.toggle.is_some() {
            self.stop(host, Some(state), true)?;
            if self.toggle.is_some() {
                self.note = Some("Waiting for the owned toggle crouch to release");
                return Ok(());
            }
        }
        if let Some(hold) = self.hold {
            if hold.player == local.key
                && hold.character == local.character_address
                && hold.key == key
                && host.renew_hold(hold.token)?
            {
                self.note = Some(if state.crouching == Some(true) {
                    "VD reports crouching; holding the configured crouch key"
                } else {
                    "Crouch key held; VD has not reported crouching"
                });
                return Ok(());
            }
            self.release_hold(host)?;
        }
        if state.crouching == Some(true) {
            self.note = Some("Already crouching; preserving manual crouch state");
            return Ok(());
        }
        if let Some(token) = host.begin_movement_hold(key)? {
            self.hold = Some(Hold {
                token,
                player: local.key,
                character: local.character_address,
                key,
            });
            self.note = Some("Crouch key held; game result is unconfirmed");
        } else {
            self.note = Some("Waiting for the crouch key or input channel to be released");
        }
        Ok(())
    }

    fn update_toggle(
        &mut self,
        host: &mut dyn GameModifierHost,
        local: &PlayerSnapshot,
        key: u16,
        attack: Attack,
        state: State,
    ) -> Result<(), String> {
        self.release_hold(host)?;
        if let Some(toggle) = self.toggle.as_mut() {
            if toggle.player != local.key
                || toggle.character != local.character_address
                || toggle.key != key
            {
                self.toggle = None;
            } else if state.crouching == Some(true) {
                if toggle.phase == TogglePhase::Starting {
                    toggle.phase = TogglePhase::Active;
                }
                self.note = Some("VD reports crouching in toggle mode");
                return Ok(());
            } else if toggle.phase == TogglePhase::Starting
                && toggle.submitted_at.elapsed() < __toggle_ack_timeout
            {
                self.note = Some("Toggle crouch input submitted; waiting for VD state");
                return Ok(());
            } else {
                let starting = toggle.phase == TogglePhase::Starting;
                self.toggle = None;
                self.note = Some(if starting {
                    "Unknown crouch outcome: VD did not acknowledge the toggle input"
                } else {
                    "VD reports uncrouched; preserving the manual change"
                });
                return Ok(());
            }
        }
        if state.crouching == Some(true) {
            self.note = Some("Already crouching; preserving manual crouch state");
            return Ok(());
        }
        if self.consumed == Some(attack) {
            self.note = Some("Toggle crouch already attempted for this Abyss attack");
            return Ok(());
        }
        self.consumed = Some(attack);
        match host.press_key(key, __toggle_press_ms) {
            Ok(true) => {
                self.toggle = Some(Toggle {
                    player: local.key,
                    character: local.character_address,
                    key,
                    phase: TogglePhase::Starting,
                    submitted_at: Instant::now(),
                });
                self.note = Some("Toggle crouch input submitted; waiting for VD state");
                Ok(())
            }
            Ok(false) => {
                self.note = Some("Crouch input was rejected or its key is already held");
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    fn stop(
        &mut self,
        host: &mut dyn GameModifierHost,
        state: Option<State>,
        input_allowed: bool,
    ) -> Result<(), String> {
        self.threat_active = false;
        self.release_hold(host)?;
        let Some(mut toggle) = self.toggle else {
            return Ok(());
        };
        match state.and_then(|state| state.crouching) {
            Some(false)
                if toggle.phase == TogglePhase::Starting
                    && toggle.submitted_at.elapsed() < __toggle_ack_timeout =>
            {
                // a late crouch acknowledgement still needs its release edge.
                self.note = Some("Waiting for the submitted crouch state before release");
            }
            Some(false) => {
                self.toggle = None;
            }
            Some(true) if input_allowed && toggle.phase != TogglePhase::Releasing => {
                toggle.phase = TogglePhase::Releasing;
                self.toggle = Some(toggle);
                match host.press_key(toggle.key, __toggle_press_ms) {
                    Ok(true) => {
                        self.note = Some("Toggle crouch release submitted; waiting for VD state");
                    }
                    Ok(false) => {
                        self.toggle = None;
                        self.note = Some("Crouch release left to the currently held manual key");
                    }
                    Err(error) => return Err(error),
                }
            }
            Some(true) => {}
            None => {
                self.toggle = None;
                self.note = Some("Crouch state is unavailable; no toggle release was guessed");
            }
        }
        Ok(())
    }

    fn release_hold(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
        if let Some(hold) = self.hold {
            host.end_hold(hold.token)?;
            self.hold = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
use super::*;
use crate::process::{ProcessMemory, TargetProcess};
use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus};
use std::sync::Arc;
use std::time::Instant;

struct Host {
    presses: usize,
    holds: usize,
    renews: usize,
    releases: usize,
    press_sent: bool,
}

impl GameModifierHost for Host {
    fn process(&self) -> &dyn ProcessMemory {
        panic!("crouch must use observed state and native input")
    }

    fn data_model(&self) -> usize {
        0
    }

    fn workspace(&self) -> usize {
        0
    }

    fn clone_reader(&self) -> Result<TargetProcess, String> {
        panic!("state-machine tests do not start the observer")
    }

    fn press_key(&mut self, _: u16, _: u16) -> Result<bool, String> {
        self.presses += 1;
        Ok(self.press_sent)
    }

    fn begin_movement_hold(&mut self, _: u16) -> Result<Option<u64>, String> {
        self.holds += 1;
        Ok(Some(7))
    }

    fn renew_hold(&mut self, _: u64) -> Result<bool, String> {
        self.renews += 1;
        Ok(true)
    }

    fn end_hold(&mut self, _: u64) -> Result<(), String> {
        self.releases += 1;
        Ok(())
    }

    fn refresh_world_depth(
        &mut self,
        _: Arc<[usize]>,
        _: Instant,
    ) -> Result<Arc<[crate::shared::frame::DepthMesh]>, String> {
        panic!("crouch must not scan geometry")
    }
}

fn host() -> Host {
    Host {
        presses: 0,
        holds: 0,
        renews: 0,
        releases: 0,
        press_sent: true,
    }
}

fn player(
    role: &str,
    address: usize,
    character: usize,
    distance: f32,
    now_ms: u64,
) -> PlayerSnapshot {
    PlayerSnapshot {
        key: PlayerKey {
            player_address: address,
            generation: 1,
        },
        character_address: character,
        team_name: Some(role.into()),
        health: 100.0,
        max_health: 100.0,
        life_state: if role == "Survivors" {
            PlayerLifeState::Alive
        } else {
            PlayerLifeState::Unknown
        },
        distance,
        position: Some(crate::shared::shared_math::Vec3 {
            x: distance,
            y: 0.0,
            z: 0.0,
        }),
        state_updated_at_ms: now_ms,
        updated_at_ms: now_ms,
        sequence: 4,
        ..Default::default()
    }
}

fn attack() -> Attack {
    Attack {
        player: PlayerKey {
            player_address: 0x3000,
            generation: 1,
        },
        character: 0x4000,
        generation: 9,
    }
}

#[test]
fn hold_mode_uses_the_shared_movement_hold_and_releases_at_threat_end() {
    let mut crouch = Crouch::default();
    let mut host = host();
    let local = player("Survivors", 0x1000, 0x2000, 0.0, 1);
    let state = State {
        toggle: Some(false),
        crouching: Some(false),
    };
    crouch.update_hold(&mut host, &local, 0x43, state).unwrap();
    crouch
        .update_hold(
            &mut host,
            &local,
            0x43,
            State {
                crouching: Some(true),
                ..state
            },
        )
        .unwrap();
    assert_eq!((host.holds, host.renews, host.releases), (1, 1, 0));
    crouch.stop(&mut host, Some(state), true).unwrap();
    assert_eq!(host.releases, 1);
    assert!(!crouch.active());
}

#[test]
fn existing_manual_crouch_is_never_claimed() {
    let mut crouch = Crouch::default();
    let mut host = host();
    let local = player("Survivors", 0x1000, 0x2000, 0.0, 1);
    crouch
        .update_hold(
            &mut host,
            &local,
            0x43,
            State {
                toggle: Some(false),
                crouching: Some(true),
            },
        )
        .unwrap();
    crouch
        .update_toggle(
            &mut host,
            &local,
            0x43,
            attack(),
            State {
                toggle: Some(true),
                crouching: Some(true),
            },
        )
        .unwrap();
    assert_eq!((host.holds, host.presses), (0, 0));
}

#[test]
fn owned_toggle_crouch_gets_one_observed_release_edge() {
    let mut crouch = Crouch::default();
    let mut host = host();
    let local = player("Survivors", 0x1000, 0x2000, 0.0, 1);
    let active = State {
        toggle: Some(true),
        crouching: Some(false),
    };
    crouch
        .update_toggle(&mut host, &local, 0x43, attack(), active)
        .unwrap();
    assert_eq!(host.presses, 1);
    crouch
        .update_toggle(
            &mut host,
            &local,
            0x43,
            attack(),
            State {
                crouching: Some(true),
                ..active
            },
        )
        .unwrap();
    crouch
        .stop(
            &mut host,
            Some(State {
                crouching: Some(true),
                ..active
            }),
            true,
        )
        .unwrap();
    crouch
        .stop(
            &mut host,
            Some(State {
                crouching: Some(true),
                ..active
            }),
            true,
        )
        .unwrap();
    assert_eq!(host.presses, 2);
    crouch.stop(&mut host, Some(active), true).unwrap();
    assert!(!crouch.active());
}

#[test]
fn rejected_toggle_edge_is_not_spammed_for_the_same_attack() {
    let mut crouch = Crouch::default();
    let mut host = host();
    host.press_sent = false;
    let local = player("Survivors", 0x1000, 0x2000, 0.0, 1);
    let state = State {
        toggle: Some(true),
        crouching: Some(false),
    };
    crouch
        .update_toggle(&mut host, &local, 0x43, attack(), state)
        .unwrap();
    crouch
        .update_toggle(&mut host, &local, 0x43, attack(), state)
        .unwrap();
    assert_eq!(host.presses, 1);
}

#[test]
fn delayed_toggle_acknowledgement_keeps_ownership_until_release() {

    let mut crouch = Crouch::default();
    let mut host = host();
    let local = player("Survivors", 0x1000, 0x2000, 0.0, 1);
    let pending = State {
        toggle: Some(true),
        crouching: Some(false),
    };
    crouch.update_toggle(&mut host, &local, 0x43, attack(), pending).unwrap();
    crouch.update_toggle(&mut host, &local, 0x43, attack(), pending).unwrap();
    assert!(crouch.active());
    assert_eq!(host.presses, 1);
    crouch.stop(&mut host, Some(pending), true).unwrap();
    assert!(crouch.active());
    let acknowledged = State { crouching: Some(true), ..pending };
    crouch.stop(&mut host, Some(acknowledged), true).unwrap();
    crouch.stop(&mut host, Some(acknowledged), true).unwrap();
    assert_eq!(host.presses, 2);
    crouch.stop(&mut host, Some(pending), true).unwrap();
    assert!(!crouch.active());

}

#[test]
fn an_unacknowledged_toggle_expires_without_retry_or_success() {

    let mut crouch = Crouch::default();
    let mut host = host();
    let local = player("Survivors", 0x1000, 0x2000, 0.0, 1);
    let pending = State {
        toggle: Some(true),
        crouching: Some(false),
    };
    crouch.update_toggle(&mut host, &local, 0x43, attack(), pending).unwrap();
    crouch.toggle.as_mut().unwrap().submitted_at = Instant::now() - __toggle_ack_timeout;
    crouch.update_toggle(&mut host, &local, 0x43, attack(), pending).unwrap();
    assert!(!crouch.active());
    assert!(crouch.note().unwrap().starts_with("Unknown crouch outcome:"));
    crouch.update_toggle(&mut host, &local, 0x43, attack(), pending).unwrap();
    assert_eq!(host.presses, 1);

}

#[test]
fn candidate_snapshot_includes_every_current_killer_inside_the_user_range() {
    let now_ms = crate::shared::time::unix_ms();
    let local = player("Survivors", 0x1000, 0x2000, 0.0, now_ms);
    let near = player("Killer", 0x3000, 0x4000, 8.0, now_ms);
    let second = player("Killer", 0x5000, 0x6000, 11.0, now_ms);
    let far = player("Killer", 0x7000, 0x8000, 13.0, now_ms);
    let survivor = player("Survivors", 0x9000, 0xA000, 5.0, now_ms);
    let roster = PlayerRosterSnapshot {
        sequence: 4,
        updated_at_ms: now_ms,
        status: PlayerRosterStatus::Ready,
        players: vec![local.clone(), second.clone(), survivor, far, near.clone()].into(),
        ..Default::default()
    };
    assert!(local_ready(&local, now_ms));
    let candidates = threats(&local, &roster, 12.0, now_ms);
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates[0].player, near.key);
    assert_eq!(candidates[1].player, second.key);
}

#[test]
fn independent_local_updates_do_not_suppress_current_killer_observation() {

    let now_ms = 1_000;
    let mut local = player("Survivors", 0x1000, 0x2000, 0.0, now_ms - 3);
    local.sequence = 71;
    let killer = player("Killer", 0x3000, 0x4000, 8.0, now_ms - 10);
    let roster = PlayerRosterSnapshot {
        sequence: 4,
        updated_at_ms: now_ms - 10,
        status: PlayerRosterStatus::Ready,
        players: vec![killer.clone()].into(),
        ..Default::default()
    };
    assert!(local_ready(&local, now_ms));
    let candidates = threats(&local, &roster, 12.0, now_ms);
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].player, killer.key);

}

#[test]
fn threat_range_uses_current_positions_instead_of_cached_roster_distance() {

    let now_ms = 1_000;
    let mut local = player("Survivors", 0x1000, 0x2000, 0.0, now_ms);
    local.position.as_mut().unwrap().x = 2.0;
    local.sequence = 71;
    let killer = player("Killer", 0x3000, 0x4000, 13.0, now_ms);
    let roster = PlayerRosterSnapshot {
        sequence: 4,
        updated_at_ms: now_ms,
        status: PlayerRosterStatus::Ready,
        players: vec![killer.clone()].into(),
        ..Default::default()
    };
    let candidates = threats(&local, &roster, 12.0, now_ms);
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].distance, 11.0);

    local.position.as_mut().unwrap().x = -2.0;
    let mut cached_near = killer;
    cached_near.distance = 11.0;
    cached_near.position.as_mut().unwrap().x = 11.0;
    let roster = PlayerRosterSnapshot {
        players: vec![cached_near].into(),
        ..roster
    };
    assert!(threats(&local, &roster, 12.0, now_ms).is_empty());

}

#[test]
fn local_crouch_eligibility_keeps_its_own_freshness_and_life_guards() {

    let now_ms = 1_000;
    let local = player("Survivors", 0x1000, 0x2000, 0.0, now_ms);
    for timestamp in [0, now_ms + 1, now_ms - 101] {
        let mut stale = local.clone();
        stale.updated_at_ms = timestamp;
        assert!(!local_ready(&stale, now_ms));
    }
    for timestamp in [0, now_ms + 1, now_ms - 501] {
        let mut stale = local.clone();
        stale.state_updated_at_ms = timestamp;
        assert!(!local_ready(&stale, now_ms));
    }
    let invalid = [
        PlayerSnapshot { sequence: 0, ..local.clone() },
        PlayerSnapshot { character_address: 0, ..local.clone() },
        PlayerSnapshot { health: f32::NAN, ..local.clone() },
        PlayerSnapshot { life_state: PlayerLifeState::Downed, ..local.clone() },
        PlayerSnapshot { team_name: Some("Killer".into()), ..local.clone() },
    ];
    for value in invalid {
        assert!(!local_ready(&value, now_ms));
    }
    let mut blocked = local.clone();
    blocked.control.stunned = Some(true);
    assert!(!local_ready(&blocked, now_ms));
    blocked.control.stunned = Some(false);
    blocked.control.immobile = Some(true);
    assert!(!local_ready(&blocked, now_ms));

}

#[test]
fn fresh_local_state_does_not_make_a_stale_killer_eligible() {

    let now_ms = 1_000;
    let local = player("Survivors", 0x1000, 0x2000, 0.0, now_ms);
    let killer = player("Killer", 0x3000, 0x4000, 8.0, now_ms - 101);
    let roster = PlayerRosterSnapshot {
        sequence: 4,
        updated_at_ms: now_ms - 101,
        status: PlayerRosterStatus::Ready,
        players: vec![killer].into(),
        ..Default::default()
    };
    assert!(local_ready(&local, now_ms));
    assert!(threats(&local, &roster, 12.0, now_ms).is_empty());

}

#[test]
fn fresh_killer_motion_does_not_renew_stale_life_state() {

    let now_ms = 1_000;
    let local = player("Survivors", 0x1000, 0x2000, 0.0, now_ms);
    let mut killer = player("Killer", 0x3000, 0x4000, 8.0, now_ms);
    killer.state_updated_at_ms = now_ms - 501;
    let roster = PlayerRosterSnapshot {
        sequence: 4,
        updated_at_ms: now_ms,
        status: PlayerRosterStatus::Ready,
        players: vec![killer].into(),
        ..Default::default()
    };
    assert!(threats(&local, &roster, 12.0, now_ms).is_empty());

}

mod response {
use super::*;

#[test]
fn hold_response_does_not_require_a_previously_initialized_posture() {

    let mut crouch = Crouch::default();
    let mut host = host();
    let local = player("Survivors", 0x1000, 0x2000, 0.0, 1);
    let state = State {
        toggle: Some(false),
        crouching: None,
    };
    crouch
        .respond(&mut host, &local, 0x43, None, state)
        .unwrap();
    assert_eq!((host.holds, host.presses), (0, 0));
    crouch
        .respond(&mut host, &local, 0x43, Some(attack()), state)
        .unwrap();
    assert_eq!((host.holds, host.presses), (1, 0));
    assert_eq!(
        crouch.note(),
        Some("Crouch key held; game result is unconfirmed")
    );
    crouch
        .respond(&mut host, &local, 0x43, Some(attack()), state)
        .unwrap();
    assert_eq!((host.holds, host.renews), (1, 1));
    assert_eq!(
        crouch.note(),
        Some("Crouch key held; VD has not reported crouching")
    );
    crouch
        .respond(
            &mut host,
            &local,
            0x43,
            Some(attack()),
            State {
                crouching: Some(true),
                ..state
            },
        )
        .unwrap();
    assert_eq!(
        crouch.note(),
        Some("VD reports crouching; holding the configured crouch key")
    );
    crouch
        .respond(&mut host, &local, 0x43, None, state)
        .unwrap();
    assert_eq!(host.releases, 1);
    assert!(!crouch.active());

}

#[test]
fn unknown_toggle_posture_and_unknown_mode_cannot_start_a_response() {

    let local = player("Survivors", 0x1000, 0x2000, 0.0, 1);
    for state in [
        State {
            toggle: Some(true),
            crouching: None,
        },
        State {
            toggle: None,
            crouching: None,
        },
        State {
            toggle: None,
            crouching: Some(false),
        },
        State {
            toggle: Some(false),
            crouching: Some(true),
        },
    ] {
        let mut crouch = Crouch::default();
        let mut host = host();
        crouch
            .respond(&mut host, &local, 0x43, Some(attack()), state)
            .unwrap();
        assert_eq!((host.holds, host.presses), (0, 0));
        assert!(!crouch.active());
    }

}
}

}

}

mod __crouch_observer {
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::offsets;
use crate::process::{ProcessIo, TargetProcess, read_value};
use crate::sdk::Instance;
use crate::services::players::PlayerKey;
use crate::shared::latest_slot::LatestSlot;

use super::__animations::{AnimationReader, AnimationSample};

const __abyss_attack: u64 = 80_411_309_607_666;
const __clock_age: Duration = Duration::from_millis(50);
const __max_threats: usize = 8;

#[derive(Clone, Copy, Debug)]
pub(super) struct ThreatRequest {
    pub(super) player: PlayerKey,
    pub(super) character: usize,
    pub(super) distance: f32,
}

#[derive(Clone)]
struct Request {
    player: PlayerKey,
    character: usize,
    threats: Arc<[ThreatRequest]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Attack {
    pub(super) player: PlayerKey,
    pub(super) character: usize,
    pub(super) generation: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct State {
    pub(super) toggle: Option<bool>,
    pub(super) crouching: Option<bool>,
}

#[derive(Clone, Debug)]
pub(super) struct Observation {
    pub(super) player: PlayerKey,
    pub(super) character: usize,
    pub(super) attack: Option<Attack>,
    pub(super) state: State,
    pub(super) reliable: bool,
    pub(super) observed_at: Instant,
    pub(super) read_span: Duration,
}

impl Observation {
    pub(super) fn fresh(&self, now: Instant) -> bool {
        now.checked_duration_since(self.observed_at)
            .and_then(|age| age.checked_add(self.read_span))
            .is_some_and(|age| age <= __clock_age)
    }
}

#[derive(Default)]
struct Mailbox {
    request: LatestSlot<Request>,
    result: LatestSlot<Observation>,
}

#[derive(Default)]
struct Actor {
    reader: AnimationReader,
    tracks: HashMap<usize, TrackState>,
    generation: u64,
}

#[derive(Clone, Copy, Debug, Default)]
struct TrackState {
    node: usize,
    animation: usize,
    id: u64,
    generation: u64,
    last_playing: bool,
    last_time_position: f32,
    last_advance: Option<Instant>,
}

pub(super) struct CrouchObserver {
    mailbox: Arc<Mailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl CrouchObserver {
    pub(super) fn spawn(process: TargetProcess) -> Result<Self, String> {
        let mailbox = Arc::new(Mailbox::default());
        let worker = Arc::clone(&mailbox);
        let running = Arc::new(AtomicBool::new(true));
        let alive = Arc::clone(&running);
        let thread = thread::Builder::new()
            .name("a7omic-vd-crouch".into())
            .spawn(move || {
                let mut identity = None;
                let mut actors = HashMap::<(PlayerKey, usize), Actor>::new();
                while alive.load(Ordering::Acquire) {
                    let Some(request) = worker.request.wait(Duration::from_millis(50)) else {
                        continue;
                    };
                    let next_identity = (request.player, request.character);
                    if identity != Some(next_identity) {
                        identity = Some(next_identity);
                        actors.clear();
                    }
                    if !current_character(&process, request.player, request.character) {
                        actors.clear();
                        continue;
                    }
                    actors.retain(|identity, _| {
                        request
                            .threats
                            .iter()
                            .take(__max_threats)
                            .any(|threat| *identity == (threat.player, threat.character))
                    });
                    let sample_started = Instant::now();
                    let state = read_state(&process, request.player, request.character);
                    let mut reliable = true;
                    let mut attack = None;
                    let mut best_distance = f32::INFINITY;
                    for threat in request.threats.iter().take(__max_threats) {
                        if !current_character(&process, threat.player, threat.character) {
                            reliable = false;
                            actors.remove(&(threat.player, threat.character));
                            continue;
                        }
                        let actor = actors.entry((threat.player, threat.character)).or_default();
                        let Some(tracks) = actor.reader.read(&process, threat.character) else {
                            reliable = false;
                            *actor = Actor::default();
                            continue;
                        };
                        actor.tracks.retain(|address, _| {
                            tracks.iter().any(|track| track.address == *address)
                        });
                        let Some(generation) = sample_attack(&tracks, actor, Instant::now()) else {
                            continue;
                        };
                        if threat.distance < best_distance {
                            best_distance = threat.distance;
                            attack = Some(Attack {
                                player: threat.player,
                                character: threat.character,
                                generation,
                            });
                        }
                    }
                    if !current_character(&process, request.player, request.character) {
                        actors.clear();
                        continue;
                    }
                    let observed_at = Instant::now();
                    let read_span = observed_at.saturating_duration_since(sample_started);
                    worker.result.publish(Observation {
                        player: request.player,
                        character: request.character,
                        attack,
                        state,
                        reliable: reliable && read_span <= __clock_age,
                        observed_at,
                        read_span,
                    });
                }
            })
            .map_err(|error| format!("VD crouch observer could not start: {error}"))?;
        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
        })
    }

    pub(super) fn refresh(
        &self,
        player: PlayerKey,
        character: usize,
        threats: Arc<[ThreatRequest]>,
    ) -> Option<Observation> {
        self.mailbox.request.publish(Request {
            player,
            character,
            threats,
        });
        self.mailbox
            .result
            .take()
            .filter(|sample| sample.player == player && sample.character == character)
    }

    pub(super) fn stopped(&self) -> bool {
        self.thread.as_ref().is_some_and(JoinHandle::is_finished)
    }
}

impl Drop for CrouchObserver {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.request.wake();
        self.thread.take();
    }
}

fn sample_attack(tracks: &[AnimationSample], actor: &mut Actor, now: Instant) -> Option<u64> {
    let mut active = None;
    for track in tracks {
        let state = actor.tracks.entry(track.address).or_default();
        let same =
            state.node == track.node && state.animation == track.animation && state.id == track.id;
        let clock_was_active = state
            .last_advance
            .is_some_and(|last| now.saturating_duration_since(last) <= __clock_age);
        let restarted = !same
            || track.time_position + 0.03 < state.last_time_position
            || (track.playing && !state.last_playing && !clock_was_active);
        if restarted {
            actor.generation = actor.generation.wrapping_add(1).max(1);
            state.generation = actor.generation;
            state.last_advance = None;
        }
        if same && track.time_position > state.last_time_position {
            state.last_advance = Some(now);
        }
        let advancing = state
            .last_advance
            .is_some_and(|last| now.saturating_duration_since(last) <= __clock_age);
        state.node = track.node;
        state.animation = track.animation;
        state.id = track.id;
        state.last_playing = track.playing;
        state.last_time_position = track.time_position;
        if track.id == __abyss_attack
            && !track.looped
            && state.generation != 0
            && (track.playing || advancing)
            && track.time_position.is_finite()
            && track.time_position >= 0.0
            && track.speed.is_finite()
            && track.speed > 0.0
            && active.is_none_or(|generation| state.generation > generation)
        {
            active = Some(state.generation);
        }
    }
    active
}

fn read_state(process: &dyn ProcessIo, player: PlayerKey, character: usize) -> State {
    let player = Instance::new(process, player.player_address)
        .typed_attributes()
        .ok()
        .flatten();
    let character = Instance::new(process, character)
        .typed_attributes()
        .ok()
        .flatten();
    let server = character
        .as_ref()
        .and_then(|attributes| attributes.boolean("Crouchingserver"));
    let local = character
        .as_ref()
        .and_then(|attributes| attributes.boolean("Crouching"));
    let crouching = match (server, local) {
        (Some(server), Some(local)) if server != local => None,
        (Some(server), _) => Some(server),
        (None, local) => local,
    };
    State {
        toggle: player.and_then(|attributes| attributes.boolean("crouchtoggle")),
        crouching,
    }
}

fn current_character(process: &dyn ProcessIo, player: PlayerKey, character: usize) -> bool {
    player.player_address != 0
        && player.generation != 0
        && character != 0
        && read_value::<usize>(
            process,
            player.player_address + offsets::player::__model_instance,
        )
        .is_ok_and(|current| current == character)
}

#[cfg(test)]
mod tests {
use super::*;

fn sample(id: u64, playing: bool, time_position: f32) -> AnimationSample {
    AnimationSample {
        address: 0x1000,
        node: 0x2000,
        animation: 0x3000,
        id,
        playing,
        looped: false,
        time_position,
        speed: 1.0,
        named_attack: false,
    }
}

#[test]
fn only_the_exact_active_abyss_attack_arms_crouch() {
    let now = Instant::now();
    let mut actor = Actor::default();
    assert_eq!(
        sample_attack(&[sample(__abyss_attack, true, 0.05)], &mut actor, now),
        Some(1)
    );
    assert_eq!(
        sample_attack(&[sample(74968262036854, true, 0.05)], &mut actor, now),
        None
    );
    assert_eq!(
        sample_attack(
            &[sample(__abyss_attack, false, 0.05)],
            &mut actor,
            now + __clock_age + Duration::from_millis(1)
        ),
        None
    );
}

#[test]
fn a_restarted_track_gets_a_new_generation_without_a_release_delay() {
    let now = Instant::now();
    let mut actor = Actor::default();
    assert_eq!(
        sample_attack(&[sample(__abyss_attack, true, 0.10)], &mut actor, now),
        Some(1)
    );
    assert_eq!(
        sample_attack(
            &[sample(__abyss_attack, true, 0.30)],
            &mut actor,
            now + Duration::from_millis(10)
        ),
        Some(1)
    );
    assert_eq!(
        sample_attack(
            &[sample(__abyss_attack, true, 0.02)],
            &mut actor,
            now + Duration::from_millis(20)
        ),
        Some(2)
    );
}

#[test]
fn looped_or_invalid_clock_samples_never_arm_crouch() {
    let now = Instant::now();
    let mut actor = Actor::default();
    let mut track = sample(__abyss_attack, true, 0.05);
    track.looped = true;
    assert_eq!(sample_attack(&[track], &mut actor, now), None);
    track.looped = false;
    track.speed = 0.0;
    assert_eq!(sample_attack(&[track], &mut actor, now), None);
    track.speed = 1.0;
    track.time_position = f32::NAN;
    assert_eq!(sample_attack(&[track], &mut actor, now), None);
}

#[test]
#[ignore = "reads the current verified Violence District round without submitting input"]
fn read_live_auto_crouch_observer() {
    let process = TargetProcess::attach(crate::auth_services::AuthService::new(
        crate::auth::AuthControl::default(),
    ))
    .expect("attach verified target");
    let fake = read_value::<usize>(
        &process,
        process.module_base + offsets::fake_data_model::__pointer,
    )
    .expect("read fake data model");
    let data_model =
        read_value::<usize>(&process, fake + offsets::fake_data_model::__real_data_model)
            .expect("read data model");
    let players = Instance::new(&process, data_model)
        .find_class("Players")
        .expect("enumerate data model")
        .expect("find Players");
    let local_address =
        read_value::<usize>(&process, players.address + offsets::player::__local_player)
            .expect("read local player");
    let local_player = Instance::new(&process, local_address);
    let local_character = local_player
        .model()
        .expect("read local character")
        .expect("current local character");
    let local_root = local_character
        .find_child("HumanoidRootPart")
        .expect("enumerate local character")
        .expect("find local root");
    let local_position = local_root
        .position()
        .expect("read local root position")
        .expect("current local root position");
    let team_name = |player: Instance<'_>| {
        let team = read_value::<usize>(&process, player.address + offsets::player::__team).ok()?;
        (team != 0)
            .then(|| Instance::new(&process, team).name().ok())
            .flatten()
    };
    let local_team = team_name(local_player);
    let attributes = |instance: Instance<'_>| {

        match instance.typed_attributes() {
            Ok(Some(values)) => serde_json::json!({
                "read": "available",
                "crouchtoggle": values.get("crouchtoggle").map(|value| format!("{value:?}")),
                "Crouchingserver": values.get("Crouchingserver").map(|value| format!("{value:?}")),
                "Crouching": values.get("Crouching").map(|value| format!("{value:?}")),
            }),
            Ok(None) => serde_json::json!({ "read": "unavailable" }),
            Err(error) => serde_json::json!({ "read": "failed", "error": error.to_string() }),
        }

    };
    let initial_attributes = serde_json::json!({
        "player": attributes(local_player),
        "character": attributes(local_character),
    });
    let mut threats = Vec::new();
    let mut threat_receipt = Vec::new();
    for player in players.children().expect("enumerate players") {
        if player.address == local_address || team_name(player) != Some("Killer".into()) {
            continue;
        }
        let Some(character) = player.model().expect("read candidate character") else {
            continue;
        };
        let Some(root) = character
            .find_child("HumanoidRootPart")
            .expect("enumerate candidate character")
        else {
            continue;
        };
        let Some(position) = root.position().expect("read candidate position") else {
            continue;
        };
        let distance = position.distance(local_position);
        let key = PlayerKey {
            player_address: player.address,
            generation: 1,
        };
        threats.push(ThreatRequest {
            player: key,
            character: character.address,
            distance,
        });
        threat_receipt.push(serde_json::json!({
            "player": format!("0x{:x}", player.address),
            "character": format!("0x{:x}", character.address),
            "distance": distance,
        }));
    }
    threats.sort_by(|left, right| left.distance.total_cmp(&right.distance));
    let threats: Arc<[ThreatRequest]> = threats.into();
    let observer = CrouchObserver::spawn(process.try_clone_reader().expect("clone target reader"))
        .expect("start crouch observer");
    let local_key = PlayerKey {
        player_address: local_address,
        generation: 1,
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut samples = Vec::new();
    while Instant::now() < deadline {
        if let Some(sample) =
            observer.refresh(local_key, local_character.address, Arc::clone(&threats))
        {
            samples.push(serde_json::json!({
                "fresh": sample.fresh(Instant::now()),
                "reliable": sample.reliable,
                "read_us": sample.read_span.as_micros(),
                "toggle": sample.state.toggle,
                "crouching": sample.state.crouching,
                "attack": sample.attack.map(|attack| serde_json::json!({
                    "player": format!("0x{:x}", attack.player.player_address),
                    "character": format!("0x{:x}", attack.character),
                    "generation": attack.generation,
                })),
            }));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let receipt = serde_json::json!({
        "local_team": local_team,
        "local_player": format!("0x{local_address:x}"),
        "local_character": format!("0x{:x}", local_character.address),
        "initial_attributes": initial_attributes,
        "final_attributes": {
            "player": attributes(local_player),
            "character": attributes(local_character),
        },
        "threats": threat_receipt,
        "samples": samples,
    });
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repository root")
        .join("work/vd_auto_crouch_live_observer.json");
    std::fs::write(&path, serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
    eprintln!(
        "auto crouch observer: team={local_team:?} threats={} samples={} receipt={}",
        threats.len(),
        receipt["samples"].as_array().map_or(0, Vec::len),
        path.display(),
    );
    assert!(!receipt["samples"].as_array().unwrap().is_empty());
}

}

}
