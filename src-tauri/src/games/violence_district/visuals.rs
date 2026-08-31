use std::collections::HashMap;

use bytemuck::Pod;

use crate::offsets;
use crate::process::ProcessMemory;
use crate::sdk::Instance;
use crate::services::value_lease::ValueLease;

use super::visual_plan::{
    ViolenceDistrictVisualOverrides, ViolenceDistrictVisualSettings, visual_overrides,
};

#[derive(Default)]
pub(crate) struct ViolenceDistrictVisuals {
    brightness: ValueLease<f32>,
    ambient: ValueLease<[f32; 3]>,
    outdoor_ambient: ValueLease<[f32; 3]>,
    global_shadows: ValueLease<u8>,
    exposure: ValueLease<f32>,
    fog_start: ValueLease<f32>,
    fog_end: ValueLease<f32>,
    atmosphere_density: HashMap<usize, ValueLease<f32>>,
    blur_enabled: HashMap<usize, ValueLease<u8>>,
    depth_of_field_enabled: HashMap<usize, ValueLease<u8>>,
}

struct VisualAddresses {
    lighting: usize,
    atmospheres: Vec<usize>,
    blurs: Vec<usize>,
    depth_of_fields: Vec<usize>,
}

impl ViolenceDistrictVisuals {
    pub(crate) fn update(
        &mut self,
        process: &dyn ProcessMemory,
        data_model: usize,
        settings: ViolenceDistrictVisualSettings,
    ) -> Result<(), String> {
        let addresses = discover(process, data_model)?;
        let overrides = visual_overrides(settings);
        if let Err(error) = self.apply(process, &addresses, overrides) {
            let restore_error = self.restore(process).err();
            return Err(match restore_error {
                Some(restore_error) => format!(
                    "violence district visuals failed: {error}; rollback failed: {restore_error}"
                ),
                None => format!("violence district visuals failed: {error}"),
            });
        }
        Ok(())
    }

    pub(crate) fn restore(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {
        let mut errors = Vec::new();
        restore_value(&mut self.brightness, process, &mut errors);
        restore_value(&mut self.ambient, process, &mut errors);
        restore_value(&mut self.outdoor_ambient, process, &mut errors);
        restore_value(&mut self.global_shadows, process, &mut errors);
        restore_value(&mut self.exposure, process, &mut errors);
        restore_value(&mut self.fog_start, process, &mut errors);
        restore_value(&mut self.fog_end, process, &mut errors);
        restore_values(&mut self.atmosphere_density, process, &mut errors);
        restore_values(&mut self.blur_enabled, process, &mut errors);
        restore_values(&mut self.depth_of_field_enabled, process, &mut errors);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    fn apply(
        &mut self,
        process: &dyn ProcessMemory,
        addresses: &VisualAddresses,
        overrides: ViolenceDistrictVisualOverrides,
    ) -> Result<(), String> {
        apply_value(
            &mut self.brightness,
            process,
            add(addresses.lighting, offsets::lighting::BRIGHTNESS)?,
            overrides.brightness,
        )?;
        apply_value(
            &mut self.ambient,
            process,
            add(addresses.lighting, offsets::lighting::AMBIENT)?,
            overrides.ambient,
        )?;
        apply_value(
            &mut self.outdoor_ambient,
            process,
            add(addresses.lighting, offsets::lighting::OUTDOOR_AMBIENT)?,
            overrides.outdoor_ambient,
        )?;
        apply_value(
            &mut self.global_shadows,
            process,
            add(addresses.lighting, offsets::lighting::GLOBAL_SHADOWS)?,
            overrides.global_shadows,
        )?;
        apply_value(
            &mut self.exposure,
            process,
            add(addresses.lighting, offsets::lighting::EXPOSURE_COMPENSATION)?,
            overrides.exposure,
        )?;
        apply_value(
            &mut self.fog_start,
            process,
            add(addresses.lighting, offsets::lighting::FOG_START)?,
            overrides.fog_start,
        )?;
        apply_value(
            &mut self.fog_end,
            process,
            add(addresses.lighting, offsets::lighting::FOG_END)?,
            overrides.fog_end,
        )?;
        apply_values(
            &mut self.atmosphere_density,
            process,
            &addresses.atmospheres,
            offsets::atmosphere::DENSITY,
            overrides.atmosphere_density,
        )?;
        apply_values(
            &mut self.blur_enabled,
            process,
            &addresses.blurs,
            offsets::blur_effect::ENABLED,
            overrides.disable_blur.then_some(0),
        )?;
        apply_values(
            &mut self.depth_of_field_enabled,
            process,
            &addresses.depth_of_fields,
            offsets::depth_of_field_effect::ENABLED,
            overrides.disable_depth_of_field.then_some(0),
        )?;
        Ok(())
    }
}

fn discover(process: &dyn ProcessMemory, data_model: usize) -> Result<VisualAddresses, String> {
    if data_model == 0 {
        return Err("violence district visuals require a valid data model".to_string());
    }
    let data_model = Instance::new(process, data_model);
    let lighting = data_model
        .find_class("Lighting")
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "violence district visuals could not find Lighting".to_string())?;
    let mut addresses = VisualAddresses {
        lighting: lighting.address,
        atmospheres: Vec::new(),
        blurs: Vec::new(),
        depth_of_fields: Vec::new(),
    };
    for effect in lighting.children().map_err(|error| error.to_string())? {
        match effect.class().map_err(|error| error.to_string())?.as_str() {
            "Atmosphere" => addresses.atmospheres.push(effect.address),
            "BlurEffect" => addresses.blurs.push(effect.address),
            "DepthOfFieldEffect" => addresses.depth_of_fields.push(effect.address),
            _ => {}
        }
    }
    Ok(addresses)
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

fn apply_values<T: Pod + Copy + PartialEq>(
    leases: &mut HashMap<usize, ValueLease<T>>,
    process: &dyn ProcessMemory,
    instances: &[usize],
    offset: usize,
    requested: Option<T>,
) -> Result<(), String> {
    let active = instances
        .iter()
        .copied()
        .collect::<std::collections::HashSet<_>>();
    for (instance, lease) in leases.iter_mut() {
        if !active.contains(instance) {
            lease.restore(process)?;
        }
    }
    leases.retain(|instance, lease| active.contains(instance) || lease.active());
    if let Some(requested) = requested {
        for instance in instances {
            let address = add(*instance, offset)?;
            leases
                .entry(*instance)
                .or_default()
                .apply(process, address, requested)?;
        }
    } else {
        for lease in leases.values_mut() {
            lease.restore(process)?;
        }
        leases.retain(|_, lease| lease.active());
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

fn restore_values<T: Pod + Copy + PartialEq>(
    leases: &mut HashMap<usize, ValueLease<T>>,
    process: &dyn ProcessMemory,
    errors: &mut Vec<String>,
) {
    for lease in leases.values_mut() {
        restore_value(lease, process, errors);
    }
    leases.retain(|_, lease| lease.active());
}

fn add(address: usize, offset: usize) -> Result<usize, String> {
    address
        .checked_add(offset)
        .ok_or_else(|| "violence district visual address overflowed".to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value};

    use super::*;

    struct FakeMemory(Mutex<Vec<u8>>);

    impl FakeMemory {
        fn new(values: [f32; 2]) -> Self {
            Self(Mutex::new(bytemuck::cast_slice(&values).to_vec()))
        }
    }

    impl ProcessIo for FakeMemory {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            let bytes = self.0.lock().unwrap();
            let source = bytes.get(address..address + buffer.len()).ok_or(
                ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected: buffer.len(),
                },
            )?;
            buffer.copy_from_slice(source);
            Ok(())
        }
    }

    impl ProcessWrite for FakeMemory {
        fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {
            let mut bytes = self.0.lock().unwrap();
            let expected = buffer.len();
            let target = bytes.get_mut(address..address + expected).ok_or(
                ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected,
                },
            )?;
            target.copy_from_slice(buffer);
            Ok(())
        }
    }

    #[test]
    fn removed_effect_restores_its_original_value() {
        let memory = FakeMemory::new([0.25, 0.75]);
        let mut leases = HashMap::new();

        apply_values(&mut leases, &memory, &[0, 4], 0, Some(0.0_f32)).unwrap();
        apply_values(&mut leases, &memory, &[0], 0, Some(0.0_f32)).unwrap();

        assert_eq!(read_value::<f32>(&memory, 4).unwrap(), 0.75);
        assert!(!leases.contains_key(&4));
    }
}
