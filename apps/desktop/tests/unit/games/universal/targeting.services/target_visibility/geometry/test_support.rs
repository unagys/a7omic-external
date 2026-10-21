use super::*;

impl VisibilityObb {
    #[cfg(test)]
    pub(in crate::games::universal::engine) fn fixture(
        address: usize,
        primitive: usize,
        anchored: bool,
        box_depth_proxy: bool,
        mesh_id: Option<u64>,
        position: Vec3,
        rotation: Mat3,
        size: Vec3,
    ) -> Self {

        Self {
            address,
            primitive,
            anchored,
            native_shape: box_depth_proxy.then_some(NativeShape::Block),
            mesh_id,
            position,
            rotation,
            size,
        }

    }
}
