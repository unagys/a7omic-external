use std::collections::HashMap;
use std::sync::Mutex;

use bytemuck::bytes_of;

use super::*;

struct FakeProcess {
    bytes: Mutex<HashMap<usize, u8>>,
}

impl FakeProcess {
    fn set<T: bytemuck::Pod>(&self, address: usize, value: T) {
        let mut memory = self.bytes.lock().unwrap();
        for (index, byte) in bytes_of(&value).iter().enumerate() {
            memory.insert(address + index, *byte);
        }
    }
}

impl ProcessIo for FakeProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        let memory = self.bytes.lock().unwrap();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = *memory.get(&(address + index)).unwrap_or(&0);
        }
        Ok(())
    }
}

#[test]
fn resolves_direct_visual_engine_chain_until_services() {
    let fake = FakeProcess {
        bytes: Mutex::new(HashMap::new()),
    };
    let base = 0x100;
    fake.set(base + offsets::fake_data_model::POINTER, 0x200usize);
    fake.set(
        0x200 + offsets::fake_data_model::REAL_DATA_MODEL,
        0x400usize,
    );
    fake.set(base + offsets::visual_engine::POINTER, 0x800usize);
    assert!(resolve_addresses(&fake, base).is_err());
}

#[test]
fn reads_stats_item_metric_value() {
    let fake = FakeProcess {
        bytes: Mutex::new(HashMap::new()),
    };
    let item = 0x1000;
    fake.set(item + offsets::stats_item::VALUE, 42.5_f64);
    assert_eq!(read_metric(&fake, item), Some(42.5));
    assert_eq!(read_metric(&fake, 0), None);
}

#[test]
fn normalizes_local_player_ping_to_milliseconds() {
    assert!((normalize_ping_ms(0.081).unwrap() - 81.0).abs() < 0.001);
    assert!((normalize_ping_ms(81.0).unwrap() - 81.0).abs() < 0.001);
    assert_eq!(normalize_ping_ms(0.0), None);
}

#[test]
fn frame_counter_tracks_a_drop_within_half_a_second() {
    let started = std::time::Instant::now();
    let mut tracker = session_engine::FrameRateTracker::default();
    assert_eq!(tracker.update(1_000, started), None);
    for sample in 1..=4 {
        let fps = tracker.update(
            1_000 + sample * 12,
            started + std::time::Duration::from_millis(sample as u64 * 100),
        );
        if sample == 4 {
            assert!((fps.unwrap() - 120.0).abs() < 0.01);
        }
    }
}
