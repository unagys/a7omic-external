use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use super::*;

const __base: usize = 0x1_0000_0000;
const __root: usize = 0x10000;
const __replica: usize = 0x20000;
const __remote: usize = 0x30000;
const __slots: usize = 0x40000;
const __item: usize = 0x50000;
const __outer: usize = 0x60000;
const __tuple_at: usize = 0x70000;
const __data: usize = 0x80000;

#[derive(Default)]
struct Bytes {
    bytes: RefCell<BTreeMap<usize, u8>>,
    writable: Cell<bool>,
    partial: Cell<bool>,
    serialize_before_check: Cell<bool>,
    writes: Cell<usize>,
}

impl Bytes {
    fn put(&self, address: usize, value: &[u8]) {

        self.bytes
            .borrow_mut()
            .extend(value.iter().enumerate().map(|(index, value)| (address + index, *value)));

    }

    fn word(&self, address: usize, value: usize) {

        self.put(address, &value.to_le_bytes());

    }

    fn class(&self, address: usize, index: usize, name: &str) {

        let table = __base + 0x1000 * index;
        let locator = table + 0x100;
        let descriptor = table + 0x200;
        self.word(address, table);
        self.word(table - 8, locator);
        self.put(locator, &[0; 24]);
        self.put(locator, &1u32.to_le_bytes());
        self.put(locator + 12, &((descriptor - __base) as u32).to_le_bytes());
        self.put(locator + 20, &((locator - __base) as u32).to_le_bytes());
        self.put(descriptor + 16, &[0; 128]);
        self.put(descriptor + 16, name.as_bytes());

    }

    fn event(&self, sequence: usize) {

        self.word(__root + 0x828, __slots);
        self.word(__root + 0x830, __slots + 8);
        self.word(__root + 0x838, __slots + 8);
        self.word(__replica + 0x3898, __root);
        self.word(__slots, __item);
        self.put(__item, &[0; 200]);
        for (offset, value) in [
            (0, __base + __item_table),
            (0x50, sequence),
            (0x58, sequence + 100),
            (0x88, __remote),
            (0x98, __base + 0x80c7930),
            (0xa0, __outer),
            (0xa8, __outer + 80),
            (0xb0, __outer + 80),
        ] {
            self.word(__item + offset, value);
        }
        self.put(__outer, &[0; 80]);
        self.word(__outer, __base + __tuple);
        self.word(__outer + 8, __base + 0x100);
        self.word(__outer + 16, __tuple_at);
        self.word(__tuple_at, __data);
        self.word(__tuple_at + 8, __data + 240);
        self.word(__tuple_at + 16, __data + 240);
        self.put(__data, &[0; 240]);
        for (index, kind) in [__vector, __double, __vector].into_iter().enumerate() {

            self.word(__data + index * 80, __base + kind);
            self.word(__data + index * 80 + 8, __base + 0x100);

        }
        self.put(__data + 16, &1.0f32.to_le_bytes());
        self.put(__data + 96, &142.5f64.to_le_bytes());

    }
}

impl Memory for Bytes {
    fn base(&self) -> usize {

        __base

    }

    fn read(&self, address: usize, output: &mut [u8]) -> Result<(), String> {

        let bytes = self.bytes.borrow();
        for (index, value) in output.iter_mut().enumerate() {
            *value = *bytes.get(&(address + index)).ok_or("unmapped fixture address")?;
        }
        Ok(())

    }

    fn image(&self, address: usize, bytes: &mut [u8]) -> Result<(), String> {

        if address < __base {
            return Err("not the native image".into());
        }
        self.read(address, bytes)

    }

    fn writable(&self, address: usize, count: usize) -> Result<(), String> {

        if !self.writable.get() || address != __data + 16 || count != 12 {
            return Err("write range rejected".into());
        }
        Ok(())

    }

    fn write(&self, address: usize, bytes: &[u8], check: impl FnOnce() -> Result<(), String>) -> Result<(), String> {

        if self.serialize_before_check.get() {
            self.word(__item + 0x60, 0xc0000);
        }
        check()?;
        self.writes.set(self.writes.get() + 1);
        if self.partial.get() {

            self.put(address, &bytes[..4]);
            return Err("partial write".into());

        }
        self.put(address, bytes);
        Ok(())

    }
}

fn fixture() -> (Bytes, Queue) {

    let memory = Bytes::default();
    memory.writable.set(true);
    memory.event(1);
    let queue = Queue {
        replica: __replica,
        network: 0x90000,
        remote: __remote,
        parent: 0xa0000,
        root: __root,
        root_table: 0,
        replica_table: 0,
        remote_table: 0,
        consumed: HashSet::new(),
        recent: VecDeque::new(),
        attempts: 0,
    };
    (memory, queue)

}

#[test]
fn native_queue_rejects_wrong_classes_and_changed_remote_ownership() {

    let (memory, _) = fixture();
    memory.class(__replica, 1, ".?AVClientReplicator@Network@RBX@@");
    memory.class(__remote, 2, ".?AVRemoteEvent@RBX@@");
    memory.class(__root, 3, ".?AVMegaReplicator@Network@RBX@@");
    memory.word(__replica + 0x68, 0x90000);
    memory.word(__remote + 0x68, 0xa0000);
    memory.word(__base + __item_table - 8, __base + 0x7374138);
    memory.word(__base + __item_table, __base + 0x46195a0);
    let queue = Queue::open(&memory, __replica, 0x90000, __remote, 0xa0000).unwrap();
    assert!(queue.check(&memory).is_ok());
    memory.word(__remote + 0x68, 0xb0000);
    assert!(queue.check(&memory).is_err());
    assert!(Queue::open(&memory, __replica, 0x90000, __remote, 0xa0000).is_err());
    memory.word(__remote + 0x68, 0xa0000);
    memory.class(__remote, 2, ".?AVFolder@RBX@@");
    assert!(Queue::open(&memory, __replica, 0x90000, __remote, 0xa0000).is_err());
    assert_eq!(memory.writes.get(), 0);

}

#[test]
fn repeated_throws_change_only_each_original_direction_once() {

    let (memory, mut queue) = fixture();
    for sequence in 1..=3 {

        memory.event(sequence);
        let before = read::<240>(&memory, __data).unwrap();
        let candidate = queue.next(&memory).unwrap().unwrap();
        let receipt = queue.redirect(&memory, candidate, [170.0, 2.0, 0.0], || true).unwrap();
        assert!(receipt.readback);
        assert_eq!(receipt.attempt, sequence as u64);
        let after = read::<240>(&memory, __data).unwrap();
        assert_eq!(&before[..16], &after[..16]);
        assert_eq!(&before[28..], &after[28..]);
        assert_ne!(&before[16..28], &after[16..28]);
        assert!(queue.next(&memory).unwrap().is_none());

    }
    assert_eq!(memory.writes.get(), 3);

}

#[test]
fn changed_ownership_and_cleared_selection_never_write() {

    for change in 0..5 {

        let (memory, mut queue) = fixture();
        let candidate = queue.next(&memory).unwrap().unwrap();
        match change {

            0 => memory.word(__root + 0x830, __slots),
            1 => memory.word(__slots, __item + 256),
            2 => memory.word(__item + 0x60, 0xc0000),
            3 => memory.writable.set(false),
            _ => {}

        }
        assert!(
            queue
                .redirect(&memory, candidate, [50.0, 0.0, 0.0], || change != 4)
                .is_err()
        );
        assert_eq!(memory.writes.get(), 0);
        assert_eq!(queue.attempts, 0);
        memory.writable.set(true);
        memory.event(2);
        let next = queue.next(&memory).unwrap().unwrap();
        assert!(
            queue
                .redirect(&memory, next, [50.0, 0.0, 0.0], || true)
                .unwrap()
                .readback
        );

    }

}

#[test]
fn serialization_during_write_authorization_is_rejected_without_consuming_the_item() {

    let (memory, mut queue) = fixture();
    let candidate = queue.next(&memory).unwrap().unwrap();
    memory.serialize_before_check.set(true);
    assert!(
        queue
            .redirect(&memory, candidate, [50.0, 0.0, 0.0], || true)
            .is_err()
    );
    assert_eq!(queue.attempts, 0);
    assert_eq!(memory.writes.get(), 0);
    memory.serialize_before_check.set(false);
    memory.event(2);
    let candidate = queue.next(&memory).unwrap().unwrap();
    assert!(
        queue
            .redirect(&memory, candidate, [50.0, 0.0, 0.0], || true)
            .unwrap()
            .readback
    );
    assert_eq!(queue.attempts, 1);

}

#[test]
fn partial_direction_write_is_consumed_without_retry_or_restore() {

    let (memory, mut queue) = fixture();
    memory.partial.set(true);
    let candidate = queue.next(&memory).unwrap().unwrap();
    assert!(
        queue
            .redirect(&memory, candidate, [50.0, 0.0, 0.0], || true)
            .is_err()
    );
    assert_eq!(queue.attempts, 1);
    assert_eq!(memory.writes.get(), 1);
    assert!(queue.next(&memory).unwrap().is_none());

}

#[test]
fn trajectory_has_no_arbitrary_distance_cap_and_rejects_impossible_shots() {

    for (speed, gravity, range) in [(142.5, 96.05, 180.0), (165.0, 96.5, 260.0)] {

        let value = direction([0.0; 3], [range, 0.0, 0.0], speed).unwrap();
        let time = range as f64 / (speed * value[0] as f64);
        assert!((speed * value[1] as f64 * time - 0.5 * gravity * time * time).abs() < 0.0001);
        assert!((value.iter().map(|value| value * value).sum::<f32>() - 1.0).abs() < 0.00001);

    }
    assert!(direction([0.0; 3], [300.0, 0.0, 0.0], 142.5).is_err());
    assert!(direction([0.0; 3], [f32::NAN, 0.0, 0.0], 142.5).is_err());

}
