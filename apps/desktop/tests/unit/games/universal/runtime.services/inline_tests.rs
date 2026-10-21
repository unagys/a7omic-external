use std::sync::{Arc, Mutex};

use crate::games::game_runtime::{GameModifierHost, GameRuntime};
use crate::process::{ProcessError, ProcessIo, ProcessWrite, TargetProcess, read_value};
use crate::settings::{AppSettings, UniversalFogSettings, UniversalWorldColorSettings, UniversalWorldValueSettings};

use super::*;

const __test_lighting: usize = 0x100;

struct FakeMemory {
    bytes: Mutex<Vec<u8>>,
    fail_once: Mutex<Option<usize>>,
}

impl FakeMemory {
    fn new(size: usize) -> Self {

        Self {
            bytes: Mutex::new(vec![0; size]),
            fail_once: Mutex::new(None),
        }

    }

    fn set<T: Pod>(&self, address: usize, value: T) {

        let bytes = bytemuck::bytes_of(&value);
        self.bytes.lock().unwrap()[address..address + bytes.len()].copy_from_slice(bytes);

    }
}

impl ProcessIo for FakeMemory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let bytes = self.bytes.lock().unwrap();
        let Some(source) = bytes.get(address..address + buffer.len()) else {
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });
        };
        buffer.copy_from_slice(source);
        Ok(())

    }
}

impl ProcessWrite for FakeMemory {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

        {

            let mut fail_once = self.fail_once.lock().unwrap();
            if *fail_once == Some(address) {

                *fail_once = None;
                return Err(ProcessError::WriteUnavailable);

            }

        }
        let mut bytes = self.bytes.lock().unwrap();
        let Some(target) = bytes.get_mut(address..address + buffer.len()) else {
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });
        };
        target.copy_from_slice(buffer);
        Ok(())

    }
}

impl GameModifierHost for FakeMemory {
    fn process(&self) -> &dyn ProcessMemory {

        self

    }

    fn data_model(&self) -> usize {

        0x80

    }

    fn lighting(&self) -> usize {

        __test_lighting

    }

    fn workspace(&self) -> usize {

        0

    }

    fn clone_reader(&self) -> Result<TargetProcess, String> {

        Err("test host has no process reader".to_string())

    }

    fn refresh_world_depth(
        &mut self,
        _ignored_parts: Arc<[usize]>,
        _now: Instant,
    ) -> Result<Arc<[crate::shared::frame::DepthMesh]>, String> {

        Ok(Arc::from([]))

    }
}

fn settings() -> UniversalWorldSettings {

    UniversalWorldSettings {
        time: UniversalWorldValueSettings { enabled: true, value: 18.0 },
        brightness: UniversalWorldValueSettings { enabled: true, value: 4.0 },
        ambient: UniversalWorldColorSettings { enabled: true, color: "#336699".to_string() },
        fog: UniversalFogSettings {
            enabled: true,
            start: 25.0,
            end: 500.0,
            color: "#102030".to_string(),
        },
        exposure: UniversalWorldValueSettings { enabled: true, value: 1.25 },
        sky: Default::default(),
    }

}

fn control(memory: &FakeMemory, lighting: usize) -> WorldControls {

    memory.set(lighting + offsets::lighting::__clock_time, 12.0_f32);
    memory.set(lighting + offsets::lighting::__brightness, 2.0_f32);
    memory.set(lighting + offsets::lighting::__ambient, [0.5_f32; 3]);
    memory.set(lighting + offsets::lighting::__fog_start, 0.0_f32);
    memory.set(lighting + offsets::lighting::__fog_end, 1_000.0_f32);
    memory.set(lighting + offsets::lighting::__fog_color, [0.5_f32; 3]);
    memory.set(lighting + offsets::lighting::__exposure_compensation, 0.0_f32);
    WorldControls { lighting, ..Default::default() }

}

#[test]
fn menu_path_applies_read_back_and_restores_the_original_world() {

    let mut memory = FakeMemory::new(0x1000);
    let mut runtime = crate::games::universal::Runtime::default();
    runtime.world_controls = control(&memory, __test_lighting);
    let mut app_settings = AppSettings::default();
    app_settings.universal.world = settings();

    runtime.update_modifiers(&mut memory, &app_settings, false, Instant::now()).unwrap();
    assert_eq!(
        read_value::<f32>(&memory, __test_lighting + offsets::lighting::__clock_time,).unwrap(),
        18.0
    );
    assert_eq!(
        read_value::<[f32; 3]>(&memory, __test_lighting + offsets::lighting::__ambient,).unwrap(),
        [0.2, 0.4, 0.6]
    );
    assert_eq!(
        read_value::<[f32; 3]>(&memory, __test_lighting + offsets::lighting::__fog_color,).unwrap(),
        [16.0 / 255.0, 32.0 / 255.0, 48.0 / 255.0]
    );
    assert_eq!(
        read_value::<f32>(
            &memory,
            __test_lighting + offsets::lighting::__exposure_compensation,
        )
        .unwrap(),
        1.25
    );
    runtime.restore_modifiers(&mut memory).unwrap();
    assert_eq!(
        read_value::<f32>(&memory, __test_lighting + offsets::lighting::__brightness,).unwrap(),
        2.0
    );
    assert_eq!(
        read_value::<f32>(&memory, __test_lighting + offsets::lighting::__fog_end).unwrap(),
        1_000.0
    );
    assert_eq!(
        read_value::<[f32; 3]>(&memory, __test_lighting + offsets::lighting::__fog_color,).unwrap(),
        [0.5; 3]
    );
    assert_eq!(
        read_value::<f32>(
            &memory,
            __test_lighting + offsets::lighting::__exposure_compensation,
        )
        .unwrap(),
        0.0
    );

}

#[test]
fn partial_write_failure_rolls_back_every_captured_value() {

    let memory = FakeMemory::new(0x1000);
    let lighting = 0x100;
    let mut control = control(&memory, lighting);
    *memory.fail_once.lock().unwrap() = Some(lighting + offsets::lighting::__brightness);

    assert!(control.apply_with_rollback(&memory, &settings()).is_err());
    assert_eq!(
        read_value::<f32>(&memory, lighting + offsets::lighting::__clock_time).unwrap(),
        12.0
    );
    assert_eq!(
        read_value::<f32>(&memory, lighting + offsets::lighting::__brightness).unwrap(),
        2.0
    );

}

#[test]
fn blade_demand_and_enrichment_require_the_blade_ball_universe() {

    let mut settings = AppSettings::default();
    settings.blade_ball.auto_parry.enabled = true;
    settings.blade_ball.esp.enabled = true;
    settings.blade_ball.esp.ability_esp = true;
    let mut runtime = Runtime::default();

    assert!(!runtime.demand(&settings).input_busy);
    assert!(!runtime.demand(&settings).full_rate_control);
    assert!(runtime.player_enrichment(&settings).is_none());

    runtime.blade_ball_active = true;

    assert!(runtime.demand(&settings).input_busy);
    assert!(runtime.demand(&settings).full_rate_control);
    assert!(runtime.player_enrichment(&settings).is_some());

}

#[test]
fn hypershot_runtime_keeps_its_distinct_profile() {

    let runtime = Runtime::for_profile(GameProfile::Hypershot);

    assert_eq!(runtime.profile(), GameProfile::Hypershot);
    assert!(runtime.capabilities().universal_tools);

}
