#![allow(dead_code)]

use std::sync::atomic::{AtomicUsize, Ordering};

static __ACTIVE_VERSION: AtomicUsize = AtomicUsize::new(0);

#[inline]
pub(crate) fn active_index() -> usize {
    __ACTIVE_VERSION.load(Ordering::Acquire)
}

pub(crate) fn activate_version(index: usize) {
    assert!(
        index < SUPPORTED_VERSIONS.len(),
        "unsupported offset table index"
    );
    __ACTIVE_VERSION.store(index, Ordering::Release);
}

pub(crate) fn active_version() -> &'static str {
    SUPPORTED_VERSIONS[active_index()]
}

include!(concat!(env!("OUT_DIR"), "/__offsets.rs"));

pub mod linear_velocity {
    pub const VECTOR_VELOCITY: usize = 0x244;
}

pub mod ui_gradient {
    pub const OFFSET: usize = 0x140;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archived_build_has_its_own_index() {
        assert_eq!(version_index(CLIENT_VERSION), Some(0));
        assert!(version_index("version-4310300497aa4917").is_some());
        assert_eq!(version_index("version-ffffffffffffffff"), None);
    }

    #[test]
    fn executable_hash_selects_its_actual_build() {
        assert_eq!(
            version_for_binary_sha256(
                "9518fb1d796961118e849129d9108d5ecccd8e977e711a263de124dca90e72ec"
            ),
            Some("version-4310300497aa4917")
        );
        assert_eq!(
            version_for_binary_sha256(
                "8e249c4fd24df55ee589b522dd8c389a9b78fad2bbd900d0744ae68964f6ea2d"
            ),
            Some("version-2366ba214ec740ca")
        );
        assert_eq!(version_for_binary_sha256("unknown"), None);
    }
}

// offsets are maintained in the upstream repository.
