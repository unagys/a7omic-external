fn section<'a>(source: &'a str, start: &str, next: &str) -> &'a str {
    let offset = source
        .find(start)
        .unwrap_or_else(|| panic!("missing {start}"));
    let tail = &source[offset..];
    let end = tail.find(next).unwrap_or(tail.len());
    &tail[..end]
}

#[test]
fn tauri_commands_keep_server_side_auth_gates() {
    let source = include_str!("app/commands.rs");
    for command in [
        "get_app_state",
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
        let body = section(source, &signature, "#[tauri::command]");
        assert!(
            body.contains("auth.require_active()?;"),
            "{command} lost its native auth gate"
        );
    }

    let runtime = include_str!("runtime/control.rs");
    let recorder = section(runtime, "pub fn get_gameplay_recorder_state(", "\n    }\n}");
    assert!(recorder.contains("self.auth.require_active()?;"));
}

#[test]
fn privileged_os_calls_stay_behind_core_permits() {
    let process = include_str!("platform/process/memory.rs");
    assert_eq!(process.matches("WriteProcessMemory(").count(), 1);
    let writes = section(
        process,
        "impl ProcessWrite for TargetProcess",
        "impl TargetProcess",
    );
    assert!(writes.contains("authorize(CoreCapability::MemoryWrite)"));
    assert!(writes.find("authorize(").unwrap() < writes.find("raw_write_bytes(").unwrap());
    assert!(writes.contains("run_if_valid(CoreCapability::MemoryWrite"));

    let input = include_str!("games/bladeball/auto_parry/input.rs");
    let platform = include_str!("games/bladeball/auto_parry/input_platform.rs");
    assert_eq!(platform.matches("unsafe { SendInput(").count(), 1);
    assert_eq!(platform.matches("send_count(").count(), 4);
    assert!(!input.contains("keybd_event("));
    assert!(!platform.contains("keybd_event("));
    assert!(!input.contains("mouse_event("));
    assert!(!platform.contains("mouse_event("));
    let authorized = section(platform, "fn send_count_authorized(", "fn release_input(");
    assert!(authorized.contains(".run_if_valid(CoreCapability::Input"));
    assert!(authorized.find(".run_if_valid").unwrap() < authorized.find("send_count(").unwrap());

    let sink = section(input, "pub trait InputSink", "enum ReleaseCommand");
    assert_eq!(sink.matches("fn send_input(").count(), 1);
    assert!(!sink.contains("fn parry("));
    assert!(!sink.contains("fn parry_external2("));
    assert!(!sink.contains("fn spam("));
    assert!(!sink.contains("fn spam_external2("));

    let windows = section(
        input,
        "impl WindowsInput",
        "#[path = \"input_platform.rs\"]",
    );
    assert!(windows.contains("InputMode::External2"));
    assert!(windows.contains("send_count_authorized("));

    let windows_sink = section(
        platform,
        "impl InputSink for WindowsInput",
        "pub(super) fn keyboard_input(",
    );
    assert_eq!(windows_sink.matches("fn send_input(").count(), 1);

    let held = section(input, "fn dispatch_held_keyboard(", "fn dispatch_pair(");
    assert!(held.contains("Err(error)"));
    assert!(held.contains("self.keyboard_pressed.store(false, Ordering::Release)"));
    assert!(held.find("self.permit()").unwrap() < held.find("send_count_authorized(").unwrap());

    let cleanup = section(platform, "fn release_input(", "fn wait_for_release(");
    assert!(cleanup.contains("send_count(&[input])"));
}

#[test]
fn game_services_have_direct_domain_ownership() {
    let auth_flow = include_str!("security/auth_service.rs");
    let auth = include_str!("security/auth_services/mod.rs");
    assert!(auth_flow.contains("pub(crate) struct AuthFlow"));
    assert!(!auth_flow.contains("pub struct AuthFlow"));
    assert!(auth.contains("flow: AuthFlow"));
    assert!(auth.contains("self.flow.login(app, license)"));
    assert!(auth.contains("self.flow.sign_out(app)"));
    assert!(auth.contains("self.flow.authorize(capability)"));

    let ball = include_str!("games/bladeball/ball/service.rs");
    let combat_input = include_str!("games/bladeball/combat/input.rs");
    let combat_types = include_str!("games/bladeball/combat/types.rs");
    let combat_trigger = include_str!("games/bladeball/combat/trigger.rs");
    assert!(ball.contains("pub(crate) fn send_input("));
    assert!(ball.contains("self.input.send_input(request)"));
    assert!(ball.contains("heartbeat: BallHeartbeat"));
    assert!(ball.contains("target_detector: TargetDetector"));
    assert!(ball.contains("motion_detector: MotionDetector"));
    assert!(ball.contains("connection: BallConnection"));
    assert!(ball.contains("let update = self.heartbeat.update(telemetry)"));
    assert!(ball.contains("self.target_detector.detect(&update, &self.connection)"));
    assert!(ball.contains("self.motion_detector.detect(&update, &self.connection)"));
    assert!(combat_input.contains("service: BallService"));
    assert!(combat_input.contains(".send_input(request)"));
    assert!(!ball.contains("TriggerLatch"));
    assert!(!ball.contains("PulseAccumulator"));
    assert!(combat_types.contains("struct TriggerLatch"));
    assert!(combat_trigger.contains("struct PulseAccumulator"));

    let bladeball_esp = include_str!("games/bladeball/esp/render.rs");
    let universal_esp = include_str!("games/universal/engine/esp.rs");
    let runtime = include_str!("runtime/presentation.rs");
    let root = include_str!("lib.rs");
    assert!(bladeball_esp.contains("pub fn build_frame("));
    assert!(universal_esp.contains("pub(crate) fn build_runtime_frame("));
    assert!(runtime.contains("active.update_players(&settings)"));
    assert!(runtime.contains("game.render(active, &settings, bounds)"));
    assert!(!runtime.contains("GameProfile::"));
    assert!(!root.contains("external_services"));
}

#[test]
fn ball_events_follow_combat_samples_without_ipc_flooding() {
    let heartbeat = include_str!("games/bladeball/ball/heartbeat.rs");
    let target_detector = include_str!("games/bladeball/ball/target_detector.rs");
    let motion_detector = include_str!("games/bladeball/ball/motion_detector.rs");
    let connection = include_str!("games/bladeball/ball/connection.rs");
    let signal = include_str!("services/signal.rs");
    let combat = include_str!("games/bladeball/combat/engine/update.rs");
    let runtime_events = include_str!("runtime/ball_events.rs");

    assert!(heartbeat.contains("latest: Arc<Mutex<Option<BallSnapshot>>>"));
    assert!(heartbeat.contains("std::mem::replace(&mut *latest, current.clone())"));
    assert!(!heartbeat.contains("Duration::"));
    assert!(target_detector.contains("previous.local_target && !current.local_target"));
    assert!(!target_detector.contains("Duration::"));
    assert!(!motion_detector.contains("Duration::"));
    assert!(connection.contains("crate::services::signal"));
    assert!(signal.contains("subscriber_count.load(Ordering::Acquire) == 0"));
    assert!(signal.contains(".map(|(_, callback)| Arc::clone(callback))"));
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
    let runtime = include_str!("runtime/run.rs");
    let gameplay = include_str!("runtime/gameplay.rs");
    let requests = include_str!("runtime/requests.rs");
    let input_gate = section(
        gameplay,
        "let input_allowed = auth.is_active()",
        "match active.update_combat(",
    );
    assert!(input_gate.contains("&& target_focused"));
    assert!(input_gate.contains("&& !menu_focused"));
    assert!(input_gate.contains("!recorder.is_recording() || recording_input"));

    let poll = section(
        requests,
        "fn combat_poll_interval(",
        "fn runtime_sleep_interval(",
    );
    assert!(poll.contains("local_target: bool"));
    assert!(poll.contains("combat_active && local_target"));

    let heartbeat = include_str!("shared/ball_pos_heartbeat.rs");
    assert!(runtime.contains("BallPosHeartbeat::new"));
    assert!(gameplay.contains("ball_pos_heartbeat.due(now)"));
    assert!(heartbeat.contains("Duration::from_millis(50)"));
    assert!(runtime.contains("state.update(|current| current.menu_open = true)"));
    assert!(runtime.contains("!authorized,\n                !authorized,"));
    assert!(runtime.contains(
        "sync_overlay_visibility(overlay.as_ref(), &state, false, &mut overlay_visible)"
    ));
}

#[test]
fn large_domain_entrypoints_stay_split() {
    let modules = [
        (
            "settings",
            include_str!("settings/mod.rs"),
            &["mod types;", "mod combat_apply;"][..],
        ),
        (
            "runtime",
            include_str!("runtime.rs"),
            &["mod control;", "mod ball_events;", "mod run;"][..],
        ),
        (
            "recorder",
            include_str!("games/bladeball/recorder/mod.rs"),
            &["mod types;", "mod analysis;"][..],
        ),
        (
            "runtime session",
            include_str!("runtime/session/mod.rs"),
            &["mod engine;", "mod resolve;"][..],
        ),
        (
            "auto_parry",
            include_str!("games/bladeball/auto_parry/mod.rs"),
            &["mod reader;", "mod input;", "mod engine;", "mod rules;"][..],
        ),
        (
            "combat",
            include_str!("games/bladeball/combat/mod.rs"),
            &[
                "mod types;",
                "mod trigger;",
                "mod input;",
                "mod engine;",
                "mod rules;",
            ][..],
        ),
        (
            "universal",
            include_str!("games/universal/engine/mod.rs"),
            &[
                "mod control;",
                "mod target;",
                "mod camera;",
                "mod esp;",
                "mod esp_shapes;",
            ][..],
        ),
        (
            "fastflags",
            include_str!("services/fastflags/mod.rs"),
            &["mod catalog;", "mod types;", "mod engine;", "mod helpers;"][..],
        ),
        (
            "player_mods",
            include_str!("services/player_mods/mod.rs"),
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
    let pack = include_str!("../../scripts/__pack_a7mc_core.ps1");
    assert!(pack.contains("this A7MC BuildId already has a release key"));
    assert!(pack.contains("this A7MC BuildId already has an immutable release bundle"));
    assert!(pack.contains(".staging-$BuildId-"));
    assert!(pack.contains("Move-Item -LiteralPath $stagingPath -Destination $releasePath"));
    assert!(pack.contains("build --quiet --locked --release"));
    assert!(pack.contains("$start.FileName = $packerExe"));
    assert!(!pack.contains("$start.FileName = $cargo"));
    assert!(pack.contains("[IO.FileShare]::None"));
    assert!(pack.contains("another A7MC pack operation already owns this BuildId"));
    assert!(pack.contains("[string]$ScriptId"));
    assert!(pack.contains("$BuildId, $ScriptId, $ClientVersion, $MinClientVersion"));
    assert!(!pack.contains("ProtectedData]::Unprotect"));

    let packer = include_str!("../../tools/a7mc_pack/src/main.rs");
    for field in [
        "a7mc-release/1",
        "script_id",
        "ciphertext_size",
        "cipher_hash",
        "plain_hash",
        "core_nonce",
        "core_tag",
    ] {
        assert!(
            packer.contains(field),
            "release packer lost manifest field: {field}"
        );
    }
    for legacy in [
        "core_alg",
        "core_cipher_sha256_b64url",
        "core_plain_sha256_b64url",
        "core_nonce_b64url",
        "core_tag_b64url",
    ] {
        assert!(
            !packer.contains(legacy),
            "release packer restored legacy manifest field: {legacy}"
        );
    }

    let importer = include_str!("../../scripts/__import_a7mc_release.ps1");
    assert!(importer.contains("/opt/lua-aegis-ext/bin/a7mc-import-release"));
    assert!(importer.contains("[Text.Encoding]::ASCII.GetBytes('A7I1')"));
    assert!(importer.contains("$Manifest.Length -gt 16384"));
    assert!(importer.contains("$Core.Length -gt 1048576"));
    assert!(importer.contains("$Dek.Length -ne 32"));
    assert!(importer.contains("'StrictHostKeyChecking=yes'"));
    assert!(importer.contains("$sshKnownHosts = $knownHosts.Replace('\\', '/')"));
    assert!(importer.contains("UserKnownHostsFile=$sshKnownHosts"));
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
    assert!(importer.contains("a7mc-release-import/1"));
    assert!(importer.contains("'request_id'"));
    assert!(importer.contains("'current_kid'"));
    assert!(importer.contains("'next_kid'"));
    assert!(importer.contains("-cnotin $receiptFields"));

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

    let frame_test = include_str!("../../scripts/__test_a7mc_import_frame.ps1");
    assert!(frame_test.contains("413749310000000301020300000002aabb"));
    assert!(frame_test.contains("invoke_with_frame"));

    let build = include_str!("../../scripts/__build_a7mc_release.ps1");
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
    assert!(build.contains("src-tauri\\target\\.a7mc-build.lock"));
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
    assert!(!build.contains("[string]$NextServerSpkiB64 = ''"));
    assert!(build.contains("assets/a7mc/releases/$BuildId/core.bin"));
    assert!(!build.contains("$bun x tauri"));
    assert!(build.contains("-cnotin $backendReceiptFields"));

    let preflight = include_str!("../../scripts/__check_a7mc_production.ps1");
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
    assert!(
        preflight
            .contains("security::device::device_tests::tests::platform_provider_reports_hardware")
    );
    assert!(
        preflight.contains(
            "security::device::device_tests::tests::persisted_device_keys_sign_and_derive"
        )
    );
    assert!(preflight.contains("test result: ok\\. 1 passed;"));
    assert!(preflight.contains("-cnotin $backendReceiptFields"));

    let attributes = include_str!("../../.gitattributes");
    assert!(
        attributes.contains("src-tauri/assets/a7mc/releases/*/release_manifest.json text eol=lf")
    );

    let archive = include_str!("../../scripts/__verify_a7mc_archive.ps1");
    assert!(archive.contains("Rfc3161TimestampRequest"));
    assert!(archive.contains("CheckSignature($true)"));
    assert!(archive.contains("VerificationTime = $trustedTime"));
    assert!(archive.contains("archive toolchain provenance is incomplete or invalid"));
    assert!(archive.contains("archive contains missing, nested, or unexpected files"));
    assert!(archive.contains("$backendReceiptFields.Count"));
    assert!(archive.contains("-cnotin $backendReceiptFields"));

    let build_rs = include_str!("../build/support.rs");
    assert!(build_rs.contains("const REQUIRED: [&str; 7]"));
    assert!(build_rs.contains("\"A7MC_SERVER_SPKI_NEXT_B64\""));
    assert!(build_rs.contains(".join(\"releases\")"));
    assert!(build_rs.contains("a7mc-release/1"));
    assert!(build_rs.contains("\"script_id\""));
    assert!(build_rs.contains("\"ciphertext_size\""));
    assert!(build_rs.contains("\"cipher_hash\""));

    let auth_release = include_str!("security/auth_release.rs");
    assert!(auth_release.contains(".join(\"releases\")"));
    assert!(auth_release.contains("next A7MC server pin is not compiled into this client"));

    let config = include_str!("../tauri.conf.json");
    assert!(config.contains("assets/a7mc/releases/*/core.bin"));
    assert!(!config.contains("assets/a7mc/core.bin"));

    let runbook = include_str!("../../docs/__a7mc_production_runbook.md");
    assert!(runbook.contains("containing exactly one dedicated A7MC script"));
    assert!(runbook.contains(
        "manifest, core, public identities, and DEK are not duplicated into remote arguments or environment variables"
    ));
    assert!(runbook.contains(
        "The DEK must never enter standard output, a command argument, environment variable"
    ));
    assert!(runbook.contains("Clean-machine acceptance"));
    assert!(runbook.contains("Canary and rollback"));
    assert!(runbook.contains("Any missing item is a no-go"));

    let client_ci = include_str!("../../.github/workflows/frontend.yml");
    for gate in [
        "runs-on: windows-latest",
        "permissions:",
        "contents: read",
        "bun-version: 1.3.14",
        "rustup toolchain install 1.97.1",
        "Parse production PowerShell",
        "cargo test --manifest-path src-tauri/Cargo.toml --lib",
        "cargo test --manifest-path tools/a7mc_pack/Cargo.toml --locked",
        "cargo clippy --manifest-path src-tauri/Cargo.toml --lib -- -D warnings",
        "cargo audit --file src-tauri/Cargo.lock",
        "cargo audit --file tools/a7mc_pack/Cargo.lock",
        "bun audit",
    ] {
        assert!(client_ci.contains(gate), "A7MC client CI lost gate: {gate}");
    }
    let frontend_build = client_ci
        .find("bun run build")
        .expect("A7MC client CI must build the frontend");
    let rust_lint = client_ci
        .find("cargo clippy --manifest-path src-tauri/Cargo.toml")
        .expect("A7MC client CI must lint the Rust client");
    assert!(
        frontend_build < rust_lint,
        "Tauri compile-time context requires frontendDist before Rust lint/build"
    );
    assert!(!client_ci.contains("@v"));
    assert!(!client_ci.contains("bun-version: latest"));
}
