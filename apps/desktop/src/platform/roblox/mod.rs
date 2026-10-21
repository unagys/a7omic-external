#![allow(non_upper_case_globals)]

use crate::offsets;
use crate::process::{ProcessError, ProcessIo, read_value};
use crate::shared::math::{Mat3, Vec3};

const attribute_component_map: usize = 0x38;
const attribute_key_name: usize = 0x8;
const attribute_value: usize = 0x18;
const attribute_size: usize = 0x58;
const component_stride: usize = 0x10;
const attribute_lane_offsets: [usize; 4] = [0, 0x8, 0x10, 0x18];

const max_attributes_per_lane: usize = 128;
const max_attribute_component_span: usize = 0x100000;

const min_user_address: usize = 0x1000;
const max_user_address: usize = 0x0000_8000_0000_0000;

#[derive(Clone, Copy)]
pub struct Instance<'a> {
    process: &'a dyn ProcessIo,
    pub address: usize,
}

mod instance;

fn add(address: usize, offset: usize) -> Result<usize, ProcessError> {

    address.checked_add(offset).ok_or(ProcessError::AddressOverflow { base: address, offset })

}

#[cfg(test)]
#[path = "../../../tests/unit/platform/roblox/tests.rs"]
mod roblox_tests;

mod attributes;
pub(crate) use attributes::{AttributeCache, AttributeCatalog};
mod typed_attributes;
pub(crate) use typed_attributes::{AttributeValue, AttributeWriteTarget};

mod children;
pub use children::HierarchyError;

mod string;
pub use string::read_string;
