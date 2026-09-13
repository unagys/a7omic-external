#[allow(dead_code)]
pub(crate) mod visual_plan {
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ViolenceDistrictVisualSettings {
    pub full_bright: bool,
    pub no_fog: bool,
    pub no_blur: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ViolenceDistrictVisualOverrides {
    pub brightness: Option<f32>,
    pub ambient: Option<[f32; 3]>,
    pub outdoor_ambient: Option<[f32; 3]>,
    pub global_shadows: Option<u8>,
    pub exposure: Option<f32>,
    pub fog_start: Option<f32>,
    pub fog_end: Option<f32>,
    pub atmosphere_density: Option<f32>,
    pub disable_blur: bool,
    pub disable_depth_of_field: bool,
    pub disable_color_correction: bool,
}

pub(crate) fn settings_from_app(
    settings: &crate::settings::AppSettings,
) -> ViolenceDistrictVisualSettings {
    let visuals = &settings.violence_district.visuals;
    ViolenceDistrictVisualSettings {
        full_bright: visuals.full_bright,
        no_fog: visuals.no_fog,
        no_blur: visuals.no_blur,
    }
}

pub(crate) fn visual_overrides(
    settings: ViolenceDistrictVisualSettings,
) -> ViolenceDistrictVisualOverrides {
    ViolenceDistrictVisualOverrides {
        brightness: settings.full_bright.then_some(3.0),
        ambient: settings.full_bright.then_some([1.0, 1.0, 1.0]),
        outdoor_ambient: settings.full_bright.then_some([1.0, 1.0, 1.0]),
        global_shadows: settings.full_bright.then_some(0),
        exposure: settings.full_bright.then_some(0.0),
        fog_start: settings.no_fog.then_some(0.0),
        fog_end: settings.no_fog.then_some(100_000.0),
        atmosphere_density: settings.no_fog.then_some(0.0),
        disable_blur: settings.no_blur,
        disable_depth_of_field: settings.no_blur,
        disable_color_correction: settings.full_bright,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_settings_feed_each_visual_toggle_independently() {
        let mut settings = crate::settings::AppSettings::default();
        settings.violence_district.visuals.full_bright = true;
        settings.violence_district.visuals.no_blur = true;

        assert_eq!(
            settings_from_app(&settings),
            ViolenceDistrictVisualSettings {
                full_bright: true,
                no_fog: false,
                no_blur: true,
            }
        );
    }

    #[test]
    fn disabled_visuals_request_no_mutations() {
        assert_eq!(
            visual_overrides(ViolenceDistrictVisualSettings::default()),
            ViolenceDistrictVisualOverrides::default()
        );
    }

    #[test]
    fn full_bright_has_a_complete_lighting_contract() {
        let overrides = visual_overrides(ViolenceDistrictVisualSettings {
            full_bright: true,
            ..Default::default()
        });

        assert_eq!(overrides.brightness, Some(3.0));
        assert_eq!(overrides.ambient, Some([1.0, 1.0, 1.0]));
        assert_eq!(overrides.outdoor_ambient, Some([1.0, 1.0, 1.0]));
        assert_eq!(overrides.global_shadows, Some(0));
        assert_eq!(overrides.exposure, Some(0.0));
        assert!(overrides.disable_color_correction);
    }

    #[test]
    fn no_fog_covers_legacy_fog_and_atmosphere() {
        let overrides = visual_overrides(ViolenceDistrictVisualSettings {
            no_fog: true,
            ..Default::default()
        });

        assert_eq!(overrides.fog_start, Some(0.0));
        assert_eq!(overrides.fog_end, Some(100_000.0));
        assert_eq!(overrides.atmosphere_density, Some(0.0));
    }

    #[test]
    fn no_blur_disables_blur_and_depth_of_field() {
        let overrides = visual_overrides(ViolenceDistrictVisualSettings {
            no_blur: true,
            ..Default::default()
        });

        assert!(overrides.disable_blur);
        assert!(overrides.disable_depth_of_field);
        assert!(!overrides.disable_color_correction);
    }
}

}

#[allow(dead_code)]
pub(crate) mod visuals {
use std::collections::HashMap;

use bytemuck::Pod;

use crate::offsets;
use crate::process::ProcessMemory;
use crate::sdk::Instance;
use crate::services::value_lease::ValueLease;

use super::visual_plan::{
    ViolenceDistrictVisualOverrides, ViolenceDistrictVisualSettings, visual_overrides,
};

mod __visual_effects {
use std::collections::HashMap;

use crate::offsets;
use crate::process::{ProcessMemory, read_value};
use crate::sdk::Instance;
use crate::services::value_lease::ValueLease;

use super::super::visual_plan::ViolenceDistrictVisualOverrides;

#[derive(Clone, Copy, Eq, PartialEq)]
struct Effect {
    address: usize,
    owner: Owner,
    class: &'static str,
    offset: usize,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Owner {
    Lighting {
        data_model: usize,
        lighting: usize,
    },
    Camera {
        workspace: usize,
        camera: usize,
    },
}

struct Lease {
    effect: Effect,
    value: ValueLease<u8>,
}

#[derive(Default)]
pub(super) struct Effects {
    leases: HashMap<usize, Lease>,
}

impl Effects {
    pub(super) fn update(
        &mut self,
        process: &dyn ProcessMemory,
        data_model: usize,
        overrides: ViolenceDistrictVisualOverrides,
    ) -> Result<(), String> {

        let effects = discover(process, data_model, overrides)?;
        for lease in self.leases.values_mut() {
            if !effects.contains(&lease.effect) {
                lease.restore(process)?;
            }
        }
        self.leases.retain(|_, lease| lease.value.active());
        for effect in effects {
            if !effect.valid(process)? {
                return Err("visual effect owner changed before application".to_string());
            }
            let lease = self.leases.entry(effect.address).or_insert_with(|| Lease {
                effect,
                value: ValueLease::default(),
            });
            lease
                .value
                .ensure(process, super::add(effect.address, effect.offset)?, 0)?;
        }
        Ok(())

    }

    pub(super) fn restore(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {

        let mut errors = Vec::new();
        for lease in self.leases.values_mut() {
            if let Err(error) = lease.restore(process) {
                errors.push(error);
            }
        }
        self.leases.retain(|_, lease| lease.value.active());
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }

    }
}

impl Effect {
    fn valid(self, process: &dyn ProcessMemory) -> Result<bool, String> {

        let effect = Instance::new(process, self.address);
        Ok(
            effect.class().map_err(|error| error.to_string())? == self.class
                && effect
                    .parent()
                    .map_err(|error| error.to_string())?
                    .is_some_and(|parent| parent.address == self.owner.address())
                && self.owner.valid(process)?,
        )

    }
}

impl Owner {
    fn address(self) -> usize {

        match self {
            Self::Lighting { lighting, .. } => lighting,
            Self::Camera { camera, .. } => camera,
        }

    }

    fn valid(self, process: &dyn ProcessMemory) -> Result<bool, String> {

        match self {
            Self::Lighting {
                data_model,
                lighting,
            } => {
                let lighting = Instance::new(process, lighting);
                Ok(lighting.class().map_err(|error| error.to_string())? == "Lighting"
                    && lighting
                        .parent()
                        .map_err(|error| error.to_string())?
                        .is_some_and(|parent| parent.address == data_model))
            }
            Self::Camera { workspace, camera } => {
                let camera = Instance::new(process, camera);
                Ok(camera.class().map_err(|error| error.to_string())? == "Camera"
                    && camera
                        .parent()
                        .map_err(|error| error.to_string())?
                        .is_some_and(|parent| parent.address == workspace)
                    && read_value::<usize>(
                        process,
                        super::add(workspace, offsets::workspace::__current_camera)?,
                    )
                    .map_err(|error| error.to_string())?
                        == camera.address)
            }
        }

    }
}

impl Lease {
    fn restore(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {

        if self.effect.valid(process)? {
            self.value.restore_if_value(process, 0)?;
        } else {
            // detached or replaced objects no longer own this lease.
            self.value.commit();
        }
        Ok(())

    }
}

fn discover(
    process: &dyn ProcessMemory,
    data_model: usize,
    overrides: ViolenceDistrictVisualOverrides,
) -> Result<Vec<Effect>, String> {

    let mut effects = Vec::new();
    if !overrides.disable_blur
        && !overrides.disable_depth_of_field
        && !overrides.disable_color_correction
    {
        return Ok(effects);
    }
    let root = Instance::new(process, data_model);
    if let Some(lighting) = root
        .find_class("Lighting")
        .map_err(|error| error.to_string())?
    {
        for child in lighting.children().map_err(|error| error.to_string())? {
            let (class, offset) = match child.class().map_err(|error| error.to_string())?.as_str() {
                "BlurEffect" if overrides.disable_blur => {
                    ("BlurEffect", offsets::blur_effect::__enabled)
                }
                "DepthOfFieldEffect" if overrides.disable_depth_of_field => (
                    "DepthOfFieldEffect",
                    offsets::depth_of_field_effect::__enabled,
                ),
                "ColorCorrectionEffect" if overrides.disable_color_correction => (
                    "ColorCorrectionEffect",
                    offsets::color_correction_effect::__enabled,
                ),
                _ => continue,
            };
            effects.push(Effect {
                address: child.address,
                owner: Owner::Lighting {
                    data_model,
                    lighting: lighting.address,
                },
                class,
                offset,
            });
        }
    }
    let Some(workspace) = root
        .find_class("Workspace")
        .map_err(|error| error.to_string())?
    else {
        return Ok(effects);
    };
    let address = super::add(workspace.address, offsets::workspace::__current_camera)?;
    let current: usize = read_value(process, address).map_err(|error| error.to_string())?;
    if current == 0 {
        return Ok(effects);
    }
    let camera = Instance::new(process, current);
    if camera.class().map_err(|error| error.to_string())? != "Camera"
        || camera
            .parent()
            .map_err(|error| error.to_string())?
            .is_none_or(|parent| parent.address != workspace.address)
    {
        return Err("visual camera identity is unavailable".to_string());
    }
    for child in camera.children().map_err(|error| error.to_string())? {
        let (class, offset) = match child.class().map_err(|error| error.to_string())?.as_str() {
            "BlurEffect" if overrides.disable_blur => ("BlurEffect", offsets::blur_effect::__enabled),
            "DepthOfFieldEffect" if overrides.disable_depth_of_field => (
                "DepthOfFieldEffect",
                offsets::depth_of_field_effect::__enabled,
            ),
            "ColorCorrectionEffect" if overrides.disable_color_correction => (
                "ColorCorrectionEffect",
                offsets::color_correction_effect::__enabled,
            ),
            _ => continue,
        };
        effects.push(Effect {
            address: child.address,
            owner: Owner::Camera {
                workspace: workspace.address,
                camera: current,
            },
            class,
            offset,
        });
    }
    Ok(effects)

}

#[cfg(test)]
mod tests {
use std::sync::Mutex;

use bytemuck::{Pod, bytes_of};

use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value};

use super::*;

struct Memory {
    bytes: Mutex<Vec<u8>>,
    writes: Mutex<usize>,
}

impl Default for Memory {
    fn default() -> Self {

        Self {
            bytes: Mutex::new(vec![0; 0x10_000]),
            writes: Mutex::new(0),
        }

    }
}

impl Memory {
    fn set<T: Pod>(&self, address: usize, value: T) {

        let value = bytes_of(&value);
        self.bytes.lock().unwrap()[address..address + value.len()].copy_from_slice(value);

    }

    fn text(&self, address: usize, value: &str) {

        self.bytes.lock().unwrap()[address..address + value.len()]
            .copy_from_slice(value.as_bytes());
        self.set(
            address + offsets::misc::__string_length,
            value.len() as u64,
        );

    }

    fn class(&self, address: usize, value: &str) {

        let descriptor = address + 0x400;
        let name = address + 0x600;
        self.set(
            address + offsets::instance::__class_descriptor,
            descriptor,
        );
        self.set(descriptor + offsets::instance::__class_name, name);
        self.text(name, value);

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        buffer.copy_from_slice(&self.bytes.lock().unwrap()[address..address + buffer.len()]);
        Ok(())

    }
}

impl ProcessWrite for Memory {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

        self.bytes.lock().unwrap()[address..address + buffer.len()].copy_from_slice(buffer);
        *self.writes.lock().unwrap() += 1;
        Ok(())

    }
}

fn lighting_effect(memory: &Memory) -> (Effect, usize) {

    let data_model = 0x1000;
    let lighting = 0x3000;
    let address = 0x5000;
    memory.class(lighting, "Lighting");
    memory.class(address, "BlurEffect");
    memory.set(lighting + offsets::instance::__parent, data_model);
    memory.set(address + offsets::instance::__parent, lighting);
    (
        Effect {
            address,
            owner: Owner::Lighting {
                data_model,
                lighting,
            },
            class: "BlurEffect",
            offset: offsets::blur_effect::__enabled,
        },
        address + offsets::blur_effect::__enabled,
    )

}

#[test]
fn detached_or_reused_lighting_effect_is_not_restored() {

    let memory = Memory::default();
    let (effect, enabled) = lighting_effect(&memory);
    memory.set(enabled, 1_u8);
    let mut lease = Lease {
        effect,
        value: ValueLease::default(),
    };
    lease.value.ensure(&memory, enabled, 0).unwrap();
    let writes = *memory.writes.lock().unwrap();

    memory.class(effect.address, "Part");
    lease.restore(&memory).unwrap();

    assert_eq!(read_value::<u8>(&memory, enabled).unwrap(), 0);
    assert_eq!(*memory.writes.lock().unwrap(), writes);
    assert!(!lease.value.active());

}

#[test]
fn newer_game_effect_value_wins_during_restore() {

    let memory = Memory::default();
    let (effect, enabled) = lighting_effect(&memory);
    memory.set(enabled, 1_u8);
    let mut lease = Lease {
        effect,
        value: ValueLease::default(),
    };
    lease.value.ensure(&memory, enabled, 0).unwrap();
    memory.set(enabled, 1_u8);
    let writes = *memory.writes.lock().unwrap();

    lease.restore(&memory).unwrap();

    assert_eq!(read_value::<u8>(&memory, enabled).unwrap(), 1);
    assert_eq!(*memory.writes.lock().unwrap(), writes);
    assert!(!lease.value.active());

}

}
}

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
    effects: __visual_effects::Effects,
}

struct VisualAddresses {
    lighting: usize,
    atmospheres: Vec<usize>,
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
        if let Err(error) = self
            .apply(process, &addresses, overrides)
            .and_then(|_| self.effects.update(process, data_model, overrides))
        {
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
        if let Err(error) = self.effects.restore(process) {
            errors.push(error);
        }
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
            add(addresses.lighting, offsets::lighting::__brightness)?,
            overrides.brightness,
        )?;
        apply_value(
            &mut self.ambient,
            process,
            add(addresses.lighting, offsets::lighting::__ambient)?,
            overrides.ambient,
        )?;
        apply_value(
            &mut self.outdoor_ambient,
            process,
            add(addresses.lighting, offsets::lighting::__outdoor_ambient)?,
            overrides.outdoor_ambient,
        )?;
        apply_value(
            &mut self.global_shadows,
            process,
            add(addresses.lighting, offsets::lighting::__global_shadows)?,
            overrides.global_shadows,
        )?;
        apply_value(
            &mut self.exposure,
            process,
            add(addresses.lighting, offsets::lighting::__exposure_compensation)?,
            overrides.exposure,
        )?;
        apply_value(
            &mut self.fog_start,
            process,
            add(addresses.lighting, offsets::lighting::__fog_start)?,
            overrides.fog_start,
        )?;
        apply_value(
            &mut self.fog_end,
            process,
            add(addresses.lighting, offsets::lighting::__fog_end)?,
            overrides.fog_end,
        )?;
        apply_values(
            &mut self.atmosphere_density,
            process,
            &addresses.atmospheres,
            offsets::atmosphere::__density,
            overrides.atmosphere_density,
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
    };
    for effect in lighting.children().map_err(|error| error.to_string())? {
        match effect.class().map_err(|error| error.to_string())?.as_str() {
            "Atmosphere" => addresses.atmospheres.push(effect.address),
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

}
