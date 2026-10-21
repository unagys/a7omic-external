use std::collections::HashMap;
use std::sync::Mutex;

use bytemuck::{Pod, bytes_of};

use super::*;
use crate::process::ProcessError;

const base_address: usize = 0x1000_0000;
const ping_vtable_offset: usize = 0x6cca8c8;
const ping_accessor_offset: usize = 0x316b4b0;
const ping_mean_load_offset: usize = 0x316b4d1;

#[derive(Default)]
struct FakeProcess {
    memory: Mutex<HashMap<usize, u8>>,
    reads: Mutex<Vec<usize>>,
    replace_on_mean: Mutex<bool>,
}

impl FakeProcess {
    fn set<T: Pod>(&self, address: usize, value: T) {

        let mut memory = self.memory.lock().unwrap();
        for (index, byte) in bytes_of(&value).iter().enumerate() {
            memory.insert(address + index, *byte);
        }

    }

    fn bind(&self, value: f64) -> PingAddresses {

        let ancestry = [0x1000, 0x2000, 0x3000, 0x4000, 0x5000];
        let parent_offset = 0x50;
        self.set(base_address + offsets::fake_data_model::pointer(), 0x8000usize);
        self.set(0x8000 + offsets::fake_data_model::real_data_model(), ancestry[0]);
        self.set(ancestry[4], base_address + ping_vtable_offset);
        self.set(base_address + ping_vtable_offset + ping_accessor_slot, base_address + ping_accessor_offset);
        self.set(base_address + ping_mean_load_offset, ping_load_bytes);
        self.set(ancestry[4] + ping_average_offset, 0x6000usize);
        for pair in ancestry.windows(2) {
            self.set(pair[1] + parent_offset, pair[0]);
        }
        self.set(0x6000 + ping_mean_offset, value);
        bind_ping(self, base_address, ancestry, parent_offset, ping_layout("version-2366ba214ec740ca").unwrap())
            .unwrap()

    }
}

impl ProcessIo for FakeProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.lock().unwrap().push(address);
        let memory = self.memory.lock().unwrap();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = *memory.get(&(address + index)).ok_or(ProcessError::InvalidString)?;
        }
        drop(memory);
        if address == 0x6000 + ping_mean_offset && *self.replace_on_mean.lock().unwrap() {
            self.set(0x5000 + ping_average_offset, 0x7000usize);
        }
        Ok(())

    }
}

#[test]
fn reads_replication_rtt_in_milliseconds_without_scaling() {

    let fake = FakeProcess::default();
    let ping = fake.bind(50.25);
    // stale display and unrelated server values must never supply the sample.
    fake.set(ping.ancestry[4] + 0xa0, 25.0f64);
    assert_eq!(read_ping(&fake, Some(&ping)), Some(50.25));
    fake.set(ping.average + ping_mean_offset, 0.5f64);
    assert_eq!(read_ping(&fake, Some(&ping)), Some(0.5));

}

#[test]
fn invalid_or_missing_values_do_not_reinterpret_other_numeric_types() {

    let fake = FakeProcess::default();
    let ping = fake.bind(50.0);
    for value in [f64::NAN, f64::INFINITY, -1.0, 0.0, 2_001.0] {

        fake.set(ping.average + ping_mean_offset, value);
        assert_eq!(read_ping(&fake, Some(&ping)), None);

    }
    fake.set(ping.average + ping_mean_offset, 25u64);
    assert_eq!(read_ping(&fake, Some(&ping)), None);
    fake.memory.lock().unwrap().remove(&(ping.average + ping_mean_offset + 7));
    assert_eq!(read_ping(&fake, Some(&ping)), None);
    fake.reads.lock().unwrap().clear();
    assert_eq!(read_ping(&fake, None), None);
    assert!(fake.reads.lock().unwrap().is_empty());

}

#[test]
fn mismatched_version_does_not_discover_statistics() {

    let fake = FakeProcess::default();
    assert!(resolve_ping(&fake, base_address, 0x1000, "version-unknown").is_none());
    assert!(fake.reads.lock().unwrap().is_empty());

}

#[test]
fn binding_requires_the_verified_accessor() {

    let fake = FakeProcess::default();
    let ping = fake.bind(50.0);
    fake.set(base_address + ping_mean_load_offset, [0u8; 12]);
    let layout = ping_layout("version-2366ba214ec740ca").unwrap();
    assert!(bind_ping(&fake, base_address, ping.ancestry, ping.parent_offset, layout).is_none());
    fake.set(base_address + ping_mean_load_offset, ping_load_bytes);
    fake.set(base_address + ping_vtable_offset + ping_accessor_slot, base_address + ping_accessor_offset + 1);
    assert!(bind_ping(&fake, base_address, ping.ancestry, ping.parent_offset, layout).is_none());
    assert!(bind_ping(&fake, usize::MAX, ping.ancestry, ping.parent_offset, layout).is_none());

}

#[test]
fn removed_or_reparented_ancestors_invalidate_the_sample() {

    let fake = FakeProcess::default();
    let ping = fake.bind(50.0);
    for pair in ping.ancestry.windows(2) {

        for replacement in [0usize, 0x9000] {

            fake.set(pair[1] + ping.parent_offset, replacement);
            assert_eq!(read_ping(&fake, Some(&ping)), None);

        }
        fake.set(pair[1] + ping.parent_offset, pair[0]);

    }
    fake.set(ping.ancestry[4], base_address + ping_vtable_offset + 8);
    assert_eq!(read_ping(&fake, Some(&ping)), None);

}

#[test]
fn average_replacement_before_or_during_sampling_is_rejected() {

    let fake = FakeProcess::default();
    let ping = fake.bind(50.0);
    fake.set(ping.ancestry[4] + ping_average_offset, 0x7000usize);
    assert_eq!(read_ping(&fake, Some(&ping)), None);
    fake.set(ping.ancestry[4] + ping_average_offset, ping.average);
    *fake.replace_on_mean.lock().unwrap() = true;
    assert_eq!(read_ping(&fake, Some(&ping)), None);

}

#[test]
fn session_change_rejects_an_old_tree_that_is_still_readable() {

    let fake = FakeProcess::default();
    let ping = fake.bind(50.0);
    fake.set(0x8000 + ping.data_model_offset, 0x9000usize);
    assert_eq!(read_ping(&fake, Some(&ping)), None);

}

#[test]
fn repeated_samples_have_bounded_direct_reads_without_child_lists() {

    let fake = FakeProcess::default();
    let ping = fake.bind(50.0);
    fake.reads.lock().unwrap().clear();
    for _ in 0..20 {
        assert_eq!(read_ping(&fake, Some(&ping)), Some(50.0));
    }
    let reads = fake.reads.lock().unwrap();
    assert_eq!(reads.len(), 20 * 17);
    assert!(reads.iter().all(|address| {
        *address == ping.ancestry[4]
            || *address == ping.ancestry[4] + ping_average_offset
            || *address == ping.average + ping_mean_offset
            || *address == ping.data_model_slot
            || *address == 0x8000 + ping.data_model_offset
            || ping.ancestry[1..]
                .iter()
                .any(|child| *address == child + ping.parent_offset)
    }));

}

#[test]
fn current_client_binds_only_its_verified_layout() {

    let fake = FakeProcess::default();
    let old = fake.bind(45.5);
    let layout = ping_layout("version-02c37bc51a384b8f").unwrap();
    assert!(bind_ping(&fake, base_address, old.ancestry, old.parent_offset, layout).is_none());
    fake.set(old.ancestry[4], base_address + layout.vtable_offset);
    fake.set(base_address + layout.vtable_offset + ping_accessor_slot, base_address + layout.accessor_offset);
    fake.set(base_address + layout.mean_load_offset, ping_load_bytes);
    let current = bind_ping(&fake, base_address, old.ancestry, old.parent_offset, layout).unwrap();
    assert_eq!(read_ping(&fake, Some(&current)), Some(45.5));
    assert_eq!(read_ping(&fake, Some(&old)), None);
    fake.set(base_address + layout.mean_load_offset, [0u8; 12]);
    assert!(bind_ping(&fake, base_address, old.ancestry, old.parent_offset, layout).is_none());

}
