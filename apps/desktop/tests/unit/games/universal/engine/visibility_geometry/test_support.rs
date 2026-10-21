use super::*;

impl VisibilityObb {
    #[cfg(test)]
    pub(in super::super) fn fixture(
        address: usize,
        primitive: usize,
        anchored: bool,
        position: Vec3,
        rotation: Mat3,
        size: Vec3,
    ) -> Self {

        Self { address, primitive, anchored, position, rotation, size }

    }
}
