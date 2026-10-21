use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

#[test]
fn attachments_with_the_same_addresses_have_distinct_generations() {

    let first = SessionIdentity::new(100, Some(1), Some(2));
    let second = SessionIdentity::new(100, Some(1), Some(2));

    assert_ne!(first.generation, second.generation);
    assert!(uuid::Uuid::parse_str(&first.generation).is_ok());
    assert!(uuid::Uuid::parse_str(&second.generation).is_ok());

}

#[test]
fn stable_identity_keeps_its_generation_without_discovery() {

    let mut identity = SessionIdentity::new(100, Some(1), Some(2));
    let generation = identity.generation.clone();

    for _ in 0..256 {

        assert!(!identity.refresh(100, Some(1), Some(2)));
        assert_eq!(identity.generation, generation);

    }

}

#[test]
fn returning_to_a_previous_model_cannot_reuse_its_token() {

    let mut identity = SessionIdentity::new(100, Some(1), Some(2));
    let first = identity.generation.clone();
    assert!(identity.refresh(200, Some(1), Some(2)));
    let second = identity.generation.clone();

    assert!(identity.refresh(100, Some(1), Some(2)));
    assert_ne!(identity.generation, first);
    assert_ne!(identity.generation, second);
    assert_eq!((identity.universe_id, identity.place_id), (Some(1), Some(2)));

}

#[test]
fn late_game_ids_and_place_changes_replace_the_incarnation() {

    let mut identity = SessionIdentity::new(100, None, None);
    let loading = identity.generation.clone();
    assert!(identity.refresh(100, Some(1), Some(2)));
    let joined = identity.generation.clone();

    assert_ne!(joined, loading);
    assert!(identity.refresh(100, Some(1), Some(3)));
    assert_ne!(identity.generation, joined);
    assert_eq!(identity.place_id, Some(3));
    assert!(identity.refresh(100, None, None));
    assert_ne!(identity.generation, loading);

}

struct IdentityProcess {
    reads: AtomicUsize,
    fail: bool,
}

impl ProcessIo for IdentityProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.fetch_add(1, Ordering::Relaxed);
        if self.fail {
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });
        }
        buffer.fill(0);
        Ok(())

    }
}

#[test]
fn identity_sampling_reads_only_two_fields_and_keeps_zero_ids_unknown() {

    let process = IdentityProcess { reads: AtomicUsize::new(0), fail: false };
    let (universe, place) = read_game_identity(&process, 100).unwrap();

    assert_eq!((universe, place), (None, None));
    assert_eq!(process.reads.load(Ordering::Relaxed), 2);
    assert!(matches!(read_game_identity(&process, usize::MAX), Err(ProcessError::AddressOverflow { .. })));
    assert_eq!(process.reads.load(Ordering::Relaxed), 2);

}

#[test]
fn a_failed_identity_sample_does_not_become_an_unknown_target_or_reset_the_epoch() {

    let process = IdentityProcess { reads: AtomicUsize::new(0), fail: true };
    let mut identity = SessionIdentity::new(100, Some(1), Some(2));
    let generation = identity.generation.clone();

    let refreshed = read_game_identity(&process, 100).map(|(universe, place)| {

        identity.refresh(100, universe, place)

    });

    assert!(matches!(refreshed, Err(ProcessError::PartialTransfer { .. })));
    assert_eq!(identity.generation, generation);
    assert_eq!((identity.data_model, identity.universe_id, identity.place_id), (100, Some(1), Some(2)));
    assert_eq!(process.reads.load(Ordering::Relaxed), 1);

}

struct TargetIdentityProcess {
    base: usize,
    memory: HashMap<usize, u64>,
    reads: AtomicUsize,
}

impl ProcessIo for TargetIdentityProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.fetch_add(1, Ordering::Relaxed);
        let Some(value) = self.memory.get(&address) else {
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });
        };
        assert!(buffer.len() <= std::mem::size_of::<u64>());
        buffer.copy_from_slice(&value.to_ne_bytes()[..buffer.len()]);
        Ok(())

    }
}

fn target_identity() -> (SessionIdentity, ResolvedAddresses, TargetIdentityProcess) {

    let base = 0x10000;
    let fake = 0x30000;
    let addresses = ResolvedAddresses {
        data_model: 0x40000,
        render_engine: 0x50000,
        players: 0x60000,
        workspace: 0x70000,
        local_player: 0x80000,
        ping: None,
    };
    let memory = HashMap::from([
        (base + offsets::fake_data_model::pointer(), fake as u64),
        (fake + offsets::fake_data_model::real_data_model(), addresses.data_model as u64),
        (addresses.data_model + offsets::data_model::game_id(), 1),
        (addresses.data_model + offsets::data_model::place_id(), 2),

        (addresses.players + offsets::instance::parent(), addresses.data_model as u64),
        (addresses.workspace + offsets::instance::parent(), addresses.data_model as u64),
        (addresses.players + offsets::player::local_player(), addresses.local_player as u64),
        (addresses.local_player + offsets::instance::parent(), addresses.players as u64),
    ]);

    (
        SessionIdentity::new(addresses.data_model, Some(1), Some(2)),
        addresses,
        TargetIdentityProcess { base, memory, reads: AtomicUsize::new(0) },
    )

}

#[test]
fn request_validation_uses_bounded_direct_reads_without_discovery() {

    let (identity, addresses, process) = target_identity();
    let generation = identity.generation.clone();

    for _ in 0..128 {
        identity.validate(&process, process.base, &addresses).unwrap();
    }
    assert_eq!(process.reads.load(Ordering::Relaxed), 128 * 8);
    assert_eq!(identity.generation, generation);

}

#[test]
fn target_change_before_periodic_refresh_rejects_the_cached_incarnation() {

    let (identity, addresses, mut process) = target_identity();
    let generation = identity.generation.clone();
    process.memory.insert(0x30000 + offsets::fake_data_model::real_data_model(), 0x90000);

    assert!(identity.validate(&process, process.base, &addresses).is_err());
    assert_eq!(process.reads.load(Ordering::Relaxed), 2);
    assert_eq!(identity.generation, generation);

}

#[test]
fn game_identity_change_at_the_same_address_rejects_a_queued_request() {

    let (identity, addresses, mut process) = target_identity();
    process.memory.insert(addresses.data_model + offsets::data_model::place_id(), 3);

    assert!(identity.validate(&process, process.base, &addresses).is_err());
    assert_eq!(process.reads.load(Ordering::Relaxed), 4);

}

#[test]
fn detached_owners_and_replaced_local_player_cannot_use_the_cached_target() {

    for owner in 0..4 {

        let (identity, addresses, mut process) = target_identity();
        let field = match owner {

            0 => addresses.players + offsets::instance::parent(),
            1 => addresses.workspace + offsets::instance::parent(),
            2 => addresses.players + offsets::player::local_player(),
            _ => addresses.local_player + offsets::instance::parent(),

        };
        process.memory.insert(field, 0x90000);

        assert!(identity.validate(&process, process.base, &addresses).is_err(), "owner field {owner}");
        assert_eq!(process.reads.load(Ordering::Relaxed), 8);

    }

}

#[test]
fn unavailable_metadata_cannot_authorize_a_request_with_cached_ids() {

    let (identity, addresses, mut process) = target_identity();
    process.memory.remove(&(addresses.data_model + offsets::data_model::game_id()));

    assert!(identity.validate(&process, process.base, &addresses).is_err());
    assert_eq!(process.reads.load(Ordering::Relaxed), 3);
    assert_eq!((identity.universe_id, identity.place_id), (Some(1), Some(2)));

}

#[test]
fn missing_data_model_pointer_does_not_read_from_a_null_owner() {

    let (_, _, mut process) = target_identity();
    process.memory.insert(process.base + offsets::fake_data_model::pointer(), 0);

    assert!(matches!(data_model(&process, process.base), Err(ProcessError::InvalidString)));
    assert_eq!(process.reads.load(Ordering::Relaxed), 1);
    assert!(matches!(data_model(&process, usize::MAX), Err(ProcessError::AddressOverflow { .. })));
    assert_eq!(process.reads.load(Ordering::Relaxed), 1);

}

#[test]
fn a_rebound_owner_cannot_authorize_cleanup_before_metadata_recovers() {

    let (mut identity, addresses, process) = target_identity();
    let previous = identity.generation.clone();

    identity.invalidate_owner(addresses.data_model);

    assert_ne!(identity.generation, previous);
    assert_eq!((identity.universe_id, identity.place_id), (None, None));
    assert!(identity.validate(&process, process.base, &addresses).is_err());
    assert_eq!(process.reads.load(Ordering::Relaxed), 0);

}

#[test]
fn metadata_recovery_keeps_the_rebound_token_and_never_revives_the_old_owner() {

    let (mut identity, addresses, process) = target_identity();
    let previous = identity.generation.clone();
    identity.invalidate_owner(addresses.data_model);
    let rebound = identity.generation.clone();

    assert!(identity.refresh(addresses.data_model, Some(1), Some(2)));
    identity.validate(&process, process.base, &addresses).unwrap();

    assert_ne!(identity.generation, previous);
    assert_eq!(identity.generation, rebound);
    assert_eq!(process.reads.load(Ordering::Relaxed), 8);
    assert!(!identity.refresh(addresses.data_model, Some(1), Some(2)));

}

#[test]
fn a_second_owner_replacement_during_loading_discards_the_pending_incarnation() {

    let mut identity = SessionIdentity::new(100, Some(1), Some(2));
    let previous = identity.generation.clone();
    identity.invalidate_owner(200);
    let loading = identity.generation.clone();
    identity.invalidate_owner(300);
    let next = identity.generation.clone();

    assert!(identity.refresh(300, Some(1), Some(2)));
    assert_ne!(next, previous);
    assert_ne!(next, loading);
    assert_eq!(identity.generation, next);
    assert_eq!((identity.data_model, identity.universe_id, identity.place_id), (300, Some(1), Some(2)));

}
