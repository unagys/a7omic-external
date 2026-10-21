use std::collections::HashMap;
use std::sync::Mutex;

use crate::process::{ProcessError, ProcessWrite};

use super::*;

#[derive(Default)]
struct Memory {
    bytes: Mutex<HashMap<usize, u8>>,
    writes: AtomicU64,
    fail_writes: AtomicBool,
}

impl Memory {
    fn put(&self, address: usize, bytes: &[u8]) {

        let mut memory = self.bytes.lock().unwrap();
        for (offset, value) in bytes.iter().copied().enumerate() {
            memory.insert(address + offset, value);
        }

    }

    fn word(&self, address: usize, value: usize) {

        self.put(address, &(value as u64).to_le_bytes());

    }

    fn owner(&self, base: usize, rva: usize, data_model: usize) {

        let owner = base + rva;
        self.word(owner, 2);
        self.word(owner + 8, base + 0x1000);
        self.word(owner + __window_state_offset, 0x20000 + rva);
        self.word(owner + 0xc58, 0);
        self.word(owner + __data_model_offset, data_model - __instance_from_native_offset);
        self.word(owner + __data_model_control_offset, 0x40000 + rva);
        self.put(owner + __force_free_offset, &[0]);

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let memory = self.bytes.lock().unwrap();
        let expected = buffer.len();
        for (offset, target) in buffer.iter_mut().enumerate() {
            *target = *memory.get(&(address + offset)).ok_or(ProcessError::PartialTransfer {
                address,
                actual: offset,
                expected,
            })?;
        }
        Ok(())

    }
}

impl ProcessWrite for Memory {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

        if self.fail_writes.load(Ordering::Acquire) {
            return Err(ProcessError::WriteUnavailable);
        }
        self.writes.fetch_add(1, Ordering::AcqRel);
        self.put(address, buffer);
        Ok(())

    }
}

fn layout_memory() -> (Memory, usize, usize, usize) {

    let memory = Memory::default();
    let base = 0x1000_0000;
    let module_size = 0x9000_000;
    let data_model = 0x9000_0000;
    memory.put(base + __code_rva, &__code);
    memory.owner(base, __owner_rvas[0], data_model);
    memory.put(base + __owner_rvas[1], &[0; 16]);
    (memory, base, module_size, data_model)

}

fn mouse_service_memory(value: u32) -> (Memory, usize, usize, usize, usize) {

    let memory = Memory::default();
    let base = 0x1000_0000;
    let module_size = 0x9000_000;
    let data_model = 0x9000_0000;
    let header = 0x9100_0000;
    let root = 0x9200_0000;
    let service = 0x9300_0000;
    let key = 0x1234_5678_9abc_def0;
    memory.put(base + __mouse_getter_rva, &__mouse_getter_code);
    memory.put(base + __mouse_setter_rva, &__mouse_setter_code);
    memory.word(base + __mouse_service_key_rva, key);
    memory.word(data_model + __mouse_service_tree_offset, header);
    memory.word(header + size_of::<usize>(), root);
    memory.put(root + 0x19, &[0]);
    memory.word(root + 0x20, key);
    memory.word(root + 0x28, service);
    memory.word(service, base + __mouse_service_vtable_rva);
    memory.put(service + __mouse_override_offset, &value.to_le_bytes());
    (memory, base, module_size, data_model, service)

}

#[test]
fn layout_requires_one_matching_owner_and_exact_code() {

    let (memory, base, module_size, data_model) = layout_memory();
    let layout = resolve_layout_from(&memory, base, module_size, data_model).unwrap();
    assert_eq!(layout.owner, base + __owner_rvas[0]);

    memory.owner(base, __owner_rvas[1], data_model);
    assert!(
        resolve_layout_from(&memory, base, module_size, data_model)
            .unwrap_err()
            .contains("ambiguous")
    );
    memory.put(base + __code_rva, &[0; __code.len()]);
    assert!(
        resolve_layout_from(&memory, base, module_size, data_model)
            .unwrap_err()
            .contains("code changed")
    );

}

#[test]
fn layout_rejects_a_different_data_model() {

    let (memory, base, module_size, data_model) = layout_memory();
    assert!(
        resolve_layout_from(&memory, base, module_size, data_model + 0x1000)
            .unwrap_err()
            .contains("owner is unavailable")
    );

}

#[test]
fn layout_accepts_zero_c58_and_rejects_a_malformed_window_pointer() {

    let (memory, base, module_size, data_model) = layout_memory();
    let owner = base + __owner_rvas[0];
    assert_eq!(read_word(&memory, owner + 0xc58).unwrap(), 0);
    assert!(resolve_layout_from(&memory, base, module_size, data_model).is_ok());

    memory.word(owner + __window_state_offset, 0);
    assert!(
        resolve_layout_from(&memory, base, module_size, data_model)
            .unwrap_err()
            .contains("owner is unavailable")
    );

}

#[test]
fn mouse_service_resolve_requires_the_proven_tree_code_and_binding() {

    let (memory, base, module_size, data_model, service) = mouse_service_memory(2);
    let mut checked = 0;
    let resolved = resolve_mouse_service_from(&memory, base, module_size, data_model, |_, _| {

        checked += 1;
        Ok(())

    })
    .unwrap();
    assert_eq!(resolved, service);
    assert!(checked >= 4);

    memory.word(service, base + __mouse_service_vtable_rva + 8);
    assert!(
        resolve_mouse_service_from(&memory, base, module_size, data_model, |_, _| Ok(()))
            .unwrap_err()
            .contains("vtable changed")
    );

}

#[test]
fn mouse_service_resolve_rejects_changed_code_and_invalid_override() {

    let (memory, base, module_size, data_model, service) = mouse_service_memory(0);
    memory.put(base + __mouse_getter_rva, &[0; __mouse_getter_code.len()]);
    assert!(
        resolve_mouse_service_from(&memory, base, module_size, data_model, |_, _| Ok(()))
            .unwrap_err()
            .contains("getter code changed")
    );

    memory.put(base + __mouse_getter_rva, &__mouse_getter_code);
    memory.put(service + __mouse_override_offset, &3_u32.to_le_bytes());
    assert!(
        resolve_mouse_service_from(&memory, base, module_size, data_model, |_, _| Ok(()))
            .unwrap_err()
            .contains("visibility override is invalid")
    );

}

#[test]
fn release_and_visibility_leases_restore_their_own_originals() {

    let memory = Memory::default();
    let flag = 0x10000;
    let service = 0x20000;
    memory.put(flag, &[0]);
    memory.put(service + __mouse_override_offset, &2_u32.to_le_bytes());
    let mut release = ValueLease::<u8>::default();
    let mut visibility = ValueLease::<u32>::default();

    acquire_flag(&memory, flag, &mut release).unwrap();
    acquire_visibility(&memory, service, &mut visibility).unwrap();
    assert_eq!(read_value::<u8>(&memory, flag).unwrap(), 1);
    assert_eq!(
        read_value::<u32>(&memory, service + __mouse_override_offset).unwrap(),
        __mouse_override_force_show
    );

    assert_eq!(
        visibility.restore_if_value(&memory, __mouse_override_force_show),
        Ok(true)
    );
    assert_eq!(release.restore_if_value(&memory, 1), Ok(true));
    assert_eq!(read_value::<u8>(&memory, flag).unwrap(), 0);
    assert_eq!(
        read_value::<u32>(&memory, service + __mouse_override_offset).unwrap(),
        2
    );

}

#[test]
fn unreadable_visibility_binding_keeps_cleanup_owned_until_retry() {

    let memory = Memory::default();
    let service = 0x20000;
    memory.put(service + __mouse_override_offset, &2_u32.to_le_bytes());
    let mut visibility = ValueLease::<u32>::default();
    acquire_visibility(&memory, service, &mut visibility).unwrap();

    let error =
        restore_visibility(&memory, Some(service), Err("temporary binding read failed".to_string()), &mut visibility)
            .unwrap_err();
    assert!(error.contains("temporary binding read failed"));
    assert!(visibility.active());
    assert_eq!(
        read_value::<u32>(&memory, service + __mouse_override_offset).unwrap(),
        __mouse_override_force_show
    );

    restore_visibility(&memory, Some(service), Ok(service), &mut visibility).unwrap();
    assert!(!visibility.active());
    assert_eq!(
        read_value::<u32>(&memory, service + __mouse_override_offset).unwrap(),
        2
    );

}

#[test]
fn original_external_flag_is_never_acquired() {

    let memory = Memory::default();
    memory.put(0, &[1]);
    let mut lease = ValueLease::<u8>::default();
    assert!(matches!(
        acquire_flag(&memory, 0, &mut lease),
        Err(OwnedError::External(_))
    ));
    assert!(!lease.active());
    assert_eq!(memory.writes.load(Ordering::Acquire), 0);

}

#[test]
fn captured_flag_restore_retries_and_stale_request_cannot_apply() {

    let memory = Memory::default();
    memory.put(0, &[0]);
    let mut lease = ValueLease::<u8>::default();
    let shared = Shared::default();
    shared.desired.store(2, Ordering::Release);
    let stale = Request {
        input: Input {
            data_model: 0x9000_0000,
            enabled: true,
            right_button: false,
            input_allowed: true,
        },
        generation: 1,
        captured_at: Instant::now(),
    };
    if stale.current(shared.desired.load(Ordering::Acquire)) {
        lease.apply(&memory, 0, 1).unwrap();
    }
    assert!(!lease.active());
    assert_eq!(memory.writes.load(Ordering::Acquire), 0);

    lease.apply(&memory, 0, 1).unwrap();
    memory.fail_writes.store(true, Ordering::Release);
    assert!(lease.restore_if_value(&memory, 1).is_err());
    assert!(lease.active());
    memory.fail_writes.store(false, Ordering::Release);
    assert_eq!(lease.restore_if_value(&memory, 1), Ok(true));
    assert_eq!(read_value::<u8>(&memory, 0).unwrap(), 0);

}

#[test]
fn right_button_and_input_gates_restore_the_native_flag() {

    let input = |enabled, right_button, input_allowed| Request {
        input: Input {
            data_model: 0x9000_0000,
            enabled,
            right_button,
            input_allowed,
        },
        generation: 1,
        captured_at: Instant::now(),
    };
    assert!(input(true, false, true).wants_release());
    assert!(!input(true, true, true).wants_release());
    assert!(!input(true, false, false).wants_release());
    assert!(!input(false, false, true).wants_release());
    let stale = Request {
        captured_at: Instant::now() - __request_max_age - Duration::from_millis(1),
        ..input(true, false, true)
    };
    assert!(!stale.current(stale.generation));

}

#[test]
fn stop_waits_for_an_unowned_state_newer_than_the_last_acquire() {

    let old = WorkerState { generation: 7, ..Default::default() };
    assert!(!stop_complete(true, false, true, &old, Some(7)));

    let newer = WorkerState { generation: 8, ..Default::default() };
    assert!(stop_complete(true, false, true, &newer, Some(7)));

}

#[test]
fn stop_is_complete_when_acquire_was_impossible_or_worker_finished_cleanly() {

    let state = WorkerState::default();
    assert!(stop_complete(true, false, false, &state, None));
    assert!(stop_complete(false, false, false, &state, Some(1)));
    assert!(stop_complete(true, true, true, &state, Some(1)));
    assert!(!stop_complete(true, true, false, &state, Some(1)));

}
