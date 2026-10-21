use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::services::players::PlayerKey;

struct ModelProcess {
    character: Option<usize>,
    reads: AtomicUsize,
}

struct ActionProcess {
    character: usize,
    parent: usize,
    reads: AtomicUsize,
}

impl ProcessIo for ModelProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.fetch_add(1, Ordering::Relaxed);
        assert_eq!(address, 0x1000 + offsets::player::model_instance());
        assert_eq!(buffer.len(), std::mem::size_of::<usize>());
        let Some(character) = self.character else {
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });
        };
        buffer.copy_from_slice(&character.to_ne_bytes());
        Ok(())

    }
}

impl ProcessIo for ActionProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.fetch_add(1, Ordering::Relaxed);
        let value = if address == 0x1000 + offsets::instance::parent() {
            self.parent
        } else if address == 0x1000 + offsets::player::model_instance() {
            self.character
        } else {
            panic!("unexpected read at {address:#x}");
        };
        assert_eq!(buffer.len(), std::mem::size_of::<usize>());
        buffer.copy_from_slice(&value.to_ne_bytes());
        Ok(())

    }
}

fn cached_player() -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey { player_address: 0x1000, generation: 7 },
        character_address: 0x2000,
        ..Default::default()
    }

}

#[test]
fn stable_cached_generation_uses_one_direct_character_read_per_lookup() {

    let process = ModelProcess { character: Some(0x2000), reads: AtomicUsize::new(0) };
    let cached = cached_player();

    for _ in 0..128 {
        assert_eq!(read_player_generation(&process, 0x1000, Some(&cached)).as_deref(), Some("7:0"));
    }
    assert_eq!(process.reads.load(Ordering::Relaxed), 128);

}

#[test]
fn respawn_before_roster_publication_rejects_the_cached_generation() {

    let process = ModelProcess { character: Some(0x3000), reads: AtomicUsize::new(0) };

    assert_eq!(read_player_generation(&process, 0x1000, Some(&cached_player())), None);

}

#[test]
fn missing_character_cannot_reuse_a_cached_generation() {

    let process = ModelProcess { character: Some(0), reads: AtomicUsize::new(0) };

    assert_eq!(read_player_generation(&process, 0x1000, Some(&cached_player())), None);

}

#[test]
fn failed_character_read_cannot_reuse_a_cached_generation() {

    let process = ModelProcess { character: None, reads: AtomicUsize::new(0) };

    assert_eq!(read_player_generation(&process, 0x1000, Some(&cached_player())), None);

}

#[test]
fn fallback_keeps_its_existing_live_character_address_token() {

    let process = ModelProcess { character: Some(0x2000), reads: AtomicUsize::new(0) };

    assert_eq!(read_player_generation(&process, 0x1000, None).as_deref(), Some("8192"));

}

#[test]
fn fallback_selector_requires_refresh_after_roster_publication() {

    let process = ModelProcess { character: Some(0x2000), reads: AtomicUsize::new(0) };
    let fallback = read_player_generation(&process, 0x1000, None).unwrap();
    let cached = cached_player();
    let (current, character) = read_player_incarnation(&process, 0x1000, Some(&cached)).unwrap();

    assert_eq!(fallback, "8192");
    assert_eq!(current, "7:0");
    assert_eq!(character, 0x2000);
    assert_ne!(fallback, current);
    assert_eq!(process.reads.load(Ordering::Relaxed), 2);

}

#[test]
fn fallback_selector_rejects_a_replaced_character() {

    let process = ModelProcess { character: Some(0x3000), reads: AtomicUsize::new(0) };
    let old_fallback = "8192";
    let mut cached = cached_player();

    assert!(read_player_incarnation(&process, 0x1000, Some(&cached)).is_none());
    cached.character_address = 0x3000;
    let (current, character) = read_player_incarnation(&process, 0x1000, Some(&cached)).unwrap();
    assert_eq!(character, 0x3000);
    assert_ne!(old_fallback, current);

}

#[test]
fn active_action_checks_live_parent_and_character_even_with_a_stale_roster() {

    let cached = cached_player();
    let player = home_server_player(&cached);
    let key = player_action_key(None, &player.name, Some(0x1000), Some(0x2000));
    let listed = std::slice::from_ref(&player);
    let live = ActionProcess {
        character: 0x2000,
        parent: 0x5000,
        reads: AtomicUsize::new(0),
    };
    let respawned = ActionProcess {
        character: 0x3000,
        parent: 0x5000,
        reads: AtomicUsize::new(0),
    };
    let removed = ActionProcess { character: 0x2000, parent: 0, reads: AtomicUsize::new(0) };

    assert!(active_player_is_live(&live, 0x5000, listed, &key, Some("7:0"), Some((0x1000, 0x2000))));
    assert_eq!(live.reads.load(Ordering::Relaxed), 2);
    assert!(!active_player_is_live(&respawned, 0x5000, listed, &key, Some("7:0"), Some((0x1000, 0x2000))));
    assert!(!active_player_is_live(&removed, 0x5000, listed, &key, Some("7:0"), Some((0x1000, 0x2000))));
    assert!(!active_player_is_live(&live, 0x5000, listed, &key, Some("7:0"), Some((0x1001, 0x2000))));

}
