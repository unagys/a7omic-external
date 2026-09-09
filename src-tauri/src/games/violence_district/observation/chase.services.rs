mod __chase_assist {
use std::cmp::Ordering;
use std::sync::Arc;
use std::time::Instant;

use crate::services::players::{
    PlayerKey, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
};
use crate::services::world::{PalletState, WorldEntityKey, WorldEntityKind, WorldSnapshot};
use crate::shared::frame::DepthMesh;
use crate::shared::shared_math::Vec3;

mod geometry {
use super::route::{cross, length_squared, subtract};
use super::{Unavailable, WorkError};
use crate::services::world::{WorldEntityKey, WorldSnapshot};
use crate::shared::frame::DepthMesh;
use crate::shared::shared_math::{Mat4, Vec3};
use std::collections::HashMap;

const __max_triangles: usize = 300_000;
const __max_cell_references: usize = 2_000_000;
const __max_global_triangles: usize = 4_096;
const __max_route_triangles: usize = 65_536;
const __max_route_cells: usize = 512;
const __max_cells_per_triangle: usize = 256;
const __cell_size: f32 = 16.0;

#[derive(Clone, Copy)]
pub(super) struct Triangle {
    pub(super) points: [Vec3; 3],
    pub(super) minimum: Vec3,
    pub(super) maximum: Vec3,
    pub(super) floor_like: bool,
    pub(super) entity: Option<WorldEntityKey>,
}

pub(super) struct Geometry {
    pub(super) triangles: Vec<Triangle>,
    pub(super) cells: HashMap<(i32, i32), Vec<usize>>,
    pub(super) global: Vec<usize>,
}

pub(super) fn build_geometry(
    depth: &[DepthMesh],
    world: &WorldSnapshot,
    current: &dyn Fn() -> bool,
) -> Result<Geometry, WorkError> {
    let mut triangles = Vec::new();
    for mesh in depth {
        append_mesh(
            &mut triangles,
            &mesh.vertices,
            &mesh.indices,
            mesh.model,
            None,
            current,
        )?;
    }
    for entity in world.entities.iter() {
        if !current() {
            return Err(WorkError::Cancelled);
        }
        for part in entity.geometry.iter() {
            let Some(mesh) = part.mesh.as_ref() else {
                continue;
            };
            let Some(model) =
                super::super::world_overlay::mesh_model(part, mesh.center, mesh.extent)
            else {
                return Err(Unavailable::RouteGeometry.into());
            };
            let vertices = mesh
                .render_vertices
                .iter()
                .map(|vertex| Vec3 {
                    x: vertex.position[0],
                    y: vertex.position[1],
                    z: vertex.position[2],
                })
                .collect::<Vec<_>>();
            append_mesh(
                &mut triangles,
                &vertices,
                &mesh.render_indices,
                model,
                Some(entity.key),
                current,
            )?;
        }
    }
    if triangles.is_empty() {
        return Err(Unavailable::RouteGeometry.into());
    }

    index_geometry(triangles, current)
}

fn append_mesh(
    triangles: &mut Vec<Triangle>,
    vertices: &[Vec3],
    indices: &[u32],
    model: Mat4,
    entity: Option<WorldEntityKey>,
    current: &dyn Fn() -> bool,
) -> Result<(), WorkError> {
    if vertices.is_empty()
        || indices.is_empty()
        || indices.len() % 3 != 0
        || !model.data.iter().all(|value| value.is_finite())
    {
        return Err(Unavailable::RouteGeometry.into());
    }
    if triangles.len().saturating_add(indices.len() / 3) > __max_triangles {
        return Err(Unavailable::RouteGeometry.into());
    }
    for (index, face) in indices.chunks_exact(3).enumerate() {
        if index % 512 == 0 && !current() {
            return Err(WorkError::Cancelled);
        }
        let points = [
            vertices
                .get(face[0] as usize)
                .copied()
                .map(|point| transform(model, point))
                .ok_or(Unavailable::RouteGeometry)?,
            vertices
                .get(face[1] as usize)
                .copied()
                .map(|point| transform(model, point))
                .ok_or(Unavailable::RouteGeometry)?,
            vertices
                .get(face[2] as usize)
                .copied()
                .map(|point| transform(model, point))
                .ok_or(Unavailable::RouteGeometry)?,
        ];
        if !points.iter().all(finite) {
            continue;
        }
        let normal = cross(
            subtract(points[1], points[0]),
            subtract(points[2], points[0]),
        );
        if length_squared(normal) <= 0.0000001 {
            continue;
        }
        let (minimum, maximum) = triangle_bounds(points);
        triangles.push(Triangle {
            points,
            minimum,
            maximum,
            floor_like: normal.y.abs() > normal.x.hypot(normal.z),
            entity,
        });
    }
    Ok(())
}

fn index_geometry(
    triangles: Vec<Triangle>,
    current: &dyn Fn() -> bool,
) -> Result<Geometry, WorkError> {
    let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    let mut global = Vec::new();
    let mut references = 0_usize;
    for (index, triangle) in triangles.iter().enumerate() {
        if index % 512 == 0 && !current() {
            return Err(WorkError::Cancelled);
        }
        let Some((minimum_x, maximum_x, minimum_z, maximum_z)) = cell_bounds(
            triangle.minimum.x,
            triangle.maximum.x,
            triangle.minimum.z,
            triangle.maximum.z,
        ) else {
            return Err(Unavailable::RouteGeometry.into());
        };
        let width = i64::from(maximum_x) - i64::from(minimum_x) + 1;
        let depth = i64::from(maximum_z) - i64::from(minimum_z) + 1;
        let count = width
            .checked_mul(depth)
            .and_then(|value| usize::try_from(value).ok());
        if count.is_none_or(|count| count > __max_cells_per_triangle) {
            if global.len() >= __max_global_triangles {
                return Err(Unavailable::RouteGeometry.into());
            }
            global.push(index);
            continue;
        }
        let count = count.expect("bounded chase cell count missing");
        if references.saturating_add(count) > __max_cell_references {
            return Err(Unavailable::RouteGeometry.into());
        }
        references += count;
        for x in minimum_x..=maximum_x {
            for z in minimum_z..=maximum_z {
                cells.entry((x, z)).or_default().push(index);
            }
        }
    }

    Ok(Geometry {
        triangles,
        cells,
        global,
    })
}

fn triangle_bounds(points: [Vec3; 3]) -> (Vec3, Vec3) {
    let mut minimum = points[0];
    let mut maximum = points[0];
    for point in &points[1..] {
        minimum.x = minimum.x.min(point.x);
        minimum.y = minimum.y.min(point.y);
        minimum.z = minimum.z.min(point.z);
        maximum.x = maximum.x.max(point.x);
        maximum.y = maximum.y.max(point.y);
        maximum.z = maximum.z.max(point.z);
    }

    (minimum, maximum)
}

fn cell_bounds(
    minimum_x: f32,
    maximum_x: f32,
    minimum_z: f32,
    maximum_z: f32,
) -> Option<(i32, i32, i32, i32)> {
    Some((
        cell(minimum_x)?,
        cell(maximum_x)?,
        cell(minimum_z)?,
        cell(maximum_z)?,
    ))
}

fn cell(value: f32) -> Option<i32> {
    (value.is_finite() && value.abs() <= 1_000_000.0)
        .then_some((value / __cell_size).floor() as i32)
}

pub(super) fn route_triangles(
    geometry: &Geometry,
    start: Vec3,
    end: Vec3,
    padding: f32,
    current: &dyn Fn() -> bool,
) -> Result<Vec<usize>, WorkError> {
    let Some((minimum_x, maximum_x, minimum_z, maximum_z)) = cell_bounds(
        start.x.min(end.x) - padding,
        start.x.max(end.x) + padding,
        start.z.min(end.z) - padding,
        start.z.max(end.z) + padding,
    ) else {
        return Err(Unavailable::RouteGeometry.into());
    };
    let width = i64::from(maximum_x) - i64::from(minimum_x) + 1;
    let depth = i64::from(maximum_z) - i64::from(minimum_z) + 1;
    let cells = width
        .checked_mul(depth)
        .and_then(|value| usize::try_from(value).ok());
    if cells.is_none_or(|count| count > __max_route_cells) {
        return Err(Unavailable::RouteGeometry.into());
    }
    let mut indices = geometry.global.clone();
    for x in minimum_x..=maximum_x {
        if !current() {
            return Err(WorkError::Cancelled);
        }
        for z in minimum_z..=maximum_z {
            if let Some(cell) = geometry.cells.get(&(x, z)) {
                if indices.len().saturating_add(cell.len()) > __max_route_triangles * 4 {
                    return Err(Unavailable::RouteGeometry.into());
                }
                indices.extend(cell);
            }
        }
    }
    indices.sort_unstable();
    indices.dedup();
    if indices.len() > __max_route_triangles {
        return Err(Unavailable::RouteGeometry.into());
    }

    Ok(indices)
}

fn transform(model: Mat4, point: Vec3) -> Vec3 {
    Vec3 {
        x: model.data[0] * point.x
            + model.data[1] * point.y
            + model.data[2] * point.z
            + model.data[3],
        y: model.data[4] * point.x
            + model.data[5] * point.y
            + model.data[6] * point.z
            + model.data[7],
        z: model.data[8] * point.x
            + model.data[9] * point.y
            + model.data[10] * point.z
            + model.data[11],
    }
}

fn finite(point: &Vec3) -> bool {
    point.x.is_finite() && point.y.is_finite() && point.z.is_finite()
}

}
mod route {
use super::geometry::{Geometry, route_triangles};
use super::{RouteKind, SupportObservation, Unavailable, WorkError, planar_distance};
use crate::services::world::WorldEntityKey;
use crate::shared::shared_math::Vec3;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

const __max_segment_samples: usize = 512;
const __max_search_nodes: usize = 2_048;
const __max_search_edges: usize = 12_288;
const __max_detour: f32 = 24.0;
const __position_epsilon: f32 = 0.02;

#[derive(Clone, Debug)]
pub(super) struct Route {
    pub(super) points: Vec<Vec3>,
    pub(super) distance: f32,
    pub(super) kind: RouteKind,
}

#[derive(Clone, Copy, Debug)]
struct OpenNode {
    key: NodeKey,
    point: Vec3,
    cost: f32,
    score: f32,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct NodeKey {
    x: i32,
    z: i32,
    level: i32,
}

impl PartialEq for OpenNode {
    fn eq(&self, other: &Self) -> bool {

        self.key == other.key && self.score.total_cmp(&other.score) == Ordering::Equal

    }
}

impl Eq for OpenNode {}

impl PartialOrd for OpenNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {

        Some(self.cmp(other))

    }
}

impl Ord for OpenNode {
    fn cmp(&self, other: &Self) -> Ordering {

        other
            .score
            .total_cmp(&self.score)
            .then_with(|| other.cost.total_cmp(&self.cost))
            .then_with(|| other.key.cmp(&self.key))

    }
}

pub(super) fn find_route(
    start: Vec3,
    end: Vec3,
    support: SupportObservation,
    target: WorldEntityKey,
    geometry: &Geometry,
    current: &dyn Fn() -> bool,
) -> Result<Route, WorkError> {

    let start_floor = starting_floor(start, support, geometry, current)?;
    let mut approaches = approach_points(start, end, support, target, geometry)?;
    approaches.sort_by(|left, right| {
        planar_distance(start, *left).total_cmp(&planar_distance(start, *right))
    });
    let mut direct = None;
    for approach in &approaches {
        if let Some(end_point) = walk_segment(
            start, *approach, start_floor, support, geometry, current,
        )? {
            let route = Route {
                points: vec![start, end_point],
                distance: planar_distance(start, end_point),
                kind: RouteKind::Direct,
            };
            if direct
                .as_ref()
                .is_none_or(|best: &Route| route.distance < best.distance)
            {
                direct = Some(route);
            }
        }
    }
    if let Some(route) = direct {
        return Ok(route);
    }

    for approach in approaches.into_iter().take(4) {
        match connected_route(
            start, approach, start_floor, support, geometry, current,
        ) {
            Ok(route) => return Ok(route),
            Err(WorkError::Cancelled) => return Err(WorkError::Cancelled),
            Err(WorkError::Unavailable(_)) => {}
        }
    }

    Err(Unavailable::RouteSearch.into())

}

fn approach_points(
    start: Vec3,
    end: Vec3,
    support: SupportObservation,
    target: WorldEntityKey,
    geometry: &Geometry,
) -> Result<Vec<Vec3>, WorkError> {

    let mut minimum = None::<Vec3>;
    let mut maximum = None::<Vec3>;
    for triangle in geometry
        .triangles
        .iter()
        .filter(|triangle| triangle.entity == Some(target))
    {
        minimum = Some(match minimum {
            Some(value) => Vec3 {
                x: value.x.min(triangle.minimum.x),
                y: value.y.min(triangle.minimum.y),
                z: value.z.min(triangle.minimum.z),
            },
            None => triangle.minimum,
        });
        maximum = Some(match maximum {
            Some(value) => Vec3 {
                x: value.x.max(triangle.maximum.x),
                y: value.y.max(triangle.maximum.y),
                z: value.z.max(triangle.maximum.z),
            },
            None => triangle.maximum,
        });
    }
    let (minimum, maximum) = minimum
        .zip(maximum)
        .ok_or(Unavailable::RouteGeometry)?;
    let center = Vec3 {
        x: (minimum.x + maximum.x) * 0.5,
        y: end.y,
        z: (minimum.z + maximum.z) * 0.5,
    };
    let extent_x = (maximum.x - minimum.x) * 0.5 + support.body_half_extents.x;
    let extent_z = (maximum.z - minimum.z) * 0.5 + support.body_half_extents.z;
    if !extent_x.is_finite() || !extent_z.is_finite() || extent_x <= 0.0 || extent_z <= 0.0 {
        return Err(Unavailable::RouteGeometry.into());
    }
    let toward_start = normalize(start.x - center.x, start.z - center.z).unwrap_or((1.0, 0.0));
    let mut points = Vec::new();
    for (x, z) in [
        toward_start,
        (1.0, 0.0),
        (-1.0, 0.0),
        (0.0, 1.0),
        (0.0, -1.0),
        normalize(1.0, 1.0).expect("fixed chase direction"),
        normalize(1.0, -1.0).expect("fixed chase direction"),
        normalize(-1.0, 1.0).expect("fixed chase direction"),
        normalize(-1.0, -1.0).expect("fixed chase direction"),
    ] {
        let tx = (x.abs() > 0.000001).then_some(extent_x / x.abs());
        let tz = (z.abs() > 0.000001).then_some(extent_z / z.abs());
        let distance = match (tx, tz) {
            (Some(tx), Some(tz)) => tx.min(tz),
            (Some(tx), None) => tx,
            (None, Some(tz)) => tz,
            (None, None) => continue,
        } + __position_epsilon * 2.0;
        let point = Vec3 {
            x: center.x + x * distance,
            y: end.y,
            z: center.z + z * distance,
        };
        if points
            .iter()
            .all(|existing| planar_distance(*existing, point) > __position_epsilon)
        {
            points.push(point);
        }
    }
    if points.is_empty() {
        return Err(Unavailable::RouteGeometry.into());
    }

    Ok(points)

}

fn normalize(x: f32, z: f32) -> Option<(f32, f32)> {

    let length = x.hypot(z);

    (length.is_finite() && length > 0.000001).then_some((x / length, z / length))

}

fn connected_route(
    start: Vec3,
    end: Vec3,
    start_floor: f32,
    support: SupportObservation,
    geometry: &Geometry,
    current: &dyn Fn() -> bool,
) -> Result<Route, WorkError> {

    let direct_distance = planar_distance(start, end);
    let half = support.body_half_extents;
    let step = (half.x.min(half.z) * 0.75).clamp(0.5, 1.5);
    if !direct_distance.is_finite() || direct_distance <= 0.001 || !step.is_finite() {
        return Err(Unavailable::RouteGeometry.into());
    }
    let detour = (direct_distance * 0.5).clamp(step * 6.0, __max_detour);
    let minimum_x = start.x.min(end.x) - detour;
    let maximum_x = start.x.max(end.x) + detour;
    let minimum_z = start.z.min(end.z) - detour;
    let maximum_z = start.z.max(end.z) + detour;
    drop(route_triangles(
        geometry,
        start,
        end,
        detour + half.x.max(half.z),
        current,
    )?);

    let start_point = Vec3 {
        y: start_floor + support.root_clearance,
        ..start
    };
    let start_key = node_key(0, 0, start_floor)?;
    let mut open = BinaryHeap::new();
    let mut costs = HashMap::from([(start_key, 0.0_f32)]);
    let mut points = HashMap::from([(start_key, start_point)]);
    let mut parents = HashMap::new();
    let mut visited = 0_usize;
    let mut edges = 0_usize;
    open.push(OpenNode {
        key: start_key,
        point: start_point,
        cost: 0.0,
        score: planar_distance(start_point, end),
    });

    while let Some(node) = open.pop() {
        if !current() {
            return Err(WorkError::Cancelled);
        }
        if costs
            .get(&node.key)
            .is_none_or(|cost| node.cost > *cost + __position_epsilon)
        {
            continue;
        }
        visited += 1;
        if visited > __max_search_nodes {
            return Err(Unavailable::RouteSearch.into());
        }
        if planar_distance(node.point, end) <= step * 1.5
            && let Some(end_point) = walk_segment(
                node.point,
                end,
                node.point.y - support.root_clearance,
                support,
                geometry,
                current,
            )?
        {
            let mut route = rebuild(node.key, &parents, &points)?;
            route.push(end_point);
            shorten(&mut route, support, geometry, current)?;
            return Ok(Route {
                distance: path_distance(&route),
                points: route,
                kind: RouteKind::Connected,
            });
        }

        for (dx, dz) in [
            (-1, -1), (-1, 0), (-1, 1), (0, -1),
            (0, 1), (1, -1), (1, 0), (1, 1),
        ] {
            edges += 1;
            if edges > __max_search_edges {
                return Err(Unavailable::RouteSearch.into());
            }
            if edges % 64 == 0 && !current() {
                return Err(WorkError::Cancelled);
            }
            let grid_x = node.key.x + dx;
            let grid_z = node.key.z + dz;
            let candidate = Vec3 {
                x: start.x + grid_x as f32 * step,
                y: node.point.y,
                z: start.z + grid_z as f32 * step,
            };
            if candidate.x < minimum_x
                || candidate.x > maximum_x
                || candidate.z < minimum_z
                || candidate.z > maximum_z
            {
                continue;
            }
            let Some(candidate) = walk_segment(
                node.point,
                candidate,
                node.point.y - support.root_clearance,
                support,
                geometry,
                current,
            )? else {
                continue;
            };
            let key = node_key(
                grid_x,
                grid_z,
                candidate.y - support.root_clearance,
            )?;
            let cost = node.cost + planar_distance(node.point, candidate);
            if costs
                .get(&key)
                .is_some_and(|previous| cost >= *previous - __position_epsilon)
            {
                continue;
            }
            costs.insert(key, cost);
            points.insert(key, candidate);
            parents.insert(key, node.key);
            open.push(OpenNode {
                key,
                point: candidate,
                cost,
                score: cost + planar_distance(candidate, end),
            });
        }
    }

    Err(Unavailable::RouteSearch.into())

}

fn node_key(x: i32, z: i32, floor: f32) -> Result<NodeKey, WorkError> {

    if !floor.is_finite() || floor.abs() > 1_000_000.0 {
        return Err(Unavailable::RouteGeometry.into());
    }
    let level = (floor / __position_epsilon).round();
    if level < i32::MIN as f32 || level > i32::MAX as f32 {
        return Err(Unavailable::RouteGeometry.into());
    }

    Ok(NodeKey {
        x,
        z,
        level: level as i32,
    })

}

fn rebuild(
    mut key: NodeKey,
    parents: &HashMap<NodeKey, NodeKey>,
    points: &HashMap<NodeKey, Vec3>,
) -> Result<Vec<Vec3>, WorkError> {

    let mut route = Vec::new();
    loop {
        route.push(points.get(&key).copied().ok_or(Unavailable::RouteGeometry)?);
        let Some(parent) = parents.get(&key).copied() else {
            break;
        };
        key = parent;
        if route.len() > __max_search_nodes {
            return Err(Unavailable::RouteSearch.into());
        }
    }
    route.reverse();

    Ok(route)

}

fn shorten(
    route: &mut Vec<Vec3>,
    support: SupportObservation,
    geometry: &Geometry,
    current: &dyn Fn() -> bool,
) -> Result<(), WorkError> {

    let mut anchor = 0_usize;
    while anchor + 2 < route.len() {
        if !current() {
            return Err(WorkError::Cancelled);
        }
        let mut probe = route.len() - 1;
        let mut replacement = None;
        while probe > anchor + 1 {
            if let Some(end) = walk_segment(
                route[anchor],
                route[probe],
                route[anchor].y - support.root_clearance,
                support,
                geometry,
                current,
            )? {
                replacement = Some((probe, end));
                break;
            }
            probe -= 1;
        }
        if let Some((probe, end)) = replacement {
            route[probe] = end;
            route.drain(anchor + 1..probe);
        }
        anchor += 1;
    }

    Ok(())

}

fn starting_floor(
    start: Vec3,
    support: SupportObservation,
    geometry: &Geometry,
    current: &dyn Fn() -> bool,
) -> Result<f32, WorkError> {

    let expected = start.y - support.root_clearance;
    let padding = support.body_half_extents.x.max(support.body_half_extents.z);
    let indices = route_triangles(geometry, start, start, padding, current)?;
    floor_near(
        geometry,
        &indices,
        start.x,
        start.z,
        expected,
        numeric_tolerance(expected),
        support.max_slope_degrees,
    )
    .ok_or(Unavailable::SupportState.into())

}

fn walk_segment(
    start: Vec3,
    end: Vec3,
    start_floor: f32,
    support: SupportObservation,
    geometry: &Geometry,
    current: &dyn Fn() -> bool,
) -> Result<Option<Vec3>, WorkError> {

    let length = planar_distance(start, end);
    let sample_stride = (support.body_half_extents.x.min(support.body_half_extents.z) * 0.2)
        .clamp(0.1, 0.25);
    if !length.is_finite() || length <= 0.001 || !sample_stride.is_finite() {
        return Ok(None);
    }
    let samples = (length / sample_stride).ceil() as usize;
    if !(1..=__max_segment_samples).contains(&samples) {
        return Err(Unavailable::RouteSearch.into());
    }
    let padding = support.body_half_extents.x.max(support.body_half_extents.z);
    let indices = route_triangles(geometry, start, end, padding, current)?;
    let slope = support.max_slope_degrees.to_radians().tan();
    if !slope.is_finite() || slope < 0.0 {
        return Err(Unavailable::SupportState.into());
    }
    let step_length = length / samples as f32;
    let mut floor = start_floor;
    let mut end_point = start;
    let mut previous_root = Vec3 {
        y: start_floor + support.root_clearance,
        ..start
    };
    for index in 0..=samples {
        if index % 16 == 0 && !current() {
            return Err(WorkError::Cancelled);
        }
        let amount = index as f32 / samples as f32;
        let x = start.x + (end.x - start.x) * amount;
        let z = start.z + (end.z - start.z) * amount;
        let tolerance = if index == 0 {
            numeric_tolerance(floor)
        } else {
            slope * step_length + numeric_tolerance(floor)
        };
        let Some(next_floor) = floor_near(
            geometry,
            &indices,
            x,
            z,
            floor,
            tolerance,
            support.max_slope_degrees,
        ) else {
            return Ok(None);
        };
        let root = Vec3 {
            x,
            y: next_floor + support.root_clearance,
            z,
        };
        if index > 0
            && (!support_interval(
                geometry,
                &indices,
                previous_root,
                root,
                floor,
                next_floor,
                support.max_slope_degrees,
            ) || !body_sweep_clear(
                geometry,
                &indices,
                previous_root,
                root,
                floor,
                next_floor,
                support,
            )?)
        {
            return Ok(None);
        }
        if !body_clear(geometry, &indices, root, next_floor, support)? {
            return Ok(None);
        }
        floor = next_floor;
        previous_root = root;
        end_point = root;
    }

    Ok(Some(end_point))

}

#[allow(clippy::too_many_arguments)]
fn floor_near(
    geometry: &Geometry,
    indices: &[usize],
    x: f32,
    z: f32,
    expected: f32,
    tolerance: f32,
    max_slope_degrees: f32,
) -> Option<f32> {

    indices
        .iter()
        .filter_map(|index| geometry.triangles.get(*index))
        .filter(|triangle| triangle.floor_like)
        .filter(|triangle| triangle_slope(triangle.points) <= max_slope_degrees)
        .filter_map(|triangle| surface_y(triangle.points, x, z))
        .filter(|height| (height - expected).abs() <= tolerance)
        .min_by(|left, right| {
            (left - expected)
                .abs()
                .total_cmp(&(right - expected).abs())
        })

}

fn surface_y(triangle: [Vec3; 3], x: f32, z: f32) -> Option<f32> {

    let [a, b, c] = triangle;
    let denominator = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
    if !denominator.is_finite() || denominator.abs() <= 0.000001 {
        return None;
    }
    let u = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / denominator;
    let v = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / denominator;
    let w = 1.0 - u - v;
    if u < -0.0001 || v < -0.0001 || w < -0.0001 {
        return None;
    }
    let y = u * a.y + v * b.y + w * c.y;

    y.is_finite().then_some(y)

}

fn triangle_slope(triangle: [Vec3; 3]) -> f32 {

    let normal = cross(subtract(triangle[1], triangle[0]), subtract(triangle[2], triangle[0]));

    normal.x.hypot(normal.z).atan2(normal.y.abs()).to_degrees()

}

#[allow(clippy::too_many_arguments)]
fn support_interval(
    geometry: &Geometry,
    indices: &[usize],
    start: Vec3,
    end: Vec3,
    start_floor: f32,
    end_floor: f32,
    max_slope_degrees: f32,
) -> bool {

    let length = planar_distance(start, end);
    if !length.is_finite() || length <= 0.0 {
        return false;
    }
    let mut intervals = indices
        .iter()
        .filter_map(|index| geometry.triangles.get(*index))
        .filter(|triangle| {
            triangle.floor_like && triangle_slope(triangle.points) <= max_slope_degrees
        })
        .filter_map(|triangle| projected_interval(triangle.points, start, end).map(|range| (triangle, range)))
        .filter(|(triangle, (low, high))| {
            [*low, *high].into_iter().all(|amount| {
                let x = start.x + (end.x - start.x) * amount;
                let z = start.z + (end.z - start.z) * amount;
                let expected = start_floor + (end_floor - start_floor) * amount;
                surface_y(triangle.points, x, z)
                    .is_some_and(|height| (height - expected).abs() <= numeric_tolerance(expected))
            })
        })
        .map(|(_, range)| range)
        .collect::<Vec<_>>();
    intervals.sort_by(|left, right| left.0.total_cmp(&right.0));
    let gap = (__position_epsilon / length).min(0.25);
    let mut covered = 0.0_f32;
    for (low, high) in intervals {
        if low > covered + gap {
            return false;
        }
        covered = covered.max(high);
        if covered >= 1.0 - gap {
            return true;
        }
    }

    false

}

fn projected_interval(triangle: [Vec3; 3], start: Vec3, end: Vec3) -> Option<(f32, f32)> {

    let start_weights = barycentric(triangle, start.x, start.z)?;
    let end_weights = barycentric(triangle, end.x, end.z)?;
    let mut low = 0.0_f32;
    let mut high = 1.0_f32;
    for (start, end) in start_weights.into_iter().zip(end_weights) {
        let delta = end - start;
        if delta.abs() <= 0.000001 {
            if start < -0.0001 {
                return None;
            }
            continue;
        }
        let crossing = (-0.0001 - start) / delta;
        if delta > 0.0 {
            low = low.max(crossing);
        } else {
            high = high.min(crossing);
        }
        if low > high {
            return None;
        }
    }

    Some((low.clamp(0.0, 1.0), high.clamp(0.0, 1.0)))

}

fn barycentric(triangle: [Vec3; 3], x: f32, z: f32) -> Option<[f32; 3]> {

    let [a, b, c] = triangle;
    let denominator = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
    if !denominator.is_finite() || denominator.abs() <= 0.000001 {
        return None;
    }
    let u = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / denominator;
    let v = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / denominator;

    Some([u, v, 1.0 - u - v])

}

fn body_sweep_clear(
    geometry: &Geometry,
    indices: &[usize],
    start: Vec3,
    end: Vec3,
    start_floor: f32,
    end_floor: f32,
    support: SupportObservation,
) -> Result<bool, WorkError> {

    let start_center = add(start, support.body_center_from_root);
    let end_center = add(end, support.body_center_from_root);
    let center = Vec3 {
        x: (start_center.x + end_center.x) * 0.5,
        y: (start_center.y + end_center.y) * 0.5,
        z: (start_center.z + end_center.z) * 0.5,
    };
    let half = Vec3 {
        x: support.body_half_extents.x + (end_center.x - start_center.x).abs() * 0.5,
        y: support.body_half_extents.y + (end_center.y - start_center.y).abs() * 0.5,
        z: support.body_half_extents.z + (end_center.z - start_center.z).abs() * 0.5,
    };
    let floor = start_floor.min(end_floor);
    for index in indices {
        let triangle = geometry
            .triangles
            .get(*index)
            .ok_or(Unavailable::RouteGeometry)?;
        if triangle.floor_like
            && triangle.maximum.y <= floor + numeric_tolerance(floor)
        {
            continue;
        }
        if triangle_aabb(triangle.points, center, half) {
            return Ok(false);
        }
    }

    Ok(true)

}

fn body_clear(
    geometry: &Geometry,
    indices: &[usize],
    root: Vec3,
    floor: f32,
    support: SupportObservation,
) -> Result<bool, WorkError> {

    let center = Vec3 {
        x: root.x + support.body_center_from_root.x,
        y: root.y + support.body_center_from_root.y,
        z: root.z + support.body_center_from_root.z,
    };
    let half = support.body_half_extents;
    for index in indices {
        let triangle = geometry
            .triangles
            .get(*index)
            .ok_or(Unavailable::RouteGeometry)?;
        if triangle.floor_like
            && triangle.maximum.y <= floor + numeric_tolerance(floor)
        {
            continue;
        }
        if triangle_aabb(triangle.points, center, half) {
            return Ok(false);
        }
    }

    Ok(true)

}

fn add(left: Vec3, right: Vec3) -> Vec3 {

    Vec3 {
        x: left.x + right.x,
        y: left.y + right.y,
        z: left.z + right.z,
    }

}

fn path_distance(points: &[Vec3]) -> f32 {

    points
        .windows(2)
        .map(|segment| planar_distance(segment[0], segment[1]))
        .sum()

}

fn numeric_tolerance(value: f32) -> f32 {

    __position_epsilon.max(value.abs() * f32::EPSILON * 32.0)

}

fn triangle_aabb(triangle: [Vec3; 3], center: Vec3, half: Vec3) -> bool {

    let points = triangle.map(|point| subtract(point, center));
    let edges = [
        subtract(points[1], points[0]),
        subtract(points[2], points[1]),
        subtract(points[0], points[2]),
    ];
    let axes = [
        Vec3 { x: 1.0, y: 0.0, z: 0.0 },
        Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        Vec3 { x: 0.0, y: 0.0, z: 1.0 },
    ];
    let normal = cross(edges[0], edges[1]);
    if axes
        .iter()
        .chain(std::iter::once(&normal))
        .any(|axis| separated(points, *axis, half))
    {
        return false;
    }
    for edge in edges {
        for axis in axes {
            if separated(points, cross(edge, axis), half) {
                return false;
            }
        }
    }

    true

}

fn separated(points: [Vec3; 3], axis: Vec3, half: Vec3) -> bool {

    if length_squared(axis) <= 0.0000001 {
        return false;
    }
    let values = points.map(|point| dot(point, axis));
    let minimum = values[0].min(values[1]).min(values[2]);
    let maximum = values[0].max(values[1]).max(values[2]);
    let radius = half.x * axis.x.abs() + half.y * axis.y.abs() + half.z * axis.z.abs();

    minimum > radius || maximum < -radius

}

pub(super) fn subtract(left: Vec3, right: Vec3) -> Vec3 {

    Vec3 { x: left.x - right.x, y: left.y - right.y, z: left.z - right.z }

}

pub(super) fn cross(left: Vec3, right: Vec3) -> Vec3 {

    Vec3 {
        x: left.y * right.z - left.z * right.y,
        y: left.z * right.x - left.x * right.z,
        z: left.x * right.y - left.y * right.x,
    }

}

pub(super) fn dot(left: Vec3, right: Vec3) -> f32 {

    left.x * right.x + left.y * right.y + left.z * right.z

}

pub(super) fn length_squared(vector: Vec3) -> f32 {

    dot(vector, vector)

}

}
mod worker {
#[cfg(test)]
use super::recommend;
use super::{Completion, Request, WorkError, build_geometry, recommend_with_geometry};
use crate::services::players::PlayerKey;
use crate::shared::latest_slot::LatestSlot;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering as AtomicOrdering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Debug, Default)]
struct Mailbox {
    request: LatestSlot<(u64, u64, Request)>,
    result: LatestSlot<(u64, u64, Completion)>,
    current: AtomicU64,
    #[cfg(test)]
    geometry_builds: AtomicU64,
    #[cfg(test)]
    completions: AtomicU64,
    #[cfg(test)]
    pause: std::sync::Mutex<
        Option<(
            std::sync::mpsc::SyncSender<()>,
            std::sync::mpsc::Receiver<()>,
        )>,
    >,
}

pub(crate) struct Worker {
    mailbox: Arc<Mailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    sequence: u64,
    identity: Option<(usize, PlayerKey, usize)>,
}

impl Worker {
    pub(crate) fn spawn() -> Result<Self, String> {
        let mailbox = Arc::new(Mailbox::default());
        let worker_mailbox = Arc::clone(&mailbox);
        let running = Arc::new(AtomicBool::new(true));
        let worker_running = Arc::clone(&running);
        let thread = thread::Builder::new()
            .name("a7omic-violence-chase".to_string())
            .spawn(move || {
                let mut geometry_source: Option<Request> = None;
                let mut geometry = None;
                while worker_running.load(AtomicOrdering::Acquire) {
                    let Some((epoch, sequence, request)) =
                        worker_mailbox.request.wait(Duration::from_millis(50))
                    else {
                        continue;
                    };
                    if !worker_running.load(AtomicOrdering::Acquire) {
                        break;
                    }
                    let current_request = || {
                        worker_running.load(AtomicOrdering::Acquire)
                            && worker_mailbox.current.load(AtomicOrdering::Acquire) == epoch
                    };
                    #[cfg(test)]
                    {
                        let pause = worker_mailbox.pause.lock().expect("worker pause").take();
                        if let Some((started, resume)) = pause {
                            let _ = started.send(());
                            let _ = resume.recv_timeout(Duration::from_secs(2));
                        }
                    }
                    if geometry_source.as_ref().is_none_or(|source| {
                        source.source_data_model != request.source_data_model
                            || !Arc::ptr_eq(&source.depth, &request.depth)
                            || !super::super::__chase_source::same_world(
                                &source.world,
                                &request.world,
                            )
                    }) {
                        let next = match build_geometry(
                            &request.depth,
                            &request.world,
                            &current_request,
                        ) {
                            Ok(geometry) => Ok(Arc::new(geometry)),
                            Err(WorkError::Unavailable(unavailable)) => Err(unavailable),
                            Err(WorkError::Cancelled) => continue,
                        };
                        #[cfg(test)]
                        worker_mailbox
                            .geometry_builds
                            .fetch_add(1, AtomicOrdering::Relaxed);
                        geometry_source = Some(request.clone());
                        geometry = Some(next);
                    }
                    let result = match geometry.as_ref().expect("chase geometry cache missing") {
                        Ok(geometry) => {
                            match recommend_with_geometry(&request, geometry, &current_request) {
                                Ok(recommendation) => Ok(recommendation),
                                Err(WorkError::Unavailable(unavailable)) => Err(unavailable),
                                Err(WorkError::Cancelled) => continue,
                            }
                        }
                        Err(unavailable) => Err(*unavailable),
                    };
                    if current_request() {
                        #[cfg(test)]
                        worker_mailbox
                            .completions
                            .fetch_add(1, AtomicOrdering::Relaxed);
                        worker_mailbox.result.publish((
                            epoch,
                            sequence,
                            Completion {
                                source: request,
                                result,
                            },
                        ));
                    }
                }
            })
            .map_err(|error| format!("violence district chase worker could not start: {error}"))?;

        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
            sequence: 0,
            identity: None,
        })
    }

    pub(crate) fn submit(&mut self, request: Request) -> u64 {
        let identity = (
            request.source_data_model,
            request.local.key,
            request.local.character_address,
        );
        if self.identity != Some(identity) {
            self.cancel();
            self.identity = Some(identity);
        }
        self.sequence = self.sequence.wrapping_add(1).max(1);
        self.mailbox.request.publish((
            self.mailbox.current.load(AtomicOrdering::Acquire),
            self.sequence,
            request,
        ));
        self.sequence
    }

    pub(crate) fn cancel(&mut self) {
        self.identity = None;
        self.sequence = self.sequence.wrapping_add(1).max(1);
        self.mailbox
            .current
            .store(self.sequence, AtomicOrdering::Release);
        self.mailbox.request.take();
        self.mailbox.result.take();
        self.mailbox.request.wake();
    }

    pub(crate) fn take(&self) -> Option<(u64, Completion)> {
        let (epoch, sequence, completion) = self.mailbox.result.take()?;
        (epoch == self.mailbox.current.load(AtomicOrdering::Acquire))
            .then_some((sequence, completion))
    }

    pub(crate) fn stopped(&self) -> bool {
        self.thread.as_ref().is_some_and(JoinHandle::is_finished)
    }

    #[cfg(test)]
    pub(crate) fn geometry_builds(&self) -> u64 {
        self.mailbox.geometry_builds.load(AtomicOrdering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn pause(
        &self,
        started: std::sync::mpsc::SyncSender<()>,
        resume: std::sync::mpsc::Receiver<()>,
    ) {
        *self.mailbox.pause.lock().expect("worker pause") = Some((started, resume));
    }

    #[cfg(test)]
    pub(crate) fn completions(&self) -> u64 {
        self.mailbox.completions.load(AtomicOrdering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn completed_for_test(source: Request) -> Self {
        let mailbox = Arc::new(Mailbox::default());
        let result = recommend(&source);
        let identity = Some((
            source.source_data_model,
            source.local.key,
            source.local.character_address,
        ));
        mailbox
            .result
            .publish((0, 1, Completion { source, result }));
        Self {
            mailbox,
            running: Arc::new(AtomicBool::new(true)),
            thread: None,
            sequence: 1,
            identity,
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.running.store(false, AtomicOrdering::Release);
        self.mailbox.current.fetch_add(1, AtomicOrdering::Release);
        self.mailbox.request.wake();
        drop(self.thread.take());
    }
}
}

use geometry::{Geometry, build_geometry};
use route::find_route;
pub(crate) use worker::Worker;

const __player_max_age_ms: u64 = 100;
const __min_speed: f32 = 0.1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Unavailable {
    NotChased,
    LocalState,
    KillerState,
    WorldState,
    RouteGeometry,
    RouteSearch,
    SupportState,
    Motion,
    NoWinningRoute,
}

impl Unavailable {
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::NotChased => "No current observed IsChased state",
            Self::LocalState => "Waiting for a fresh survivor position and motion snapshot",
            Self::KillerState => "Waiting for a fresh Killer position and motion snapshot",
            Self::WorldState => "Waiting for fresh pallet and window state",
            Self::RouteGeometry => "Waiting for current visual route geometry",
            Self::RouteSearch => "Connected route search exceeded its bounded visual coverage",
            Self::SupportState => "Waiting for a fresh rig-correct grounded support observation",
            Self::Motion => "Waiting for observed survivor and Killer movement",
            Self::NoWinningRoute => "No visual route estimate beats the observed Killer interception",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RouteKind {
    Direct,
    Connected,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RouteGeometryEvidence {
    VisualMesh,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SupportObservation {
    pub(crate) source_data_model: usize,
    pub(crate) local: PlayerKey,
    pub(crate) character: usize,
    pub(crate) humanoid: usize,
    pub(crate) root: usize,
    pub(crate) root_position: Vec3,
    pub(crate) root_clearance: f32,
    pub(crate) body_center_from_root: Vec3,
    pub(crate) body_half_extents: Vec3,
    pub(crate) max_slope_degrees: f32,
    pub(crate) grounded: bool,
    pub(crate) observed_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Recommendation {
    pub(crate) source_data_model: usize,
    pub(crate) local: PlayerKey,
    pub(crate) character: usize,
    pub(crate) key: WorldEntityKey,
    pub(crate) kind: WorldEntityKind,
    pub(crate) position: Vec3,
    pub(crate) route: Arc<[Vec3]>,
    pub(crate) route_kind: RouteKind,
    pub(crate) geometry_evidence: RouteGeometryEvidence,
    pub(crate) local_seconds: f32,
    pub(crate) killer_seconds: f32,
    pub(crate) margin_seconds: f32,
    pub(crate) roster_sequence: u64,
    pub(crate) world_sequence: u64,
    pub(crate) captured_at_ms: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct Request {
    pub(crate) source_data_model: usize,
    pub(crate) local: Arc<PlayerSnapshot>,
    pub(crate) roster: PlayerRosterSnapshot,
    pub(crate) world: WorldSnapshot,
    pub(crate) depth: Arc<[DepthMesh]>,
    pub(crate) depth_observed_at: Instant,
    pub(crate) support: Option<SupportObservation>,
    pub(crate) chased: Option<bool>,
    pub(crate) mechanic_updated_at_ms: u64,
    pub(crate) now_ms: u64,
}

#[derive(Debug)]
pub(crate) struct Completion {
    pub(crate) source: Request,
    pub(crate) result: Result<Recommendation, Unavailable>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WorkError {
    Cancelled,
    Unavailable(Unavailable),
}

impl From<Unavailable> for WorkError {
    fn from(value: Unavailable) -> Self {
        Self::Unavailable(value)
    }
}

pub(crate) fn recommend(request: &Request) -> Result<Recommendation, Unavailable> {
    let current = || true;
    let geometry = match build_geometry(&request.depth, &request.world, &current) {
        Ok(geometry) => geometry,
        Err(WorkError::Unavailable(unavailable)) => return Err(unavailable),
        Err(WorkError::Cancelled) => return Err(Unavailable::RouteGeometry),
    };

    match recommend_with_geometry(request, &geometry, &current) {
        Ok(recommendation) => Ok(recommendation),
        Err(WorkError::Unavailable(unavailable)) => Err(unavailable),
        Err(WorkError::Cancelled) => Err(Unavailable::RouteGeometry),
    }
}

fn recommend_with_geometry(
    request: &Request,
    geometry: &Geometry,
    current: &dyn Fn() -> bool,
) -> Result<Recommendation, WorkError> {
    if !current() {
        return Err(WorkError::Cancelled);
    }
    if request.chased != Some(true) {
        return Err(Unavailable::NotChased.into());
    }
    if request.source_data_model == 0 || stale(request.mechanic_updated_at_ms, request.now_ms) {
        return Err(Unavailable::NotChased.into());
    }
    let local = request.local.as_ref();
    if local.sequence == 0
        || stale(local.updated_at_ms, request.now_ms)
        || !super::__action_types::fresh_state(local.state_updated_at_ms, request.now_ms)
        || super::player_role::detect_player_role(local)
            != super::player_role::ViolenceDistrictRole::Survivor
        || !super::player_role::can_act(local)
    {
        return Err(Unavailable::LocalState.into());
    }
    if !request.world.fresh(request.now_ms) {
        return Err(Unavailable::WorldState.into());
    }
    if !super::__chase_source::geometry_fresh(request.depth_observed_at, Instant::now()) {
        return Err(Unavailable::RouteGeometry.into());
    }
    let local_position = local.position.ok_or(Unavailable::LocalState)?;
    let local_velocity = local
        .root_velocity
        .filter(|velocity| planar_speed(Some(*velocity)).is_some())
        .ok_or(Unavailable::Motion)?;
    let support = current_support(request, local).ok_or(Unavailable::SupportState)?;
    let killers = request
        .roster
        .players
        .iter()
        .filter(|player| {
            player.key != local.key
                && current_player(&request.roster, player, request.now_ms)
                && super::player_role::detect_player_role(player)
                    == super::player_role::ViolenceDistrictRole::Killer
                && super::player_role::can_act(player)
        })
        .map(|player| Some((player.position?, planar_speed(player.root_velocity)?)))
        .collect::<Option<Vec<_>>>()
        .ok_or(Unavailable::Motion)?;
    if killers.is_empty() {
        return Err(Unavailable::KillerState.into());
    }
    let mut found_route = false;
    let mut search_incomplete = false;
    let mut best = None;

    for entity in request.world.entities.iter().filter(|entity| {
        matches!(
            entity.kind,
            WorldEntityKind::Pallet | WorldEntityKind::Window
        ) && (entity.kind != WorldEntityKind::Pallet
            || entity.pallet_state == Some(PalletState::Available))
            && entity.key.address != 0
            && entity.key.generation != 0
            && !entity.geometry.is_empty()
            && entity.geometry.iter().any(|part| part.mesh.is_some())
    }) {
        if !current() {
            return Err(WorkError::Cancelled);
        }
        let route = match find_route(
            local_position,
            entity.position,
            support,
            entity.key,
            geometry,
            current,
        ) {
            Ok(route) => route,
            Err(WorkError::Cancelled) => return Err(WorkError::Cancelled),
            Err(WorkError::Unavailable(Unavailable::RouteSearch)) => {
                search_incomplete = true;
                continue;
            }
            Err(WorkError::Unavailable(_)) => continue,
        };
        found_route = true;
        let Some(first_segment) = route.points.windows(2).next() else {
            continue;
        };
        if toward_speed(Some(local_velocity), first_segment[0], first_segment[1]).is_none() {
            continue;
        }
        let local_speed = planar_speed(Some(local_velocity)).ok_or(Unavailable::Motion)?;
        let local_seconds = route.distance / local_speed;
        let margin_seconds = killers
            .iter()
            .filter_map(|(position, speed)| {
                route_margin(&route.points, local_speed, *position, *speed)
            })
            .min_by(|left, right| left.total_cmp(right));
        let Some(margin_seconds) = margin_seconds else {
            continue;
        };
        if !margin_seconds.is_finite() || margin_seconds <= 0.0 {
            continue;
        }
        let killer_seconds = local_seconds + margin_seconds;
        let recommendation = Recommendation {
            source_data_model: request.source_data_model,
            local: local.key,
            character: local.character_address,
            key: entity.key,
            kind: entity.kind,
            position: entity.position,
            route: Arc::from(route.points),
            route_kind: route.kind,
            geometry_evidence: RouteGeometryEvidence::VisualMesh,
            local_seconds,
            killer_seconds,
            margin_seconds,
            roster_sequence: request.roster.sequence,
            world_sequence: request.world.sequence,
            captured_at_ms: request
                .mechanic_updated_at_ms
                .min(support.observed_at_ms)
                .min(request.roster.updated_at_ms)
                .min(local.updated_at_ms)
                .min(request.now_ms),
        };
        if best.as_ref().is_none_or(|current: &Recommendation| {
            compare(&recommendation, current) == Ordering::Greater
        }) {
            best = Some(recommendation);
        }
    }

    best.ok_or_else(|| {
        WorkError::Unavailable(if found_route {
            Unavailable::NoWinningRoute
        } else if search_incomplete {
            Unavailable::RouteSearch
        } else {
            Unavailable::RouteGeometry
        })
    })
}

fn compare(left: &Recommendation, right: &Recommendation) -> Ordering {
    left.margin_seconds
        .total_cmp(&right.margin_seconds)
        .then_with(|| right.local_seconds.total_cmp(&left.local_seconds))
        .then_with(|| right.key.address.cmp(&left.key.address))
}

fn current_player(roster: &PlayerRosterSnapshot, player: &PlayerSnapshot, now_ms: u64) -> bool {
    roster.status == PlayerRosterStatus::Ready
        && roster.sequence != 0
        && roster.updated_at_ms != 0
        && roster.updated_at_ms <= now_ms
        && now_ms - roster.updated_at_ms <= __player_max_age_ms
        && player.sequence == roster.sequence
        && player.updated_at_ms == roster.updated_at_ms
        && player.key.player_address != 0
        && player.key.generation != 0
        && player.character_address != 0
}

fn current_support(request: &Request, local: &PlayerSnapshot) -> Option<SupportObservation> {

    let support = request.support?;
    let root = local.part_addresses.get("HumanoidRootPart").copied()?;
    let finite = |point: Vec3| point.x.is_finite() && point.y.is_finite() && point.z.is_finite();
    let positive = |point: Vec3| {
        finite(point) && point.x > 0.0 && point.y > 0.0 && point.z > 0.0
    };
    let local_position = local.position?;
    let age_seconds = request
        .now_ms
        .checked_sub(support.observed_at_ms)? as f32
        / 1_000.0;
    let drift = Vec3 {
        x: local_position.x - support.root_position.x,
        y: local_position.y - support.root_position.y,
        z: local_position.z - support.root_position.z,
    };
    let observed_speed = local
        .root_velocity
        .filter(|velocity| finite(*velocity))
        .map(|velocity| {
            velocity
                .x
                .hypot(velocity.y)
                .hypot(velocity.z)
        })
        .unwrap_or(0.0);
    let maximum_drift = observed_speed * age_seconds + 0.02;
    (support.source_data_model == request.source_data_model
        && support.local == local.key
        && support.character == local.character_address
        && support.humanoid != 0
        && support.root == root
        && support.grounded
        && !stale(support.observed_at_ms, request.now_ms)
        && finite(support.root_position)
        && drift.x.hypot(drift.y).hypot(drift.z) <= maximum_drift
        && support.root_clearance.is_finite()
        && support.root_clearance > 0.0
        && finite(support.body_center_from_root)
        && positive(support.body_half_extents)
        && support.max_slope_degrees.is_finite()
        && (0.0..90.0).contains(&support.max_slope_degrees))
    .then_some(support)

}

fn stale(updated_at_ms: u64, now_ms: u64) -> bool {
    updated_at_ms == 0 || updated_at_ms > now_ms || now_ms - updated_at_ms > __player_max_age_ms
}

fn planar_speed(velocity: Option<Vec3>) -> Option<f32> {
    let velocity = velocity?;
    let speed = velocity.x.hypot(velocity.z);

    (speed.is_finite() && speed >= __min_speed).then_some(speed)
}

fn toward_speed(velocity: Option<Vec3>, start: Vec3, end: Vec3) -> Option<f32> {
    let velocity = velocity?;
    let dx = end.x - start.x;
    let dz = end.z - start.z;
    let distance = dx.hypot(dz);
    if !distance.is_finite() || distance <= 0.001 {
        return None;
    }
    let speed = velocity.x * (dx / distance) + velocity.z * (dz / distance);

    (speed.is_finite() && speed >= __min_speed).then_some(speed)
}

fn route_margin(
    route: &[Vec3],
    local_speed: f32,
    killer: Vec3,
    killer_speed: f32,
) -> Option<f32> {

    if route.len() < 2
        || !local_speed.is_finite()
        || local_speed < __min_speed
        || !killer_speed.is_finite()
        || killer_speed < __min_speed
    {
        return None;
    }
    let mut elapsed = 0.0_f32;
    let mut minimum = f32::INFINITY;
    for segment in route.windows(2) {
        let margin = segment_margin(
            segment[0],
            segment[1],
            local_speed,
            killer,
            killer_speed,
            elapsed,
        )?;
        minimum = minimum.min(margin);
        elapsed += planar_distance(segment[0], segment[1]) / local_speed;
    }

    minimum.is_finite().then_some(minimum)

}

fn segment_margin(
    start: Vec3,
    end: Vec3,
    local_speed: f32,
    killer: Vec3,
    killer_speed: f32,
    elapsed: f32,
) -> Option<f32> {

    let distance = planar_distance(start, end);
    if !distance.is_finite() || distance <= 0.001 || !elapsed.is_finite() || elapsed < 0.0 {
        return None;
    }
    let duration = distance / local_speed;
    let velocity = Vec3 {
        x: (end.x - start.x) / distance * local_speed,
        y: 0.0,
        z: (end.z - start.z) / distance * local_speed,
    };
    let offset = Vec3 {
        x: start.x - killer.x,
        y: 0.0,
        z: start.z - killer.z,
    };
    if first_interception_at(offset, velocity, killer_speed, elapsed, duration).is_some() {
        return Some(0.0);
    }
    let margin = |time: f32| {
        let x = offset.x + velocity.x * time;
        let z = offset.z + velocity.z * time;
        x.hypot(z) / killer_speed - elapsed - time
    };
    let mut low = 0.0_f32;
    let mut high = duration;
    for _ in 0..40 {
        let third = (high - low) / 3.0;
        let left = low + third;
        let right = high - third;
        if margin(left) <= margin(right) {
            high = right;
        } else {
            low = left;
        }
    }

    [margin(0.0), margin(duration), margin((low + high) * 0.5)]
        .into_iter()
        .filter(|value| value.is_finite())
        .min_by(f32::total_cmp)
}

fn first_interception(
    offset: Vec3,
    velocity: Vec3,
    killer_speed: f32,
    duration: f32,
) -> Option<f32> {

    first_interception_at(offset, velocity, killer_speed, 0.0, duration)

}

fn first_interception_at(
    offset: Vec3,
    velocity: Vec3,
    killer_speed: f32,
    elapsed: f32,
    duration: f32,
) -> Option<f32> {
    if !elapsed.is_finite() || elapsed < 0.0 || !duration.is_finite() || duration < 0.0 {
        return None;
    }
    let a = velocity.x * velocity.x + velocity.z * velocity.z - killer_speed * killer_speed;
    let reach = killer_speed * elapsed;
    let b = 2.0 * (offset.x * velocity.x + offset.z * velocity.z - killer_speed * reach);
    let c = offset.x * offset.x + offset.z * offset.z - reach * reach;
    if c <= f32::EPSILON {
        return Some(0.0);
    }
    if a.abs() <= 0.000001 {
        if b.abs() <= 0.000001 {
            return None;
        }
        let time = -c / b;
        return (time >= 0.0 && time <= duration).then_some(time);
    }
    let discriminant = b * b - 4.0 * a * c;
    if !discriminant.is_finite() || discriminant < 0.0 {
        return None;
    }
    let root = discriminant.sqrt();
    let first = (-b - root) / (2.0 * a);
    let second = (-b + root) / (2.0 * a);

    [first, second]
        .into_iter()
        .filter(|time| time.is_finite() && *time >= 0.0 && *time <= duration)
        .min_by(f32::total_cmp)
}

fn planar_distance(left: Vec3, right: Vec3) -> f32 {
    (right.x - left.x).hypot(right.z - left.z)
}

#[cfg(test)]
pub(super) mod tests {
use super::*;
use std::collections::HashMap;
use std::thread;
use std::time::Duration;

use crate::services::players::{PlayerKey, PlayerLifeState};
use crate::services::world::{WorldEntitySnapshot, WorldPartGeometry};
use crate::shared::frame::MeshVertex;
use crate::shared::shared_math::{Mat3, Mat4};

const __now: u64 = 10_000;

fn player(address: usize, team: &str, position: Vec3, velocity: Vec3) -> PlayerSnapshot {
    PlayerSnapshot {
        key: PlayerKey {
            player_address: address,
            generation: 1,
        },
        address,
        character_address: address + 1,
        team_name: Some(team.to_string()),
        health: 100.0,
        max_health: 100.0,
        life_state: PlayerLifeState::Alive,
        position: Some(position),
        root_velocity: Some(velocity),
        part_addresses: HashMap::from([("HumanoidRootPart".to_string(), address + 2)]),
        part_sizes: HashMap::from([(
            "HumanoidRootPart".to_string(),
            Vec3 {
                x: 2.0,
                y: 4.0,
                z: 2.0,
            },
        )]),
        state_updated_at_ms: __now,
        updated_at_ms: __now,
        sequence: 7,
        ..Default::default()
    }
}

fn identity() -> Mat4 {
    Mat4 {
        data: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    }
}

fn floor(wall: bool) -> Arc<[DepthMesh]> {
    let mut vertices = vec![
        Vec3 {
            x: -20.0,
            y: 0.0,
            z: -20.0,
        },
        Vec3 {
            x: 20.0,
            y: 0.0,
            z: -20.0,
        },
        Vec3 {
            x: 20.0,
            y: 0.0,
            z: 20.0,
        },
        Vec3 {
            x: -20.0,
            y: 0.0,
            z: 20.0,
        },
    ];
    let mut indices = vec![0, 1, 2, 0, 2, 3];
    if wall {
        let base = vertices.len() as u32;
        vertices.extend([
            Vec3 {
                x: -3.0,
                y: 0.0,
                z: -2.0,
            },
            Vec3 {
                x: -3.0,
                y: 6.0,
                z: -2.0,
            },
            Vec3 {
                x: -3.0,
                y: 6.0,
                z: 2.0,
            },
            Vec3 {
                x: -3.0,
                y: 0.0,
                z: 2.0,
            },
        ]);
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Arc::from([DepthMesh {
        vertices: Arc::from(vertices),
        indices: Arc::from(indices),
        model: identity(),
    }])
}

fn floor_with_narrow_wall() -> Arc<[DepthMesh]> {
    let mut depth = floor(false).to_vec();
    let mut vertices = depth[0].vertices.to_vec();
    let mut indices = depth[0].indices.to_vec();
    let base = vertices.len() as u32;
    vertices.extend([
        Vec3 {
            x: -3.0,
            y: 0.1,
            z: 0.7,
        },
        Vec3 {
            x: -3.0,
            y: 3.9,
            z: 0.7,
        },
        Vec3 {
            x: -3.0,
            y: 3.9,
            z: 0.8,
        },
        Vec3 {
            x: -3.0,
            y: 0.1,
            z: 0.8,
        },
    ]);
    indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    depth[0].vertices = Arc::from(vertices);
    depth[0].indices = Arc::from(indices);

    Arc::from(depth)
}

fn stacked_floor_with_lower_wall() -> Arc<[DepthMesh]> {
    let mut depth = floor(false).to_vec();
    let mut vertices = depth[0].vertices.to_vec();
    let mut indices = depth[0].indices.to_vec();
    let upper = vertices.len() as u32;
    vertices.extend([
        Vec3 {
            x: -20.0,
            y: 5.0,
            z: -20.0,
        },
        Vec3 {
            x: 20.0,
            y: 5.0,
            z: -20.0,
        },
        Vec3 {
            x: 20.0,
            y: 5.0,
            z: 20.0,
        },
        Vec3 {
            x: -20.0,
            y: 5.0,
            z: 20.0,
        },
    ]);
    indices.extend([upper, upper + 1, upper + 2, upper, upper + 2, upper + 3]);
    let wall = vertices.len() as u32;
    vertices.extend([
        Vec3 {
            x: -3.0,
            y: 0.0,
            z: -20.0,
        },
        Vec3 {
            x: -3.0,
            y: 4.0,
            z: -20.0,
        },
        Vec3 {
            x: -3.0,
            y: 4.0,
            z: 20.0,
        },
        Vec3 {
            x: -3.0,
            y: 0.0,
            z: 20.0,
        },
    ]);
    indices.extend([wall, wall + 1, wall + 2, wall, wall + 2, wall + 3]);
    depth[0].vertices = Arc::from(vertices);
    depth[0].indices = Arc::from(indices);

    Arc::from(depth)
}

fn geometry(position: Vec3) -> Arc<[WorldPartGeometry]> {
    let vertices = Arc::from([
        Vec3 {
            x: -0.5,
            y: -0.5,
            z: -0.5,
        },
        Vec3 {
            x: 0.5,
            y: -0.5,
            z: -0.5,
        },
        Vec3 {
            x: 0.0,
            y: 0.5,
            z: 0.0,
        },
    ]);
    let indices = Arc::from([0_u32, 1, 2]);
    let render_vertices = Arc::from([
        MeshVertex {
            position: [-0.5, -0.5, -0.5],
            normal: [0.0; 3],
            joints: [0; 4],
            weights: [0.0; 4],
        },
        MeshVertex {
            position: [0.5, -0.5, -0.5],
            normal: [0.0; 3],
            joints: [0; 4],
            weights: [0.0; 4],
        },
        MeshVertex {
            position: [0.0, 0.5, 0.0],
            normal: [0.0; 3],
            joints: [0; 4],
            weights: [0.0; 4],
        },
    ]);
    Arc::from([WorldPartGeometry {
        address: position.x.abs() as usize + 100,
        position,
        rotation: Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        },
        size: Vec3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
        authored_scale: None,
        mesh_id: None,
        mesh: Some(Arc::new(crate::services::world::WorldMeshGeometry {
            vertices,
            triangles: Arc::from([crate::services::world::WorldMeshTriangle {
                vertices: [0, 1, 2],
            }]),
            edges: Arc::from([]),
            render_vertices,
            render_indices: indices,
            center: Vec3::default(),
            extent: Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
        })),
    }])
}

fn entity(address: usize, kind: WorldEntityKind, x: f32) -> WorldEntitySnapshot {
    let position = Vec3 { x, y: 2.0, z: 0.0 };

    WorldEntitySnapshot {
        key: WorldEntityKey {
            address,
            generation: 1,
        },
        kind,
        name: format!("{kind:?}"),
        position,
        distance: x.abs(),
        geometry: geometry(position),
        occlusion_parts: Arc::from([]),
        generator_activity: Default::default(),
        generator_progress: None,
        pallet_state: (kind == WorldEntityKind::Pallet).then_some(PalletState::Available),
    }
}

pub(crate) fn request(wall: bool) -> Request {
    let local = Arc::new(player(
        10,
        "Survivors",
        Vec3 {
            x: 0.0,
            y: 2.0,
            z: 0.0,
        },
        Vec3 {
            x: -4.0,
            y: 0.0,
            z: 0.0,
        },
    ));
    let killer = player(
        20,
        "Killer",
        Vec3 {
            x: 4.0,
            y: 2.0,
            z: 0.0,
        },
        Vec3 {
            x: -4.0,
            y: 0.0,
            z: 0.0,
        },
    );

    Request {
        source_data_model: 0x1000,
        roster: PlayerRosterSnapshot {
            sequence: 7,
            updated_at_ms: __now,
            status: PlayerRosterStatus::Ready,
            players: Arc::from([local.as_ref().clone(), killer]),
            ..Default::default()
        },
        world: WorldSnapshot {
            sequence: 8,
            updated_at_ms: __now,
            entities: Arc::from([
                entity(30, WorldEntityKind::Pallet, 3.0),
                entity(40, WorldEntityKind::Window, -6.0),
            ]),
        },
        local: Arc::clone(&local),
        depth: floor(wall),
        depth_observed_at: Instant::now(),
        support: Some(SupportObservation {
            source_data_model: 0x1000,
            local: local.key,
            character: local.character_address,
            humanoid: local.character_address + 10,
            root: local.part_addresses["HumanoidRootPart"],
            root_position: local.position.expect("fixture root"),
            root_clearance: 2.0,
            body_center_from_root: Vec3::default(),
            body_half_extents: Vec3 {
                x: 1.0,
                y: 2.0,
                z: 1.0,
            },
            max_slope_degrees: 45.0,
            grounded: true,
            observed_at_ms: __now,
        }),
        chased: Some(true),
        mechanic_updated_at_ms: __now,
        now_ms: __now,
    }
}

#[test]
fn chooses_the_visual_route_that_beats_interception_not_the_nearest_resource() {
    let result = recommend(&request(false)).expect("a visual route estimate");

    assert_eq!(result.key.address, 40);
    assert_eq!(result.kind, WorldEntityKind::Window);
    assert_eq!(result.route_kind, RouteKind::Direct);
    assert_eq!(result.geometry_evidence, RouteGeometryEvidence::VisualMesh);
    assert_eq!(result.route.len(), 2);
    assert!(result.margin_seconds > 0.0);
}

#[test]
fn chase_accepts_the_independent_current_local_snapshot() {
    let mut value = request(false);
    let local = Arc::make_mut(&mut value.local);
    local.sequence = 29;
    local.updated_at_ms = __now - 1;
    local.state_updated_at_ms = __now - 150;
    Arc::make_mut(&mut value.roster.players).swap(0, 1);
    value.roster.players = Arc::from([value.roster.players[0].clone()]);
    let result = recommend(&value).expect("independent local and remote publications are current");
    assert_eq!(result.key.address, 40);
}

#[test]
fn independent_local_motion_and_state_still_expire() {
    for change in 0..5 {
        let mut value = request(false);
        let local = Arc::make_mut(&mut value.local);
        match change {
            0 => local.updated_at_ms = __now - 101,
            1 => local.updated_at_ms = __now + 1,
            2 => local.state_updated_at_ms = __now - 501,
            3 => local.state_updated_at_ms = __now + 1,
            _ => local.sequence = 0,
        }
        assert_eq!(
            recommend(&value),
            Err(Unavailable::LocalState),
            "local change {change}"
        );
    }
}

#[test]
fn connected_search_routes_around_a_wall_instead_of_rejecting_the_endpoint() {
    let value = request(true);
    let current = || true;
    let geometry = build_geometry(&value.depth, &value.world, &current).expect("visual geometry");
    let route = find_route(
        value.local.position.expect("local position"),
        value.world.entities[1].position,
        value.support.expect("support"),
        value.world.entities[1].key,
        &geometry,
        &current,
    )
    .expect("connected visual route");

    assert_eq!(route.kind, RouteKind::Connected);
    assert!(route.points.len() > 2);
    assert!(route.distance > planar_distance(route.points[0], value.world.entities[1].position));
}

#[test]
fn a_stacked_floor_cannot_move_the_player_route_to_an_unreachable_upper_corridor() {
    let mut value = request(false);
    value.depth = stacked_floor_with_lower_wall();
    value.world.entities = Arc::from([value.world.entities[1].clone()]);

    assert_eq!(recommend(&value), Err(Unavailable::RouteSearch));
}

#[test]
fn lateral_interception_between_the_endpoints_rejects_the_route() {
    let mut value = request(false);
    Arc::make_mut(&mut value.local).root_velocity = Some(Vec3 {
        x: 10.0,
        y: 0.0,
        z: 0.0,
    });
    let killer = &mut Arc::make_mut(&mut value.roster.players)[1];
    killer.position = Some(Vec3 {
        x: 5.0,
        y: 2.0,
        z: 1.0,
    });
    killer.root_velocity = Some(Vec3 {
        x: 0.0,
        y: 0.0,
        z: 3.0,
    });
    value.world.entities = Arc::from([entity(50, WorldEntityKind::Window, 20.0)]);

    let contact = first_interception(
        Vec3 {
            x: -5.0,
            y: 0.0,
            z: -1.0,
        },
        Vec3 {
            x: 10.0,
            y: 0.0,
            z: 0.0,
        },
        3.0,
        2.0,
    )
    .unwrap();
    assert!((contact - 0.42224).abs() < 0.0001);
    assert_eq!(recommend(&value), Err(Unavailable::NoWinningRoute));
}

#[test]
fn stale_mechanic_source_is_rejected() {
    let mut value = request(false);
    value.mechanic_updated_at_ms = __now - __player_max_age_ms - 1;

    assert_eq!(recommend(&value), Err(Unavailable::NotChased));
}

#[test]
fn swept_root_volume_rejects_a_narrow_obstacle_between_point_rays() {
    let mut value = request(false);
    value.depth = floor_with_narrow_wall();
    let current = || true;
    let geometry = build_geometry(&value.depth, &value.world, &current).expect("visual geometry");
    let route = find_route(
        value.local.position.expect("local position"),
        value.world.entities[1].position,
        value.support.expect("support"),
        value.world.entities[1].key,
        &geometry,
        &current,
    )
    .expect("detour around the swept obstacle");

    assert_eq!(route.kind, RouteKind::Connected);
}

#[test]
fn target_geometry_blocks_before_the_final_contact_stride() {
    let mut value = request(false);
    let mut entities = value.world.entities.to_vec();
    entities[1].geometry = geometry(Vec3 {
        x: -3.0,
        y: 2.0,
        z: 0.0,
    });
    value.world.entities = Arc::from(entities);

    let result = recommend(&value).expect("a visual approach outside target geometry");
    let approach = *result.route.last().expect("route approach");
    assert!(planar_distance(approach, result.position) > 0.5);
}

#[test]
fn local_motion_away_from_a_resource_is_not_a_winning_route() {
    let mut value = request(false);
    value.world.entities = Arc::from([value.world.entities[1].clone()]);
    Arc::make_mut(&mut value.local).root_velocity = Some(Vec3 {
        x: 4.0,
        y: 0.0,
        z: 0.0,
    });
    value.roster.players = Arc::from([
        value.local.as_ref().clone(),
        value.roster.players[1].clone(),
    ]);

    assert_eq!(recommend(&value), Err(Unavailable::NoWinningRoute));
}

fn wait_result(worker: &Worker, sequence: u64) -> Option<Result<Recommendation, Unavailable>> {
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        if let Some((result_sequence, result)) = worker.take()
            && result_sequence == sequence
        {
            return Some(result.result);
        }
        thread::sleep(Duration::from_millis(5));
    }

    None
}

#[test]
fn worker_reuses_geometry_for_the_same_world_and_depth_generation() {
    let mut worker = Worker::spawn().expect("chase worker");
    let mut source = request(false);
    let first = worker.submit(source.clone());
    assert!(wait_result(&worker, first).is_some());
    assert_eq!(worker.geometry_builds(), 1);

    source.world.sequence += 1;
    let second = worker.submit(source);
    assert!(wait_result(&worker, second).is_some());
    assert_eq!(worker.geometry_builds(), 1);
}

#[test]
fn chase_and_motion_evidence_fail_closed() {
    let mut value = request(false);
    value.chased = None;
    assert_eq!(recommend(&value), Err(Unavailable::NotChased));

    value.chased = Some(true);
    Arc::make_mut(&mut value.local).root_velocity = Some(Vec3::default());
    value.roster.players = Arc::from([
        value.local.as_ref().clone(),
        value.roster.players[1].clone(),
    ]);
    assert_eq!(recommend(&value), Err(Unavailable::Motion));
}

#[test]
fn dropped_pallets_are_not_candidates() {
    let mut value = request(false);
    let mut entities = value.world.entities.to_vec();
    entities[1].geometry = Arc::from([]);
    entities[0].pallet_state = Some(PalletState::Dropped);
    value.world.entities = Arc::from(entities);

    assert_eq!(recommend(&value), Err(Unavailable::RouteGeometry));
}

#[test]
fn completed_routes_reject_changed_sources_and_expired_evidence() {
    let source = request(false);
    for change in 0..16 {
        let mut current = source.clone();
        let mut now_ms = __now;
        match change {
            0 => Arc::make_mut(&mut current.local).character_address += 1,
            1 => Arc::make_mut(&mut current.local).key.generation += 1,
            2 => current.roster.players = Arc::from([]),
            3 => Arc::make_mut(&mut current.roster.players)[1].character_address += 1,
            4 => Arc::make_mut(&mut current.roster.players)[1].key.generation += 1,
            5 => current.world.entities = Arc::from([]),
            6 => Arc::make_mut(&mut current.world.entities)[1].position.x -= 1.0,
            7 => {
                Arc::make_mut(&mut current.world.entities)[0].pallet_state =
                    Some(PalletState::Dropped)
            }
            8 => current.depth = floor(true),
            9 => now_ms += 101,
            10 => now_ms -= 1,
            11 => Arc::make_mut(&mut current.roster.players)[1].state_updated_at_ms -= 501,
            12 => {
                let parts =
                    Arc::make_mut(&mut Arc::make_mut(&mut current.world.entities)[1].geometry);
                parts[0].position.x += 1.0;
            }
            13 => current.support.as_mut().expect("support").root_clearance += 0.5,
            14 => current.support.as_mut().expect("support").body_half_extents.x += 0.5,
            _ => current.support = None,
        }
        assert!(
            !super::super::__chase_source::valid(
                &source,
                &current.local,
                &current.roster,
                &current.world,
                &current.depth,
                current.support,
                now_ms
            ),
            "source change {change}"
        );
    }
}

#[test]
fn continuous_publication_finishes_active_work_and_replaces_pending_work() {
    for cancel in [false, true] {
        let mut worker = Worker::spawn().expect("chase worker");
        let (started, waiting) = std::sync::mpsc::sync_channel(1);
        let (resume, paused) = std::sync::mpsc::sync_channel(1);
        worker.pause(started, paused);
        let source = request(false);
        worker.submit(source.clone());
        waiting
            .recv_timeout(Duration::from_secs(2))
            .expect("worker started the first request");
        if cancel {
            worker.cancel();
        }
        let mut latest = 0;
        for _ in 0..500 {
            latest = worker.submit(source.clone());
        }
        resume.send(()).expect("resume active request");
        assert!(
            wait_result(&worker, latest)
                .expect("latest request completed")
                .is_ok()
        );
        assert_eq!(worker.completions(), if cancel { 1 } else { 2 });
        assert_eq!(worker.geometry_builds(), 1);
    }
}

#[test]
fn fresh_players_cannot_freshen_an_expired_geometry_snapshot() {
    let now = Instant::now();
    assert!(super::super::__chase_source::geometry_fresh(
        now - Duration::from_millis(750),
        now
    ));
    for observed_at in [
        now - Duration::from_millis(751),
        now + Duration::from_secs(1),
    ] {
        let mut source = request(false);
        source.depth_observed_at = observed_at;
        assert_eq!(recommend(&source), Err(Unavailable::RouteGeometry));
        assert!(!super::super::__chase_source::valid(
            &source,
            &source.local,
            &source.roster,
            &source.world,
            &source.depth,
            source.support,
            __now
        ));
    }
}

#[test]
fn rig_correct_root_clearance_selects_the_observed_standing_plane() {
    let mut value = request(false);
    let local = Arc::make_mut(&mut value.local);
    local.position = Some(Vec3 {
        x: 0.0,
        y: 3.0,
        z: 0.0,
    });
    let support = value.support.as_mut().expect("support");
    support.root_position = local.position.expect("root position");
    support.root_clearance = 3.0;
    support.body_half_extents.y = 3.0;

    assert!(recommend(&value).is_ok());
}

#[test]
fn stale_translated_or_airborne_support_fails_closed() {
    for change in 0..2 {
        let mut value = request(false);
        let support = value.support.as_mut().expect("support");
        if change == 0 {
            support.root_position.x += 2.0;
        } else {
            support.grounded = false;
        }

        assert_eq!(recommend(&value), Err(Unavailable::SupportState));
    }
}

#[test]
fn interception_on_a_later_connected_segment_is_not_skipped() {
    let route = [
        Vec3 {
            x: 0.0,
            y: 2.0,
            z: 0.0,
        },
        Vec3 {
            x: 10.0,
            y: 2.0,
            z: 0.0,
        },
        Vec3 {
            x: 10.0,
            y: 2.0,
            z: 10.0,
        },
    ];
    let killer = Vec3 {
        x: 10.0,
        y: 2.0,
        z: 5.0,
    };

    assert_eq!(route_margin(&route, 10.0, killer, 3.0), Some(0.0));
}

}

}

mod __chase_source {
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::services::players::{PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot};
use crate::services::world::{WorldPartGeometry, WorldSnapshot};
use crate::shared::frame::DepthMesh;

use super::__chase_assist::{Request, SupportObservation};
use super::player_role::{ViolenceDistrictRole, can_act, detect_player_role};

pub(crate) fn valid(
    source: &Request,
    local: &PlayerSnapshot,
    roster: &PlayerRosterSnapshot,
    world: &WorldSnapshot,
    depth: &Arc<[DepthMesh]>,
    support: Option<SupportObservation>,
    now_ms: u64,
) -> bool {
    fresh(source.now_ms, now_ms)
        && geometry_fresh(source.depth_observed_at, Instant::now())
        && fresh(source.mechanic_updated_at_ms, now_ms)
        && fresh(source.local.updated_at_ms, now_ms)
        && source.support.is_some_and(|support| {
            support.source_data_model == source.source_data_model
                && support.local == source.local.key
                && support.character == source.local.character_address
                && support.humanoid != 0
                && source
                    .local
                    .part_addresses
                    .get("HumanoidRootPart")
                    .is_some_and(|root| *root == support.root)
                && support.grounded
                && fresh(support.observed_at_ms, now_ms)
        })
        && fresh(source.roster.updated_at_ms, now_ms)
        && same_support(source.support, support, local, now_ms)
        && source.local.key == local.key
        && source.local.character_address == local.character_address
        && local.character_address != 0
        && local.key.player_address != 0
        && local.key.generation != 0
        && local.sequence != 0
        && fresh(local.updated_at_ms, now_ms)
        && super::__action_types::fresh_state(local.state_updated_at_ms, now_ms)
        && super::__action_types::fresh_state(source.local.state_updated_at_ms, now_ms)
        && can_act(local)
        && detect_player_role(local) == ViolenceDistrictRole::Survivor
        && roster.status == PlayerRosterStatus::Ready
        && roster.sequence >= source.roster.sequence
        && fresh(roster.updated_at_ms, now_ms)
        && same_killers(&source.roster, roster, now_ms)
        && world.fresh(now_ms)
        && source.world.fresh(now_ms)
        && world.sequence >= source.world.sequence
        && Arc::ptr_eq(&source.depth, depth)
        && same_world(&source.world, world)
}

fn same_support(
    source: Option<SupportObservation>,
    current: Option<SupportObservation>,
    local: &PlayerSnapshot,
    now_ms: u64,
) -> bool {

    let Some((source, current, position)) = source.zip(current).zip(local.position).map(
        |((source, current), position)| (source, current, position),
    ) else {
        return false;
    };
    let finite = |point: crate::shared::shared_math::Vec3| {
        point.x.is_finite() && point.y.is_finite() && point.z.is_finite()
    };
    let Some(age_ms) = now_ms.checked_sub(current.observed_at_ms) else {
        return false;
    };
    let speed = local
        .root_velocity
        .filter(|velocity| finite(*velocity))
        .map(|velocity| velocity.x.hypot(velocity.y).hypot(velocity.z))
        .unwrap_or(0.0);
    let drift = crate::shared::shared_math::Vec3 {
        x: position.x - current.root_position.x,
        y: position.y - current.root_position.y,
        z: position.z - current.root_position.z,
    };
    source.source_data_model == current.source_data_model
        && source.local == current.local
        && source.character == current.character
        && source.humanoid == current.humanoid
        && source.root == current.root
        && source.root_clearance == current.root_clearance
        && contains_body(source, current)
        && source.max_slope_degrees == current.max_slope_degrees
        && current.grounded
        && fresh(current.observed_at_ms, now_ms)
        && drift.x.hypot(drift.y).hypot(drift.z)
            <= speed * age_ms as f32 / 1_000.0 + 0.02

}

fn contains_body(source: SupportObservation, current: SupportObservation) -> bool {

    [
        (source.body_center_from_root.x, source.body_half_extents.x, current.body_center_from_root.x, current.body_half_extents.x),
        (source.body_center_from_root.y, source.body_half_extents.y, current.body_center_from_root.y, current.body_half_extents.y),
        (source.body_center_from_root.z, source.body_half_extents.z, current.body_center_from_root.z, current.body_half_extents.z),
    ].into_iter().all(|(center, half, current_center, current_half)| {
        center.is_finite() && half.is_finite() && current_center.is_finite() && current_half.is_finite()
            && half > 0.0 && current_half > 0.0
            && current_center - current_half >= center - half
            && current_center + current_half <= center + half
    })

}

pub(crate) fn geometry_fresh(observed_at: Instant, now: Instant) -> bool {
    now.checked_duration_since(observed_at)
        .is_some_and(|age| age <= Duration::from_millis(750))
}

pub(crate) fn same_world(left: &WorldSnapshot, right: &WorldSnapshot) -> bool {
    if Arc::ptr_eq(&left.entities, &right.entities) {
        return true;
    }
    left.entities.len() == right.entities.len()
        && left
            .entities
            .iter()
            .zip(right.entities.iter())
            .all(|(left, right)| {
                left.key == right.key
                    && left.kind == right.kind
                    && left.position == right.position
                    && left.pallet_state == right.pallet_state
                    && (Arc::ptr_eq(&left.geometry, &right.geometry)
                        || (left.geometry.len() == right.geometry.len()
                            && left
                                .geometry
                                .iter()
                                .zip(right.geometry.iter())
                                .all(|(left, right)| same_part(left, right))))
            })
}

fn same_part(left: &WorldPartGeometry, right: &WorldPartGeometry) -> bool {
    left.address == right.address
        && left.position == right.position
        && left.rotation == right.rotation
        && left.size == right.size
        && left.authored_scale == right.authored_scale
        && left.mesh_id == right.mesh_id
        && match (&left.mesh, &right.mesh) {
            (Some(left), Some(right)) => Arc::ptr_eq(left, right),
            (None, None) => true,
            _ => false,
        }
}

fn same_killers(left: &PlayerRosterSnapshot, right: &PlayerRosterSnapshot, now_ms: u64) -> bool {
    let killer =
        |player: &&PlayerSnapshot| detect_player_role(player) == ViolenceDistrictRole::Killer;
    let mut count = 0;
    for player in left.players.iter().filter(killer) {
        count += 1;
        if !right.players.iter().any(|current| {
            current.key == player.key
                && current.character_address == player.character_address
                && current.sequence == right.sequence
                && current.updated_at_ms == right.updated_at_ms
                && super::__action_types::fresh_state(current.state_updated_at_ms, now_ms)
                && can_act(current)
                && detect_player_role(current) == ViolenceDistrictRole::Killer
        }) {
            return false;
        }
    }
    count != 0 && count == right.players.iter().filter(killer).count()
}

fn fresh(at_ms: u64, now_ms: u64) -> bool {
    at_ms != 0 && at_ms <= now_ms && now_ms - at_ms <= 100
}

}
