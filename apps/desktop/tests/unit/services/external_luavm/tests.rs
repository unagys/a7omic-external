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

        Some(WindowBounds { x: 0, y: 0, width: 1_920, height: 1_080 })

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

    fn executable_sha256(&self) -> &str {

        ""

    }

    fn device_id(&self) -> Option<String> {

        Some("00000000-0000-4000-8000-000000000002".to_string())

    }

    fn check_private_data(&self, _address: usize, _count: usize, _writable: bool) -> Result<(), String> {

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

pub(super) fn fake_target() -> ExternalLuaVmTarget {

    ExternalLuaVmTarget {
        process: Arc::new(FakeLuaVmProcess),
        input: None,
        app: None,
        addresses: ResolvedAddresses { data_model: 0x1000, workspace: 0x2000, ..Default::default() },
        user_input_service: Arc::new(std::sync::OnceLock::new()),
        generation: "fake-target".to_string(),
    }

}

#[test]
fn script_ui_keeps_its_worker_alive_and_runs_yielding_callbacks() {

    let run_id = format!("ui-worker-{}", uuid::Uuid::new_v4());
    let mut target = fake_target();
    target.generation = run_id.clone();
    let generation = target.generation.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    let lines = Arc::new(Mutex::new(Vec::new()));
    let worker_cancel = cancel.clone();
    let worker_lines = lines.clone();
    let worker_id = run_id.clone();
    thread::scope(|scope| {

        let worker = scope.spawn(move || {
            run_script(
                &worker_id,
                "menu worker",
                r#"
                UI.AddTab("Probe", function(tab)
                    local section = tab:Section("Values", "Left")
                    section:Toggle("on", "Enabled", false, function(value)
                        wait()
                        assert(value == true)
                        print("callback finished")
                        UI.RemoveTab("Probe")
                    end)
                end)
            "#,
                Some(5_000),
                false,
                false,
                false,
                target,
                std::env::temp_dir().join(&worker_id),
                worker_cancel,
                Arc::new(move |_, message| worker_lines.lock().push(message)),
            )
        });
        let deadline = Instant::now() + Duration::from_secs(3);
        let widget = loop {

            if let Some(widget) = ui::external_luavm_ui(&generation)
                .into_iter()
                .flat_map(|menu| menu.tabs)
                .flat_map(|tab| tab.sections)
                .flat_map(|section| section.widgets)
                .find(|widget| widget.id == "on")
            {
                break widget;
            }
            assert!(
                !worker.is_finished(),
                "UI-only script exited before creating its controls"
            );
            assert!(
                Instant::now() < deadline,
                "UI-only script did not publish its controls"
            );
            thread::park_timeout(Duration::from_millis(1));

        };
        ui::set_external_luavm_ui(ui::ExternalLuaVmUiRequest {
            run_id,
            target_generation: generation.clone(),
            action: ui::UiAction::Value {
                id: widget.id,
                scope: widget.scope,
                value: serde_json::json!(true),
            },
        })
        .unwrap();
        let outcome = worker.join().unwrap();
        cancel.store(true, Ordering::Release);
        assert_eq!(
            outcome.status,
            ExternalLuaVmRunStatus::Succeeded,
            "{:?}",
            outcome.error
        );
        assert_eq!(lines.lock().as_slice(), &["callback finished"]);
        assert!(ui::external_luavm_ui(&generation).is_empty());

    });

}

#[test]
fn requests_are_bounded_before_the_worker_sees_them() {

    let safe_default: ExternalLuaVmRunRequestDto = serde_json::from_value(serde_json::json!({
        "name": "safe default",
        "source": "return true",
        "targetGeneration": "target-1",
        "timeoutMs": 500
    }))
    .unwrap();
    assert!(!safe_default.workspace_write);
    assert!(!safe_default.workspace_delete);
    assert!(!safe_default.unsafe_mode);

    let valid = ExternalLuaVmRunRequestDto {
        name: "probe".to_string(),
        source: "print(game.Name)".to_string(),
        target_generation: "target-1".to_string(),
        timeout_ms: Some(u64::MAX),
        workspace_write: false,
        workspace_delete: false,
        unsafe_mode: false,
    };
    let normalized = normalize_request(valid).unwrap();

    assert_eq!(normalized.timeout_ms, Some(__maximum_timeout_ms));
    assert_eq!(
        normalize_request(ExternalLuaVmRunRequestDto {
            name: "persistent probe".to_string(),
            source: "wait()".to_string(),
            target_generation: "target-1".to_string(),
            timeout_ms: None,
            workspace_write: false,
            workspace_delete: false,
            unsafe_mode: false,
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
            workspace_write: false,
            workspace_delete: false,
            unsafe_mode: false,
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
            workspace_write: false,
            workspace_delete: false,
            unsafe_mode: false,
        })
        .is_err()
    );
    assert!(
        normalize_request(ExternalLuaVmRunRequestDto {
            name: "invalid delete".to_string(),
            source: "return true".to_string(),
            target_generation: "target-1".to_string(),
            timeout_ms: None,
            workspace_write: false,
            workspace_delete: true,
            unsafe_mode: false,
        })
        .is_err()
    );

}

#[test]
fn builtin_input_monitor_counts_clicks_and_releases_its_overlay() {

    use crate::shared::frame::{DrawCommand, RenderFrame};

    let run_id = format!("input-monitor-{}", uuid::Uuid::new_v4());
    let mut target = fake_target();
    target.generation = run_id.clone();
    let generation = target.generation.clone();
    let bounds = target.process.client_bounds().unwrap();
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../frontend/src/lib/input/__input_monitor.luau"
    );
    let source = format!(
        "{}\n{}",
        r#"
        local clock = 0
        tick = function() clock += 0.01 return clock end
        isrbxactive = function() return true end
        iskeypressed = function(key) return key == 1 and clock >= 0.02 and clock < 0.03 end
    "#,
        std::fs::read_to_string(script).unwrap()
    );
    let worker_id = run_id.clone();
    thread::scope(|scope| {

        let worker = scope.spawn(move || {
            run_script(
                &worker_id,
                "input monitor",
                &source,
                Some(5_000),
                false,
                false,
                false,
                target,
                std::env::temp_dir().join(&worker_id),
                Arc::new(AtomicBool::new(false)),
                Arc::new(|_, _| {}),
            )
        });
        let deadline = Instant::now() + Duration::from_secs(3);
        let button = loop {

            let mut frame = RenderFrame::default();
            drawing::append_external_drawings(&mut frame, &generation, bounds);
            let counted = frame.commands.iter().any(|command| matches!(
                command,
                DrawCommand::StyledTextLine { segments, .. } if segments.iter().any(|segment| segment.text == "1 L / 0 R CPS")
            ));
            let button = ui::external_luavm_ui(&generation)
                .into_iter()
                .flat_map(|menu| menu.tabs)
                .flat_map(|tab| tab.sections)
                .flat_map(|section| section.widgets)
                .find(|widget| widget.label == "Close monitor");
            if counted && let Some(button) = button {
                break button;
            }
            assert!(
                !worker.is_finished(),
                "input monitor exited before drawing its counter"
            );
            assert!(
                Instant::now() < deadline,
                "input monitor did not count the fabricated click"
            );
            thread::park_timeout(Duration::from_millis(1));

        };
        ui::set_external_luavm_ui(ui::ExternalLuaVmUiRequest {
            run_id,
            target_generation: generation.clone(),
            action: ui::UiAction::Click { id: button.id, scope: button.scope },
        })
        .unwrap();
        let outcome = worker.join().unwrap();
        assert_eq!(
            outcome.status,
            ExternalLuaVmRunStatus::Succeeded,
            "{:?}",
            outcome.error
        );
        assert!(ui::external_luavm_ui(&generation).is_empty());
        let mut frame = RenderFrame::default();
        drawing::append_external_drawings(&mut frame, &generation, bounds);
        assert!(frame.commands.is_empty());

    });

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
            "test-persistent-drawing",
            "persistent drawing",
            r#"
                local square = Drawing.new("Square")
                square.Size = Vector2.new(20, 20)
                square.Visible = true
            "#,
            None,
            false,
            false,
            false,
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
        "test-bounded-loop",
        "bounded loop",
        "while true do end",
        Some(50),
        false,
        false,
        false,
        fake_target(),
        std::env::temp_dir().join(format!("a7omic-luavm-loop-test-{}", std::process::id())),
        Arc::new(AtomicBool::new(false)),
        Arc::new(|_, _| {}),
    );

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::TimedOut);

}

#[test]
fn task_spawn_hides_internal_vm_preemption() {

    let outcome = run_script(
        "test-task-spawn-preemption",
        "task spawn preemption",
        r#"
            local finished = false
            local function burn()
                local started = os.clock()
                local total = 0
                while os.clock() - started < 0.006 do
                    total += 1
                end
                assert(total > 0)
            end
            local resumed = coroutine.create(function()
                burn()
                return "resumed"
            end)
            local resumed_ok, resumed_value = coroutine.resume(resumed)
            assert(resumed_ok and resumed_value == "resumed")
            local wrapped = coroutine.wrap(function()
                burn()
                return "wrapped"
            end)
            assert(wrapped() == "wrapped")
            task.spawn(function()
                burn()
                finished = true
            end)
            assert(finished, "task.spawn returned during an internal VM preemption")
        "#,
        Some(2_000),
        false,
        false,
        false,
        fake_target(),
        std::env::temp_dir().join(format!(
            "a7omic-luavm-spawn-preemption-test-{}",
            std::process::id()
        )),
        Arc::new(AtomicBool::new(false)),
        Arc::new(|_, _| {}),
    );

    assert_eq!(
        outcome.status,
        ExternalLuaVmRunStatus::Succeeded,
        "{:?}",
        outcome.error
    );

}

#[test]
fn sustained_vm_slices_trip_the_cpu_runaway_cutoff() {

    let guard = RunGuard::new(Arc::new(AtomicBool::new(false)), None);

    for _ in 1..__continuous_vm_slice_limit {

        guard.start_slice();
        guard.mark_forced_yield();
        assert!(guard.finish_slice().expect("bounded VM slice"));

    }
    guard.start_slice();
    guard.mark_forced_yield();
    let error = guard.finish_slice().expect_err("continuous VM work must be stopped");

    assert!(error.to_string().contains("stopped sustained CPU use"));
    guard.start_slice();
    guard.finish_slice().expect("a voluntary yield resets the cutoff");

}

#[test]
fn timed_background_tasks_cannot_starve_frame_waits() {

    let lines = Arc::new(Mutex::new(Vec::new()));
    let output = lines.clone();
    let outcome = run_script(
        "scheduler-frame-starvation",
        "scheduler frame starvation",
        r#"
            local alive = true
            task.spawn(function()
                while alive do task.wait(0.001) end
            end)
            for _ = 1, 3 do wait() end
            alive = false
            print("frame waits finished")
        "#,
        Some(1_000),
        false,
        false,
        false,
        fake_target(),
        std::env::temp_dir().join(format!(
            "a7omic-luavm-frame-starvation-test-{}",
            std::process::id()
        )),
        Arc::new(AtomicBool::new(false)),
        Arc::new(move |_, message| output.lock().push(message)),
    );

    assert_eq!(
        outcome.status,
        ExternalLuaVmRunStatus::Succeeded,
        "{:?}",
        outcome.error
    );
    assert_eq!(lines.lock().as_slice(), &["frame waits finished"]);

}

#[test]
fn safe_mode_blocks_host_side_effects_and_raw_target_access() {

    let outcome = run_script(
        "test-safe-mode",
        "safe_mode",
        r#"
            local caps = getexecutorcapabilities()
            assert(caps.safeByDefault == true)
            assert(caps.unsafeMode == false and caps.readOnly == true)
            assert(caps.workspaceRead == true and caps.workspaceWrite == false)
            assert(caps.workspaceDelete == false and caps.targetReadOnly == true)
            assert(caps.workspaceRoot == "Documents/A7OMIC/workspace")
            assert(caps.workspacePathScope == "validated_relative_paths_only")
            assert(caps.workspaceSystemPaths == false and caps.workspaceLinks == false)
            assert(caps.workspaceHardLinks == false and caps.workspaceRootDelete == false)
            assert(caps.workspaceRecursiveDelete == false and caps.workspaceExecutableFiles == false)
            assert(caps.rawMemoryRead == false and caps.rawMemoryWrite == false)
            assert(caps.input == false and caps.clipboard == false and caps.http == false)
            assert(caps.robloxInputCapture == false and caps.inputGate == "script_dispatch_only")
            for _, call in ipairs({
                function() return getbase() end,
                function() return gethwid() end,
                function() return memory_read("byte", 0x10000) end,
                function() return memory_write("byte", 0x10000, 1) end,
                function() return getgc("Ammo") end,
                function() return setfflag("DFIntTaskSchedulerTargetFps", 240) end,
                function() return httpget("https://example.com") end,
                function() return setclipboard("blocked") end,
                function() return keypress(0x41) end,
            }) do
                local ok, message = pcall(call)
                assert(not ok and string.find(tostring(message), "requires unsafe LuaVM mode", 1, true))
            end
            local write_ok, write_message = pcall(writefile, "blocked.txt", "blocked")
            assert(not write_ok and string.find(tostring(write_message), "require Workspace write", 1, true))
        "#,
        Some(500),
        false,
        false,
        false,
        fake_target(),
        std::env::temp_dir().join(format!(
            "a7omic-luavm-safe-mode-test-{}",
            std::process::id()
        )),
        Arc::new(AtomicBool::new(false)),
        Arc::new(|_, _| {}),
    );

    assert_eq!(
        outcome.status,
        ExternalLuaVmRunStatus::Succeeded,
        "{:?}",
        outcome.error
    );

}

#[test]
fn workspace_write_mode_cannot_escape_or_unlock_destructive_host_access() {

    let workspace = std::env::temp_dir().join(format!(
        "a7omic-luavm-workspace-write-test-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    let outcome = run_script(
        "test-workspace-write-mode",
        "workspace_write_mode",
        r#"
            local caps = getexecutorcapabilities()
            assert(caps.safeByDefault == true and caps.unsafeMode == false)
            assert(caps.workspaceRead == true and caps.workspaceWrite == true)
            assert(caps.workspaceDelete == false and caps.targetReadOnly == true)
            assert(caps.readOnly == false)

            for _, path in ipairs({
                "../outside.txt",
                "C:/Windows/win.ini",
                "C:Windows/win.ini",
                "//?/C:/Windows/win.ini",
                "//./GLOBALROOT/Device/HarddiskVolumeShadowCopy1/x.txt",
                "//server/share/file.txt",
                "/Windows/win.ini",
                "state.txt:stream",
                "CON.txt",
                "folder/COM⁰.lua",
                "folder/LPT⁰.cfg",
                "folder/NUL.json",
            }) do
                assert(not pcall(function() readfile(path) end))
                assert(not pcall(function() writefile(path, "blocked") end))
                assert(not pcall(function() appendfile(path, "blocked") end))
                assert(not pcall(function() listfiles(path) end))
                assert(not pcall(function() isfile(path) end))
                assert(not pcall(function() isfolder(path) end))
                assert(not pcall(function() makefolder(path) end))
            end
            for _, path in ipairs({
                "payload.exe",
                "payload.dll",
                "payload.com",
                "payload.bat",
                "payload.cmd",
                "payload.ps1",
                "payload.vbs",
                "payload.js",
                "payload.msi",
                "payload.scr",
                "payload.pif",
                "payload.reg",
                "payload.lnk",
                "payload.url",
            }) do
                assert(not pcall(function() readfile(path) end))
                assert(not pcall(function() writefile(path, "blocked") end))
                assert(not pcall(function() appendfile(path, "blocked") end))
            end

            makefolder("scoped")
            writefile("scoped/state.txt", "safe")
            appendfile("scoped/state.txt", " workspace")
            assert(readfile("scoped/state.txt") == "safe workspace")
            writefile("scoped/chunk.luau", "return 40 + 2")
            local chunk = assert(loadfile("scoped/chunk.luau"))
            assert(chunk() == 42)
            writefile("scoped/module.luau", "return {answer = 42}")
            assert(require("scoped/module.luau").answer == 42)
            assert(#listfiles("scoped") == 3)

            for _, call in ipairs({
                function() return delfile("scoped/state.txt") end,
                function() return delfolder("scoped") end,
            }) do
                local ok, message = pcall(call)
                assert(not ok and string.find(tostring(message), "require both Workspace write and Workspace delete", 1, true))
            end

            for _, call in ipairs({
                function() return getbase() end,
                function() return memory_read("byte", 0x10000) end,
                function() return setfflag("DFIntTaskSchedulerTargetFps", 240) end,
                function() return httpget("https://example.com") end,
                function() return setclipboard("blocked") end,
                function() return keypress(0x41) end,
            }) do
                local ok, message = pcall(call)
                assert(not ok and string.find(tostring(message), "requires unsafe LuaVM mode", 1, true))
            end
        "#,
        Some(1_500),
        true,
        false,
        false,
        fake_target(),
        workspace.clone(),
        Arc::new(AtomicBool::new(false)),
        Arc::new(|_, _| {}),
    );

    assert_eq!(
        outcome.status,
        ExternalLuaVmRunStatus::Succeeded,
        "{:?}",
        outcome.error
    );
    assert_eq!(
        std::fs::read_to_string(workspace.join("scoped/state.txt")).unwrap(),
        "safe workspace"
    );
    std::fs::remove_dir_all(&workspace).unwrap();

}

#[test]
fn workspace_delete_is_independent_and_cannot_escape_the_workspace() {

    let base = std::env::temp_dir().join(format!(
        "a7omic-luavm-workspace-delete-test-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    let workspace = base.join("workspace");
    let outside = base.join("outside.txt");
    std::fs::create_dir_all(&workspace).unwrap();
    std::fs::write(&outside, "outside stays intact").unwrap();
    let outcome = run_script(
        "test-workspace-delete-mode",
        "workspace_delete_mode",
        r#"
            local caps = getexecutorcapabilities()
            assert(caps.safeByDefault == true and caps.unsafeMode == false)
            assert(caps.workspaceRead == true and caps.workspaceWrite == true)
            assert(caps.workspaceDelete == true and caps.targetReadOnly == true)
            assert(caps.http == false and caps.rawMemoryWrite == false)

            makefolder("scoped")
            writefile("scoped/state.txt", "temporary")
            makefolder("non-empty")
            writefile("non-empty/keep.txt", "keep")
            assert(not pcall(function() delfolder("non-empty") end))
            assert(isfile("non-empty/keep.txt"))
            assert(not pcall(function() delfolder("") end))
            delfile("scoped/state.txt")
            delfolder("scoped")
            delfile("non-empty/keep.txt")
            delfolder("non-empty")
            assert(not isfile("scoped/state.txt"))
            assert(not isfolder("scoped"))
            assert(not isfolder("non-empty"))

            for _, path in ipairs({
                "../outside.txt",
                "folder/../../outside.txt",
                "C:/Windows/win.ini",
                "C:Windows/win.ini",
                "//?/C:/Windows/win.ini",
                "//./GLOBALROOT/Device/HarddiskVolumeShadowCopy1/x.txt",
                "//server/share/file.txt",
                "/Windows/win.ini",
                "state.txt:stream",
                "CON.txt",
                "folder/COM⁰.lua",
                "folder/LPT⁰.cfg",
            }) do
                assert(not pcall(function() delfile(path) end))
                assert(not pcall(function() delfolder(path) end))
            end
            for _, path in ipairs({
                "payload.exe",
                "payload.dll",
                "payload.com",
                "payload.bat",
                "payload.cmd",
                "payload.ps1",
                "payload.vbs",
                "payload.js",
                "payload.msi",
                "payload.scr",
                "payload.pif",
                "payload.reg",
                "payload.lnk",
                "payload.url",
            }) do
                assert(not pcall(function() delfile(path) end))
            end

            local http_ok, http_message = pcall(httpget, "https://example.com")
            assert(not http_ok and string.find(tostring(http_message), "requires unsafe LuaVM mode", 1, true))
        "#,
        Some(1_500),
        true,
        true,
        false,
        fake_target(),
        workspace.clone(),
        Arc::new(AtomicBool::new(false)),
        Arc::new(|_, _| {}),
    );

    assert_eq!(
        outcome.status,
        ExternalLuaVmRunStatus::Succeeded,
        "{:?}",
        outcome.error
    );
    assert_eq!(
        std::fs::read_to_string(&outside).unwrap(),
        "outside stays intact"
    );
    assert!(!workspace.join("scoped").exists());
    std::fs::remove_dir_all(&base).unwrap();

}

#[cfg(windows)]
#[test]
fn workspace_hard_link_cannot_read_write_or_delete_outside() {

    let base = std::env::temp_dir().join(format!(
        "a7omic-luavm-workspace-hard-link-test-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    let workspace = base.join("workspace");
    let outside = base.join("outside.txt");
    let linked = workspace.join("linked.txt");
    std::fs::create_dir_all(&workspace).unwrap();
    std::fs::write(&outside, "outside stays intact").unwrap();
    std::fs::hard_link(&outside, &linked).unwrap();
    let outcome = run_script(
        "test-workspace-hard-link",
        "workspace_hard_link",
        r#"
            assert(not isfile("linked.txt"))
            for _, call in ipairs({
                function() return readfile("linked.txt") end,
                function() return writefile("linked.txt", "changed") end,
                function() return appendfile("linked.txt", "changed") end,
                function() return delfile("linked.txt") end,
            }) do
                assert(not pcall(call))
            end
        "#,
        Some(1_500),
        true,
        true,
        false,
        fake_target(),
        workspace.clone(),
        Arc::new(AtomicBool::new(false)),
        Arc::new(|_, _| {}),
    );

    assert_eq!(
        outcome.status,
        ExternalLuaVmRunStatus::Succeeded,
        "{:?}",
        outcome.error
    );
    assert_eq!(
        std::fs::read_to_string(&outside).unwrap(),
        "outside stays intact"
    );
    assert!(linked.exists());
    std::fs::remove_file(&linked).unwrap();
    std::fs::remove_file(&outside).unwrap();
    std::fs::remove_dir(&workspace).unwrap();
    std::fs::remove_dir(&base).unwrap();

}

#[cfg(windows)]
#[test]
fn workspace_append_uses_copy_on_write_when_a_hard_link_appears_after_validation() {

    let base = std::env::temp_dir().join(format!(
        "a7omic-luavm-workspace-hard-link-race-test-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    let workspace = base.join("workspace");
    let target = workspace.join("state.txt");
    let outside = base.join("outside.txt");
    std::fs::create_dir_all(&workspace).unwrap();
    std::fs::write(&target, "outside stays intact").unwrap();
    let outside_for_hook = outside.clone();
    super::filesystem::set_workspace_write_hook(target.clone(), move |path| {
        std::fs::hard_link(path, &outside_for_hook).unwrap();
    });

    let outcome = run_script(
        "test-workspace-hard-link-race",
        "workspace_hard_link_race",
        r#"
            appendfile("state.txt", " + workspace")
            assert(readfile("state.txt") == "outside stays intact + workspace")
        "#,
        Some(1_500),
        true,
        false,
        false,
        fake_target(),
        workspace.clone(),
        Arc::new(AtomicBool::new(false)),
        Arc::new(|_, _| {}),
    );

    assert_eq!(
        outcome.status,
        ExternalLuaVmRunStatus::Succeeded,
        "{:?}",
        outcome.error
    );
    assert_eq!(
        std::fs::read_to_string(&target).unwrap(),
        "outside stays intact + workspace"
    );
    assert_eq!(
        std::fs::read_to_string(&outside).unwrap(),
        "outside stays intact"
    );
    std::fs::remove_file(&target).unwrap();
    std::fs::remove_file(&outside).unwrap();
    std::fs::remove_dir(&workspace).unwrap();
    std::fs::remove_dir(&base).unwrap();

}

#[cfg(windows)]
#[test]
fn workspace_directory_link_cannot_escape_the_workspace() {

    use std::os::windows::fs::symlink_dir;

    let base = std::env::temp_dir().join(format!(
        "a7omic-luavm-workspace-directory-link-test-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    let workspace = base.join("workspace");
    let outside = base.join("outside");
    let linked = workspace.join("escape");
    std::fs::create_dir_all(&workspace).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.txt"), "outside stays intact").unwrap();
    if let Err(symlink_error) = symlink_dir(&outside, &linked) {

        let junction = std::process::Command::new("cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&linked)
            .arg(&outside)
            .output()
            .unwrap();
        assert!(
            junction.status.success(),
            "directory-link fixture failed: {symlink_error}; junction fallback failed: {}",
            String::from_utf8_lossy(&junction.stderr)
        );

    }
    let outcome = run_script(
        "test-workspace-directory-link",
        "workspace_directory_link",
        r#"
            local probe_ok, is_link_folder = pcall(isfolder, "escape")
            assert(not probe_ok or is_link_folder == false)
            for _, call in ipairs({
                function() return readfile("escape/secret.txt") end,
                function() return writefile("escape/secret.txt", "changed") end,
                function() return appendfile("escape/secret.txt", "changed") end,
                function() return makefolder("escape/new") end,
                function() return delfile("escape/secret.txt") end,
                function() return delfolder("escape") end,
            }) do
                assert(not pcall(call))
            end
        "#,
        Some(1_500),
        true,
        true,
        false,
        fake_target(),
        workspace.clone(),
        Arc::new(AtomicBool::new(false)),
        Arc::new(|_, _| {}),
    );

    assert_eq!(
        outcome.status,
        ExternalLuaVmRunStatus::Succeeded,
        "{:?}",
        outcome.error
    );
    assert_eq!(
        std::fs::read_to_string(outside.join("secret.txt")).unwrap(),
        "outside stays intact"
    );
    assert!(!outside.join("new").exists());
    std::fs::remove_dir(&linked).unwrap();
    std::fs::remove_file(outside.join("secret.txt")).unwrap();
    std::fs::remove_dir(&outside).unwrap();
    std::fs::remove_dir(&workspace).unwrap();
    std::fs::remove_dir(&base).unwrap();

}

#[test]
fn unsafe_mode_alone_cannot_mutate_the_workspace() {

    let outcome = run_script(
        "test-unsafe-without-workspace",
        "unsafe_without_workspace",
        r#"
            local caps = getexecutorcapabilities()
            assert(caps.unsafeMode == true)
            assert(caps.workspaceRead == true)
            assert(caps.workspaceWrite == false)
            assert(caps.workspaceDelete == false)
            assert(getbase() == 0x140000000)

            for _, call in ipairs({
                function() return writefile("blocked.txt", "blocked") end,
                function() return appendfile("blocked.txt", "blocked") end,
                function() return makefolder("blocked") end,
                function() return delfile("blocked.txt") end,
                function() return delfolder("blocked") end,
            }) do
                local ok, message = pcall(call)
                assert(not ok and string.find(tostring(message), "Workspace write", 1, true))
            end
        "#,
        Some(500),
        false,
        false,
        true,
        fake_target(),
        std::env::temp_dir().join(format!(
            "a7omic-luavm-unsafe-workspace-test-{}",
            std::process::id()
        )),
        Arc::new(AtomicBool::new(false)),
        Arc::new(|_, _| {}),
    );

    assert_eq!(
        outcome.status,
        ExternalLuaVmRunStatus::Succeeded,
        "{:?}",
        outcome.error
    );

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
fn matcha_gitbook_contract_is_registered_end_to_end() {

    let contract: serde_json::Value =
        serde_json::from_str(include_str!(
        "../../../../../../docs/assets/__matcha_luavm_contract.json"
    ))
            .expect("Matcha contract must be valid JSON");
    assert_eq!(contract["source"]["pages"], 32);

    let capabilities = external_luavm_capabilities();
    for group in contract["functions"].as_object().expect("function groups").values() {
        for name in group.as_array().expect("function names") {

            let name = name.as_str().expect("function name");
            assert!(
                capabilities.globals.contains(&name),
                "documented Matcha function {name} is not registered"
            );

        }
    }
    for (name, _) in contract["classes"].as_object().expect("classes") {
        assert!(
            capabilities.classes.contains(&name.as_str()),
            "documented Matcha class {name} is not registered"
        );
    }
    for (name, _) in contract["dataTypes"].as_object().expect("data types") {
        assert!(
            capabilities.data_types.contains(&name.as_str()),
            "documented Matcha data type {name} is not registered"
        );
    }
    assert!(
        capabilities.globals.contains(
            &contract["drawing"]["constructor"]
                .as_str()
                .expect("drawing constructor")
        ),
        "documented Matcha Drawing constructor is not registered"
    );

    let registration_source = concat!(
        include_str!("../../../../src/services/external_luavm/instance.rs"),
        include_str!("../../../../src/services/external_luavm/instance/identity.rs"),
        include_str!("../../../../src/services/external_luavm/instance/properties.rs"),
        include_str!("../../../../src/services/external_luavm/instance/methods.rs"),
        include_str!("../../../../src/services/external_luavm/globals.rs"),
        include_str!("../../../../src/services/external_luavm/data_types.rs"),
        include_str!("../../../../src/services/external_luavm/memory.rs"),
        include_str!("../../../../src/services/external_luavm/data_types/vector3.rs"),
        include_str!("../../../../src/services/external_luavm/data_types/cframe.rs"),
        include_str!("../../../../src/services/external_luavm/drawing/state.rs"),
        include_str!("../../../../src/services/external_luavm/drawing/userdata.rs"),
        include_str!("../../../../src/services/external_luavm/drawing/userdata/content.rs"),
        include_str!("../../../../src/services/external_luavm/drawing/userdata/geometry.rs")
    );
    for (_, class) in contract["classes"].as_object().expect("classes") {
        for group in ["properties", "methods"] {
            for name in class[group].as_array().expect("class members") {
                assert_registration_token(registration_source, name);
            }
        }
    }
    for (_, data_type) in contract["dataTypes"].as_object().expect("data types") {
        for group in ["constructors", "properties"] {
            for name in data_type[group].as_array().expect("data type members") {
                assert_registration_token(registration_source, name);
            }
        }
    }
    for name in contract["memoryTypes"].as_array().expect("memory types") {
        assert_registration_token(registration_source, name);
    }
    for name in contract["libraries"].as_array().expect("libraries") {
        assert!(
            capabilities
                .libraries
                .contains(&name.as_str().expect("library name")),
            "documented Matcha library {name} is not registered"
        );
    }
    for name in contract["drawing"]["types"].as_array().expect("drawing types") {
        assert_registration_token(registration_source, name);
    }
    for group in ["baseProperties", "fonts"] {
        for name in contract["drawing"][group].as_array().expect("drawing members") {
            assert_registration_token(registration_source, name);
        }
    }
    assert_registration_token(registration_source, &contract["drawing"]["method"]);
    for (_, properties) in contract["drawing"]["properties"].as_object().expect("drawing types") {
        for name in properties.as_array().expect("drawing properties") {
            assert_registration_token(registration_source, name);
        }
    }

}

fn assert_registration_token(source: &str, value: &serde_json::Value) {

    let name = value.as_str().expect("registration token");
    assert!(
        source.contains(&format!("\"{name}\"")),
        "documented Matcha member {name} has no runtime registration"
    );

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
        "test-contract-probe",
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
                assert(_G == getgenv())
                _G.shared_value = 42
                assert(shared_value == 42)
                assert(not pcall(function() math.abs = false end))
                assert(type(os.clock()) == "number" and type(os.time()) == "number")
                assert(os.difftime(12, 5) == 7 and os.date("!%Y-%m-%d", 0) == "1970-01-01")
                assert(os.execute == nil and os.getenv == nil and io == nil and package == nil)
                assert(type(debug.traceback("probe")) == "string" and debug.getregistry == nil)
                assert(not pcall(function() os.clock = false end))
                assert(not pcall(function() debug.info = false end))
                assert(bit32.band(0xf0, 0x3c) == 0x30 and bit32.bxor(0xaa, 0xff) == 0x55)
                local bytes = buffer.create(8)
                buffer.writeu32(bytes, 0, 0x78563412)
                assert(buffer.readu32(bytes, 0) == 0x78563412 and buffer.len(bytes) == 8)
                local native_vector = vector.create(3, 4, 0)
                assert(vector.magnitude(native_vector) == 5 and vector.dot(native_vector, native_vector) == 25)
                assert(utf8.len("A7OMIC") == 6 and type(utf8.charpattern) == "string")
                assert(type(UI.AddTab) == "function" and getexecutorcapabilities().ui == true)
                assert(Enum.KeyCode.F == 0x46 and Enum.KeyCode.RightShift == 0xa1)
                assert(Enum.KeyCode.MouseButton3 == 4 and Enum.KeyCode.F12 == 0x7b)
                assert(Enum.UserInputType.Keyboard == "Keyboard" and Enum.UserInputState.End == "End")
                assert(not pcall(function() Enum.KeyCode.F = 0 end))
                assert(type(getfenv) == "function")
                assert(type(setfenv) == "function")
                local secure = create_run_secure("return 6 * 7")
                assert(secure() == 42)
                assert(run_secure("return 7 * 6")() == 42)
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
                assert(type(getgc) == "function" and type(setgc) == "function")
                assert(type(applygc) == "function" and type(refreshgc) == "function")
                assert(getexecutorcapabilities().gameGc == true)
                local square = Drawing.new("Square")
                square.Position = Vector2.new(20, 20)
                square.Size = Vector2.new(120, 80)
                square.Color = Color3.fromRGB(255, 0, 0)
                square.Filled = true
                square.Rounding = 12
                assert(square.Corner == 12)
                for _, depth in ipairs({-2147483648, -10001, 100001, 2147483647}) do
                    square.ZIndex = depth
                    assert(square.ZIndex == depth)
                end
                for _, depth in ipairs({-2147483649, 2147483648, 1.5, math.huge, 0 / 0}) do
                    assert(not pcall(function() square.ZIndex = depth end))
                end
                square.Visible = true
                assert(typeof(square) == "DrawingObject" and square.Visible == true)
                square:Remove()
                local label = Drawing.new("Text")
                label.Font = Drawing.Fonts.ProximaSoftBold
                label.FontSize = 18
                assert(label.Size == 18 and label.FontSize == 18)
                label:Remove()
                assert(base64decode(base64encode("external")) == "external")
                local blocked_paths = {
                    "../outside.txt",
                    "C:/Windows/win.ini",
                    "//server/share/file.txt",
                    "/Windows/win.ini",
                    "state.txt:stream",
                    "CON.txt",
                    "folder/NUL.json",
                }
                for _, path in ipairs(blocked_paths) do
                    assert(not pcall(function() readfile(path) end))
                    assert(not pcall(function() writefile(path, "blocked") end))
                    assert(not pcall(function() appendfile(path, "blocked") end))
                    assert(not pcall(function() delfile(path) end))
                    assert(not pcall(function() delfolder(path) end))
                end
                makefolder("nonempty")
                writefile("nonempty/state.txt", "keep")
                assert(not pcall(function() delfolder("nonempty") end))
                assert(readfile("nonempty/state.txt") == "keep")
                delfile("nonempty/state.txt")
                delfolder("nonempty")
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
        Some(1_500),
        true,
        true,
        true,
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

#[test]
#[ignore = "requires reviewed local source paths in A7OMIC_LUAVM_COMPILE_SOURCES"]
fn reviewed_sources_compile_without_execution() {

    let paths = std::env::var_os("A7OMIC_LUAVM_COMPILE_SOURCES")
        .expect("A7OMIC_LUAVM_COMPILE_SOURCES must contain local source paths");
    let mut count = 0;
    for path in std::env::split_paths(&paths) {

        let source = std::fs::read(&path).expect("source file must be readable");
        assert!(
            source.len() <= __source_limit,
            "{} exceeds the source limit",
            path.display()
        );
        let lua = Lua::new();
        lua.set_memory_limit(__memory_limit).unwrap();
        lua.sandbox(true).unwrap();
        lua.load(&source)
            .set_name(path.file_name().unwrap().to_string_lossy())
            .set_mode(ChunkMode::Text)
            .into_function()
            .unwrap_or_else(|error| panic!("{} did not compile: {error}", path.display()));
        eprintln!(
            "compiled {} ({} bytes) without execution",
            path.display(),
            source.len()
        );
        count += 1;

    }
    assert!(count > 0, "at least one reviewed source path is required");

}

#[test]
#[ignore = "requires a reviewed invalid source path in A7OMIC_LUAVM_INVALID_SOURCE"]
fn reviewed_invalid_source_matches_luau_register_limit() {

    let path = std::env::var_os("A7OMIC_LUAVM_INVALID_SOURCE")
        .expect("A7OMIC_LUAVM_INVALID_SOURCE must contain one local source path");
    let path = std::path::PathBuf::from(path);
    let source = std::fs::read(&path).expect("source file must be readable");
    assert!(
        source.len() <= __source_limit,
        "{} exceeds the source limit",
        path.display()
    );
    let lua = Lua::new();
    lua.set_memory_limit(__memory_limit).unwrap();
    lua.sandbox(true).unwrap();
    let error = match lua
        .load(&source)
        .set_name(path.file_name().unwrap().to_string_lossy())
        .set_mode(ChunkMode::Text)
        .into_function()
    {

        Ok(_) => panic!("{} unexpectedly compiled", path.display()),
        Err(error) => error.to_string(),

    };
    assert!(
        error.contains("Out of local registers") && error.contains("exceeded limit 200"),
        "{} failed for an unexpected reason: {error}",
        path.display()
    );

}

#[test]
#[ignore = "requires a reviewed INS UI source path in A7OMIC_LUAVM_UI_SOURCE"]
fn reviewed_ui_renders_with_fabricated_services() {

    use crate::shared::frame::{DrawCommand, RenderFrame};

    let path = std::env::var_os("A7OMIC_LUAVM_UI_SOURCE")
        .expect("A7OMIC_LUAVM_UI_SOURCE must contain the reviewed local UI source path");
    let library = std::fs::read_to_string(path).unwrap();
    assert!(library.len() <= __source_limit);
    let source = format!(
        "{}\nlocal library = (function()\n{}\nend)()\n{}",
        r#"
        local files, folders = {}, {}
        local png = base64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4////fwAJ+wP9KobjigAAAABJRU5ErkJggg==")
        local function http_fixture(url)
            if string.find(url, "thumbnails.", 1, true) then return '{"imageUrl":"https://fixture.invalid/avatar.png"}' end
            assert(url == "https://fixture.invalid/avatar.png", "unexpected HTTP request")
            return png
        end
        httpget = http_fixture
        httppost = function() error("unexpected HTTP POST") end
        request = function() error("unexpected HTTP request") end
        http_request = request
        readfile = function(path) assert(files[path], "fixture file is missing") return files[path] end
        writefile = function(path, value) files[path] = value end
        appendfile = function(path, value) files[path] = (files[path] or "") .. value end
        delfile = function(path) files[path] = nil end
        isfile = function(path) return files[path] ~= nil end
        isfolder = function(path) return folders[path] == true end
        makefolder = function(path) folders[path] = true end
        listfiles = function() local result = {} for path in pairs(files) do table.insert(result, path) end return result end
        delfolder = function() error("unexpected folder removal") end
        setclipboard = function() error("unexpected clipboard write") end
        getclipboard = function() error("unexpected clipboard read") end
        iskeypressed = function() return false end
        ismouse1pressed = function() return false end
        ismouse2pressed = function() return false end
        isrbxactive = function() return true end
        local player = {Name = "Fixture", DisplayName = "Fixture", UserId = 1}
        function player:GetMouse() return {X = 1900, Y = 1000} end
        local services = {
            Players = {LocalPlayer = player},
            HttpService = {
                JSONEncode = function(_, value) return JSONEncode(value) end,
                JSONDecode = function(_, value) return JSONDecode(value) end,
            },
        }
        game = {Name = "Fixture", GetService = function(_, name) assert(services[name], name) return services[name] end}
        workspace = {CurrentCamera = {ViewportSize = Vector2.new(1920, 1080)}}
        Game, Workspace = game, workspace
        getgamename = function() return "Fixture" end
    "#,
        library,
        r#"
        assert(type(library) == "table", "UI loader must return its library")
        local window = library:CreateWindow({title = "Compatibility fixture", subtitle = "Offline", position = Vector2.new(100, 100)})
        local section = window:Tab("UI"):Section("Main", "Left")
        local changed = false
        section:Toggle("Enabled", false, function(value) changed = value end)
        section:Slider("Amount", 20, 1, 0, 100, "%")
        section:Dropdown("Choice", {"One"}, {"One", "Two"}, false)
        section:Textbox("Name", "Fixture")
        section:Button("Apply", function() end)
        library:SetValue("UI.Main.Enabled", true)
        assert(library:GetValue("UI.Main.Enabled") == true and changed)
        for _ = 1, 30 do wait() end
        library:SaveConfig("fixture")
        library:LoadConfig("fixture")
        library:Destroy()
        task.wait(0.05)
        Drawing.clear()
        print("reviewed UI fixture finished")
    "#,
    );
    let run_id = format!("reviewed-ui-{}", uuid::Uuid::new_v4());
    let mut target = fake_target();
    target.generation = run_id.clone();
    let generation = run_id.clone();
    let bounds = target.process.client_bounds().unwrap();
    let lines = Arc::new(Mutex::new(Vec::new()));
    let worker_lines = lines.clone();
    thread::scope(|scope| {

        let worker = scope.spawn(move || {
            run_script(
                &run_id,
                "reviewed UI fixture",
                &source,
                Some(10_000),
                false,
                false,
                false,
                target,
                std::env::temp_dir().join(&run_id),
                Arc::new(AtomicBool::new(false)),
                Arc::new(move |level, message| worker_lines.lock().push((level, message))),
            )
        });
        let mut saw_title = false;
        while !worker.is_finished() {

            let mut frame = RenderFrame::default();
            drawing::append_external_drawings(&mut frame, &generation, bounds);
            saw_title |= frame.commands.iter().any(|command| matches!(
                command,
                DrawCommand::StyledTextLine { segments, .. } if segments.iter().any(|segment| segment.text == "Compatibility fixture")
            ));
            thread::park_timeout(Duration::from_millis(1));

        }
        let outcome = worker.join().unwrap();
        assert_eq!(
            outcome.status,
            ExternalLuaVmRunStatus::Succeeded,
            "{:?}; {:?}",
            outcome.error,
            lines.lock()
        );
        assert!(
            saw_title,
            "reviewed UI did not render its title; {:?}",
            lines.lock()
        );
        assert!(
            lines
                .lock()
                .iter()
                .all(|(level, _)| *level != ExternalLuaVmOutputLevel::Error),
            "{:?}",
            lines.lock()
        );
        let mut frame = RenderFrame::default();
        drawing::append_external_drawings(&mut frame, &generation, bounds);
        assert!(frame.commands.is_empty());

    });

}
