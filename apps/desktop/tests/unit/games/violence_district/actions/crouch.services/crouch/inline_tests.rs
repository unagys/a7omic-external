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

fn player(role: &str, address: usize, character: usize, distance: f32, now_ms: u64) -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey { player_address: address, generation: 1 },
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
        position: Some(crate::shared::shared_math::Vec3 { x: distance, y: 0.0, z: 0.0 }),
        state_updated_at_ms: now_ms,
        updated_at_ms: now_ms,
        sequence: 4,
        ..Default::default()
    }

}

fn attack() -> Attack {

    Attack {
        player: PlayerKey { player_address: 0x3000, generation: 1 },
        character: 0x4000,
        generation: 9,
    }

}

#[test]
fn hold_mode_uses_the_shared_movement_hold_and_releases_at_threat_end() {

    let mut crouch = Crouch::default();
    let mut host = host();
    let local = player("Survivors", 0x1000, 0x2000, 0.0, 1);
    let state = State { toggle: Some(false), crouching: Some(false) };
    crouch.update_hold(&mut host, &local, 0x43, state).unwrap();
    crouch.update_hold(&mut host, &local, 0x43, State { crouching: Some(true), ..state }).unwrap();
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
        .update_hold(&mut host, &local, 0x43, State { toggle: Some(false), crouching: Some(true) })
        .unwrap();
    crouch
        .update_toggle(&mut host, &local, 0x43, attack(), State { toggle: Some(true), crouching: Some(true) })
        .unwrap();
    assert_eq!((host.holds, host.presses), (0, 0));

}

#[test]
fn owned_toggle_crouch_gets_one_observed_release_edge() {

    let mut crouch = Crouch::default();
    let mut host = host();
    let local = player("Survivors", 0x1000, 0x2000, 0.0, 1);
    let active = State { toggle: Some(true), crouching: Some(false) };
    crouch.update_toggle(&mut host, &local, 0x43, attack(), active).unwrap();
    assert_eq!(host.presses, 1);
    crouch
        .update_toggle(&mut host, &local, 0x43, attack(), State { crouching: Some(true), ..active })
        .unwrap();
    crouch.stop(&mut host, Some(State { crouching: Some(true), ..active }), true).unwrap();
    crouch.stop(&mut host, Some(State { crouching: Some(true), ..active }), true).unwrap();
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
    let state = State { toggle: Some(true), crouching: Some(false) };
    crouch.update_toggle(&mut host, &local, 0x43, attack(), state).unwrap();
    crouch.update_toggle(&mut host, &local, 0x43, attack(), state).unwrap();
    assert_eq!(host.presses, 1);

}

#[test]
fn delayed_toggle_acknowledgement_keeps_ownership_until_release() {

    let mut crouch = Crouch::default();
    let mut host = host();
    let local = player("Survivors", 0x1000, 0x2000, 0.0, 1);
    let pending = State { toggle: Some(true), crouching: Some(false) };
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
    let pending = State { toggle: Some(true), crouching: Some(false) };
    crouch.update_toggle(&mut host, &local, 0x43, attack(), pending).unwrap();
    crouch.toggle.as_mut().unwrap().submitted_at = Instant::now() - __toggle_ack_timeout;
    crouch.update_toggle(&mut host, &local, 0x43, attack(), pending).unwrap();
    assert!(!crouch.active());
    assert!(
        crouch
            .note()
            .unwrap()
            .starts_with("Unknown crouch outcome:")
    );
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
    let roster = PlayerRosterSnapshot { players: vec![cached_near].into(), ..roster };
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
        let state = State { toggle: Some(false), crouching: None };
        crouch.respond(&mut host, &local, 0x43, None, state).unwrap();
        assert_eq!((host.holds, host.presses), (0, 0));
        crouch.respond(&mut host, &local, 0x43, Some(attack()), state).unwrap();
        assert_eq!((host.holds, host.presses), (1, 0));
        assert_eq!(
            crouch.note(),
            Some("Crouch key held; game result is unconfirmed")
        );
        crouch.respond(&mut host, &local, 0x43, Some(attack()), state).unwrap();
        assert_eq!((host.holds, host.renews), (1, 1));
        assert_eq!(
            crouch.note(),
            Some("Crouch key held; VD has not reported crouching")
        );
        crouch
            .respond(&mut host, &local, 0x43, Some(attack()), State { crouching: Some(true), ..state })
            .unwrap();
        assert_eq!(
            crouch.note(),
            Some("VD reports crouching; holding the configured crouch key")
        );
        crouch.respond(&mut host, &local, 0x43, None, state).unwrap();
        assert_eq!(host.releases, 1);
        assert!(!crouch.active());

    }

    #[test]
    fn unknown_toggle_posture_and_unknown_mode_cannot_start_a_response() {

        let local = player("Survivors", 0x1000, 0x2000, 0.0, 1);
        for state in [
            State { toggle: Some(true), crouching: None },
            State { toggle: None, crouching: None },
            State { toggle: None, crouching: Some(false) },
            State { toggle: Some(false), crouching: Some(true) },
        ] {

            let mut crouch = Crouch::default();
            let mut host = host();
            crouch.respond(&mut host, &local, 0x43, Some(attack()), state).unwrap();
            assert_eq!((host.holds, host.presses), (0, 0));
            assert!(!crouch.active());

        }

    }
}
