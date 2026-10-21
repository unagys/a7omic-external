use super::*;
use parts::{RayHit, intersect_obb, magnitude, read_part, valid_vector};

#[cfg(test)]
use parts::RayPart;

#[path = "raycast/parts.rs"]
mod parts;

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

        Self { kind: RaycastFilterKind::Exclude }

    }

    fn include() -> Self {

        Self { kind: RaycastFilterKind::Include }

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

        methods
            .add_meta_method(MetaMethod::ToString, |_, this, ()| {
                Ok(format!("Enum.RaycastFilterType.{}", this.name()))
            });
        methods.add_meta_function(MetaMethod::Eq, |_, (left, right): (UserDataRef<Self>, UserDataRef<Self>)| Ok(left.kind == right.kind));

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
                return Err(lua_error("external Raycast only supports the Default collision group"));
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

pub(super) fn install_raycast(lua: &Lua, globals: &mlua::Table) -> mlua::Result<()> {

    let params = lua.create_table()?;
    params.set("new", lua.create_function(|_, ()| Ok(LuaRaycastParams::default()))?)?;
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

    workspace.require_service(workspace.host.target.addresses.workspace, "Workspace", "Raycast")?;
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
            return Err(lua_error("external Raycast hierarchy contains a cycle or duplicate"));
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
            return Err(lua_error("FilterDescendantsInstances entries must be Instances"));
        };
        if !value.is::<LuaInstance>() {
            return Err(lua_error("FilterDescendantsInstances entries must be Instances"));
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
        _ => Err(lua_error("FilterType requires Enum.RaycastFilterType.Exclude or Include")),

    }

}

fn checked_filter(workspace: &LuaInstance, params: &LuaRaycastParams) -> mlua::Result<HashSet<usize>> {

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

#[cfg(test)]
#[path = "../../../tests/unit/services/external_luavm/raycast/inline_tests.rs"]
mod tests;
