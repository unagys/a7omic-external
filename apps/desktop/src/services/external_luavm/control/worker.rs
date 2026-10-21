use super::{
    AppHandle, Arc, ControlState, Emitter, ExternalLuaVmOutputDto, ExternalLuaVmOutputLevel, ExternalLuaVmRunStatus,
    Mutex, Ordering, OutputLevel, OutputSink, RunOutcome, WorkerRun, __output_capacity, __output_line_limit,
    luavm_workspace_root, run_script, unix_ms,
};

pub(super) fn run_worker(app: AppHandle, state: Arc<Mutex<ControlState>>, worker: WorkerRun) {

    let workspace_root = luavm_workspace_root();

    let WorkerRun {
        run_id,
        name,
        source,
        timeout_ms,
        workspace_write,
        workspace_delete,
        unsafe_mode,
        target,
        cancel,
    } = worker;
    if cancel.load(Ordering::Acquire) {

        finish_run(
            &state,
            &run_id,
            RunOutcome {
                status: ExternalLuaVmRunStatus::Cancelled,
                used_memory_bytes: None,
                error: None,
            },
        );
        emit_state(&app, &state);
        return;

    }
    start_run(&state, &run_id);
    emit_state(&app, &state);
    crate::diagnostics::record_output(&app, OutputLevel::Info, "luavm", format!("running {name}"));
    let output = output_sink(app.clone(), Arc::clone(&state), run_id.clone());
    let outcome = match workspace_root.as_ref() {

        Ok(workspace_root) => run_script(
            &run_id,
            &name,
            &source,
            timeout_ms,
            workspace_write,
            workspace_delete,
            unsafe_mode,
            target,
            workspace_root.clone(),
            cancel,
            output,
        ),
        Err(error) => RunOutcome::failed(error.clone()),

    };
    let (level, message) = match outcome.status {

        ExternalLuaVmRunStatus::Succeeded => {
            (OutputLevel::Info, format!("finished {name}: succeeded"))
        }
        ExternalLuaVmRunStatus::Cancelled => {
            (OutputLevel::Warning, format!("finished {name}: cancelled"))
        }
        ExternalLuaVmRunStatus::TimedOut => {
            (OutputLevel::Warning, format!("finished {name}: timed out"))
        }
        ExternalLuaVmRunStatus::Failed => (
            OutputLevel::Error,
            format!(
                "finished {name}: {}",
                outcome.error.as_deref().unwrap_or("failed")
            ),
        ),
        ExternalLuaVmRunStatus::Queued | ExternalLuaVmRunStatus::Running => (
            OutputLevel::Error,
            format!("finished {name}: invalid worker state"),
        ),

    };
    crate::diagnostics::record_output(&app, level, "luavm", message);
    finish_run(&state, &run_id, outcome);
    emit_state(&app, &state);

}

fn start_run(state: &Mutex<ControlState>, run_id: &str) {

    let mut state = state.lock();
    if let Some(run) = state.runs.iter_mut().find(|run| run.dto.id == run_id) {

        run.dto.status = ExternalLuaVmRunStatus::Running;
        run.dto.started_at_ms = Some(unix_ms());
        state.updated_at_ms = unix_ms();

    }

}

pub(super) fn finish_run(state: &Mutex<ControlState>, run_id: &str, outcome: RunOutcome) {

    let mut state = state.lock();
    if let Some(run) = state.runs.iter_mut().find(|run| run.dto.id == run_id) {

        run.dto.status = outcome.status;
        run.dto.finished_at_ms = Some(unix_ms());
        run.dto.used_memory_bytes = outcome.used_memory_bytes;
        run.dto.error = outcome.error;

    }
    state.updated_at_ms = unix_ms();
    state.trim();

}

fn output_sink(app: AppHandle, state: Arc<Mutex<ControlState>>, run_id: String) -> OutputSink {

    Arc::new(move |level, message| {

        let entry = {

            let mut state = state.lock();
            let Some(run) = state.runs.iter_mut().find(|run| run.dto.id == run_id) else {
                return;
            };
            let message = message.trim_end_matches(['\r', '\n']).chars().take(__output_line_limit).collect::<String>();
            let sequence = run.dto.output_dropped.saturating_add(run.dto.output.len() as u64).saturating_add(1);
            if run.dto.output.len() == __output_capacity {

                run.dto.output.remove(0);
                run.dto.output_dropped = run.dto.output_dropped.saturating_add(1);

            }
            let entry = ExternalLuaVmOutputDto {
                run_id: run_id.clone(),
                sequence,
                timestamp_ms: unix_ms(),
                level,
                message,
            };
            run.dto.output.push(entry.clone());
            state.updated_at_ms = entry.timestamp_ms;
            entry

        };
        let _ = app.emit("app://external-luavm-output", &entry);
        crate::diagnostics::record_output(
            &app,
            match level {

                ExternalLuaVmOutputLevel::Info => OutputLevel::Info,
                ExternalLuaVmOutputLevel::Warning => OutputLevel::Warning,
                ExternalLuaVmOutputLevel::Error => OutputLevel::Error,

            },
            "luavm",
            &entry.message,
        );

    })

}

pub(super) fn emit_state(app: &AppHandle, state: &Mutex<ControlState>) {

    let snapshot = state.lock().snapshot();
    let _ = app.emit("app://external-luavm-state", snapshot);

}
