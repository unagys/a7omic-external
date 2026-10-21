use super::*;

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value};

struct OwnerMemory {
    bytes: Mutex<Vec<u8>>,
    writes: AtomicUsize,
}

impl OwnerMemory {
    fn new() -> Self {

        Self { bytes: Mutex::new(vec![0; 128]), writes: AtomicUsize::new(0) }

    }

    fn with_size(size: usize) -> Self {

        Self {
            bytes: Mutex::new(vec![0; size]),
            writes: AtomicUsize::new(0),
        }

    }
}

#[test]
fn disabled_camera_fov_leaves_game_changes_alone() {

    let fov_address = offsets::camera::field_of_view();
    let memory = OwnerMemory::with_size(fov_address + size_of::<f32>());
    let addresses = PlayerAddresses { character: 0, humanoid: 0, root_primitive: 0, camera: 0 };
    let mut engine = PlayerModsEngine::default();
    let mut settings = PlayerModsSettings::default();
    settings.camera_fov_degrees = 100.0;
    write_value(&memory, fov_address, &1.1_f32).unwrap();
    let initial_writes = memory.writes.load(Ordering::Relaxed);

    engine.update_static(&memory, &addresses, &settings, true);
    assert_eq!(memory.writes.load(Ordering::Relaxed), initial_writes);

    write_value(&memory, fov_address, &1.2_f32).unwrap();
    let disabled_writes = memory.writes.load(Ordering::Relaxed);
    engine.update_static(&memory, &addresses, &settings, true);
    engine.update_static(&memory, &addresses, &settings, true);
    assert_eq!(read_value::<f32>(&memory, fov_address).unwrap(), 1.2);
    assert_eq!(memory.writes.load(Ordering::Relaxed), disabled_writes);

    settings.camera_fov_enabled = true;
    engine.update_static(&memory, &addresses, &settings, true);
    let override_writes = memory.writes.load(Ordering::Relaxed);
    engine.update_static(&memory, &addresses, &settings, true);
    assert_eq!(memory.writes.load(Ordering::Relaxed), override_writes);

    write_value(&memory, fov_address, &1.4_f32).unwrap();
    let game_writes = memory.writes.load(Ordering::Relaxed);
    settings.camera_fov_enabled = false;
    engine.update_static(&memory, &addresses, &settings, true);
    assert_eq!(read_value::<f32>(&memory, fov_address).unwrap(), 1.4);
    assert_eq!(memory.writes.load(Ordering::Relaxed), game_writes);

}

#[test]
fn disabled_camera_fov_restores_only_its_own_override() {

    let fov_address = offsets::camera::field_of_view();
    let memory = OwnerMemory::with_size(fov_address + size_of::<f32>());
    let addresses = PlayerAddresses { character: 0, humanoid: 0, root_primitive: 0, camera: 0 };
    let mut engine = PlayerModsEngine::default();
    let mut settings = PlayerModsSettings::default();
    settings.camera_fov_enabled = true;
    settings.camera_fov_degrees = 100.0;
    write_value(&memory, fov_address, &1.1_f32).unwrap();

    engine.update_static(&memory, &addresses, &settings, true);
    assert_eq!(read_value::<f32>(&memory, fov_address).unwrap(), 100.0_f32.to_radians());
    settings.camera_fov_enabled = false;
    engine.update_static(&memory, &addresses, &settings, true);
    assert_eq!(read_value::<f32>(&memory, fov_address).unwrap(), 1.1);
    assert!(!engine.camera_fov.active());

}

#[test]
fn matching_game_fov_does_not_create_a_lease() {

    let fov_address = offsets::camera::field_of_view();
    let memory = OwnerMemory::with_size(fov_address + size_of::<f32>());
    let addresses = PlayerAddresses { character: 0, humanoid: 0, root_primitive: 0, camera: 0 };
    let mut engine = PlayerModsEngine::default();
    let mut settings = PlayerModsSettings::default();
    settings.camera_fov_enabled = true;
    settings.camera_fov_degrees = 70.0;
    write_value(&memory, fov_address, &70.0_f32.to_radians()).unwrap();
    let game_writes = memory.writes.load(Ordering::Relaxed);

    engine.update_static(&memory, &addresses, &settings, true);
    assert_eq!(memory.writes.load(Ordering::Relaxed), game_writes);
    assert!(!engine.camera_fov.active());

}

#[test]
fn camera_fov_cleanup_preserves_game_change() {

    let fov_address = offsets::camera::field_of_view();
    let memory = OwnerMemory::with_size(fov_address + size_of::<f32>());
    let addresses = PlayerAddresses { character: 0, humanoid: 0, root_primitive: 0, camera: 0 };
    let mut engine = PlayerModsEngine::default();
    let mut settings = PlayerModsSettings::default();
    settings.camera_fov_enabled = true;
    settings.camera_fov_degrees = 100.0;
    write_value(&memory, fov_address, &1.1_f32).unwrap();
    engine.update_static(&memory, &addresses, &settings, true);

    write_value(&memory, fov_address, &1.4_f32).unwrap();
    let game_writes = memory.writes.load(Ordering::Relaxed);
    assert!(engine.restore_static(&memory));
    assert_eq!(read_value::<f32>(&memory, fov_address).unwrap(), 1.4);
    assert_eq!(memory.writes.load(Ordering::Relaxed), game_writes);

}

impl ProcessIo for OwnerMemory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let bytes = self.bytes.lock().unwrap();
        let source = bytes.get(address..address + buffer.len()).ok_or(ProcessError::PartialTransfer {
            address,
            actual: 0,
            expected: buffer.len(),
        })?;
        buffer.copy_from_slice(source);
        Ok(())

    }
}

impl ProcessWrite for OwnerMemory {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

        let mut bytes = self.bytes.lock().unwrap();
        let target = bytes.get_mut(address..address + buffer.len()).ok_or(ProcessError::PartialTransfer {
            address,
            actual: 0,
            expected: buffer.len(),
        })?;
        target.copy_from_slice(buffer);
        self.writes.fetch_add(1, Ordering::Relaxed);
        Ok(())

    }
}

#[test]
fn invalidated_player_mods_never_restore_old_leases_or_collision_addresses() {

    let memory = OwnerMemory::new();
    let mut engine = PlayerModsEngine::default();
    engine.walkspeed.apply(&memory, 0, 80.0).unwrap();
    engine.walkspeed_check.apply(&memory, 4, 80.0).unwrap();
    engine.jump_power.apply(&memory, 8, 75.0).unwrap();
    engine.camera_fov.apply(&memory, 12, 100.0).unwrap();
    engine.fly_velocity.apply(&memory, 16, Vec3 { x: 1.0, y: 2.0, z: 3.0 }).unwrap();
    engine.spin_rotation.apply(&memory, 28, Mat3 { data: [1.0; 9] }).unwrap();
    engine.collision_originals.insert(80, 1);
    engine.last_character = 100;
    engine.last_humanoid = 104;
    engine.last_camera = 108;
    engine.last_root_primitive = 112;
    engine.last_verify = Some(Instant::now());

    engine.invalidate();
    let restored = engine.restore(&memory);

    assert_eq!(memory.writes.load(Ordering::Relaxed), 6);
    assert_eq!(read_value::<f32>(&memory, 0).unwrap(), 80.0);
    assert_eq!(read_value::<Vec3>(&memory, 16).unwrap(), Vec3 { x: 1.0, y: 2.0, z: 3.0 });
    assert_eq!(restored.writes, 0);
    assert!(restored.last_error.is_none());
    assert_eq!((engine.last_character, engine.last_humanoid, engine.last_camera, engine.last_root_primitive), (0, 0, 0, 0));
    assert!(engine.last_verify.is_none());

}

#[test]
fn an_address_reused_by_a_new_owner_captures_its_own_original_value() {

    let memory = OwnerMemory::new();
    let mut engine = PlayerModsEngine::default();
    engine.walkspeed.apply(&memory, 0, 80.0).unwrap();
    engine.invalidate();
    write_value(&memory, 0, &24.0_f32).unwrap();

    engine.walkspeed.apply(&memory, 0, 90.0).unwrap();
    engine.restore(&memory);

    assert_eq!(memory.writes.load(Ordering::Relaxed), 4);
    assert_eq!(read_value::<f32>(&memory, 0).unwrap(), 24.0);

}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn fly_uses_camera_basis_and_recovered_idle_velocity() {

        let camera = Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0] };
        assert_eq!(
            calculate_fly_velocity(camera, MovementKeys::default(), 50.0),
            Vec3 {
                x: 0.0,
                y: 2.6,
                z: 0.0,
            }
        );
        let forward = calculate_fly_velocity(camera, MovementKeys { forward: true, ..Default::default() }, 50.0);
        assert!((magnitude(forward) - 50.0).abs() < 0.001);

    }

    #[test]
    fn spin_rotates_the_cached_basis() {

        let initial = Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] };
        let rotated = rotate_yaw(initial, std::f32::consts::FRAC_PI_2);

        assert!(rotated.data[0].abs() < 0.001);
        assert!((rotated.data[2] - 1.0).abs() < 0.001);

    }

    #[test]
    fn static_mods_verify_periodically_instead_of_rewriting_every_frame() {

        let now = Instant::now();
        let settings = PlayerModsSettings {
            walkspeed_enabled: true,
            noclip_enabled: true,
            ..Default::default()
        };

        let steady = mod_demand(&settings, &settings, Some(now), now + Duration::from_millis(16));
        let verify = mod_demand(&settings, &settings, Some(now), now + Duration::from_millis(500));

        assert!(!steady.static_due);
        assert!(!steady.noclip_due);
        assert!(verify.static_due);
        assert!(verify.noclip_due);

    }

    #[test]
    fn fly_and_spin_keep_the_dynamic_lane_active() {

        let now = Instant::now();
        let settings = PlayerModsSettings { fly_enabled: true, ..Default::default() };

        assert!(mod_demand(&settings, &settings, Some(now), now).dynamic);

    }
}
