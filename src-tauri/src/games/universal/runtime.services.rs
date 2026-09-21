use std::sync::Arc;
use std::time::{Duration, Instant};

use bytemuck::Pod;

use crate::games::bladeball::auto_parry::{AutoParryRuntime, blade_ball_loaded};
use crate::games::game_observer::{GameObserverStart, GameObserverStatusDto};
use crate::games::game_runtime::{
    GameCapabilities, GameDemand, GameFrameHost, GameModifierHost, GameRuntime, PlayerEnrichment,
};
use crate::offsets;
use crate::process::WindowBounds;
use crate::process::{ProcessMemory, read_value};
use crate::sdk::Instance;
use crate::services::string_lease::StringLease;
use crate::services::value_lease::ValueLease;
use crate::settings::UniversalWorldSettings;
use crate::settings::{AppSettings, FastFlagSettings};
use crate::shared::frame::RenderFrame;
use crate::shared::render::parse_color;
use crate::state::GameProfile;

fn enrich_players(
    process: &crate::process::TargetProcess,
    addresses: &crate::platform::process_session::ResolvedAddresses,
    settings: &AppSettings,
    players: &mut [crate::services::players::PlayerSnapshot],
) -> Result<(), String> {
    crate::games::bladeball::ability_esp::enrich_players(process, addresses, settings, players)
}

pub(crate) struct Runtime {
    profile: GameProfile,
    auto_parry: AutoParryRuntime,
    blade_ball_active: bool,
    latest_world: Option<crate::services::world::WorldSnapshot>,
    radar_geometry: Option<crate::shared::frame::WorldGeometry>,
    world_controls: WorldControls,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            profile: GameProfile::Universal,
            auto_parry: AutoParryRuntime::default(),
            blade_ball_active: false,
            latest_world: None,
            radar_geometry: None,
            world_controls: WorldControls::default(),
        }
    }
}

impl Runtime {
    pub(crate) fn for_profile(profile: GameProfile) -> Self {
        debug_assert!(profile.uses_universal_runtime());
        Self {
            profile,
            ..Self::default()
        }
    }

    fn quiesce_auto_parry(&mut self) -> Result<(), String> {
        match self.auto_parry.quiesce_input()? {
            true => Ok(()),
            false => Err("Blade Ball input release is pending".to_string()),
        }
    }
}

impl GameRuntime for Runtime {
    fn profile(&self) -> GameProfile {
        self.profile
    }

    fn capabilities(&self) -> GameCapabilities {
        GameCapabilities {
            universal_tools: true,
            dynamic_world: true,
            ..Default::default()
        }
    }

    fn fastflags(&self, settings: &AppSettings) -> FastFlagSettings {
        let mut fastflags = settings.universal.fastflags.as_fastflags();

        super::engine::reserve_fastflags(&mut fastflags.custom_values);
        fastflags
    }

    fn demand(&self, settings: &AppSettings) -> GameDemand {
        let capabilities = self.capabilities();
        let input_quiescent = self.auto_parry.input_quiescence().0;
        let combat = self.blade_ball_active && self.auto_parry.demand(&settings.blade_ball);
        let ball_stats = self.blade_ball_active
            && self
                .auto_parry
                .ball_stats_demand(&settings.blade_ball.ball_stats);
        GameDemand {
            universal_tools: capabilities.universal_tools,
            dynamic_world: capabilities.dynamic_world,
            full_skeleton: capabilities.universal_tools,
            input_busy: combat || !input_quiescent,
            full_rate_control: combat || ball_stats || !input_quiescent,
            ..Default::default()
        }
    }

    fn player_enrichment(&self, settings: &AppSettings) -> Option<PlayerEnrichment> {
        (self.blade_ball_active
            && settings.blade_ball.esp.enabled
            && settings.blade_ball.esp.ability_esp)
            .then_some(enrich_players)
    }

    fn start_observer(
        &mut self,
        start: GameObserverStart,
    ) -> Result<GameObserverStatusDto, String> {
        self.auto_parry.start_observer(start)
    }

    fn stop_observer(&mut self) -> Result<GameObserverStatusDto, String> {
        self.auto_parry.stop_observer()
    }

    fn observer_status(&self) -> Result<GameObserverStatusDto, String> {
        Ok(self.auto_parry.observer_status())
    }

    fn render(
        &mut self,
        host: &mut dyn GameFrameHost,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        if settings.universal.radar.enabled {
            if let Some(source) = host.frame_source(self.profile, bounds)? {
                crate::runtime::radar::publish(
                    &source,
                    self.latest_world.as_ref(),
                    self.radar_geometry.as_ref(),
                    &settings.universal.radar,
                    Default::default(),
                    true,
                );
            }
        } else {
            crate::runtime::radar::clear();
        }
        let mut frame = host.build_universal_frame_scoped(
            settings,
            bounds,
            self.profile,
            self.blade_ball_active,
        )?;
        if self.blade_ball_active {
            self.auto_parry
                .draw_ball_stats(&mut frame, &settings.blade_ball.ball_stats);
        }
        Ok(frame)
    }

    fn update_modifiers(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &AppSettings,
        input_allowed: bool,
        now: Instant,
    ) -> Result<(), String> {
        self.blade_ball_active = blade_ball_loaded(host.process(), host.data_model());
        if !self.blade_ball_active {
            self.auto_parry.leave_universe()?;
        }

        self.world_controls.update(
            host.process(),
            host.data_model(),
            host.lighting(),
            &settings.universal.world,
            now,
        )?;
        if settings.universal.radar.enabled {
            let now_ms = crate::shared::time::unix_ms();
            let world = host.world_entities();
            self.latest_world = world.fresh(now_ms).then_some(world);
            match host.refresh_world_depth(Arc::from([]), now) {
                Ok(_) => self.radar_geometry = host.world_geometry(now),
                Err(_) => self.radar_geometry = None,
            }
        } else {
            self.latest_world = None;
            self.radar_geometry = None;
            crate::runtime::radar::clear();
        }
        if !self.blade_ball_active {
            return Ok(());
        }
        if input_allowed {
            self.auto_parry.update(host, settings, now)
        } else {
            self.auto_parry.suspend_input()
        }
    }

    fn pause_input(
        &mut self,
        _host: &mut dyn GameModifierHost,
        _settings: &AppSettings,
        _now: Instant,
    ) -> Result<(), String> {
        self.quiesce_auto_parry()
    }

    fn restore_modifiers(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
        self.latest_world = None;
        self.radar_geometry = None;
        crate::runtime::radar::clear();
        let input = self.quiesce_auto_parry();
        let world = host.restore_memory(&mut |process| self.world_controls.restore(process));
        match (input, world) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(error), Ok(())) => Err(format!("Input: {error}")),
            (Ok(()), Err(error)) => Err(format!("World: {error}")),
            (Err(input), Err(world)) => Err(format!("Input: {input} | World: {world}")),
        }
    }

    fn quiesce_input(&mut self) -> Result<bool, String> {
        self.auto_parry.quiesce_input()
    }

    fn deactivate(&mut self) -> Result<(), String> {
        self.latest_world = None;
        self.radar_geometry = None;
        crate::runtime::radar::clear();
        self.quiesce_auto_parry()
    }
}

const __verify_interval: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(super) struct WorldControls {
    data_model: usize,
    lighting: usize,
    time: ValueLease<f32>,
    brightness: ValueLease<f32>,
    ambient: ValueLease<[f32; 3]>,
    fog_start: ValueLease<f32>,
    fog_end: ValueLease<f32>,
    fog_color: ValueLease<[f32; 3]>,
    exposure: ValueLease<f32>,
    sky: usize,
    skybox_bk: StringLease,
    skybox_dn: StringLease,
    skybox_ft: StringLease,
    skybox_lf: StringLease,
    skybox_rt: StringLease,
    skybox_up: StringLease,
    last_settings: UniversalWorldSettings,
    last_verify: Option<Instant>,
}

impl WorldControls {
    pub(super) fn update(
        &mut self,
        process: &dyn ProcessMemory,
        data_model: usize,
        lighting: usize,
        settings: &UniversalWorldSettings,
        now: Instant,
    ) -> Result<(), String> {
        if !enabled(settings) {
            self.restore(process)?;
            self.last_settings = settings.clone();
            return Ok(());
        }

        let changed = settings != &self.last_settings
            || data_model != self.data_model
            || lighting != self.lighting;
        let verify = self
            .last_verify
            .is_none_or(|last| now.saturating_duration_since(last) >= __verify_interval);
        if !changed && !verify {
            return Ok(());
        }

        if data_model == 0 {
            return Err("Universal world controls require a valid data model".to_string());
        }
        if data_model != self.data_model || lighting != self.lighting {
            self.restore(process)?;
            self.data_model = data_model;
            self.lighting = lighting;
        }
        if self.lighting == 0 {
            return Err("Universal world controls require the Lighting service".to_string());
        }

        if let Err(error) = self.apply_with_rollback(process, settings) {
            return Err(format!("Universal world controls failed: {error}"));
        }

        self.last_settings = settings.clone();
        self.last_verify = Some(now);
        Ok(())
    }

    pub(super) fn restore(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {
        let mut errors = Vec::new();
        restore_value(&mut self.time, process, &mut errors);
        restore_value(&mut self.brightness, process, &mut errors);
        restore_value(&mut self.ambient, process, &mut errors);
        restore_value(&mut self.fog_start, process, &mut errors);
        restore_value(&mut self.fog_end, process, &mut errors);
        restore_value(&mut self.fog_color, process, &mut errors);
        restore_value(&mut self.exposure, process, &mut errors);
        restore_string(&mut self.skybox_bk, process, &mut errors);
        restore_string(&mut self.skybox_dn, process, &mut errors);
        restore_string(&mut self.skybox_ft, process, &mut errors);
        restore_string(&mut self.skybox_lf, process, &mut errors);
        restore_string(&mut self.skybox_rt, process, &mut errors);
        restore_string(&mut self.skybox_up, process, &mut errors);
        if !errors.is_empty() {
            return Err(errors.join("; "));
        }

        self.data_model = 0;
        self.lighting = 0;
        self.sky = 0;
        self.last_settings = UniversalWorldSettings::default();
        self.last_verify = None;
        Ok(())
    }

    fn apply_with_rollback(
        &mut self,
        process: &dyn ProcessMemory,
        settings: &UniversalWorldSettings,
    ) -> Result<(), String> {
        let result = self.apply(process, settings);
        if let Err(error) = result {
            let rollback = self.restore(process).err();
            return Err(match rollback {
                Some(rollback) => format!("{error}; rollback failed: {rollback}"),
                None => error,
            });
        }
        Ok(())
    }

    fn apply(
        &mut self,
        process: &dyn ProcessMemory,
        settings: &UniversalWorldSettings,
    ) -> Result<(), String> {
        apply_value(
            &mut self.time,
            process,
            add(self.lighting, offsets::lighting::__clock_time)?,
            settings.time.enabled.then_some(settings.time.value),
        )?;
        apply_value(
            &mut self.brightness,
            process,
            add(self.lighting, offsets::lighting::__brightness)?,
            settings
                .brightness
                .enabled
                .then_some(settings.brightness.value),
        )?;
        apply_value(
            &mut self.ambient,
            process,
            add(self.lighting, offsets::lighting::__ambient)?,
            settings
                .ambient
                .enabled
                .then(|| color_value(&settings.ambient.color)),
        )?;
        apply_value(
            &mut self.fog_start,
            process,
            add(self.lighting, offsets::lighting::__fog_start)?,
            settings.fog.enabled.then_some(settings.fog.start),
        )?;
        apply_value(
            &mut self.fog_end,
            process,
            add(self.lighting, offsets::lighting::__fog_end)?,
            settings.fog.enabled.then_some(settings.fog.end),
        )?;
        apply_value(
            &mut self.fog_color,
            process,
            add(self.lighting, offsets::lighting::__fog_color)?,
            settings
                .fog
                .enabled
                .then(|| color_value(&settings.fog.color)),
        )?;
        apply_value(
            &mut self.exposure,
            process,
            add(self.lighting, offsets::lighting::__exposure_compensation)?,
            settings.exposure.enabled.then_some(settings.exposure.value),
        )?;
        self.apply_sky(process, settings)
    }

    fn apply_sky(
        &mut self,
        process: &dyn ProcessMemory,
        settings: &UniversalWorldSettings,
    ) -> Result<(), String> {
        if !settings.sky.enabled {
            let mut errors = Vec::new();
            restore_string(&mut self.skybox_bk, process, &mut errors);
            restore_string(&mut self.skybox_dn, process, &mut errors);
            restore_string(&mut self.skybox_ft, process, &mut errors);
            restore_string(&mut self.skybox_lf, process, &mut errors);
            restore_string(&mut self.skybox_rt, process, &mut errors);
            restore_string(&mut self.skybox_up, process, &mut errors);
            if !errors.is_empty() {
                return Err(errors.join("; "));
            }
            self.sky = 0;
            return Ok(());
        }
        let sky = find_sky(process, self.lighting)?;
        if self.sky != 0 && self.sky != sky {
            let mut errors = Vec::new();
            restore_string(&mut self.skybox_bk, process, &mut errors);
            restore_string(&mut self.skybox_dn, process, &mut errors);
            restore_string(&mut self.skybox_ft, process, &mut errors);
            restore_string(&mut self.skybox_lf, process, &mut errors);
            restore_string(&mut self.skybox_rt, process, &mut errors);
            restore_string(&mut self.skybox_up, process, &mut errors);
            if !errors.is_empty() {
                return Err(errors.join("; "));
            }
        }
        self.sky = sky;
        apply_string(
            &mut self.skybox_bk,
            process,
            add(sky, offsets::sky::__skybox_bk)?,
            &sky_asset(&settings.sky.skybox_bk),
        )?;
        apply_string(
            &mut self.skybox_dn,
            process,
            add(sky, offsets::sky::__skybox_dn)?,
            &sky_asset(&settings.sky.skybox_dn),
        )?;
        apply_string(
            &mut self.skybox_ft,
            process,
            add(sky, offsets::sky::__skybox_ft)?,
            &sky_asset(&settings.sky.skybox_ft),
        )?;
        apply_string(
            &mut self.skybox_lf,
            process,
            add(sky, offsets::sky::__skybox_lf)?,
            &sky_asset(&settings.sky.skybox_lf),
        )?;
        apply_string(
            &mut self.skybox_rt,
            process,
            add(sky, offsets::sky::__skybox_rt)?,
            &sky_asset(&settings.sky.skybox_rt),
        )?;
        apply_string(
            &mut self.skybox_up,
            process,
            add(sky, offsets::sky::__skybox_up)?,
            &sky_asset(&settings.sky.skybox_up),
        )
    }
}

fn enabled(settings: &UniversalWorldSettings) -> bool {
    settings.time.enabled
        || settings.brightness.enabled
        || settings.ambient.enabled
        || settings.fog.enabled
        || settings.exposure.enabled
        || settings.sky.enabled
}

fn apply_value<T: Pod + Copy + PartialEq>(
    lease: &mut ValueLease<T>,
    process: &dyn ProcessMemory,
    address: usize,
    requested: Option<T>,
) -> Result<(), String> {
    if let Some(requested) = requested {
        lease.apply(process, address, requested)?;
    } else {
        lease.restore(process)?;
    }
    Ok(())
}

fn restore_value<T: Pod + Copy + PartialEq>(
    lease: &mut ValueLease<T>,
    process: &dyn ProcessMemory,
    errors: &mut Vec<String>,
) {
    if let Err(error) = lease.restore(process) {
        errors.push(error);
    }
}

fn apply_string(
    lease: &mut StringLease,
    process: &dyn ProcessMemory,
    address: usize,
    requested: &str,
) -> Result<(), String> {
    lease.ensure(process, address, requested)?;
    Ok(())
}

fn restore_string(lease: &mut StringLease, process: &dyn ProcessMemory, errors: &mut Vec<String>) {
    if let Err(error) = lease.restore(process) {
        errors.push(error);
    }
}

fn find_sky(process: &dyn ProcessMemory, lighting: usize) -> Result<usize, String> {
    let direct = add(lighting, offsets::lighting::__sky)
        .ok()
        .and_then(|address| read_value::<usize>(process, address).ok())
        .filter(|address| *address != 0)
        .filter(|address| Instance::new(process, *address).class().ok().as_deref() == Some("Sky"));
    if let Some(address) = direct {
        return Ok(address);
    }
    Instance::new(process, lighting)
        .find_class("Sky")
        .map_err(|error| error.to_string())?
        .map(|instance| instance.address)
        .ok_or_else(|| "Custom Sky requires a Sky instance under Lighting".to_string())
}

fn sky_asset(value: &str) -> String {
    format!("rbxassetid://{}", value.trim())
}

fn color_value(value: &str) -> [f32; 3] {
    let [red, green, blue, _] = parse_color(value);
    [
        f32::from(red) / 255.0,
        f32::from(green) / 255.0,
        f32::from(blue) / 255.0,
    ]
}

fn add(address: usize, offset: usize) -> Result<usize, String> {
    address
        .checked_add(offset)
        .ok_or_else(|| "Universal world control address overflowed".to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use crate::games::game_runtime::{GameModifierHost, GameRuntime};
    use crate::process::{ProcessError, ProcessIo, ProcessWrite, TargetProcess, read_value};
    use crate::settings::{
        AppSettings, UniversalFogSettings, UniversalWorldColorSettings, UniversalWorldValueSettings,
    };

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
                return Err(ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected: buffer.len(),
                });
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
                return Err(ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected: buffer.len(),
                });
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
            time: UniversalWorldValueSettings {
                enabled: true,
                value: 18.0,
            },
            brightness: UniversalWorldValueSettings {
                enabled: true,
                value: 4.0,
            },
            ambient: UniversalWorldColorSettings {
                enabled: true,
                color: "#336699".to_string(),
            },
            fog: UniversalFogSettings {
                enabled: true,
                start: 25.0,
                end: 500.0,
                color: "#102030".to_string(),
            },
            exposure: UniversalWorldValueSettings {
                enabled: true,
                value: 1.25,
            },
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
        memory.set(
            lighting + offsets::lighting::__exposure_compensation,
            0.0_f32,
        );
        WorldControls {
            lighting,
            ..Default::default()
        }
    }

    #[test]
    fn menu_path_applies_read_back_and_restores_the_original_world() {
        let mut memory = FakeMemory::new(0x1000);
        let mut runtime = crate::games::universal::Runtime::default();
        runtime.world_controls = control(&memory, __test_lighting);
        let mut app_settings = AppSettings::default();
        app_settings.universal.world = settings();

        runtime
            .update_modifiers(&mut memory, &app_settings, false, Instant::now())
            .unwrap();
        assert_eq!(
            read_value::<f32>(&memory, __test_lighting + offsets::lighting::__clock_time,).unwrap(),
            18.0
        );
        assert_eq!(
            read_value::<[f32; 3]>(&memory, __test_lighting + offsets::lighting::__ambient,)
                .unwrap(),
            [0.2, 0.4, 0.6]
        );
        assert_eq!(
            read_value::<[f32; 3]>(&memory, __test_lighting + offsets::lighting::__fog_color,)
                .unwrap(),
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
            read_value::<[f32; 3]>(&memory, __test_lighting + offsets::lighting::__fog_color,)
                .unwrap(),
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
}
