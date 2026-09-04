use crate::offsets;
use crate::process::{ProcessIo, read_value};
use crate::sdk::Instance;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum NativeShape {
    Block,
    Ball,
    Cylinder,
    Wedge,
    CornerWedge,
}

pub(crate) fn read_native_shape(process: &dyn ProcessIo, address: usize, class: &str) -> Result<Option<NativeShape>, ()> {

    let shape = match class {
        "WedgePart" => NativeShape::Wedge,
        "CornerWedgePart" => NativeShape::CornerWedge,
        "Part" | "SpawnLocation" | "Seat" => {
            let field = address.checked_add(offsets::base_part::SHAPE).ok_or(())?;
            match read_value::<u8>(process, field).map_err(|_| ())? {
                0 => NativeShape::Ball,
                1 => NativeShape::Block,
                2 => NativeShape::Cylinder,
                3 => NativeShape::Wedge,
                4 => NativeShape::CornerWedge,
                _ => return Ok(None),
            }
        }
        _ => return Ok(None),
    };
    // a mesh child replaces the parent's visible shape, including scale and offset.
    for child in Instance::new(process, address).children_complete(4_096).map_err(|_| ())? {
        let class = child.class().map_err(|_| ())?;
        if class.is_empty() {
            return Err(());
        }
        if matches!(class.as_str(), "SpecialMesh" | "BlockMesh" | "CylinderMesh" | "FileMesh" | "BevelMesh") {
            return Ok(None);
        }
    }
    Ok(Some(shape))

}
