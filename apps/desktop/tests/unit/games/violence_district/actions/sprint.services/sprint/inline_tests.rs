use super::*;
use crate::process::{ProcessMemory, TargetProcess};
use crate::services::players::{PlayerLifeState, PlayerSnapshot};
use std::sync::Arc;

struct Host {
    local: PlayerSnapshot,
    moving: bool,
    presses: usize,
    holds: usize,
    releases: usize,
    fail_press: bool,
}

impl GameModifierHost for Host {
    fn process(&self) -> &dyn ProcessMemory {

        panic!("sprint must use observed state and native input")

    }

    fn data_model(&self) -> usize {

        0

    }

    fn workspace(&self) -> usize {

        0

    }

    fn clone_reader(&self) -> Result<TargetProcess, String> {

        panic!("sprint must not discover instances")

    }

    fn refresh_world_depth(
        &mut self,
        _: Arc<[usize]>,
        _: std::time::Instant,
    ) -> Result<Arc<[crate::shared::frame::DepthMesh]>, String> {

        panic!("sprint must not scan geometry")

    }

    fn local_snapshot(&self) -> Option<Arc<PlayerSnapshot>> {

        let mut local = self.local.clone();
        local.updated_at_ms = crate::shared::time::unix_ms();
        local.state_updated_at_ms = local.updated_at_ms;
        Some(Arc::new(local))

    }

    fn movement_pressed(&self) -> bool {

        self.moving

    }

    fn press_key(&mut self, _: u16, _: u16) -> Result<bool, String> {

        self.presses += 1;
        if self.fail_press {
            Err("receipt lost after key down".into())
        } else {
            Ok(true)
        }

    }

    fn begin_movement_hold(&mut self, _: u16) -> Result<Option<u64>, String> {

        self.holds += 1;
        Ok(Some(1))

    }

    fn renew_hold(&mut self, _: u64) -> Result<bool, String> {

        Ok(true)

    }

    fn end_hold(&mut self, _: u64) -> Result<(), String> {

        self.releases += 1;
        Ok(())

    }
}

fn fixture() -> (Sprint, Host, ViolenceDistrictPlayerSettings) {

    (
        Sprint::default(),
        Host {
            local: PlayerSnapshot {
                key: PlayerKey { player_address: 0x1000, generation: 1 },
                character_address: 0x2000,
                team_name: Some("Survivors".into()),
                life_state: PlayerLifeState::Alive,
                health: 100.0,
                max_health: 100.0,
                ..Default::default()
            },
            moving: true,
            presses: 0,
            holds: 0,
            releases: 0,
            fail_press: false,
        },
        ViolenceDistrictPlayerSettings { auto_sprint: true, ..Default::default() },
    )

}

#[test]
fn toggle_attempt_is_not_replayed_by_feedback_gaps_or_input_pauses() {

    let (mut sprint, mut host, settings) = fixture();
    for running in [Some(false), None, Some(false), Some(true), Some(false)] {
        sprint.update(&mut host, settings, true, State { toggle: Some(true), running }).unwrap();
    }
    sprint.update(&mut host, settings, false, State::default()).unwrap();
    sprint
        .update(&mut host, settings, true, State { toggle: Some(true), running: Some(false) })
        .unwrap();
    assert_eq!(host.presses, 1);
    host.moving = false;
    sprint
        .update(&mut host, settings, true, State { toggle: Some(true), running: Some(false) })
        .unwrap();
    host.moving = true;
    sprint
        .update(&mut host, settings, true, State { toggle: Some(true), running: Some(false) })
        .unwrap();
    assert_eq!(host.presses, 2);

}

#[test]
fn unknown_or_already_running_toggle_state_never_sends_a_blind_edge() {

    let (mut sprint, mut host, settings) = fixture();
    for state in [
        State::default(),
        State { toggle: Some(true), running: None },
        State { toggle: Some(true), running: Some(true) },
        State { toggle: Some(true), running: Some(false) },
    ] {
        sprint.update(&mut host, settings, true, state).unwrap();
    }
    assert_eq!(host.presses, 0);

}

#[test]
fn ambiguous_toggle_failure_stays_latched() {

    let (mut sprint, mut host, settings) = fixture();
    host.fail_press = true;
    let state = State { toggle: Some(true), running: Some(false) };
    assert!(sprint.update(&mut host, settings, true, state).is_err());
    sprint.update(&mut host, settings, true, state).unwrap();
    assert_eq!(host.presses, 1);

}

#[test]
fn hold_mode_releases_on_unknown_mode_and_toggle_does_not_reuse_the_hold() {

    let (mut sprint, mut host, settings) = fixture();
    let hold = State { toggle: Some(false), running: Some(false) };
    sprint.update(&mut host, settings, true, hold).unwrap();
    sprint.update(&mut host, settings, true, hold).unwrap();
    assert_eq!(host.holds, 1);
    sprint.update(&mut host, settings, true, State::default()).unwrap();
    assert_eq!(host.releases, 1);
    sprint
        .update(&mut host, settings, true, State { toggle: Some(true), running: Some(false) })
        .unwrap();
    assert_eq!(host.presses, 1);
    host.local.life_state = PlayerLifeState::Carried;
    sprint.update(&mut host, settings, true, hold).unwrap();
    assert_eq!(host.holds, 1);

}
