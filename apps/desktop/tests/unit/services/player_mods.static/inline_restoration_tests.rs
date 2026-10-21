use super::*;
use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value, write_value};
use std::sync::Mutex;

struct Memory(Mutex<[u8; 64]>);

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        buffer.copy_from_slice(&self.0.lock().unwrap()[address..address + buffer.len()]);
        Ok(())

    }
}

impl ProcessWrite for Memory {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

        self.0.lock().unwrap()[address..address + buffer.len()].copy_from_slice(buffer);
        Ok(())

    }
}

#[test]
fn assist_cleanup_preserves_new_game_speed_and_movement_locks() {

    let memory = Memory(Mutex::new([0; 64]));
    let mut engine = PlayerModsEngine::default();
    engine.last_settings.walkspeed_floor = true;
    engine.last_settings.walkspeed = 32.0;
    write_value(&memory, 0, &16_f32).unwrap();
    write_value(&memory, 4, &16_f32).unwrap();
    engine.walkspeed.apply(&memory, 0, 32.0).unwrap();
    engine.walkspeed_check.apply(&memory, 4, 32.0).unwrap();
    engine.platform_stand.apply(&memory, 8, 0).unwrap();
    engine.auto_rotate.apply(&memory, 9, 1).unwrap();
    write_value(&memory, 0, &48_f32).unwrap();
    write_value(&memory, 8, &1_u8).unwrap();
    write_value(&memory, 9, &0_u8).unwrap();
    assert!(engine.restore_static(&memory));
    assert_eq!(read_value::<f32>(&memory, 0).unwrap(), 48.0);
    assert_eq!(read_value::<f32>(&memory, 4).unwrap(), 16.0);
    assert_eq!(read_value::<u8>(&memory, 8).unwrap(), 1);
    assert_eq!(read_value::<u8>(&memory, 9).unwrap(), 0);
    assert!(!engine.walkspeed.active() && !engine.platform_stand.active());

}
