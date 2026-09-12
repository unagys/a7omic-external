use super::*;

struct FakeLuaVmProcess;

impl ProcessIo for FakeLuaVmProcess {
    fn read_bytes(&self, _address: usize, _buffer: &mut [u8]) -> Result<(), ProcessError> {
        Err(ProcessError::InvalidString)
    }
}

impl LuaVmProcess for FakeLuaVmProcess {
    fn require_current(&self) -> Result<(), String> {
        Ok(())
    }

    fn module_base(&self) -> usize {
        0x140000000
    }

    fn module_size(&self) -> usize {
        0x10000000
    }

    fn client_bounds(&self) -> Option<WindowBounds> {
        Some(WindowBounds {
            x: 0,
            y: 0,
            width: 1_920,
            height: 1_080,
        })
    }

    fn foreground(&self) -> bool {
        true
    }

    fn target_hwnd(&self) -> usize {
        1
    }

    fn cursor_position(&self) -> Option<Vec2> {
        Some(Vec2 { x: 320.0, y: 180.0 })
    }

    fn client_version(&self) -> &str {
        "version-fake"
    }

    fn device_id(&self) -> Option<String> {
        Some("00000000-0000-4000-8000-000000000002".to_string())
    }

    fn check_private_data(
        &self,
        _address: usize,
        _count: usize,
        _writable: bool,
    ) -> Result<(), String> {
        Err("fake process has no private memory".to_string())
    }

    fn write_private_data(&self, _address: usize, _bytes: &[u8]) -> Result<(), String> {
        Err("fake process has no writable memory".to_string())
    }

    fn write_fastflag(&self, _offset: usize, _bytes: &[u8; 4]) -> Result<(), String> {
        Err("fake process has no writable FastFlags".to_string())
    }

    fn can_write(&self) -> bool {
        false
    }
}

fn fake_target() -> ExternalLuaVmTarget {
    ExternalLuaVmTarget {
        process: Arc::new(FakeLuaVmProcess),
        input: None,
        app: None,
        addresses: ResolvedAddresses {
            data_model: 0x1000,
            workspace: 0x2000,
            ..Default::default()
        },
        generation: "fake-target".to_string(),
    }
}

#[test]
fn requests_are_bounded_before_the_worker_sees_them() {
    let valid = ExternalLuaVmRunRequestDto {
        name: "probe".to_string(),
        source: "print(game.Name)".to_string(),
        target_generation: "target-1".to_string(),
        timeout_ms: Some(u64::MAX),
    };
    let normalized = normalize_request(valid).unwrap();

    assert_eq!(normalized.timeout_ms, Some(__maximum_timeout_ms));
    assert_eq!(
        normalize_request(ExternalLuaVmRunRequestDto {
            name: "persistent probe".to_string(),
            source: "wait()".to_string(),
            target_generation: "target-1".to_string(),
            timeout_ms: None,
        })
        .unwrap()
        .timeout_ms,
        None
    );
    assert_eq!(
        normalize_request(ExternalLuaVmRunRequestDto {
            name: "persistent probe".to_string(),
            source: "wait()".to_string(),
            target_generation: "target-1".to_string(),
            timeout_ms: Some(0),
        })
        .unwrap()
        .timeout_ms,
        None
    );
    assert!(
        normalize_request(ExternalLuaVmRunRequestDto {
            name: "probe".to_string(),
            source: " ".to_string(),
            target_generation: "target-1".to_string(),
            timeout_ms: None,
        })
        .is_err()
    );
}

#[test]
fn persistent_drawing_runs_stop_only_after_cancellation() {
    let cancel = Arc::new(AtomicBool::new(false));
    let worker_cancel = Arc::clone(&cancel);
    let output: OutputSink = Arc::new(|_, _| {});
    let workspace = std::env::temp_dir().join(format!(
        "a7omic-luavm-persistent-test-{}",
        std::process::id()
    ));
    let worker = thread::spawn(move || {
        run_script(
            "persistent drawing",
            r#"
                local square = Drawing.new("Square")
                square.Size = Vector2.new(20, 20)
                square.Visible = true
            "#,
            None,
            fake_target(),
            workspace,
            worker_cancel,
            output,
        )
    });
    thread::sleep(Duration::from_millis(80));
    assert!(!worker.is_finished());
    cancel.store(true, Ordering::Release);
    let outcome = worker.join().expect("persistent LuaVM worker");

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Cancelled);
}

#[test]
fn bounded_tight_loops_yield_to_the_runtime_deadline() {
    let outcome = run_script(
        "bounded loop",
        "while true do end",
        Some(50),
        fake_target(),
        std::env::temp_dir().join(format!("a7omic-luavm-loop-test-{}", std::process::id())),
        Arc::new(AtomicBool::new(false)),
        Arc::new(|_, _| {}),
    );

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::TimedOut);
}

#[test]
fn direct_script_requests_require_generation_and_address_fields() {
    let request: ExternalLuaVmScriptRequestDto = serde_json::from_value(serde_json::json!({
        "targetGeneration": "target-1",
        "scriptAddress": "0x1234"
    }))
    .expect("valid direct script request");

    assert_eq!(request.target_generation, "target-1");
    assert_eq!(request.script_address, "0x1234");
    assert!(
        serde_json::from_value::<ExternalLuaVmScriptRequestDto>(serde_json::json!({
            "targetGeneration": "target-1"
        }))
        .is_err()
    );
}

#[test]
fn roblox_inheritance_checks_are_bounded_and_explicit() {
    assert!(class_is_a("MeshPart", "BasePart"));
    assert!(class_is_a("TextLabel", "GuiObject"));
    assert!(class_is_a("LocalScript", "LuaSourceContainer"));
    assert!(!class_is_a("Folder", "BasePart"));
}

#[test]
fn color_constructors_normalize_their_inputs() {
    let color = color_from_hex("#ff8040").unwrap();
    assert_eq!(color.r, 1.0);
    assert!((color.g - 128.0 / 255.0).abs() < f32::EPSILON);
    assert!((color.b - 64.0 / 255.0).abs() < f32::EPSILON);
    assert!(color_from_hex("fff").is_err());

    let green = color_from_hsv(1.0 / 3.0, 1.0, 1.0);
    assert!(green.r.abs() < f32::EPSILON);
    assert!((green.g - 1.0).abs() < f32::EPSILON);
    assert!(green.b.abs() < f32::EPSILON);
}

#[test]
fn sandbox_runs_pure_luau_and_reports_console_output() {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let output_lines = Arc::clone(&lines);
    let output: OutputSink = Arc::new(move |level, message| {
        output_lines.lock().push((level, message));
    });
    let outcome = run_script(
        "contract_probe",
        r#"
                local name, version = identifyexecutor()
                assert(name == "A7OMIC")
                assert(version == "External LuaVM 0.1")
                assert(getbase() == 0x140000000)
                assert(getrbxversion() == "version-fake")
                assert(gethwid() == "00000000-0000-4000-8000-000000000002")
                local point = Vector3.new(3, 4, 12)
                assert(point.X == 3 and point.Magnitude == 13)
                assert(typeof(point) == "Vector3")
                assert(Vector3.one == Vector3.new(1, 1, 1))
                assert(Vector3.xAxis:Cross(Vector3.yAxis) == Vector3.zAxis)
                assert(Vector3.new(-1.2, 2.1, 0):Abs() == Vector3.new(1.2, 2.1, 0))
                assert(Vector3.new(-1.2, 2.1, 0):Ceil() == Vector3.new(-1, 3, 0))
                assert(Vector3.new(-1.2, 2.1, 0):Floor() == Vector3.new(-2, 2, 0))
                assert(Vector3.new(-2, 0, 7):Sign() == Vector3.new(-1, 0, 1))
                assert(Vector3.new(2, 3, 4):Dot(Vector3.new(5, 6, 7)) == 56)
                assert(Vector3.new(1, 2, 3) * Vector3.new(2, 3, 4) == Vector3.new(2, 6, 12))
                assert(2 * Vector3.new(1, 2, 3) == Vector3.new(2, 4, 6))
                assert(Vector3.new(2, 4, 8) / 2 == Vector3.new(1, 2, 4))
                assert(-Vector3.new(1, -2, 3) == Vector3.new(-1, 2, -3))
                assert(math.abs(Vector3.xAxis:Angle(Vector3.yAxis) - math.pi / 2) < 1e-6)
                assert(Vector3.zero:Lerp(Vector3.one, 0.25):FuzzyEq(Vector3.new(0.25, 0.25, 0.25), 1e-6))

                local frame = CFrame.new(10, 20, 30) * CFrame.Angles(0.2, -0.3, 0.4)
                assert(typeof(frame) == "CFrame" and frame == frame and frame ~= CFrame.new())
                local moved = frame * Vector3.new(2, 3, 4)
                assert(frame:Inverse():PointToWorldSpace(moved):FuzzyEq(Vector3.new(2, 3, 4), 1e-4))
                assert(frame:PointToObjectSpace(moved):FuzzyEq(Vector3.new(2, 3, 4), 1e-4))
                assert(frame:VectorToWorldSpace(frame:VectorToObjectSpace(Vector3.one)):FuzzyEq(Vector3.one, 1e-4))
                local x, y, z = CFrame.Angles(0.2, -0.3, 0.4):ToEulerAnglesXYZ()
                assert(math.abs(x - 0.2) < 1e-5 and math.abs(y + 0.3) < 1e-5 and math.abs(z - 0.4) < 1e-5)
                local ox, oy, oz = CFrame.fromOrientation(0.2, -0.3, 0.4):ToOrientation()
                assert(math.abs(ox - 0.2) < 1e-5 and math.abs(oy + 0.3) < 1e-5 and math.abs(oz - 0.4) < 1e-5)
                local px, py, pz = CFrame.new(1, 2, 3):GetComponents()
                assert(px == 1 and py == 2 and pz == 3)
                assert(CFrame.lookAt(Vector3.zero, Vector3.new(0, 0, -1)).LookVector:FuzzyEq(Vector3.new(0, 0, -1), 1e-6))
                assert(Camera.lookAt(Vector3.zero, Vector3.new(0, 0, -1)).LookVector:FuzzyEq(Vector3.new(0, 0, -1), 1e-6))

                local ray = Ray.new(Vector3.one, Vector3.zAxis)
                assert(typeof(ray) == "Ray" and ray.Origin == Vector3.one and ray.Direction == Vector3.zAxis)
                local scale = UDim.new(0.5, 12)
                local size = UDim2.new(scale, UDim.new(1, -5))
                local offset = UDim2.fromOffset(20, 30)
                assert(typeof(scale) == "UDim" and scale.Scale == 0.5 and scale.Offset == 12)
                assert(typeof(size) == "UDim2" and size.X == scale and size.Y.Offset == -5)
                assert(offset.X.Offset == 20 and offset.Y.Offset == 30)
                assert(typeof(game) == "Instance")
                local caps = getexecutorcapabilities()
                assert(caps.instanceWrites == true and caps.propertyWrites == true)
                assert(caps.attributeWrites == "version_gated_existing_bool_number_string_in_place")
                assert(caps.stringWrites == "existing_capacity_only")
                assert(caps.workspaceRaycast == true)
                local params = RaycastParams.new()
                assert(typeof(params) == "RaycastParams")
                assert(typeof(params.FilterType) == "EnumItem")
                assert(params.FilterType == Enum.RaycastFilterType.Exclude)
                params.FilterType = Enum.RaycastFilterType.Include
                params.FilterDescendantsInstances = {workspace}
                params.IgnoreWater = true
                params.RespectCanCollide = true
                assert(params.FilterType == Enum.RaycastFilterType.Include)
                assert(#params.FilterDescendantsInstances == 1)
                assert(workspace:Raycast(Vector3.zero, Vector3.zero, params) == nil)
                assert(type(tick()) == "number")
                assert(getgenv().game == game)
                assert(type(getfenv) == "function")
                assert(type(setfenv) == "function")
                local secure = create_run_secure("return 6 * 7")
                assert(secure() == 42)
                assert(type(task) == "table" and type(task.wait) == "function")
                assert(type(spawn) == "function" and type(task.spawn) == "function")
                assert(type(task.defer) == "function" and type(task.delay) == "function")
                local order = {}
                task.defer(function(value) table.insert(order, value) end, "defer")
                task.delay(0, function(value) table.insert(order, value) end, "delay")
                task.spawn(function(value)
                    table.insert(order, value)
                    local elapsed = task.wait(0)
                    assert(type(elapsed) == "number" and elapsed >= 0)
                    table.insert(order, "spawn_wait")
                end, "spawn")
                assert(#order == 1 and order[1] == "spawn")
                assert(wait(0) >= 0 and task.wait(0) >= 0)
                assert(table.concat(order, ",") == "spawn,defer,delay,spawn_wait")
                assert(type(getclipboard) == "function" and type(setclipboard) == "function")
                assert(getexecutorcapabilities().clipboard == true)
                assert(type(notify) == "function")
                assert(getexecutorcapabilities().notifications == true)
                assert(type(memory_read) == "function" and type(memory_write) == "function")
                assert(getexecutorcapabilities().rawMemory == true)
                local square = Drawing.new("Square")
                square.Position = Vector2.new(20, 20)
                square.Size = Vector2.new(120, 80)
                square.Color = Color3.fromRGB(255, 0, 0)
                square.Filled = true
                square.Rounding = 12
                assert(square.Corner == 12)
                square.Visible = true
                assert(typeof(square) == "DrawingObject" and square.Visible == true)
                square:Remove()
                local label = Drawing.new("Text")
                label.Font = Drawing.Fonts.ProximaSoftBold
                label.FontSize = 18
                assert(label.Size == 18 and label.FontSize == 18)
                label:Remove()
                assert(base64decode(base64encode("external")) == "external")
                if isfolder("contract") then delfolder("contract") end
                makefolder("contract")
                writefile("contract/state.json", JSONEncode({ok = true, count = 2}))
                local state = JSONDecode(readfile("contract/state.json"))
                assert(state.ok and state.count == 2)
                writefile("contract/module.luau", "_G.module_runs = (_G.module_runs or 0) + 1; return {answer = 42}")
                local module = require("contract/module.luau")
                assert(module.answer == 42 and require("contract/module.luau") == module and _G.module_runs == 1)
                writefile("contract/dofile.luau", "return 40 + 2")
                assert(dofile("contract/dofile.luau") == 42)
                writefile("contract/options.cfg", "enabled=true")
                appendfile("contract/options.cfg", "\nrate=240")
                writefile("contract/state.dat", string.char(0, 1, 2, 255))
                writefile("contract/profile.ini", "[main]\nactive=1")
                assert(readfile("contract/options.cfg") == "enabled=true\nrate=240")
                assert(readfile("contract/state.dat") == string.char(0, 1, 2, 255))
                local files = listfiles("contract")
                assert(#files == 6)
                delfile("contract/state.json")
                delfile("contract/module.luau")
                delfile("contract/dofile.luau")
                delfile("contract/options.cfg")
                delfile("contract/state.dat")
                delfile("contract/profile.ini")
                delfolder("contract")
                print("contract", getexecutorcapabilities().mode)
            "#,
        Some(500),
        fake_target(),
        std::env::temp_dir().join(format!("a7omic-luavm-test-{}", std::process::id())),
        Arc::new(AtomicBool::new(false)),
        output,
    );

    assert_eq!(
        outcome.status,
        ExternalLuaVmRunStatus::Succeeded,
        "{:?}",
        outcome.error
    );
    assert_eq!(
        lines.lock().as_slice(),
        &[(
            ExternalLuaVmOutputLevel::Info,
            "contract\texternal_emulation".to_string()
        )]
    );
}
