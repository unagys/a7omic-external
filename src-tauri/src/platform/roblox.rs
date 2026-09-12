use std::collections::{HashSet, VecDeque};

use crate::offsets;
use crate::process::{ProcessError, ProcessIo, read_value};
use crate::shared::shared_math::{Mat3, Vec3};

#[path = "roblox/__attributes.rs"]
mod __attributes;
pub use __attributes::{AttributeValue, AttributeWriteTarget, Attributes};

#[path = "roblox/__children.rs"]
mod __children;
pub use __children::HierarchyError;

#[path = "roblox/__string.rs"]
mod __string;
pub use __string::read_string;

const __attribute_component_map: usize = 0x38;
const __attribute_key_name: usize = 0x8;
const __attribute_value: usize = 0x18;
const __attribute_size: usize = 0x58;
const __component_stride: usize = 0x10;
const __attribute_lane_offsets: [usize; 4] = [0, 0x8, 0x10, 0x18];
const __max_attributes_per_lane: usize = 128;
const __max_attribute_component_span: usize = 0x100000;
const __min_user_address: usize = 0x1000;
const __max_user_address: usize = 0x0000_8000_0000_0000;

#[derive(Clone, Copy)]
pub struct Instance<'a> {
    process: &'a dyn ProcessIo,
    pub address: usize,
}

impl<'a> Instance<'a> {
    pub fn new(process: &'a dyn ProcessIo, address: usize) -> Self {
        Self { process, address }
    }

    pub fn name(&self) -> Result<String, ProcessError> {
        let container: usize = read_value(
            self.process,
            add(self.address, offsets::instance::__name_container)?,
        )?;
        if container == 0 {
            return Ok(String::new());
        }
        read_string(self.process, add(container, offsets::instance::__name)?)
    }

    pub fn class(&self) -> Result<String, ProcessError> {
        let descriptor: usize = read_value(
            self.process,
            self.address + offsets::instance::__class_descriptor,
        )?;
        if descriptor == 0 {
            return Ok(String::new());
        }
        let name: usize = read_value(
            self.process,
            add(descriptor, offsets::instance::__class_name)?,
        )?;
        if name == 0 {
            return Ok(String::new());
        }
        read_string(self.process, name)
    }

    pub fn children(&self) -> Result<Vec<Self>, ProcessError> {
        if self.address == 0 {
            return Ok(Vec::new());
        }
        let list: usize = read_value(
            self.process,
            self.address + offsets::instance::__children_start,
        )?;
        if list == 0 {
            return Ok(Vec::new());
        }
        let start: usize = read_value(self.process, list)?;
        let end: usize = read_value(self.process, list + offsets::instance::__children_end)?;
        if start == 0 || end < start {
            return Ok(Vec::new());
        }

        let count = ((end - start) / 0x10).min(4096);
        let mut children = Vec::with_capacity(count);
        for index in 0..count {
            let address: usize = read_value(self.process, start + index * 0x10)?;
            if address != 0 {
                children.push(Self::new(self.process, address));
            }
        }
        Ok(children)
    }

    pub fn find_child(&self, name: &str) -> Result<Option<Self>, ProcessError> {
        self.find_child_by(|child| child.name().map(|child_name| child_name == name))
    }

    pub fn find_class(&self, class: &str) -> Result<Option<Self>, ProcessError> {
        self.find_child_by(|child| child.class().map(|child_class| child_class == class))
    }

    fn find_child_by(
        &self,
        predicate: impl Fn(&Self) -> Result<bool, ProcessError>,
    ) -> Result<Option<Self>, ProcessError> {
        for child in self.children()? {
            if predicate(&child)? {
                return Ok(Some(child));
            }
        }
        Ok(None)
    }

    pub fn parent(&self) -> Result<Option<Self>, ProcessError> {
        let address = read_value(self.process, self.address + offsets::instance::__parent)?;
        Ok((address != 0).then(|| Self::new(self.process, address)))
    }

    pub fn model(&self) -> Result<Option<Self>, ProcessError> {
        let address = read_value(
            self.process,
            self.address + offsets::player::__model_instance,
        )?;
        Ok((address != 0).then(|| Self::new(self.process, address)))
    }

    pub fn primary_part(&self) -> Result<Option<Self>, ProcessError> {
        let address = read_value(
            self.process,
            add(self.address, offsets::model::__primary_part)?,
        )?;
        Ok((address != 0).then(|| Self::new(self.process, address)))
    }

    pub fn position(&self) -> Result<Option<Vec3>, ProcessError> {
        self.primitive_value(offsets::primitive::__position)
    }

    pub fn primitive(&self) -> Result<Option<usize>, ProcessError> {
        let primitive: usize =
            read_value(self.process, self.address + offsets::base_part::__primitive)?;
        Ok((primitive != 0).then_some(primitive))
    }

    fn primitive_value<T: bytemuck::Pod>(&self, offset: usize) -> Result<Option<T>, ProcessError> {
        let Some(primitive) = self.primitive()? else {
            return Ok(None);
        };
        read_value(self.process, primitive + offset).map(Some)
    }

    #[allow(dead_code)]
    pub fn rotation(&self) -> Result<Option<Mat3>, ProcessError> {
        self.primitive_value(offsets::primitive::__rotation)
    }

    pub fn velocity(&self) -> Result<Option<Vec3>, ProcessError> {
        self.primitive_value(offsets::primitive::__assembly_linear_velocity)
    }

    #[allow(dead_code)]
    pub fn size(&self) -> Result<Option<Vec3>, ProcessError> {
        self.primitive_value(offsets::primitive::__size)
    }

    pub fn transparency(&self) -> Result<f32, ProcessError> {
        read_value(
            self.process,
            self.address + offsets::base_part::__transparency,
        )
    }

    pub fn attribute_bool(&self, name: &str) -> Result<Option<bool>, ProcessError> {
        let Some(address) = self.find_attribute(name)? else {
            return Ok(None);
        };
        read_value::<u8>(self.process, add(address, __attribute_value)?).map(|value| match value {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        })
    }

    pub fn attribute_string(&self, name: &str) -> Result<Option<String>, ProcessError> {
        let Some(address) = self.find_attribute(name)? else {
            return Ok(None);
        };
        read_string(self.process, add(address, __attribute_value)?).map(Some)
    }

    pub fn attribute_bool_string(
        &self,
        bool_name: &str,
        string_name: &str,
    ) -> Result<(Option<bool>, Option<String>), ProcessError> {
        let mut bool_value = None;
        let mut string_value = None;
        for address in self.attribute_addresses()? {
            let key: usize = read_value(self.process, address)?;
            let Some(key_name) = key.checked_add(__attribute_key_name) else {
                continue;
            };
            let Ok(name) = read_string(self.process, key_name) else {
                continue;
            };
            if name == bool_name {
                bool_value = match read_value::<u8>(self.process, add(address, __attribute_value)?)?
                {
                    0 => Some(false),
                    1 => Some(true),
                    _ => None,
                };
            } else if name == string_name {
                string_value = Some(read_string(self.process, add(address, __attribute_value)?)?);
            }
            if bool_value.is_some() && string_value.is_some() {
                break;
            }
        }
        Ok((bool_value, string_value))
    }

    pub fn typed_attributes(&self) -> Result<Option<Attributes>, ProcessError> {
        __attributes::read(self.process, self.address)
    }

    pub fn typed_attribute(&self, name: &str) -> Result<Option<AttributeValue>, ProcessError> {
        __attributes::read_one(self.process, self.address, name)
    }

    pub fn attribute_write_target(
        &self,
        name: &str,
    ) -> Result<Option<AttributeWriteTarget>, ProcessError> {
        __attributes::write_target(self.process, self.address, name)
    }

    pub fn attribute_number(&self, name: &str) -> Result<Option<f64>, ProcessError> {
        let Some(address) = self.find_attribute(name)? else {
            return Ok(None);
        };
        read_value(self.process, add(address, __attribute_value)?).map(Some)
    }

    pub fn attribute_names(&self) -> Result<Vec<String>, ProcessError> {
        let mut names = Vec::new();
        for address in self.attribute_addresses()? {
            let key: usize = read_value(self.process, address)?;
            if key == 0 {
                continue;
            }
            let Ok(key_name) = add(key, __attribute_key_name) else {
                continue;
            };
            if let Ok(name) = read_string(self.process, key_name)
                && !name.is_empty()
                && !names.contains(&name)
            {
                names.push(name);
            }
        }
        Ok(names)
    }

    #[allow(dead_code)]
    pub fn descendants(
        &self,
        max_nodes: usize,
        max_depth: u16,
    ) -> Result<Vec<(Self, u16)>, ProcessError> {
        let mut found = Vec::new();
        let mut queue = VecDeque::from([(*self, 0_u16)]);
        let mut seen = HashSet::new();
        while let Some((current, depth)) = queue.pop_front() {
            if !seen.insert(current.address) {
                continue;
            }
            found.push((current, depth));
            if found.len() >= max_nodes || depth >= max_depth {
                continue;
            }
            for child in current.children()? {
                queue.push_back((child, depth + 1));
            }
        }
        Ok(found)
    }

    fn find_attribute(&self, name: &str) -> Result<Option<usize>, ProcessError> {
        for address in self.attribute_addresses()? {
            let key: usize = read_value(self.process, address)?;
            let Some(key_name) = key.checked_add(__attribute_key_name) else {
                continue;
            };
            if key != 0 && read_string(self.process, key_name).ok().as_deref() == Some(name) {
                return Ok(Some(address));
            }
        }
        Ok(None)
    }

    fn attribute_addresses(&self) -> Result<Vec<usize>, ProcessError> {
        let component: usize =
            read_value(self.process, add(self.address, __attribute_component_map)?)?;
        if component == 0 {
            return Ok(Vec::new());
        }
        let start: usize = read_value(self.process, component)?;
        let end: usize = read_value(self.process, add(component, 0x8)?)?;
        let Some(span) = end.checked_sub(start) else {
            return Ok(Vec::new());
        };
        if start == 0 || span == 0 || span > __max_attribute_component_span {
            return Ok(Vec::new());
        }

        let mut attributes = Vec::new();
        for component_offset in (0..span).step_by(__component_stride) {
            let Some(component_address) = start.checked_add(component_offset) else {
                continue;
            };
            let Ok(entry) = read_value::<usize>(self.process, component_address) else {
                continue;
            };
            if entry == 0 {
                continue;
            }
            let vector_start = read_value::<usize>(self.process, entry).ok();
            let vector_end = entry
                .checked_add(0x8)
                .and_then(|address| read_value::<usize>(self.process, address).ok());
            let vector_count = vector_start.zip(vector_end).and_then(|(start, end)| {
                let span = end.checked_sub(start)?;
                (plausible_user_address(start)
                    && plausible_user_address(end)
                    && span % __attribute_size == 0)
                    .then_some(span / __attribute_size)
                    .filter(|count| (1..=__max_attributes_per_lane).contains(count))
            });
            if let (Some(listing), Some(count)) = (vector_start, vector_count) {
                self.extend_attribute_addresses(listing, count, &mut attributes);
                continue;
            }
            for lane_offset in __attribute_lane_offsets {
                let Some(lane_address) = entry.checked_add(lane_offset) else {
                    continue;
                };
                let Ok(listing) = read_value::<usize>(self.process, lane_address) else {
                    continue;
                };
                if plausible_user_address(listing) {
                    self.extend_attribute_addresses(
                        listing,
                        __max_attributes_per_lane,
                        &mut attributes,
                    );
                }
            }
        }
        attributes.sort_unstable();
        attributes.dedup();
        Ok(attributes)
    }

    fn extend_attribute_addresses(
        &self,
        listing: usize,
        count: usize,
        attributes: &mut Vec<usize>,
    ) {
        for index in 0..count {
            let Some(address) = listing.checked_add(index * __attribute_size) else {
                break;
            };
            if read_value::<usize>(self.process, address).is_ok_and(|key| key != 0) {
                attributes.push(address);
            }
        }
    }
}

fn plausible_user_address(address: usize) -> bool {
    (__min_user_address..__max_user_address).contains(&address)
}

fn add(address: usize, offset: usize) -> Result<usize, ProcessError> {
    address
        .checked_add(offset)
        .ok_or(ProcessError::InvalidString)
}

#[cfg(test)]
#[path = "roblox_tests.rs"]
mod roblox_tests;
