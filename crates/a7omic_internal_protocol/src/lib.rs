#![no_std]
#![expect(non_upper_case_globals, reason = "project constants use snake_case")]

pub const abi_version: u32 = 1;
pub const ok: u32 = 0;
pub const bad_abi: u32 = 1;
pub const busy: u32 = 2;
pub const stale_session: u32 = 3;
pub const failed: u32 = 4;

pub const stopped: u32 = 0;
pub const running: u32 = 1;
pub const faulted: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartReply {
    pub code: u32,
    pub reserved: u32,
    pub session: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuntimeStatus {
    pub abi_version: u32,
    pub size: u32,
    pub process_id: u32,
    pub state: u32,
    pub session: u64,
    pub game_features_available: u32,
    pub error: u32,
}

pub type AbiFn = unsafe extern "system" fn() -> u32;
pub type StartFn = unsafe extern "system" fn(u32) -> StartReply;
pub type StatusFn = unsafe extern "system" fn() -> RuntimeStatus;
pub type StopFn = unsafe extern "system" fn(u64) -> u32;

const _: () = assert!(core::mem::size_of::<StartReply>() == 16);
const _: () = assert!(core::mem::size_of::<RuntimeStatus>() == 32);
