use std::time::{Duration, Instant};

use bytemuck::Pod;

use crate::offsets;
use crate::process::ProcessMemory;
use crate::services::value_lease::ValueLease;
use crate::settings::UniversalWorldSettings;
use crate::shared::render::parse_color;

const __VERIFY_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(super) struct WorldControls {
    data_model: usize,
    lighting: usize,
    time: ValueLease<f32>,
    brightness: ValueLease<f32>,
    ambient: ValueLease<[f32; 3]>,
    fog_start: ValueLease<f32>,
    fog_end: ValueLease<f32>,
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
            .is_none_or(|last| now.saturating_duration_since(last) >= __VERIFY_INTERVAL);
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
        if !errors.is_empty() {
            return Err(errors.join("; "));
        }

        self.data_model = 0;
        self.lighting = 0;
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
            add(self.lighting, offsets::lighting::CLOCK_TIME)?,
            settings.time.enabled.then_some(settings.time.value),
        )?;
        apply_value(
            &mut self.brightness,
            process,
            add(self.lighting, offsets::lighting::BRIGHTNESS)?,
            settings
                .brightness
                .enabled
                .then_some(settings.brightness.value),
        )?;
        apply_value(
            &mut self.ambient,
            process,
            add(self.lighting, offsets::lighting::AMBIENT)?,
            settings
                .ambient
                .enabled
                .then(|| color_value(&settings.ambient.color)),
        )?;
        apply_value(
            &mut self.fog_start,
            process,
            add(self.lighting, offsets::lighting::FOG_START)?,
            settings.fog.enabled.then_some(settings.fog.start),
        )?;
        apply_value(
            &mut self.fog_end,
            process,
            add(self.lighting, offsets::lighting::FOG_END)?,
            settings.fog.enabled.then_some(settings.fog.end),
        )
    }
}

fn enabled(settings: &UniversalWorldSettings) -> bool {
    settings.time.enabled
        || settings.brightness.enabled
        || settings.ambient.enabled
        || settings.fog.enabled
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
#[path = "world_controls_tests.rs"]
mod tests;
