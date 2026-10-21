use super::*;
use crate::process::ProcessError;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
struct Memory {
    words: Mutex<HashMap<usize, usize>>,
    reads: AtomicUsize,
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.fetch_add(1, Ordering::Relaxed);
        let words = self.words.lock();
        let Some(value) = words.get(&address).filter(|_| buffer.len() == std::mem::size_of::<usize>()) else {
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });
        };
        buffer.copy_from_slice(&value.to_le_bytes());
        Ok(())

    }
}

fn request(address: usize) -> PartRequest {

    PartRequest {
        key: PlayerKey { player_address: 0x1000, generation: 1 },
        character: 0x1000,
        parts_generation: 1,
        bot: true,
        name: "Head".into(),
        address,
    }

}

fn asset() -> Option<PartAsset> {

    Some(PartAsset::Mesh { id: 42, fit: MeshFit::Bounds })

}

#[test]
fn replaces_pending_and_completed_jobs_with_one_latest_ticket() {

    let queue = PartQueue::default();
    assert!(queue.submit(request(0x2000)));
    assert!(!queue.submit(request(0x3000)));
    queue.run_one(|request| {

        assert_eq!(request.address, 0x3000);
        (asset(), "mesh_part")

    });
    assert!(!queue.submit(request(0x4000)));
    assert!(queue.poll().is_none());
    queue.run_one(|request| {

        assert_eq!(request.address, 0x4000);
        (asset(), "mesh_part")

    });
    let result = queue.poll().unwrap();
    assert_eq!(result.request.address, 0x4000);
    assert_eq!(result.asset.unwrap().id(), 42);
    assert!(!queue.busy());

}

#[test]
fn runs_reads_outside_the_lock_and_rejects_replaced_inflight_results() {

    let queue = PartQueue::default();
    assert!(queue.submit(request(0x2000)));
    queue.run_one(|_| {

        assert!(queue.state.try_lock().is_some());
        assert!(!queue.submit(request(0x3000)));
        (asset(), "obsolete")

    });
    assert!(queue.poll().is_none());
    assert!(queue.busy());
    queue.run_one(|request| {

        assert_eq!(request.address, 0x3000);
        (None, "character_mesh_missing")

    });
    assert_eq!(queue.poll().unwrap().status, "character_mesh_missing");

}

#[test]
fn cancel_then_resubmit_same_identity_cannot_admit_the_old_arc() {

    let queue = PartQueue::default();
    queue.submit(request(0x2000));
    queue.run_one(|_| {

        queue.cancel();
        assert!(!queue.submit(request(0x2000)));
        (asset(), "obsolete")

    });
    assert!(queue.poll().is_none());
    queue.run_one(|_| (None, "new"));
    assert_eq!(queue.poll().unwrap().status, "new");

}

#[test]
fn cancellation_suppresses_pending_and_inflight_discovery() {

    let queue = PartQueue::default();
    queue.submit(request(0x2000));
    queue.cancel();
    queue.run_one(|_| panic!("cancelled pending job ran"));
    assert!(!queue.busy());
    queue.submit(request(0x2000));
    queue.run_one(|_| {

        queue.cancel();
        (asset(), "obsolete")

    });
    assert!(queue.poll().is_none());
    assert!(!queue.busy());

}

#[test]
fn completed_failures_keep_the_read_start_and_release_the_ticket() {

    let queue = PartQueue::default();
    queue.submit(request(0x2000));
    let before = Instant::now();
    queue.run_one(|_| (None, "part_owner_changed"));
    let after = Instant::now();
    assert!(queue.busy());
    let result = queue.poll().unwrap();
    assert!(result.sampled_at >= before && result.sampled_at <= after);
    assert!(result.asset.is_none());
    assert!(!queue.busy());
    assert!(queue.poll().is_none());

}

#[test]
fn identical_submission_preserves_the_current_ticket_and_completed_result() {

    let queue = PartQueue::default();
    assert!(queue.submit(request(0x2000)));
    let ticket = queue.state.lock().current.clone().unwrap();
    assert!(!queue.submit(request(0x2000)));
    queue.run_one(|_| (asset(), "mesh_part"));
    assert!(!queue.submit(request(0x2000)));
    assert!(Arc::ptr_eq(&ticket, &queue.poll().unwrap().request));

}

#[test]
fn peeking_after_load_does_not_clear_the_still_queued_wake() {

    let queue = PartQueue::default();
    let mut wakes = usize::from(queue.submit(request(0x2000)));
    for address in 0x2000..0x3000 {

        queue.run_one(|_| (None, "missing"));
        queue.poll();
        wakes += usize::from(queue.submit(request(address)));

    }
    assert_eq!(wakes, 1);
    queue.cancel();
    assert!(!queue.submit(request(0x4000)));
    queue.wake_received();
    queue.cancel();
    assert!(queue.submit(request(0x5000)));

}

#[test]
fn validates_real_player_model_and_bot_ownership_without_children() {

    let memory = Memory::default();
    let mut part = request(0x2000);
    memory.words.lock().insert(part.address + offsets::instance::parent(), part.character);
    assert!(owned_part(&memory, &part));
    part.bot = false;
    part.key.player_address = 0x3000;
    assert!(!owned_part(&memory, &part));
    memory
        .words
        .lock()
        .insert(part.key.player_address + offsets::player::model_instance(), part.character);
    assert!(owned_part(&memory, &part));
    memory.words.lock().insert(part.key.player_address + offsets::player::model_instance(), 0x4000);
    assert!(!owned_part(&memory, &part));
    part.bot = true;
    assert!(!owned_part(&memory, &part));

}

#[test]
fn bounds_parent_reads_for_nested_parts_missing_nodes_and_cycles() {

    let memory = Memory::default();
    let part = request(0x2000);
    for depth in 0..12 {

        let address = 0x2000 + depth * 0x1000;
        let parent = if depth == 11 { part.character } else { address + 0x1000 };
        memory.words.lock().insert(address + offsets::instance::parent(), parent);

    }
    assert!(owned_part(&memory, &part));
    assert_eq!(memory.reads.swap(0, Ordering::Relaxed), 12);
    memory.words.lock().insert(0xd000 + offsets::instance::parent(), 0xe000);
    memory.words.lock().insert(0xe000 + offsets::instance::parent(), part.character);
    assert!(!owned_part(&memory, &part));
    assert_eq!(memory.reads.swap(0, Ordering::Relaxed), 12);
    memory.words.lock().clear();
    assert!(!owned_part(&memory, &part));
    assert_eq!(memory.reads.swap(0, Ordering::Relaxed), 1);
    memory.words.lock().insert(part.address + offsets::instance::parent(), part.address);
    assert!(!owned_part(&memory, &part));
    assert_eq!(memory.reads.swap(0, Ordering::Relaxed), 12);

}

#[test]
fn zero_and_character_addresses_never_start_discovery() {

    let memory = Memory::default();
    for address in [0, 0x1000] {
        assert!(!owned_part(&memory, &request(address)));
    }
    let mut part = request(0x2000);
    part.character = 0;
    assert!(!owned_part(&memory, &part));
    assert_eq!(memory.reads.load(Ordering::Relaxed), 0);

}

#[test]
fn reparent_during_discovery_rejects_the_original_asset() {

    let memory = Memory::default();
    let part = request(0x2000);
    memory.words.lock().insert(part.address + offsets::instance::parent(), part.character);
    let (asset, status) = scan_part(&memory, &part, || {

        memory.words.lock().insert(part.address + offsets::instance::parent(), 0);
        (asset(), "mesh_part")

    });
    assert!(asset.is_none());
    assert_eq!(status, "part_owner_changed");
    scan_part(&memory, &part, || panic!("detached part started discovery"));

}

#[test]
fn stable_ownership_preserves_the_original_asset_fit_and_status() {

    let memory = Memory::default();
    let part = request(0x2000);
    memory.words.lock().insert(part.address + offsets::instance::parent(), part.character);
    let (asset, status) = scan_part(&memory, &part, || {
        (
            Some(PartAsset::Mesh {
                id: 7,
                fit: MeshFit::Authored(Vec3 { x: 2.0, y: 3.0, z: 4.0 }),
            }),
            "special_mesh",
        )
    });
    assert_eq!(status, "special_mesh");
    assert!(matches!(asset, Some(PartAsset::Mesh { id: 7, fit: MeshFit::Authored(scale) })
        if scale.x == 2.0 && scale.y == 3.0 && scale.z == 4.0));

}
