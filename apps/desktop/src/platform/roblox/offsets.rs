#![allow(dead_code)]

use std::sync::atomic::{AtomicUsize, Ordering};

#[allow(non_upper_case_globals)]
static active_version_index: AtomicUsize = AtomicUsize::new(0);

#[inline]
pub(crate) fn active_index() -> usize {

    active_version_index.load(Ordering::Acquire)

}

pub(crate) fn activate_version(index: usize) {

    assert!(
        index < SUPPORTED_VERSIONS.len(),
        "unsupported offset table index"
    );
    active_version_index.store(index, Ordering::Release);

}

pub(crate) fn active_version() -> &'static str {

    SUPPORTED_VERSIONS[active_index()]

}

include!(concat!(env!("OUT_DIR"), "/__offsets.rs"));

#[cfg(test)]
#[path = "../../../tests/unit/platform/roblox/offsets/inline_tests.rs"]
mod tests;

// offsets are maintained in the upstream repository.
