use std::sync::Arc;

use super::{__MAX_FACES, __MAX_VERTICES, MeshAsset, checked, ensure_normals, mesh_bounds};
use crate::shared::frame::MeshVertex;

pub(super) fn parse(data: &[u8], mut cursor: usize, scale: f32) -> Result<MeshAsset, String> {
    let count_end = data[cursor..]
        .iter()
        .position(|byte| *byte == b'\n')
        .map(|position| cursor + position)
        .ok_or_else(|| "mesh v1 face count line is missing".to_string())?;
    let faces = std::str::from_utf8(&data[cursor..count_end])
        .map_err(|_| "mesh v1 face count is not utf-8".to_string())?
        .trim()
        .parse::<usize>()
        .map_err(|_| "mesh v1 face count is invalid".to_string())?;
    let vertex_count = checked(faces, 3)?;
    if faces == 0 || faces > __MAX_FACES || vertex_count > __MAX_VERTICES {
        return Err("mesh v1 exceeds supported limits".to_string());
    }
    cursor = count_end + 1;
    let source = std::str::from_utf8(&data[cursor..])
        .map_err(|_| "mesh v1 data is not utf-8".to_string())?;
    let vector_count = checked(faces, 9)?;
    let mut vectors = Vec::with_capacity(vector_count);
    for chunk in source.split('[').skip(1) {
        let value = chunk
            .split_once(']')
            .map(|(value, _)| value)
            .ok_or_else(|| "mesh v1 vector is unterminated".to_string())?;
        let components = value
            .split(',')
            .map(|component| {
                component
                    .trim()
                    .parse::<f32>()
                    .map_err(|_| "mesh v1 vector is invalid".to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        if components.len() != 3 || components.iter().any(|value| !value.is_finite()) {
            return Err("mesh v1 vector is invalid".to_string());
        }
        vectors.push([components[0], components[1], components[2]]);
    }
    if vectors.len() != vector_count {
        return Err("mesh v1 vector count does not match its faces".to_string());
    }
    let mut vertices = vectors
        .chunks_exact(3)
        .map(|vectors| MeshVertex {
            position: [
                vectors[0][0] * scale,
                vectors[0][1] * scale,
                vectors[0][2] * scale,
            ],
            normal: vectors[1],
            joints: [0; 4],
            weights: [1.0, 0.0, 0.0, 0.0],
        })
        .collect::<Vec<_>>();
    let indices = (0..vertex_count as u32).collect::<Vec<_>>();
    ensure_normals(&mut vertices, &indices)?;
    let (center, extent) = mesh_bounds(&vertices)?;
    Ok(MeshAsset {
        vertices: Arc::from(vertices),
        indices: Arc::from(indices),
        bones: Arc::from([]),
        center,
        extent,
    })
}
