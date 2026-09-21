use super::*;

const __raycast_node_limit: usize = 100_000;
const __raycast_part_limit: usize = 25_000;
const __raycast_depth_limit: u16 = 128;
const __raycast_filter_limit: usize = 256;
const __raycast_timeout: Duration = Duration::from_secs(2);
const __can_collide: u32 = 8;
const __can_query: u32 = 32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RaycastFilterKind {
    Exclude,
    Include,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct LuaRaycastFilterType {
    kind: RaycastFilterKind,
}

impl LuaRaycastFilterType {
    fn exclude() -> Self {
        Self {
            kind: RaycastFilterKind::Exclude,
        }
    }

    fn include() -> Self {
        Self {
            kind: RaycastFilterKind::Include,
        }
    }

    fn name(self) -> &'static str {
        match self.kind {
            RaycastFilterKind::Exclude => "Exclude",
            RaycastFilterKind::Include => "Include",
        }
    }

    fn value(self) -> i32 {
        match self.kind {
            RaycastFilterKind::Exclude => 0,
            RaycastFilterKind::Include => 1,
        }
    }
}

impl UserData for LuaRaycastFilterType {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field(MetaMethod::Type.name(), "EnumItem");
        fields.add_field_method_get("Name", |_, this| Ok(this.name()));
        fields.add_field_method_get("Value", |_, this| Ok(this.value()));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("Enum.RaycastFilterType.{}", this.name()))
        });
        methods.add_meta_function(
            MetaMethod::Eq,
            |_, (left, right): (UserDataRef<Self>, UserDataRef<Self>)| Ok(left.kind == right.kind),
        );
    }
}

#[derive(Clone)]
pub(super) struct LuaRaycastParams {
    filter: Vec<LuaInstance>,
    filter_type: RaycastFilterKind,
    ignore_water: bool,
    respect_can_collide: bool,
}

impl Default for LuaRaycastParams {
    fn default() -> Self {
        Self {
            filter: Vec::new(),
            filter_type: RaycastFilterKind::Exclude,
            ignore_water: false,
            respect_can_collide: false,
        }
    }
}

impl UserData for LuaRaycastParams {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field(MetaMethod::Type.name(), "RaycastParams");
        fields.add_field_method_get("FilterDescendantsInstances", |lua, this| {
            instance_table(lua, this.filter.clone())
        });
        fields.add_field_method_set("FilterDescendantsInstances", |_, this, value: Value| {
            this.filter = filter_instances(value)?;
            Ok(())
        });
        fields.add_field_method_get("FilterType", |_, this| {
            Ok(LuaRaycastFilterType {
                kind: this.filter_type,
            })
        });
        fields.add_field_method_set("FilterType", |_, this, value: Value| {
            this.filter_type = filter_type(value)?;
            Ok(())
        });
        fields.add_field_method_get("IgnoreWater", |_, this| Ok(this.ignore_water));
        fields.add_field_method_set("IgnoreWater", |_, this, value: bool| {
            this.ignore_water = value;
            Ok(())
        });
        fields.add_field_method_get("RespectCanCollide", |_, this| Ok(this.respect_can_collide));
        fields.add_field_method_set("RespectCanCollide", |_, this, value: bool| {
            this.respect_can_collide = value;
            Ok(())
        });
        fields.add_field_method_get("CollisionGroup", |_, _| Ok("Default"));
        fields.add_field_method_set("CollisionGroup", |_, _, value: String| {
            if value != "Default" {
                return Err(lua_error(
                    "external Raycast only supports the Default collision group",
                ));
            }
            Ok(())
        });
    }
}

#[derive(Clone)]
pub(super) struct LuaRaycastResult {
    instance: LuaInstance,
    position: LuaVector3,
    normal: LuaVector3,
    distance: f32,
}

impl UserData for LuaRaycastResult {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field(MetaMethod::Type.name(), "RaycastResult");
        fields.add_field_method_get("Instance", |_, this| Ok(this.instance.clone()));
        fields.add_field_method_get("Position", |_, this| Ok(this.position));
        fields.add_field_method_get("Normal", |_, this| Ok(this.normal));
        fields.add_field_method_get("Distance", |_, this| Ok(this.distance));
    }
}

#[derive(Clone, Copy, Debug)]
struct RayPart {
    position: Vec3,
    rotation: Mat3,
    size: Vec3,
}

#[derive(Clone, Copy, Debug)]
struct RayHit {
    t: f32,
    position: Vec3,
    normal: Vec3,
}

pub(super) fn install_raycast(lua: &Lua, globals: &mlua::Table) -> mlua::Result<()> {
    let params = lua.create_table()?;
    params.set(
        "new",
        lua.create_function(|_, ()| Ok(LuaRaycastParams::default()))?,
    )?;
    globals.set("RaycastParams", params)?;

    let enum_root = match globals.get::<Value>("Enum")? {
        Value::Table(table) => table,
        Value::Nil => lua.create_table()?,
        _ => return Err(lua_error("Enum global is not a table")),
    };
    let filter = lua.create_table()?;
    let exclude = LuaRaycastFilterType::exclude();
    let include = LuaRaycastFilterType::include();
    filter.set("Exclude", exclude)?;
    filter.set("Blacklist", exclude)?;
    filter.set("Include", include)?;
    filter.set("Whitelist", include)?;
    enum_root.set("RaycastFilterType", filter)?;
    globals.set("Enum", enum_root)?;

    Ok(())
}

pub(super) fn raycast_workspace(
    workspace: &LuaInstance,
    origin: LuaVector3,
    direction: LuaVector3,
    params: Option<&LuaRaycastParams>,
) -> mlua::Result<Option<LuaRaycastResult>> {
    workspace.require_service(
        workspace.host.target.addresses.workspace,
        "Workspace",
        "Raycast",
    )?;
    let origin = valid_vector(origin, "Raycast origin")?;
    let direction = valid_vector(direction, "Raycast direction")?;
    let ray_length = magnitude(direction);
    if ray_length <= f32::EPSILON {
        return Ok(None);
    }
    let params = params.cloned().unwrap_or_default();
    let filter = checked_filter(workspace, &params)?;
    if params.filter_type == RaycastFilterKind::Include && filter.is_empty() {
        return Ok(None);
    }

    let deadline = Instant::now() + workspace.host.guard.bound(__raycast_timeout)?;
    workspace.host.check()?;
    let mut queue = VecDeque::from([(workspace.address, 0_u16, false)]);
    let mut seen = HashSet::new();
    let mut parts = 0_usize;
    let mut best: Option<(RayHit, usize)> = None;

    while let Some((address, depth, filtered_parent)) = queue.pop_front() {
        check_scan(workspace, deadline, seen.len())?;
        if !seen.insert(address) {
            return Err(lua_error(
                "external Raycast hierarchy contains a cycle or duplicate",
            ));
        }
        if seen.len() > __raycast_node_limit {
            return Err(lua_error("external Raycast workspace node limit exceeded"));
        }

        let matched = filter.contains(&address);
        let in_filter = filtered_parent || matched;
        if params.filter_type == RaycastFilterKind::Exclude && in_filter {
            continue;
        }

        let instance = Instance::new(workspace.host.target.process.as_ref(), address);
        let class = instance.class().map_err(lua_error)?;
        let may_hit = params.filter_type == RaycastFilterKind::Exclude || in_filter;
        if address != workspace.address && may_hit && class_is_a(&class, "BasePart") {
            parts += 1;
            if parts > __raycast_part_limit {
                return Err(lua_error("external Raycast BasePart limit exceeded"));
            }
            if let Some(part) = read_part(workspace, address, &class, params.respect_can_collide)? {
                if let Some(hit) = intersect_obb(origin, direction, part) {
                    if best.as_ref().is_none_or(|(current, _)| hit.t < current.t) {
                        best = Some((hit, address));
                    }
                }
            }
        }

        let available = __raycast_node_limit.saturating_sub(seen.len() + queue.len());
        let children = instance.children_complete(available).map_err(lua_error)?;
        if depth >= __raycast_depth_limit && !children.is_empty() {
            return Err(lua_error("external Raycast workspace depth limit exceeded"));
        }
        for child in children {
            queue.push_back((child.address, depth + 1, in_filter));
        }
    }

    workspace.host.check()?;
    Ok(best.map(|(hit, address)| LuaRaycastResult {
        instance: workspace.host.instance(address),
        position: hit.position.into(),
        normal: hit.normal.into(),
        distance: ray_length * hit.t,
    }))
}

fn filter_instances(value: Value) -> mlua::Result<Vec<LuaInstance>> {
    let Value::Table(table) = value else {
        return Err(lua_error("FilterDescendantsInstances requires a table"));
    };
    if table.raw_len() > __raycast_filter_limit {
        return Err(lua_error("Raycast filter instance limit exceeded"));
    }
    let mut instances = Vec::with_capacity(table.raw_len());
    for index in 1..=table.raw_len() {
        let value = table.raw_get::<Value>(index)?;
        let Value::UserData(value) = value else {
            return Err(lua_error(
                "FilterDescendantsInstances entries must be Instances",
            ));
        };
        if !value.is::<LuaInstance>() {
            return Err(lua_error(
                "FilterDescendantsInstances entries must be Instances",
            ));
        }
        instances.push(value.borrow::<LuaInstance>()?.clone());
    }

    Ok(instances)
}

fn filter_type(value: Value) -> mlua::Result<RaycastFilterKind> {
    match value {
        Value::String(value) => match value.to_str()?.as_ref() {
            "Exclude" | "Blacklist" => Ok(RaycastFilterKind::Exclude),
            "Include" | "Whitelist" => Ok(RaycastFilterKind::Include),
            _ => Err(lua_error("unsupported RaycastFilterType")),
        },
        Value::UserData(value) if value.is::<LuaRaycastFilterType>() => {
            Ok(value.borrow::<LuaRaycastFilterType>()?.kind)
        }
        _ => Err(lua_error(
            "FilterType requires Enum.RaycastFilterType.Exclude or Include",
        )),
    }
}

fn checked_filter(
    workspace: &LuaInstance,
    params: &LuaRaycastParams,
) -> mlua::Result<HashSet<usize>> {
    let mut addresses = HashSet::with_capacity(params.filter.len());
    for instance in &params.filter {
        workspace.host.guard.check()?;
        if instance.host.target.generation != workspace.host.target.generation {
            return Err(lua_error("Raycast filter belongs to a different target"));
        }
        if instance.address == 0 {
            return Err(lua_error("Raycast filter contains an invalid Instance"));
        }
        addresses.insert(instance.address);
    }

    Ok(addresses)
}

fn check_scan(workspace: &LuaInstance, deadline: Instant, scanned: usize) -> mlua::Result<()> {
    workspace.host.guard.check()?;
    if Instant::now() >= deadline {
        return Err(lua_error("external Raycast timed out"));
    }
    if scanned % 64 == 0 {
        workspace.host.target.require_current().map_err(lua_error)?;
    }

    Ok(())
}

fn read_part(
    workspace: &LuaInstance,
    address: usize,
    class: &str,
    respect_can_collide: bool,
) -> mlua::Result<Option<RayPart>> {
    let process = workspace.host.target.process.as_ref();
    let instance = Instance::new(process, address);
    let Some(primitive) = instance.primitive().map_err(lua_error)? else {
        return Ok(None);
    };
    let field = |offset: usize| {
        primitive
            .checked_add(offset)
            .ok_or_else(|| lua_error("external address overflow"))
    };
    let flags = crate::process::read_value::<u32>(process, field(offsets::primitive::__flags)?)
        .map_err(lua_error)?;
    if flags & __can_query == 0 || (respect_can_collide && flags & __can_collide == 0) {
        return Ok(None);
    }
    let position =
        crate::process::read_value::<Vec3>(process, field(offsets::primitive::__position)?)
            .map_err(lua_error)?;
    let rotation =
        crate::process::read_value::<Mat3>(process, field(offsets::primitive::__rotation)?)
            .map_err(lua_error)?;
    let size = crate::process::read_value::<Vec3>(process, field(offsets::primitive::__size)?)
        .map_err(lua_error)?;
    if !valid_geometry(position, rotation, size) {
        return Err(lua_error(
            "external Raycast found invalid BasePart geometry",
        ));
    }
    if instance.primitive().map_err(lua_error)? != Some(primitive)
        || instance.class().map_err(lua_error)? != class
    {
        return Err(lua_error(
            "external Raycast BasePart changed during the read",
        ));
    }

    Ok(Some(RayPart {
        position,
        rotation,
        size,
    }))
}

fn valid_vector(value: LuaVector3, label: &str) -> mlua::Result<Vec3> {
    let value: Vec3 = value.into();
    if ![value.x, value.y, value.z]
        .into_iter()
        .all(|component| component.is_finite() && component.abs() <= 10_000_000.0)
    {
        return Err(lua_error(format!(
            "{label} components must be finite and within 10000000",
        )));
    }

    Ok(value)
}

fn valid_geometry(position: Vec3, rotation: Mat3, size: Vec3) -> bool {
    [position.x, position.y, position.z, size.x, size.y, size.z]
        .into_iter()
        .all(|value| value.is_finite())
        && rotation.data.into_iter().all(f32::is_finite)
        && [size.x, size.y, size.z]
            .into_iter()
            .all(|value| value > 0.0 && value <= 1_000_000.0)
        && rotation_is_orthonormal(rotation)
}

fn rotation_is_orthonormal(rotation: Mat3) -> bool {
    let columns = [
        [rotation.data[0], rotation.data[3], rotation.data[6]],
        [rotation.data[1], rotation.data[4], rotation.data[7]],
        [rotation.data[2], rotation.data[5], rotation.data[8]],
    ];
    columns
        .iter()
        .all(|column| (dot(*column, *column) - 1.0).abs() <= 0.02)
        && dot(columns[0], columns[1]).abs() <= 0.02
        && dot(columns[0], columns[2]).abs() <= 0.02
        && dot(columns[1], columns[2]).abs() <= 0.02
}

fn intersect_obb(origin: Vec3, direction: Vec3, part: RayPart) -> Option<RayHit> {
    let local_origin = to_local(origin, part);
    let local_direction = rotate_to_local(direction, part.rotation);
    let half = Vec3 {
        x: part.size.x * 0.5,
        y: part.size.y * 0.5,
        z: part.size.z * 0.5,
    };
    let mut near = f32::NEG_INFINITY;
    let mut far = f32::INFINITY;
    let mut near_normal = Vec3::default();
    let mut far_normal = Vec3::default();
    for (axis, start, delta, extent) in [
        (0_usize, local_origin.x, local_direction.x, half.x),
        (1_usize, local_origin.y, local_direction.y, half.y),
        (2_usize, local_origin.z, local_direction.z, half.z),
    ] {
        if delta.abs() <= f32::EPSILON {
            if start < -extent || start > extent {
                return None;
            }
            continue;
        }
        let mut entry = (-extent - start) / delta;
        let mut exit = (extent - start) / delta;
        let mut entry_normal = axis_vector(axis, -1.0);
        let mut exit_normal = axis_vector(axis, 1.0);
        if entry > exit {
            std::mem::swap(&mut entry, &mut exit);
            std::mem::swap(&mut entry_normal, &mut exit_normal);
        }
        if entry > near {
            near = entry;
            near_normal = entry_normal;
        }
        if exit < far {
            far = exit;
            far_normal = exit_normal;
        }
        if near > far {
            return None;
        }
    }
    if far < 0.0 || near > 1.0 {
        return None;
    }
    let (t, local_normal) = if near >= 0.0 {
        (near, near_normal)
    } else {
        (far, far_normal)
    };
    if !(0.0..=1.0).contains(&t) {
        return None;
    }
    let normal = normalize(rotate_to_world(local_normal, part.rotation))?;

    Some(RayHit {
        t,
        position: add(origin, scale(direction, t)),
        normal,
    })
}

fn to_local(value: Vec3, part: RayPart) -> Vec3 {
    rotate_to_local(subtract(value, part.position), part.rotation)
}

fn rotate_to_local(value: Vec3, rotation: Mat3) -> Vec3 {
    Vec3 {
        x: value.x * rotation.data[0] + value.y * rotation.data[3] + value.z * rotation.data[6],
        y: value.x * rotation.data[1] + value.y * rotation.data[4] + value.z * rotation.data[7],
        z: value.x * rotation.data[2] + value.y * rotation.data[5] + value.z * rotation.data[8],
    }
}

fn rotate_to_world(value: Vec3, rotation: Mat3) -> Vec3 {
    Vec3 {
        x: value.x * rotation.data[0] + value.y * rotation.data[1] + value.z * rotation.data[2],
        y: value.x * rotation.data[3] + value.y * rotation.data[4] + value.z * rotation.data[5],
        z: value.x * rotation.data[6] + value.y * rotation.data[7] + value.z * rotation.data[8],
    }
}

fn axis_vector(axis: usize, sign: f32) -> Vec3 {
    match axis {
        0 => Vec3 {
            x: sign,
            ..Default::default()
        },
        1 => Vec3 {
            y: sign,
            ..Default::default()
        },
        _ => Vec3 {
            z: sign,
            ..Default::default()
        },
    }
}

fn dot(left: [f32; 3], right: [f32; 3]) -> f32 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

fn magnitude(value: Vec3) -> f32 {
    (value.x * value.x + value.y * value.y + value.z * value.z).sqrt()
}

fn normalize(value: Vec3) -> Option<Vec3> {
    let length = magnitude(value);
    (length > f32::EPSILON && length.is_finite()).then(|| scale(value, length.recip()))
}

fn add(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x + right.x,
        y: left.y + right.y,
        z: left.z + right.z,
    }
}

fn subtract(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }
}

fn scale(value: Vec3, amount: f32) -> Vec3 {
    Vec3 {
        x: value.x * amount,
        y: value.y * amount,
        z: value.z * amount,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(position: Vec3, rotation: Mat3, size: Vec3) -> RayPart {
        RayPart {
            position,
            rotation,
            size,
        }
    }

    fn identity() -> Mat3 {
        Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        }
    }

    #[test]
    fn nearest_face_reports_position_normal_and_fraction() {
        let part = fixture(
            Vec3 {
                x: 5.0,
                ..Default::default()
            },
            identity(),
            Vec3 {
                x: 2.0,
                y: 2.0,
                z: 2.0,
            },
        );
        let hit = intersect_obb(
            Vec3::default(),
            Vec3 {
                x: 10.0,
                ..Default::default()
            },
            part,
        )
        .unwrap();

        assert!((hit.t - 0.4).abs() < 1e-6);
        assert!((hit.position.x - 4.0).abs() < 1e-6);
        assert_eq!(
            hit.normal,
            Vec3 {
                x: -1.0,
                ..Default::default()
            }
        );
    }

    #[test]
    fn rays_from_inside_report_the_exit_face() {
        let part = fixture(
            Vec3::default(),
            identity(),
            Vec3 {
                x: 2.0,
                y: 2.0,
                z: 2.0,
            },
        );
        let hit = intersect_obb(
            Vec3::default(),
            Vec3 {
                x: 4.0,
                ..Default::default()
            },
            part,
        )
        .unwrap();

        assert!((hit.t - 0.25).abs() < 1e-6);
        assert_eq!(
            hit.normal,
            Vec3 {
                x: 1.0,
                ..Default::default()
            }
        );
    }

    #[test]
    fn rays_outside_parallel_slabs_miss() {
        let part = fixture(
            Vec3 {
                y: 3.0,
                ..Default::default()
            },
            identity(),
            Vec3 {
                x: 2.0,
                y: 2.0,
                z: 2.0,
            },
        );

        assert!(
            intersect_obb(
                Vec3::default(),
                Vec3 {
                    x: 10.0,
                    ..Default::default()
                },
                part,
            )
            .is_none()
        );
    }
}
