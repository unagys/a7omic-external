use super::{
    Arc, AtomicBool, Duration, ExternalLuaVmRunStatus, ExternalLuaVmTarget, FrameSignals, InputSignals, Instant, Lua,
    LuaVmHost, Mutex, OutputSink, PathBuf, PlayerSignals, RunGuard, RunOutcome, SchedulerState, VmState, __cancelled,
    __memory_limit, __output_line_limit, __timed_out, begin_drawing_state, begin_ui, drawing, install_environment,
    run_scheduler,
};

pub(in super::super) fn run_script(
    run_id: &str,
    name: &str,
    source: &str,
    timeout_ms: Option<u64>,
    workspace_write: bool,
    workspace_delete: bool,
    unsafe_mode: bool,
    target: ExternalLuaVmTarget,
    workspace_root: PathBuf,
    cancel: Arc<AtomicBool>,
    output: OutputSink,
) -> RunOutcome {

    let deadline = timeout_ms.map(|timeout_ms| Instant::now() + Duration::from_millis(timeout_ms));
    let guard = Arc::new(RunGuard::new(cancel, deadline));
    let drawings = begin_drawing_state(target.generation.clone());
    let ui = begin_ui(run_id, name, &target, &guard, &drawings);
    let host = LuaVmHost {
        target,
        guard: Arc::clone(&guard),
        workspace_write,
        workspace_delete,
        unsafe_mode,
        workspace_root: Arc::new(workspace_root),
        input_enabled: Arc::new(AtomicBool::new(true)),
        input_signals: Arc::new(Mutex::new(InputSignals::default())),
        drawings,
        scheduler: Arc::new(Mutex::new(SchedulerState::default())),
        frame_signals: Arc::new(Mutex::new(FrameSignals::default())),
        player_signals: Arc::new(Mutex::new(PlayerSignals::default())),
        ui: Arc::clone(&ui.state),
    };
    let lua = Lua::new();
    if let Err(error) = lua.set_memory_limit(__memory_limit) {
        return RunOutcome::failed(format!("external LuaVM memory limit failed: {error}"));
    }
    lua.set_interrupt(move |_| {
        if guard.slice_due()? {

            guard.mark_forced_yield();
            Ok(VmState::Yield)

        } else {
            Ok(VmState::Continue)
        }
    });
    if let Err(error) = lua.sandbox(true) {
        return RunOutcome::failed(format!("external LuaVM sandbox failed: {error}"));
    }
    if let Err(error) = install_environment(&lua, host.clone(), output.clone()) {
        return RunOutcome::failed(format!("external LuaVM setup failed: {error}"));
    }

    let result = run_scheduler(&lua, name, source, &host, &output);
    let used_memory_bytes = Some(lua.used_memory());
    let input_release = host.release_input();
    drawing::clear_drawings(&host.drawings);
    let _ = drawing::publish_external_drawings(&host);
    let outcome = match result {

        Ok(()) => RunOutcome {
            status: ExternalLuaVmRunStatus::Succeeded,
            used_memory_bytes,
            error: None,
        },
        Err(error) => {

            let error = error.to_string();
            if error.contains(__cancelled) {
                RunOutcome {
                    status: ExternalLuaVmRunStatus::Cancelled,
                    used_memory_bytes,
                    error: None,
                }
            } else if error.contains(__timed_out) {
                RunOutcome {
                    status: ExternalLuaVmRunStatus::TimedOut,
                    used_memory_bytes,
                    error: Some(format!(
                        "script exceeded its {} ms runtime limit",
                        timeout_ms.unwrap_or_default()
                    )),
                }
            } else {
                RunOutcome {
                    status: ExternalLuaVmRunStatus::Failed,
                    used_memory_bytes,
                    error: Some(clean_lua_error(&error)),
                }
            }

        }

    };
    finish_input_cleanup(outcome, input_release)

}

pub(super) fn finish_input_cleanup(mut outcome: RunOutcome, input_release: Result<(), String>) -> RunOutcome {

    if let Err(error) = input_release {

        let cleanup = format!("input cleanup failed: {error}");
        if outcome.status == ExternalLuaVmRunStatus::Succeeded {
            outcome.status = ExternalLuaVmRunStatus::Failed;
        }
        outcome.error = Some(match outcome.error.take() {

            Some(error) => format!("{error}; {cleanup}"),
            None => cleanup,

        });

    }

    outcome

}

fn clean_lua_error(error: &str) -> String {

    error.chars().take(__output_line_limit).collect()

}
