use super::*;

#[derive(Clone, Copy)]
enum GeometrySelection {
    Entity,
    Generator,
}

pub(super) fn entity_geometry(
    process: &dyn ProcessIo,
    instance: Instance<'_>,
) -> Result<(Vec<WorldPartGeometry>, Vec<usize>), String> {
    let parts = entity_parts(instance)?;

    read_geometry_parts(process, instance.address, parts, GeometrySelection::Entity)
}

pub(super) fn generator_geometry(
    process: &dyn ProcessIo,
    instance: Instance<'_>,
) -> Result<(Vec<WorldPartGeometry>, Vec<usize>), String> {
    let parts = entity_parts(instance)?;

    read_geometry_parts(process, instance.address, parts, GeometrySelection::Generator)
}

fn entity_parts<'a>(instance: Instance<'a>) -> Result<Vec<(Instance<'a>, String)>, String> {
    let descendants = instance
        .descendants_complete(__MAX_ENTITY_POSITION_NODES, __MAX_ENTITY_POSITION_DEPTH)
        .map_err(|error| error.to_string())?;
    let mut parts = Vec::with_capacity(descendants.len() + 1);
    let mut seen_parts = HashSet::new();
    let root_class = instance.class().map_err(|error| error.to_string())?;

    if is_base_part_class(&root_class) && seen_parts.insert(instance.address) {
        parts.push((instance, root_class));
    }
    for (child, _) in descendants {
        let class = child.class().map_err(|error| error.to_string())?;

        if class.is_empty() {
            return Err("world entity child class is unavailable".to_string());
        }
        if is_base_part_class(&class) && seen_parts.insert(child.address) {
            parts.push((child, class));
        }
    }

    Ok(parts)
}

pub(super) fn gate_geometry(
    process: &dyn ProcessIo,
    instance: Instance<'_>,
) -> Result<(Vec<WorldPartGeometry>, Vec<usize>), String> {
    let parts = gate_parts(instance)?;

    read_geometry_parts(process, instance.address, parts, GeometrySelection::Entity)
}

fn gate_parts<'a>(instance: Instance<'a>) -> Result<Vec<(Instance<'a>, String)>, String> {
    let mut box_part = None;
    let mut lever_main = None;
    for child in instance
        .children_complete(32)
        .map_err(|error| error.to_string())?
    {
        if child
            .parent()
            .map_err(|error| error.to_string())?
            .is_none_or(|parent| parent.address != instance.address)
        {
            continue;
        }
        let name = child.name().map_err(|error| error.to_string())?;
        let class = child.class().map_err(|error| error.to_string())?;
        if name.eq_ignore_ascii_case("Box") && is_base_part_class(&class) {
            if box_part.replace((child, class)).is_some() {
                return Err("exit gate has duplicate canonical Box parts".into());
            }
            continue;
        }
        if !name.eq_ignore_ascii_case("ExitLever") || class != "Model" {
            continue;
        }
        for part in child
            .children_complete(32)
            .map_err(|error| error.to_string())?
        {
            if part
                .parent()
                .map_err(|error| error.to_string())?
                .is_none_or(|parent| parent.address != child.address)
            {
                continue;
            }
            let part_name = part.name().map_err(|error| error.to_string())?;
            let part_class = part.class().map_err(|error| error.to_string())?;
            if part_name.eq_ignore_ascii_case("Main") && is_base_part_class(&part_class) {
                if lever_main.replace((part, part_class)).is_some() {
                    return Err("exit gate has duplicate canonical lever Main parts".into());
                }
            }
        }
    }

    Ok(box_part.into_iter().chain(lever_main).collect())
}

pub(super) fn gate_position(instance: Instance<'_>) -> Option<Vec3> {
    let parts = gate_parts(instance).ok()?;

    parts
        .iter()
        .find(|(part, _)| {
            part.name()
                .ok()
                .is_some_and(|name| name.eq_ignore_ascii_case("Main"))
        })
        .or_else(|| parts.first())
        .and_then(|(part, _)| base_part_position(*part))
}

fn read_geometry_parts<'a>(
    process: &dyn ProcessIo,
    root: usize,
    parts: Vec<(Instance<'a>, String)>,
    selection: GeometrySelection,
) -> Result<(Vec<WorldPartGeometry>, Vec<usize>), String> {
    let mut visual = Vec::new();
    let mut occlusion_parts = Vec::new();

    for (child, class) in parts {
        if !part_belongs_to(child, root) {
            continue;
        }
        occlusion_parts.push(child.address);
        let name = child.name().map_err(|error| error.to_string())?;
        let skip = match selection {
            GeometrySelection::Entity => is_helper_part(&name),
            GeometrySelection::Generator => is_generator_non_silhouette_part(child, root, &name),
        };
        if skip {
            continue;
        }
        let address = child
            .address
            .checked_add(offsets::base_part::TRANSPARENCY)
            .ok_or_else(|| "world entity part address overflow".to_string())?;
        let transparency =
            read_value::<f32>(process, address).map_err(|error| error.to_string())?;
        if !transparency.is_finite() || !(0.0..=1.0).contains(&transparency) {
            return Err("world entity part transparency is invalid".to_string());
        }
        if transparency >= 0.999 {
            continue;
        }
        let part = read_part_geometry(process, child, &class)
            .ok_or_else(|| "world entity part geometry is unavailable".to_string())?;
        if !part_belongs_to(child, root) {
            occlusion_parts.pop();
            continue;
        }
        if visual.len() == __MAX_ENTITY_GEOMETRY_PARTS {
            return Err("world entity geometry part limit exceeded".to_string());
        }
        visual.push(part);
    }

    occlusion_parts.sort_unstable();
    occlusion_parts.dedup();
    Ok((visual, occlusion_parts))
}

fn part_belongs_to(mut part: Instance<'_>, root: usize) -> bool {
    if part.address == root {
        return true;
    }
    let mut seen = HashSet::new();

    for _ in 0..=__MAX_ENTITY_POSITION_DEPTH {
        if !seen.insert(part.address) {
            return false;
        }
        let Some(parent) = part.parent().ok().flatten() else {
            return false;
        };
        if parent.address == root {
            return true;
        }
        let nested_entity = parent
            .name()
            .ok()
            .and_then(|name| classify_world_entity(&name))
            .is_some_and(|kind| {
                parent
                    .class()
                    .ok()
                    .is_some_and(|class| is_world_entity_class(kind, &class))
            });
        if nested_entity {
            return false;
        }
        part = parent;
    }

    false
}

pub(super) fn window_geometry(
    process: &dyn ProcessIo,
    instance: Instance<'_>,
) -> Vec<WorldPartGeometry> {
    let Ok(children) = instance.children() else {
        return Vec::new();
    };

    children
        .into_iter()
        .find_map(|child| {
            let name = child.name().ok()?;

            if !name.eq_ignore_ascii_case("inviswall") {
                return None;
            }
            let class = child.class().ok()?;

            is_base_part_class(&class)
                .then(|| read_part_geometry(process, child, &class))
                .flatten()
        })
        .into_iter()
        .collect()
}

pub(super) fn read_part_geometry(
    process: &dyn ProcessIo,
    instance: Instance<'_>,
    class: &str,
) -> Option<WorldPartGeometry> {
    let primitive_field = instance
        .address
        .checked_add(offsets::base_part::PRIMITIVE)?;
    let primitive = read_value::<usize>(process, primitive_field)
        .ok()
        .filter(|value| *value != 0)?;
    let position = read_value(
        process,
        primitive.checked_add(offsets::primitive::POSITION)?,
    )
    .ok()?;
    let rotation: crate::shared::shared_math::Mat3 = read_value(
        process,
        primitive.checked_add(offsets::primitive::ROTATION)?,
    )
    .ok()?;
    let size: Vec3 = read_value(process, primitive.checked_add(offsets::primitive::SIZE)?).ok()?;

    if !position_is_finite(&position)
        || !position_is_finite(&size)
        || !rotation.data.into_iter().all(f32::is_finite)
        || size.x <= 0.0
        || size.y <= 0.0
        || size.z <= 0.0
    {
        return None;
    }
    let (mesh_id, authored_scale, mesh) = match part_mesh(process, instance, class) {
        PartMesh::Remote { id, scale } => (Some(id), scale, None),
        PartMesh::Native => (
            None,
            None,
            read_native_shape(process, instance.address, class)
                .ok()
                .flatten()
                .and_then(native_geometry),
        ),
        PartMesh::Unresolved => (None, None, None),
    };
    if read_value::<usize>(process, primitive_field).ok() != Some(primitive)
        || instance.class().ok().as_deref() != Some(class)
    {
        return None;
    }
    Some(WorldPartGeometry {
        address: instance.address,
        position,
        rotation,
        size,
        authored_scale,
        mesh_id,
        mesh,
    })
}

enum PartMesh {
    Native,
    Remote { id: u64, scale: Option<Vec3> },
    Unresolved,
}

fn part_mesh(process: &dyn ProcessIo, instance: Instance<'_>, class: &str) -> PartMesh {
    if matches!(class, "MeshPart" | "UnionOperation") {
        return read_asset_id(
            process,
            match instance.address.checked_add(offsets::mesh_part::MESH_ID) {
                Some(address) => address,
                None => return PartMesh::Unresolved,
            },
        )
        .map(|id| PartMesh::Remote { id, scale: None })
        .unwrap_or(PartMesh::Unresolved);
    }
    let Ok(children) = instance.children_complete(64) else {
        return PartMesh::Native;
    };
    let mut meshes = children
        .into_iter()
        .filter(|child| child.class().ok().as_deref() == Some("SpecialMesh"));
    let Some(mesh) = meshes.next() else {
        return PartMesh::Native;
    };
    if meshes.next().is_some() {
        return PartMesh::Unresolved;
    }
    let Some(address) = mesh.address.checked_add(offsets::special_mesh::MESH_ID) else {
        return PartMesh::Unresolved;
    };
    let Some(id) = read_asset_id(process, address) else {
        return PartMesh::Unresolved;
    };
    let scale = mesh
        .address
        .checked_add(offsets::special_mesh::SCALE)
        .and_then(|address| read_value::<Vec3>(process, address).ok())
        .filter(valid_mesh_scale)
        .unwrap_or(Vec3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        });

    PartMesh::Remote {
        id,
        scale: Some(scale),
    }
}

fn valid_mesh_scale(scale: &Vec3) -> bool {
    scale.x.is_finite()
        && scale.y.is_finite()
        && scale.z.is_finite()
        && scale.x.abs() > 0.0001
        && scale.y.abs() > 0.0001
        && scale.z.abs() > 0.0001
}

pub(super) fn native_geometry(shape: NativeShape) -> Option<Arc<WorldMeshGeometry>> {
    type Cached = OnceLock<Result<Arc<WorldMeshGeometry>, String>>;
    static __BLOCK: Cached = Cached::new();
    static __BALL: Cached = Cached::new();
    static __CYLINDER: Cached = Cached::new();
    static __WEDGE: Cached = Cached::new();
    static __CORNER: Cached = Cached::new();
    let cache = match shape {
        NativeShape::Block => &__BLOCK,
        NativeShape::Ball => &__BALL,
        NativeShape::Cylinder => &__CYLINDER,
        NativeShape::Wedge => &__WEDGE,
        NativeShape::CornerWedge => &__CORNER,
    };
    cache
        .get_or_init(|| build_mesh_geometry(native_asset(shape)).map(Arc::new))
        .as_ref()
        .ok()
        .map(Arc::clone)
}

#[derive(Clone, Copy)]
struct MeshEdgeState {
    faces: [u32; 2],
    face_count: u8,
    normal: [f32; 3],
    crease: bool,
}

pub(super) fn build_mesh_geometry(asset: MeshAsset) -> Result<WorldMeshGeometry, String> {
    let render_vertices = Arc::clone(&asset.vertices);
    let render_indices = Arc::clone(&asset.indices);
    let mut vertices = Vec::new();
    let mut welded = HashMap::new();
    let mut source_to_welded = Vec::with_capacity(asset.vertices.len());

    for vertex in asset.vertices.iter() {
        let position = Vec3 {
            x: vertex.position[0],
            y: vertex.position[1],
            z: vertex.position[2],
        };
        let key = mesh_vertex_key(position);
        let index = *welded.entry(key).or_insert_with(|| {
            let index = vertices.len() as u32;

            vertices.push(position);
            index
        });

        source_to_welded.push(index);
    }

    let mut triangles = Vec::with_capacity(asset.indices.len() / 3);
    let mut edges = HashMap::<(u32, u32), MeshEdgeState>::new();

    for face in asset.indices.chunks_exact(3) {
        let vertices_for_face = match (
            source_to_welded.get(face[0] as usize),
            source_to_welded.get(face[1] as usize),
            source_to_welded.get(face[2] as usize),
        ) {
            (Some(a), Some(b), Some(c)) => [*a, *b, *c],
            _ => continue,
        };
        if vertices_for_face[0] == vertices_for_face[1]
            || vertices_for_face[1] == vertices_for_face[2]
            || vertices_for_face[2] == vertices_for_face[0]
        {
            continue;
        }
        let Some(normal) = face_normal(
            vertices[vertices_for_face[0] as usize],
            vertices[vertices_for_face[1] as usize],
            vertices[vertices_for_face[2] as usize],
        ) else {
            continue;
        };
        let face_index = triangles.len() as u32;

        triangles.push(WorldMeshTriangle {
            vertices: vertices_for_face,
        });
        for [start, end] in [
            [vertices_for_face[0], vertices_for_face[1]],
            [vertices_for_face[1], vertices_for_face[2]],
            [vertices_for_face[2], vertices_for_face[0]],
        ] {
            let key = if start < end {
                (start, end)
            } else {
                (end, start)
            };

            edges
                .entry(key)
                .and_modify(|edge| {
                    if edge.face_count == 1 {
                        edge.faces[1] = face_index;
                        edge.crease = normal_dot(edge.normal, normal).abs() < __CREASE_DOT;
                    } else {
                        edge.crease = true;
                    }
                    edge.face_count = edge.face_count.saturating_add(1);
                })
                .or_insert(MeshEdgeState {
                    faces: [face_index, 0],
                    face_count: 1,
                    normal,
                    crease: false,
                });
        }
    }

    let edges = edges
        .into_iter()
        .map(|((start, end), edge)| WorldMeshEdge {
            vertices: [start, end],
            faces: edge.faces,
            face_count: edge.face_count,
            crease: edge.crease || edge.face_count > 2,
        })
        .collect::<Vec<_>>();

    if vertices.is_empty() || triangles.is_empty() || edges.is_empty() {
        return Err("mesh topology is empty".to_string());
    }

    Ok(WorldMeshGeometry {
        vertices: Arc::from(vertices),
        triangles: Arc::from(triangles),
        edges: Arc::from(edges),
        render_vertices,
        render_indices,
        center: Vec3 {
            x: asset.center[0],
            y: asset.center[1],
            z: asset.center[2],
        },
        extent: Vec3 {
            x: asset.extent[0],
            y: asset.extent[1],
            z: asset.extent[2],
        },
    })
}

pub(super) fn mesh_vertex_key(position: Vec3) -> (i64, i64, i64) {
    let quantize = |value: f32| (value as f64 * 10_000.0).round() as i64;

    (
        quantize(position.x),
        quantize(position.y),
        quantize(position.z),
    )
}

pub(super) fn face_normal(a: Vec3, b: Vec3, c: Vec3) -> Option<[f32; 3]> {
    let ab = [b.x - a.x, b.y - a.y, b.z - a.z];
    let ac = [c.x - a.x, c.y - a.y, c.z - a.z];
    let normal = [
        ab[1] * ac[2] - ab[2] * ac[1],
        ab[2] * ac[0] - ab[0] * ac[2],
        ab[0] * ac[1] - ab[1] * ac[0],
    ];
    let length = normal_dot(normal, normal).sqrt();

    (length.is_finite() && length > 0.000001)
        .then(|| [normal[0] / length, normal[1] / length, normal[2] / length])
}

pub(super) fn normal_dot(left: [f32; 3], right: [f32; 3]) -> f32 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

pub(super) fn geometry_center(
    parts: &[WorldPartGeometry],
) -> Option<crate::shared::shared_math::Vec3> {
    if parts.is_empty() {
        return None;
    }
    let total = parts.iter().fold(
        crate::shared::shared_math::Vec3::default(),
        |total, part| crate::shared::shared_math::Vec3 {
            x: total.x + part.position.x,
            y: total.y + part.position.y,
            z: total.z + part.position.z,
        },
    );
    let count = parts.len() as f32;

    Some(crate::shared::shared_math::Vec3 {
        x: total.x / count,
        y: total.y / count,
        z: total.z / count,
    })
}

pub(super) fn is_base_part_class(class: &str) -> bool {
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

pub(super) fn is_visual_part_class(class: &str) -> bool {
    matches!(
        class,
        "MeshPart" | "UnionOperation" | "WedgePart" | "CornerWedgePart" | "TrussPart"
    )
}

pub(super) fn is_helper_part(name: &str) -> bool {
    let normalized = name.to_ascii_lowercase();

    normalized == "humanoidrootpart"
        || normalized == "primarypartpallet"
        || normalized == "palletpoint"
        || normalized.contains("hitbox")
        || normalized.contains("collision")
        || normalized.contains("prompt")
        || normalized.contains("trigger")
        || normalized.contains("interaction")
}

fn is_generator_support_part(name: &str) -> bool {
    let normalized = normalize_part_name(name);

    [
        "cable",
        "wire",
        "hose",
        "cord",
        "generatorpoint",
        "geninvis",
        "rootpart",
    ]
        .iter()
        .any(|token| {
            normalized == *token
                || normalized.starts_with(token)
                || normalized.ends_with(token)
        })
}

fn is_generator_non_silhouette_part(part: Instance<'_>, root: usize, name: &str) -> bool {
    if is_generator_non_silhouette_name(name) {
        return true;
    }

    let mut current = part;
    let mut seen = HashSet::new();
    for _ in 0..=__MAX_ENTITY_POSITION_DEPTH {
        if !seen.insert(current.address) {
            return false;
        }
        let Some(parent) = current.parent().ok().flatten() else {
            return false;
        };
        if parent.address == root {
            return false;
        }
        if parent
            .name()
            .ok()
            .is_some_and(|name| is_generator_non_silhouette_name(&name))
        {
            return true;
        }
        current = parent;
    }

    false
}

fn is_generator_non_silhouette_name(name: &str) -> bool {
    is_helper_part(name) || is_generator_support_part(name)
}

fn normalize_part_name(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_lowercase())
        .collect()
}
