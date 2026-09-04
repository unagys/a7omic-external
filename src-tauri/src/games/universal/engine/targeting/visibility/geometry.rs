use super::*;
use crate::games::universal::engine::scene::assets::{NativeShape, read_asset_id, read_native_shape};
use crate::process::{ProcessIo, read_value};

const __ANCHORED: u32 = 2;
const __CAN_QUERY: u32 = 32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::games::universal::engine) struct VisibilityObb {
    pub(in crate::games::universal::engine) address: usize,
    pub(in crate::games::universal::engine) primitive: usize,
    pub(in crate::games::universal::engine) anchored: bool,
    pub(in crate::games::universal::engine) native_shape: Option<NativeShape>,
    pub(in crate::games::universal::engine) mesh_id: Option<u64>,
    pub(in crate::games::universal::engine) position: Vec3,
    pub(in crate::games::universal::engine) rotation: Mat3,
    pub(in crate::games::universal::engine) size: Vec3,
}

impl VisibilityObb {
    pub(in crate::games::universal::engine) fn address(self) -> usize {
        self.address
    }

    pub(in crate::games::universal::engine) fn primitive(self) -> usize {
        self.primitive
    }

    pub(in crate::games::universal::engine) fn anchored(self) -> bool {
        self.anchored
    }

    pub(in crate::games::universal::engine) fn box_depth_proxy(self) -> bool {
        self.native_shape == Some(NativeShape::Block)
    }

    pub(in crate::games::universal::engine) fn native_shape(self) -> Option<NativeShape> {

        self.native_shape

    }

    pub(in crate::games::universal::engine) fn mesh_id(self) -> Option<u64> {
        self.mesh_id
    }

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

pub(in crate::games::universal::engine) fn instance_primitive(
    process: &dyn ProcessIo,
    address: usize,
) -> Option<usize> {
    let address = address.checked_add(offsets::base_part::PRIMITIVE)?;
    read_value::<usize>(process, address)
        .ok()
        .filter(|address| *address != 0)
}

pub(in crate::games::universal::engine) fn read_obb(
    process: &dyn ProcessIo,
    address: usize,
    primitive: usize,
) -> Option<VisibilityObb> {

    read_geometry(process, address, Some(primitive), true).ok().flatten()

}

pub(in crate::games::universal::engine) fn read_depth_part(
    process: &dyn ProcessIo, address: usize,
) -> Result<Option<VisibilityObb>, ()> {

    read_geometry(process, address, None, false)

}

fn read_geometry(
    process: &dyn ProcessIo, address: usize, expected: Option<usize>, query_only: bool,
) -> Result<Option<VisibilityObb>, ()> {

    let instance = Instance::new(process, address);
    let class = instance.class().map_err(|_| ())?;
    if class.is_empty() {
        return Err(());
    }
    if !is_base_part_class(&class) {
        return Ok(None);
    }
    let field = address.checked_add(offsets::base_part::TRANSPARENCY).ok_or(())?;
    let transparency = read_value::<f32>(process, field).map_err(|_| ())?;
    if !transparency.is_finite() || !(0.0..=1.0).contains(&transparency) {
        return Err(());
    }
    if transparency >= 0.95 {
        return Ok(None);
    }
    let field = address.checked_add(offsets::base_part::PRIMITIVE).ok_or(())?;
    let primitive = read_value::<usize>(process, field).map_err(|_| ())?;
    if primitive == 0 {
        return Ok(None);
    }
    if expected.is_some_and(|expected| expected != primitive) {
        return Err(());
    }
    let field = |offset| field_address(primitive, offset).ok_or(());
    let flags = read_value::<u32>(process, field(offsets::primitive::FLAGS)?).map_err(|_| ())?;
    if query_only && flags & __CAN_QUERY == 0 {
        return Ok(None);
    }
    let position = read_value(process, field(offsets::primitive::POSITION)?).map_err(|_| ())?;
    let rotation = read_value(process, field(offsets::primitive::ROTATION)?).map_err(|_| ())?;
    let size = read_value(process, field(offsets::primitive::SIZE)?).map_err(|_| ())?;
    if !geometry_is_valid(position, rotation, size) {
        return Err(());
    }
    let mesh_part = class == "MeshPart";
    let mesh_id = mesh_part
        .then(|| read_asset_id(process, address.checked_add(offsets::mesh_part::MESH_ID)?))
        .flatten();
    let shape = read_native_shape(process, address, &class);
    let native_shape = if query_only { shape.ok().flatten() } else { shape? };
    if instance_primitive(process, address) != Some(primitive)
        || instance.class().map_err(|_| ())? != class
    {
        return Err(());
    }

    Ok(Some(VisibilityObb {
        address,
        primitive,
        anchored: flags & __ANCHORED != 0,
        native_shape,
        mesh_id,
        position,
        rotation,
        size,
    }))

}

fn is_base_part_class(class: &str) -> bool {
    matches!(
        class,
        "Part"
            | "MeshPart"
            | "UnionOperation"
            | "WedgePart"
            | "CornerWedgePart"
            | "TrussPart"
            | "SpawnLocation"
            | "Seat"
            | "VehicleSeat"
    )
}

fn geometry_is_valid(position: Vec3, rotation: Mat3, size: Vec3) -> bool {
    [position.x, position.y, position.z, size.x, size.y, size.z]
        .into_iter()
        .all(f32::is_finite)
        && rotation.data.into_iter().all(f32::is_finite)
        && size.x > 0.0
        && size.y > 0.0
        && size.z > 0.0
}

pub(in crate::games::universal::engine) fn segment_intersects_obb(
    start: Vec3,
    end: Vec3,
    obb: VisibilityObb,
) -> bool {
    let local_start = to_local(start, obb);
    let local_end = to_local(end, obb);
    let direction = Vec3 {
        x: local_end.x - local_start.x,
        y: local_end.y - local_start.y,
        z: local_end.z - local_start.z,
    };
    let half = Vec3 {
        x: obb.size.x.abs() * 0.5,
        y: obb.size.y.abs() * 0.5,
        z: obb.size.z.abs() * 0.5,
    };
    let mut minimum = 0.0_f32;
    let mut maximum = 1.0_f32;
    for (origin, delta, extent) in [
        (local_start.x, direction.x, half.x),
        (local_start.y, direction.y, half.y),
        (local_start.z, direction.z, half.z),
    ] {
        if delta.abs() <= f32::EPSILON {
            if origin < -extent || origin > extent {
                return false;
            }
            continue;
        }
        let mut near = (-extent - origin) / delta;
        let mut far = (extent - origin) / delta;
        if near > far {
            std::mem::swap(&mut near, &mut far);
        }
        minimum = minimum.max(near);
        maximum = maximum.min(far);
        if minimum > maximum {
            return false;
        }
    }
    true
}

fn field_address(primitive: usize, offset: usize) -> Option<usize> {
    primitive.checked_add(offset)
}

fn to_local(point: Vec3, obb: VisibilityObb) -> Vec3 {
    let offset = Vec3 {
        x: point.x - obb.position.x,
        y: point.y - obb.position.y,
        z: point.z - obb.position.z,
    };
    Vec3 {
        x: offset.x * obb.rotation.data[0]
            + offset.y * obb.rotation.data[3]
            + offset.z * obb.rotation.data[6],
        y: offset.x * obb.rotation.data[1]
            + offset.y * obb.rotation.data[4]
            + offset.z * obb.rotation.data[7],
        z: offset.x * obb.rotation.data[2]
            + offset.y * obb.rotation.data[5]
            + offset.z * obb.rotation.data[8],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_parts_require_exact_triangle_depth() {
        let frame = VisibilityObb::fixture(
            1,
            1,
            true,
            false,
            Some(103433791647461),
            Vec3::default(),
            Mat3 {
                data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            Vec3 {
                x: 0.9609,
                y: 12.801,
                z: 9.7418,
            },
        );

        assert!(!frame.box_depth_proxy());
        assert_eq!(frame.mesh_id(), Some(103433791647461));
    }

    #[test]
    fn field_address_rejects_overflow() {
        assert_eq!(field_address(usize::MAX, 1), None);
    }

    #[test]
    fn accepts_only_real_base_part_classes_for_visibility_geometry() {
        for class in ["Part", "MeshPart", "UnionOperation", "WedgePart"] {
            assert!(is_base_part_class(class));
        }
        for class in ["Terrain", "Sky", "SurfaceAppearance", "SpecialMesh"] {
            assert!(!is_base_part_class(class));
        }
    }

    #[test]
    fn rejects_non_finite_or_empty_visibility_geometry() {
        let identity = Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        };

        assert!(geometry_is_valid(
            Vec3::default(),
            identity,
            Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
        ));
        assert!(!geometry_is_valid(
            Vec3 {
                x: f32::NAN,
                ..Default::default()
            },
            identity,
            Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
        ));
        assert!(!geometry_is_valid(
            Vec3::default(),
            identity,
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 1.0,
            },
        ));
    }
}
