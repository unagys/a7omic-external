#![allow(dead_code)]

include!(concat!(env!("OUT_DIR"), "/__offsets.rs"));

pub mod linear_velocity {
    pub const __vector_velocity: usize = 0x244;
}

pub mod ui_gradient {
    pub const __offset: usize = 0x140;
}

// offsets are maintained in the upstream repository.
