fn section<'a>(source: &'a str, start: &str, next: &str) -> &'a str {

    let offset = source.find(start).unwrap_or_else(|| panic!("missing {start}"));
    let tail = &source[offset..];
    let end = tail.find(next).unwrap_or(tail.len());
    &tail[..end]

}

#[test]
fn tauri_commands_keep_server_side_auth_gates() {

    let source = [
        include_str!("../src/app/commands/mod.rs"),
        include_str!("../src/app/commands/runtime.rs"),
        include_str!("../src/app/commands/preview.rs"),
        include_str!("../src/app/commands/config.rs"),
        include_str!("../src/app/commands/settings.rs"),
    ]
    .join("\n");
    for command in [
        "get_app_state",
        "get_esp_preview_avatar",
        "get_esp_preview_scene",
        "update_settings",
        "set_menu_open",
        "list_game_profiles",
        "list_configs",
        "save_config",
        "load_config",
        "delete_config",
        "set_config_auto_load",
    ] {

        let signature = format!("fn {command}(");
        let body = section(&source, &signature, "#[tauri::command]");
        assert!(
            body.contains("auth.require_active()?;"),
            "{command} lost its native auth gate"
        );

    }

    let runtime = include_str!("../src/runtime/control/requests.rs");
    let recorder = section(runtime, "pub fn get_gameplay_recorder_state(", "\n    }\n}");
    assert!(recorder.contains("self.auth.require_active()?;"));

}

#[test]
fn privileged_os_calls_stay_behind_core_permits() {

    let process = include_str!("../src/platform/process/memory/access.rs");
    let write_api = include_str!("../src/platform/process/memory/target.rs");
    assert_eq!(write_api.matches("WriteProcessMemory(").count(), 1);
    let writes = section(process, "impl ProcessWrite for TargetProcess", "impl TargetProcess");
    assert!(writes.contains("authorize(CoreCapability::MemoryWrite)"));
    assert!(writes.find("authorize(").unwrap() < writes.find("raw_write_bytes(").unwrap());
    assert!(writes.contains("run_if_valid(CoreCapability::MemoryWrite"));

    let input = include_str!("../src/services/input/mod.rs");
    let dispatch = include_str!("../src/services/input/dispatch.rs");
    let platform = include_str!("../src/services/input/native.rs");
    assert_eq!(platform.matches("unsafe { SendInput(").count(), 1);
    assert_eq!(platform.matches("send_count(").count(), 3);
    assert!(!input.contains("keybd_event("));
    assert!(!platform.contains("keybd_event("));
    assert!(!input.contains("mouse_event("));
    assert!(!platform.contains("mouse_event("));
    let authorized = section(platform, "fn send_count_authorized(", "fn release_input(");
    assert!(authorized.contains(".run_if_valid(CoreCapability::Input"));
    assert!(authorized.find(".run_if_valid").unwrap() < authorized.find("events.send(").unwrap());

    let sink = section(input, "pub trait InputSink", "struct HeldInput");
    assert_eq!(sink.matches("fn send_input(").count(), 1);
    assert!(!sink.contains("fn parry("));
    assert!(!sink.contains("fn parry_external2("));
    assert!(!sink.contains("fn spam("));
    assert!(!sink.contains("fn spam_external2("));

    let windows = [
        dispatch,
        include_str!("../src/services/input/press.rs"),
        include_str!("../src/services/input/spam.rs"),
    ]
    .join("\n");
    assert!(windows.contains("InputMode::External2"));
    assert!(windows.contains("send_count_authorized("));

    let windows_sink = section(platform, "impl InputSink for WindowsInput", "pub(super) fn keyboard_input(");
    assert_eq!(windows_sink.matches("fn send_input(").count(), 1);

    let held = section(dispatch, "fn dispatch_held(", "#[cfg(test)]");
    assert!(held.contains("if let Some(slot) = slot") && held.contains("slot.is_none()"));
    assert!(held.contains("self.releases.held.try_lock()"));
    assert!(
        held.find("send_count_authorized(").unwrap() < held.find("*slot = Some(HeldInput").unwrap()
    );
    assert!(held.find("self.permit()").unwrap() < held.find("send_count_authorized(").unwrap());

    let cleanup = section(platform, "fn release_input(", "#[cfg(test)]");
    assert!(cleanup.contains("events.send(&[input], sequence)"));
    let release = include_str!("../src/services/input/release.rs");
    let ownership = section(release, "impl HeldInputs", "impl WindowsInput");
    assert!(ownership.contains("let Some(held) = slot.as_mut() else { return }"));

}

#[test]
fn game_services_have_direct_domain_ownership() {

    let auth_flow = include_str!("../src/security/auth_service.rs");
    let auth = include_str!("../src/security/auth_services/mod.rs");
    assert!(auth_flow.contains("pub(crate) struct AuthFlow"));
    assert!(!auth_flow.contains("pub struct AuthFlow"));
    assert!(auth.contains("flow: AuthFlow"));
    assert!(auth.contains("self.flow.login(app, license)"));
    assert!(auth.contains("self.flow.sign_out(app)"));
    assert!(auth.contains("self.flow.authorize(capability)"));

    let ball = include_str!("../src/games/bladeball/ball/service.rs");
    let combat_input = include_str!("../src/games/bladeball/combat/input.rs");
    let combat_types = include_str!("../src/games/bladeball/combat/types.rs");
    let combat_trigger = include_str!("../src/games/bladeball/combat/trigger.rs");
    assert!(ball.contains("pub(crate) fn send_input("));
    assert!(ball.contains("self.input.send_guarded(request, guard)"));
    assert!(ball.contains("InputWorker::spawn(WindowsInput::with_auth(auth.clone()))"));
    assert!(ball.contains("heartbeat: BallHeartbeat"));
    assert!(ball.contains("target_detector: TargetDetector"));
    assert!(ball.contains("motion_detector: MotionDetector"));
    assert!(ball.contains("connection: BallConnection"));
    assert!(ball.contains("let update = self.heartbeat.update(telemetry)"));
    assert!(ball.contains("self.target_detector.detect(&update, &self.connection)"));
    assert!(ball.contains("self.motion_detector.detect(&update, &self.connection)"));
    assert!(combat_input.contains("service: BallService"));
    assert!(combat_input.contains(".send_input(request, self.guard.clone())"));
    let worker = include_str!("../src/services/input/worker.rs");
    let dispatch = section(worker, "fn run_input(", "#[cfg(test)]");
    assert!(dispatch.contains("mailbox.epoch.load(Ordering::Acquire) == job.epoch"));
    assert!(dispatch.contains("job.guard.as_ref().is_none_or(|guard| guard())"));
    let send = dispatch.find("input.send_guarded(job.request, job.guard.clone())").unwrap();
    assert!(dispatch.find("let result = if valid()").unwrap() < send);
    assert!(dispatch[send..].contains("if !valid()"));
    assert!(dispatch[send..].contains("input.release(parry_type, key)"));
    assert!(!ball.contains("TriggerLatch"));
    assert!(!ball.contains("PulseAccumulator"));
    assert!(combat_types.contains("struct TriggerLatch"));
    assert!(combat_trigger.contains("struct PulseAccumulator"));

    let bladeball_esp = include_str!("../src/games/bladeball/esp/render.rs");
    let universal_esp = include_str!("../src/games/universal/engine/esp.rs");
    let runtime = include_str!("../src/runtime/presentation/update.rs");
    let root = include_str!("../src/lib.rs");
    assert!(bladeball_esp.contains("pub fn build_frame("));
    assert!(universal_esp.contains("pub(crate) fn build_runtime_frame("));
    let calls: String = runtime.chars().filter(|character| !character.is_whitespace()).collect();

    assert!(calls.contains(
        "active.request_player_scan(settings.as_ref(),capabilities.avatar_visuals)"
    ));
    assert!(!calls.contains("active.update_players("));
    assert!(runtime.contains(".scene(active, settings.as_ref(), bounds)"));
    assert!(!root.contains("external_services"));

}

#[test]
fn ball_events_follow_combat_samples_without_ipc_flooding() {

    let heartbeat = include_str!("../src/games/bladeball/ball/heartbeat.rs");
    let target_detector = include_str!("../src/games/bladeball/ball/target_detector.rs");
    let motion_detector = include_str!("../src/games/bladeball/ball/motion_detector.rs");
    let connection = include_str!("../src/games/bladeball/ball/connection.rs");
    let signal = include_str!("../src/services/signal.rs");
    let combat = include_str!("../src/games/bladeball/combat/engine/update.rs");
    let runtime_events = include_str!("../src/runtime/ball_events.rs");

    assert!(heartbeat.contains("latest: Arc<Mutex<Option<BallSnapshot>>>"));
    assert!(heartbeat.contains("std::mem::replace(&mut *latest, current.clone())"));
    assert!(!heartbeat.contains("Duration::"));
    assert!(target_detector.contains("previous.local_target && !current.local_target"));
    assert!(!target_detector.contains("Duration::"));
    assert!(!motion_detector.contains("Duration::"));
    assert!(connection.contains("crate::services::signal"));
    assert!(signal.contains("subscriber_count.load(Ordering::Acquire) == 0"));
    assert!(signal.contains("let callbacks = Arc::clone(&self.inner.callbacks.read());"));
    assert!(signal.contains("for (_, callback) in callbacks.iter()"));
    assert!(connection.contains("pub on_target_changed"));
    assert!(connection.contains("pub on_target_trigger"));
    assert!(connection.contains("pub on_target_lost"));
    assert!(connection.contains("pub on_ball_update"));
    assert!(connection.contains("pub on_velocity_changed"));
    assert!(connection.contains("pub on_direction_changed"));
    assert!(connection.contains("pub on_trajectory_changed"));
    assert!(combat.contains("self.input.observe_ball(&ball)"));
    assert!(runtime_events.contains("on_target_changed.connect"));
    assert!(runtime_events.contains("on_target_trigger.connect"));
    assert!(runtime_events.contains("on_target_lost.connect"));
    assert!(!runtime_events.contains("on_ball_update.connect"));
    assert!(!runtime_events.contains("on_velocity_changed.connect"));
    assert!(!runtime_events.contains("on_direction_changed.connect"));
    assert!(!runtime_events.contains("on_trajectory_changed.connect"));

}

#[test]
fn runtime_and_shared_boundaries_remain_fail_closed() {

    let runtime = include_str!("../src/runtime/run/worker.rs");
    let gameplay = include_str!("../src/runtime/gameplay/frame.rs");
    let requests = include_str!("../src/runtime/requests/mod.rs");
    let cadence = include_str!("../src/runtime/presentation/cadence.rs");
    let input_gate = section(gameplay, "let input_gate_reason = if !auth.is_active()", "match active.update_combat(");
    assert!(input_gate.contains("!auth.is_active()"));
    assert!(input_gate.contains("!target_focused"));
    assert!(input_gate.contains("menu_focused"));
    assert!(input_gate.contains("recorder.is_recording() && !recording_input"));
    assert!(input_gate.contains("let input_allowed = input_gate_reason == \"allowed\";"));

    let poll = section(requests, "fn combat_poll_interval(", "fn runtime_sleep_interval(");
    assert!(poll.contains("local_target: bool"));
    assert!(poll.contains("ball_tti_ms: Option<f32>"));
    assert!(poll.contains("real_ball || local_target"));
    assert!(cadence.contains("tti < 40.0"));
    assert!(cadence.contains("tti <= 150.0"));

    let heartbeat = include_str!("../src/shared/ball_pos_heartbeat.rs");
    assert!(runtime.contains("BallPosHeartbeat::new"));
    assert!(gameplay.contains("ball_pos_heartbeat.due(now)"));
    assert!(heartbeat.contains("Duration::from_millis(50)"));

}

#[test]
fn large_domain_entrypoints_stay_split() {

    let modules = [
        ("settings", include_str!("../src/settings/mod.rs"), &["mod types;", "mod combat_apply;"][..]),
        ("runtime", include_str!("../src/runtime/mod.rs"), &["mod control;", "mod ball_events;", "mod run;"][..]),
        ("recorder", include_str!("../src/games/bladeball/recorder/mod.rs"), &["mod types;", "mod analysis;"][..]),
        ("runtime session", include_str!("../src/runtime/session/mod.rs"), &["mod engine;", "mod resolve;"][..]),
        (
            "auto_parry",
            include_str!("../src/games/bladeball/auto_parry/mod.rs"),
            &["mod reader;", "crate::services::input", "mod engine;", "mod rules;"][..],
        ),
        (
            "input",
            include_str!("../src/services/input/mod.rs"),
            &["mod dispatch;", "mod native;", "mod worker;", "mod release;", "mod spam;"][..],
        ),
        (
            "combat",
            include_str!("../src/games/bladeball/combat/mod.rs"),
            &["mod types;", "mod trigger;", "mod input;", "mod engine;", "mod rules;"][..],
        ),
        (
            "universal",
            include_str!("../src/games/universal/engine/mod.rs"),
            &["mod control;", "mod target;", "mod camera;", "mod esp;", "mod esp_shapes;"][..],
        ),
        (
            "fastflags",
            include_str!("../src/services/fastflags/mod.rs"),
            &["mod catalog;", "mod types;", "mod engine;", "mod helpers;"][..],
        ),
        (
            "player_mods",
            include_str!("../src/services/player_mods/mod.rs"),
            &["mod types;", "mod engine;", "mod math;"][..],
        ),
    ];

    for (name, source, parts) in modules {

        assert!(
            source.lines().count() < 200,
            "{name} entrypoint became a monolith"
        );
        for part in parts {
            assert!(source.contains(part), "{name} lost {part}");
        }

    }

}

#[test]
fn production_release_inputs_and_outputs_stay_immutable() {

    let pack = include_str!("../../../scripts/__pack_a7mc_core.ps1");
    assert!(pack.contains("this A7MC BuildId already has a release key"));
    assert!(pack.contains("this A7MC BuildId already has an immutable release bundle"));
    assert!(pack.contains(".staging-$BuildId-"));
    assert!(pack.contains("Move-Item -LiteralPath $stagingPath -Destination $releasePath"));
    assert!(pack.contains("build --quiet --locked --release"));
    assert!(pack.contains("$start.FileName = $packerExe"));
    assert!(!pack.contains("$start.FileName = $cargo"));
    assert!(pack.contains("[IO.FileShare]::None"));
    assert!(pack.contains("another A7MC pack operation already owns this BuildId"));
    assert!(!pack.contains("ProtectedData]::Unprotect"));

    let importer = include_str!("../../../scripts/__import_a7mc_release.ps1");
    assert!(importer.contains("/opt/lua-aegis-ext/bin/a7mc-import-release"));
    assert!(importer.contains("[Text.Encoding]::ASCII.GetBytes('A7I1')"));
    assert!(importer.contains("$Manifest.Length -gt 16384"));
    assert!(importer.contains("$Core.Length -gt 1048576"));
    assert!(importer.contains("$Dek.Length -ne 32"));
    assert!(importer.contains("'StrictHostKeyChecking=yes'"));
    assert!(importer.contains("UserKnownHostsFile=$knownHosts"));
    assert!(importer.contains("'GlobalKnownHostsFile=NUL'"));
    assert!(importer.contains("'UpdateHostKeys=no'"));
    assert!(importer.contains("'verify'"));
    assert!(importer.contains("System32\\OpenSSH\\ssh.exe"));
    assert!(importer.contains("Get-AuthenticodeSignature -LiteralPath $ssh"));
    assert!(importer.contains("build --quiet --locked --release"));
    assert!(importer.contains("invoke_with_dek -FilePath $packerExe"));
    assert!(!importer.contains("invoke_with_dek -FilePath $cargo"));
    assert!(!importer.contains("OpenStandardOutput().Write"));
    assert!(!importer.contains("WriteAllBytes($releaseKey"));

    let frame_writer = importer
        .split("function invoke_with_frame")
        .nth(1)
        .expect("A7I1 frame writer is missing")
        .split("\ntry {")
        .next()
        .expect("A7I1 frame writer boundary is missing");
    let mut offset = 0;
    for part in [
        "$stream.Write($magic, 0, $magic.Length)",
        "write_u32be -Stream $stream -Value $Manifest.Length",
        "$stream.Write($Manifest, 0, $Manifest.Length)",
        "write_u32be -Stream $stream -Value $Core.Length",
        "$stream.Write($Core, 0, $Core.Length)",
        "$stream.Write($Dek, 0, $Dek.Length)",
        "$process.StandardInput.Close()",
    ] {

        let next = frame_writer[offset..]
            .find(part)
            .unwrap_or_else(|| panic!("A7I1 writer lost ordered frame part: {part}"));
        offset += next + part.len();

    }

    let remote_call = importer
        .split("$remoteOutput = invoke_with_frame")
        .nth(1)
        .expect("fixed A7I1 remote call is missing");
    let remote_args = remote_call
        .split("-Arguments @(")
        .nth(1)
        .expect("fixed A7I1 remote arguments are missing")
        .split(") -TimeoutSeconds")
        .next()
        .expect("fixed A7I1 remote argument boundary is missing");
    for argument in ["'--commit'", "'--frame-fd'", "'0'"] {
        assert!(remote_args.contains(argument));
    }
    for forbidden in [
        "--protocol",
        "--script-id",
        "--build-id",
        "--client-version",
        "--min-client-version",
        "--core",
        "--manifest",
    ] {
        assert!(!remote_args.contains(forbidden));
    }

    let frame_test = include_str!("../../../scripts/__test_a7mc_import_frame.ps1");
    assert!(frame_test.contains("413749310000000301020300000002aabb"));
    assert!(frame_test.contains("invoke_with_frame"));

    let build = include_str!("../../../scripts/__build_a7mc_release.ps1");
    for gate in [
        "production releases require a clean Git worktree",
        "release input is not tracked by Git",
        "clean frozen Bun install",
        "--frozen-lockfile",
        "--no-cache",
        "--ignore-scripts",
        "the real Bun executable could not be resolved from the launcher",
        "the Bun executable is not Authenticode-signed and timestamped by a trusted publisher",
        ".rustup\\toolchains\\$expectedRust-x86_64-pc-windows-msvc\\bin",
        "cargo-audit is required for an A7MC release",
        "A7MC release requires cargo-audit $expectedCargoAudit",
        "stale A7MC node_modules backup requires operator recovery before release",
        ".a7mc-node-modules-",
        "frontend dependency audit",
        "Rust dependency audit",
        "core packer dependency audit",
        "signed build did not produce exactly one fresh app and NSIS installer",
        "immutable A7MC artifact archive already exists",
        "release_dek.dpapi",
        ".staging-$BuildId-",
        "a7mc_release_evidence.p7s",
        "backend_registration = 'staged'",
        "staged backend registration receipt is missing",
        "production release tag signature could not be verified",
        "production release tag is not signed by the approved key",
        "release Git commit changed during the build",
        "another A7MC release build is already running",
        "a7mc_release_evidence.tsr",
        "signed A7MC archive verification",
        "CARGO_TARGET_DIR",
        "a7mc-release-$BuildId-",
    ] {
        assert!(build.contains(gate), "production build lost gate: {gate}");
    }
    assert!(build.contains("apps/desktop\\target\\.a7mc-build.lock"));
    assert!(build.contains("[IO.FileShare]::None"));
    assert!(build.contains("$env:CARGO = $cargo"));
    assert!(build.contains("$env:RUSTC = $rustc"));
    assert!(
        build.contains("Move-Item -LiteralPath $nodeModulesPath -Destination $nodeModulesBackup")
    );
    assert!(
        build.contains("Move-Item -LiteralPath $nodeModulesBackup -Destination $nodeModulesPath")
    );
    assert!(build.contains("[string]$NextServerSpkiB64"));
    assert!(build.contains("[string]$ReleaseTagSignerFingerprint"));
    assert!(build.contains("$env:A7MC_AUTH_BODY_VERSION = '2'"));
    assert!(!build.contains("[string]$NextServerSpkiB64 = ''"));
    assert!(build.contains("assets/a7mc/releases/$BuildId/core.bin"));
    assert!(!build.contains("$bun x tauri"));

    let preflight = include_str!("../../../scripts/__check_a7mc_production.ps1");
    assert!(preflight.contains("release_dek_core_binding"));
    assert!(preflight.contains("backend_release_staged"));
    assert!(preflight.contains("'verify'"));
    assert!(preflight.contains("test --quiet --locked"));
    assert!(preflight.contains("build --quiet --locked --release"));
    assert!(preflight.contains("$env:RUSTC = $rustc"));
    assert!(preflight.contains("$env:RUSTDOC = $rustdoc"));
    assert!(preflight.contains("rust-toolchain.toml must pin an exact Rust version"));
    assert!(preflight.contains("$verifyStart.FileName = $packerExe"));
    assert!(!preflight.contains("$verifyStart.FileName = $cargo"));
    assert!(preflight.contains("device::tests::platform_provider_reports_hardware"));
    assert!(preflight.contains("device::tests::persisted_device_keys_sign_and_derive"));
    assert!(preflight.contains("test result: ok\\. 1 passed;"));

    let attributes = include_str!("../../../.gitattributes");
    assert!(
        attributes.contains("apps/desktop/assets/a7mc/releases/*/release_manifest.json text eol=lf")
    );

    let archive = include_str!("../../../scripts/__verify_a7mc_archive.ps1");
    assert!(archive.contains("Rfc3161TimestampRequest"));
    assert!(archive.contains("CheckSignature($true)"));
    assert!(archive.contains("VerificationTime = $trustedTime"));
    assert!(archive.contains("archive toolchain provenance is incomplete or invalid"));
    assert!(archive.contains("archive contains missing, nested, or unexpected files"));

    let build_rs = include_str!("../build/support.rs");
    assert!(build_rs.contains("const runtime_required: [&str; 9]"));
    assert!(build_rs.contains("const release_required: [&str; 2]"));
    assert!(build_rs.contains("A7MC_AUTH_BODY_VERSION must be 1, 2, or 3"));
    assert!(build_rs.contains("release builds require A7MC auth body version 3"));
    assert!(build_rs.contains("release builds require an explicit A7MC Windows publisher policy"));
    assert!(build_rs.contains("free publisher mode cannot use an Authenticode signing identity"));
    assert!(
        build_rs.contains("trusted publisher mode requires the signing identity and timestamp URL")
    );
    assert!(build_rs.contains("Fatomic builds require runtime auth purpose"));
    assert!(build_rs.contains("release builds require an explicit A7MC auth body version"));
    assert!(build_rs.contains("A7MC_AUTH_RELEASE_ID"));
    assert!(build_rs.contains("A7MC_CLIENT_RELEASE_ID"));
    assert!(build_rs.contains("A7MC_AUTH_BINDING_HASH_B64"));
    assert!(build_rs.contains("\"A7MC_SERVER_SPKI_NEXT_B64\""));
    assert!(build_rs.contains(".join(\"releases\")"));

    let auth_release = include_str!("../src/security/auth_release.rs");
    assert!(auth_release.contains(".join(\"releases\")"));
    assert!(auth_release.contains("next A7MC server pin is not compiled into this client"));

    let config = include_str!("../tauri.conf.json");
    assert!(config.contains("assets/a7mc/releases/*/core.bin"));
    assert!(!config.contains("assets/a7mc/core.bin"));

    let runbook = include_str!("../../../docs/operations/__a7mc_production_runbook.md");
    assert!(runbook.contains("containing exactly one dedicated A7MC script"));
    assert!(runbook.contains(
        "manifest, core, public identities, and DEK are not duplicated into remote arguments or environment variables"
    ));
    assert!(runbook.contains(
        "The DEK must never enter standard output, a command argument, environment variable"
    ));
    assert!(runbook.contains("Clean-machine acceptance"));
    assert!(runbook.contains("Canary and rollback"));
    assert!(runbook.contains("clean-machine acceptance passes on those exact binaries"));

}
