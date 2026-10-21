use std::time::{Duration, Instant};

use super::*;

fn motion(epoch: u64, pressed: bool, pressed_at: Option<Instant>) -> AimMotion {

    AimMotion {
        epoch,
        x: 0,
        y: 0,
        sequence: 2,
        pressed: Some(pressed),
        right_pressed: Some(false),
        pressed_at,
    }

}

#[test]
fn spear_charge_uses_the_observed_bands() {

    assert_eq!(charge_profile(Duration::ZERO), (__spear_early_floor, 0));
    assert_eq!(charge_profile(Duration::from_millis(236)), (35.4, 0));
    assert_eq!(charge_profile(Duration::from_millis(999)), (149.85, 0));
    assert_eq!(
        charge_profile(Duration::from_secs(1)),
        (__spear_mid_speed, 1)
    );
    assert_eq!(
        charge_profile(Duration::from_millis(1999)),
        (__spear_mid_speed, 1)
    );
    assert_eq!(
        charge_profile(Duration::from_secs(2)),
        (__spear_full_speed, 2)
    );

}

#[test]
fn charge_identity_is_stable_for_one_press_and_band() {

    let pressed_at = Instant::now();
    let physical = motion(7, true, Some(pressed_at));
    let first = charge_id(Some(physical), pressed_at + Duration::from_millis(100));
    let later = charge_id(Some(physical), pressed_at + Duration::from_millis(900));
    let middle = charge_id(Some(physical), pressed_at + Duration::from_secs(1));
    let full = charge_id(Some(physical), pressed_at + Duration::from_secs(2));
    assert_ne!(first, 0);
    assert_eq!(first, later);
    assert_ne!(first, middle);
    assert_ne!(middle, full);

}

#[test]
fn charge_identity_changes_for_a_new_press() {

    let now = Instant::now();
    let first = charge_id(Some(motion(9, true, Some(now))), now + Duration::from_millis(200));
    let second_at = now + Duration::from_millis(500);
    let second = charge_id(Some(motion(9, true, Some(second_at))), second_at + Duration::from_millis(200));
    assert_ne!(first, second);

}

#[test]
fn released_spear_has_a_nominal_minimum_charge_identity() {

    let now = Instant::now();
    let physical = motion(11, false, None);
    assert_eq!(spear_elapsed(physical, now), Ok(Duration::ZERO));
    assert_ne!(charge_id(Some(physical), now), 0);

}

#[test]
fn invalid_charge_timestamps_do_not_create_an_identity() {

    let now = Instant::now();
    let missing = motion(3, true, None);
    let future = motion(3, true, Some(now + Duration::from_millis(1)));
    assert_eq!(charge_id(Some(missing), now), 0);
    assert_eq!(charge_id(Some(future), now), 0);

}

#[test]
fn player_identity_uses_the_roster_key_for_local_and_remote_snapshots() {

    use crate::offsets;
    use crate::process::ProcessError;
    use crate::services::players::PlayerKey;
    use bytemuck::{Pod, bytes_of};
    use std::collections::HashMap;

    #[derive(Default)]
    struct Memory(HashMap<usize, u8>);

    impl Memory {
        fn set<T: Pod>(&mut self, address: usize, value: T) {

            self.0.extend(bytes_of(&value).iter().enumerate().map(|(index, byte)| (address + index, *byte)));

        }
    }

    impl ProcessIo for Memory {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

            for (index, byte) in buffer.iter_mut().enumerate() {
                *byte = self.0.get(&(address + index)).copied().unwrap_or(0);
            }
            Ok(())

        }
    }

    let source = Source { data_model: 0x10000, players: 0x20000, workspace: 0x30000 };
    let mut player = PlayerSnapshot {
        key: PlayerKey { player_address: 0x40000, generation: 2 },
        address: 0x50000,
        character_address: 0x50000,
        ..Default::default()
    };
    let mut memory = Memory::default();
    memory.set(player.key.player_address + offsets::instance::__class_descriptor, 0x60000usize);
    memory.set(0x60000 + offsets::instance::__class_name, 0x61000usize);
    memory.set(0x61000, *b"Player");
    memory.set(0x61000 + offsets::misc::__string_length, 6u64);
    memory.set(player.key.player_address + offsets::instance::__parent, source.players);
    memory.set(player.key.player_address + offsets::player::__model_instance, player.character_address);
    memory.set(player.character_address + offsets::instance::__parent, source.workspace);

    assert_eq!(validate_player(&memory, source, &player, "local"), Ok(()));
    player.address = player.key.player_address;
    assert_eq!(validate_player(&memory, source, &player, "target"), Ok(()));

    memory.set(player.key.player_address + offsets::player::__model_instance, 0x70000usize);
    assert!(
        validate_player(&memory, source, &player, "target")
            .unwrap_err()
            .contains("character identity changed")
    );
    player.key.generation = 0;
    assert!(
        validate_player(&memory, source, &player, "local")
            .unwrap_err()
            .contains("generation is unavailable")
    );

}
