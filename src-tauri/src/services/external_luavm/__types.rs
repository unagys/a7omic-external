use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ExternalLuaVmRunStatus {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
    TimedOut,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ExternalLuaVmOutputLevel {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExternalLuaVmRunRequestDto {
    pub(crate) name: String,
    pub(crate) source: String,
    pub(crate) target_generation: String,
    pub(crate) timeout_ms: Option<u64>,
    #[serde(default)]
    pub(crate) workspace_write: bool,
    #[serde(default)]
    pub(crate) workspace_delete: bool,
    #[serde(default)]
    pub(crate) unsafe_mode: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExternalLuaVmScriptRequestDto {
    pub(crate) target_generation: String,
    pub(crate) script_address: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExternalLuaVmScriptScanRequestDto {
    pub(crate) target_generation: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExternalLuaVmBytecodeDto {
    pub(crate) script: LuauScriptDto,
    pub(crate) encoding: &'static str,
    pub(crate) bytecode: String,
    pub(crate) bytecode_bytes: usize,
    pub(crate) compressed_bytes: usize,
    pub(crate) hash: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExternalLuaVmHashDto {
    pub(crate) script: LuauScriptDto,
    pub(crate) bytecode_bytes: usize,
    pub(crate) hash: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExternalLuaVmDecompileDto {
    pub(crate) script: LuauScriptDto,
    pub(crate) source: String,
    pub(crate) source_bytes: usize,
    pub(crate) bytecode_bytes: usize,
    pub(crate) hash: String,
    pub(crate) decompiler: &'static str,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExternalLuaVmOutputDto {
    pub(crate) run_id: String,
    pub(crate) sequence: u64,
    pub(crate) timestamp_ms: u64,
    pub(crate) level: ExternalLuaVmOutputLevel,
    pub(crate) message: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExternalLuaVmRunDto {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) target_generation: String,
    pub(crate) status: ExternalLuaVmRunStatus,
    pub(crate) submitted_at_ms: u64,
    pub(crate) started_at_ms: Option<u64>,
    pub(crate) finished_at_ms: Option<u64>,
    pub(crate) timeout_ms: Option<u64>,
    pub(crate) workspace_write: bool,
    pub(crate) workspace_delete: bool,
    pub(crate) unsafe_mode: bool,
    pub(crate) cancel_requested: bool,
    pub(crate) used_memory_bytes: Option<usize>,
    pub(crate) output: Vec<ExternalLuaVmOutputDto>,
    pub(crate) output_dropped: u64,
    pub(crate) error: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExternalLuaVmStateDto {
    pub(crate) runs: Vec<ExternalLuaVmRunDto>,
    pub(crate) active_run_id: Option<String>,
    pub(crate) active_run_ids: Vec<String>,
    pub(crate) queued: usize,
    pub(crate) running: usize,
    pub(crate) updated_at_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExternalLuaVmLimitsDto {
    pub(crate) source_bytes: usize,
    pub(crate) memory_bytes: usize,
    pub(crate) default_runtime_ms: Option<u64>,
    pub(crate) maximum_runtime_ms: u64,
    pub(crate) output_lines: usize,
    pub(crate) descendant_nodes: usize,
    pub(crate) host_calls: u32,
    pub(crate) continuous_vm_slices: u32,
    pub(crate) queued_runs: usize,
    pub(crate) concurrent_runs: usize,
    pub(crate) workspace_file_bytes: usize,
    pub(crate) workspace_bytes: usize,
    pub(crate) http_response_bytes: usize,
    pub(crate) clipboard_bytes: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExternalLuaVmCapabilitiesDto {
    pub(crate) engine: &'static str,
    pub(crate) mode: &'static str,
    pub(crate) sandboxed: bool,
    pub(crate) safe_by_default: bool,
    pub(crate) workspace_root: &'static str,
    pub(crate) workspace_write_available: bool,
    pub(crate) workspace_delete_available: bool,
    pub(crate) workspace_system_paths_available: bool,
    pub(crate) workspace_links_available: bool,
    pub(crate) workspace_recursive_delete_available: bool,
    pub(crate) workspace_executable_files_available: bool,
    pub(crate) unsafe_mode_available: bool,
    pub(crate) target_bound: bool,
    pub(crate) read_only: bool,
    pub(crate) limits: ExternalLuaVmLimitsDto,
    pub(crate) globals: Vec<&'static str>,
    pub(crate) libraries: Vec<&'static str>,
    pub(crate) classes: Vec<&'static str>,
    pub(crate) data_types: Vec<&'static str>,
    pub(crate) unavailable: Vec<&'static str>,
}

pub(crate) fn external_luavm_capabilities() -> ExternalLuaVmCapabilitiesDto {
    ExternalLuaVmCapabilitiesDto {
        engine: "mlua 0.12.1 / Luau",
        mode: "external_emulation",
        sandboxed: true,
        safe_by_default: true,
        workspace_root: "Documents/A7OMIC/workspace",
        workspace_write_available: true,
        workspace_delete_available: true,
        workspace_system_paths_available: false,
        workspace_links_available: false,
        workspace_recursive_delete_available: false,
        workspace_executable_files_available: false,
        unsafe_mode_available: true,
        target_bound: true,
        read_only: false,
        limits: ExternalLuaVmLimitsDto {
            source_bytes: __source_limit,
            memory_bytes: __memory_limit,
            default_runtime_ms: None,
            maximum_runtime_ms: __maximum_timeout_ms,
            output_lines: __output_capacity,
            descendant_nodes: __descendant_limit,
            host_calls: __host_call_limit,
            continuous_vm_slices: __continuous_vm_slice_limit,
            queued_runs: 0,
            concurrent_runs: __run_capacity,
            workspace_file_bytes: __workspace_file_limit,
            workspace_bytes: __workspace_total_limit,
            http_response_bytes: __http_response_limit,
            clipboard_bytes: __clipboard_limit,
        },
        globals: vec![
            "game",
            "Game",
            "workspace",
            "Workspace",
            "print",
            "printl",
            "warn",
            "error",
            "errorl",
            "load",
            "loadstring",
            "create_run_secure",
            "run_secure",
            "wait",
            "task.wait",
            "spawn",
            "task.spawn",
            "task.defer",
            "task.delay",
            "identifyexecutor",
            "getexecutorname",
            "getexecutorcapabilities",
            "base64encode",
            "base64decode",
            "WorldToScreen",
            "isrbxactive",
            "setrobloxinput",
            "keypress",
            "keyrelease",
            "iskeypressed",
            "ismouse1pressed",
            "ismouse2pressed",
            "mouse1press",
            "mouse1release",
            "mouse1click",
            "mouse2press",
            "mouse2release",
            "mouse2click",
            "mousemoveabs",
            "mousemoverel",
            "mousescroll",
            "getclipboard",
            "setclipboard",
            "notify",
            "Drawing.new",
            "Drawing.clear",
            "Drawing.Fonts",
            "UI.AddTab",
            "UI.RemoveTab",
            "UI.GetValue",
            "UI.SetValue",
            "Enum.KeyCode",
            "Enum.UserInputType",
            "Enum.UserInputState",
            "memory_read",
            "memory_write",
            "getbase",
            "getrbxversion",
            "gethwid",
            "getgamename",
            "getgetname",
            "GetPingValue",
            "tick",
            "typeof",
            "getgenv",
            "getfenv",
            "setfenv",
            "readfile",
            "writefile",
            "appendfile",
            "listfiles",
            "isfile",
            "isfolder",
            "makefolder",
            "delfile",
            "delfolder",
            "loadfile",
            "dofile",
            "require",
            "getfflag",
            "setfflag",
            "getgc",
            "setgc",
            "applygc",
            "refreshgc",
            "JSONEncode",
            "JSONDecode",
            "request",
            "http_request",
            "httpget",
            "httppost",
            "getscripts",
            "getscriptbytecode",
            "getscripthash",
            "decompile",
            "RaycastParams.new",
            "Workspace:Raycast",
            "Model:GetExtentsSize",
            "Camera.lookAt",
        ],
        libraries: vec!["bit32", "buffer", "vector", "utf8", "debug"],
        classes: vec![
            "Instance",
            "DataModel",
            "HttpService",
            "Workspace",
            "Players",
            "UserInputService",
            "RunService",
            "Player",
            "Model",
            "BasePart",
            "Camera",
            "Humanoid",
            "MeshPart",
            "Lighting",
            "ValueBase",
            "GuiObject",
            "TextLabel",
            "DrawingObject",
            "UITab",
            "UISection",
            "UIWidget",
            "Mouse",
        ],
        data_types: vec![
            "Vector2",
            "Vector3",
            "CFrame",
            "Color3",
            "Ray",
            "UDim",
            "UDim2",
            "RaycastParams",
            "RaycastResult",
        ],
        unavailable: vec![
            "Roblox string writes that require allocation, Parent writes, and instance pointer property writes",
            "creating or deleting attributes externally",
            "attribute access on client versions without a verified native attribute layout",
            "native Roblox signals and event connections",
            "native Roblox simulation phase timing",
            "hybrid RemoteEvent and RemoteFunction calls",
            "live FastFlags on client versions without a matching generated offset table",
            "exact mesh, union, Terrain, material, and collision-group Raycast geometry",
            "Model GetExtentsSize WorldPivot rotation when PrimaryPart is unset",
            "arbitrary host filesystem access",
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_serializes_its_run_id_for_event_routing() {
        let output = ExternalLuaVmOutputDto {
            run_id: "run-42".to_string(),
            sequence: 1,
            timestamp_ms: 2,
            level: ExternalLuaVmOutputLevel::Info,
            message: "hello".to_string(),
        };
        let value = serde_json::to_value(output).expect("output should serialize");

        assert_eq!(value["runId"], "run-42");
        assert!(value.get("run_id").is_none());
    }
}
