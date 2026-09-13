use super::*;

struct RunRecord {
    dto: ExternalLuaVmRunDto,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
struct ControlState {
    runs: VecDeque<RunRecord>,
    updated_at_ms: u64,
}

impl ControlState {
    fn snapshot(&self) -> ExternalLuaVmStateDto {
        let active_run_ids = self
            .runs
            .iter()
            .filter(|run| run.dto.status == ExternalLuaVmRunStatus::Running)
            .map(|run| run.dto.id.clone())
            .collect::<Vec<_>>();

        ExternalLuaVmStateDto {
            runs: self.runs.iter().map(|run| run.dto.clone()).collect(),
            active_run_id: active_run_ids.last().cloned(),
            active_run_ids: active_run_ids.clone(),
            queued: self
                .runs
                .iter()
                .filter(|run| run.dto.status == ExternalLuaVmRunStatus::Queued)
                .count(),
            running: active_run_ids.len(),
            updated_at_ms: self.updated_at_ms,
        }
    }

    fn unfinished(&self) -> usize {
        self.runs
            .iter()
            .filter(|run| {
                matches!(
                    run.dto.status,
                    ExternalLuaVmRunStatus::Queued | ExternalLuaVmRunStatus::Running
                )
            })
            .count()
    }

    fn trim(&mut self) {
        while self.runs.len() > __history_capacity + __run_capacity {
            let removable = self.runs.front().is_some_and(|run| {
                !matches!(
                    run.dto.status,
                    ExternalLuaVmRunStatus::Queued | ExternalLuaVmRunStatus::Running
                )
            });
            if !removable {
                break;
            }
            self.runs.pop_front();
        }
    }
}

struct WorkerRun {
    run_id: String,
    name: String,
    source: String,
    timeout_ms: Option<u64>,
    workspace_write: bool,
    workspace_delete: bool,
    unsafe_mode: bool,
    target: ExternalLuaVmTarget,
    cancel: Arc<AtomicBool>,
}

pub(crate) struct ExternalLuaVmControl {
    app: AppHandle,
    state: Arc<Mutex<ControlState>>,
    workers: Mutex<Vec<JoinHandle<()>>>,
    lifecycle: Mutex<()>,
    stopped: AtomicBool,
}

impl ExternalLuaVmControl {
    pub(crate) fn start(app: AppHandle) -> Self {
        Self {
            app,
            state: Arc::new(Mutex::new(ControlState::default())),
            workers: Mutex::new(Vec::new()),
            lifecycle: Mutex::new(()),
            stopped: AtomicBool::new(false),
        }
    }

    pub(crate) fn submit(
        &self,
        request: ExternalLuaVmRunRequestDto,
        target: ExternalLuaVmTarget,
    ) -> Result<ExternalLuaVmRunDto, String> {
        let _lifecycle = self.lifecycle.lock();
        if self.stopped.load(Ordering::Acquire) {
            return Err("external LuaVM control is stopped".to_string());
        }
        self.reap_workers();
        let normalized = normalize_request(request)?;
        target.require_current()?;
        let cancel = Arc::new(AtomicBool::new(false));
        let run = ExternalLuaVmRunDto {
            id: uuid::Uuid::new_v4().to_string(),
            name: normalized.name.clone(),
            target_generation: normalized.target_generation,
            status: ExternalLuaVmRunStatus::Queued,
            submitted_at_ms: unix_ms(),
            started_at_ms: None,
            finished_at_ms: None,
            timeout_ms: normalized.timeout_ms,
            workspace_write: normalized.workspace_write,
            workspace_delete: normalized.workspace_delete,
            unsafe_mode: normalized.unsafe_mode,
            cancel_requested: false,
            used_memory_bytes: None,
            output: Vec::new(),
            output_dropped: 0,
            error: None,
        };
        {
            let mut state = self.state.lock();
            if state.unfinished() >= __run_capacity {
                return Err(format!(
                    "external LuaVM queue is full ({__run_capacity} unfinished runs)"
                ));
            }
            state.updated_at_ms = run.submitted_at_ms;
            state.runs.push_back(RunRecord {
                dto: run.clone(),
                cancel: Arc::clone(&cancel),
            });
            state.trim();
        }
        let worker = WorkerRun {
            run_id: run.id.clone(),
            name: normalized.name,
            source: normalized.source,
            timeout_ms: normalized.timeout_ms,
            workspace_write: normalized.workspace_write,
            workspace_delete: normalized.workspace_delete,
            unsafe_mode: normalized.unsafe_mode,
            target,
            cancel,
        };
        let app = self.app.clone();
        let state = Arc::clone(&self.state);
        let panic_app = app.clone();
        let panic_state = Arc::clone(&state);
        let panic_run_id = run.id.clone();
        let thread_name = format!("a7omic-luavm-{}", &run.id[..8]);
        let spawned = thread::Builder::new().name(thread_name).spawn(move || {
            let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
                run_worker(app, state, worker);
            }));
            if result.is_err() {
                finish_run(
                    &panic_state,
                    &panic_run_id,
                    RunOutcome::failed("external LuaVM worker panicked"),
                );
                emit_state(&panic_app, &panic_state);
            }
        });
        let worker = match spawned {
            Ok(worker) => worker,
            Err(error) => {
                finish_run(
                    &self.state,
                    &run.id,
                    RunOutcome::failed(format!("external LuaVM worker failed to start: {error}")),
                );
                emit_state(&self.app, &self.state);
                return Err(format!("external LuaVM worker failed to start: {error}"));
            }
        };
        self.workers.lock().push(worker);
        emit_state(&self.app, &self.state);

        Ok(run)
    }

    pub(crate) fn snapshot(&self) -> ExternalLuaVmStateDto {
        self.state.lock().snapshot()
    }

    pub(crate) fn cancel(&self, run_id: &str) -> Result<ExternalLuaVmRunDto, String> {
        let run = {
            let mut state = self.state.lock();
            let run = state
                .runs
                .iter_mut()
                .find(|run| run.dto.id == run_id)
                .ok_or_else(|| "external LuaVM run was not found".to_string())?;
            if !matches!(
                run.dto.status,
                ExternalLuaVmRunStatus::Queued | ExternalLuaVmRunStatus::Running
            ) {
                return Ok(run.dto.clone());
            }
            run.cancel.store(true, Ordering::Release);
            run.dto.cancel_requested = true;
            let dto = run.dto.clone();
            state.updated_at_ms = unix_ms();
            dto
        };
        emit_state(&self.app, &self.state);

        Ok(run)
    }

    pub(crate) fn clear_history(&self) -> ExternalLuaVmStateDto {
        let snapshot = {
            let mut state = self.state.lock();
            state.runs.retain(|run| {
                matches!(
                    run.dto.status,
                    ExternalLuaVmRunStatus::Queued | ExternalLuaVmRunStatus::Running
                )
            });
            state.updated_at_ms = unix_ms();
            state.snapshot()
        };
        let _ = self.app.emit("app://external-luavm-state", &snapshot);

        snapshot
    }

    pub(crate) fn stop(&self) {
        let _lifecycle = self.lifecycle.lock();
        if self.stopped.swap(true, Ordering::AcqRel) {
            return;
        }
        {
            let state = self.state.lock();
            for run in state.runs.iter() {
                run.cancel.store(true, Ordering::Release);
            }
        }
        let workers = std::mem::take(&mut *self.workers.lock());
        for worker in workers {
            let _ = worker.join();
        }
    }

    fn reap_workers(&self) {
        let mut workers = self.workers.lock();
        let mut index = 0;
        while index < workers.len() {
            if workers[index].is_finished() {
                let worker = workers.swap_remove(index);
                let _ = worker.join();
            } else {
                index += 1;
            }
        }
    }
}

impl Drop for ExternalLuaVmControl {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(super) struct NormalizedRun {
    pub(super) name: String,
    pub(super) source: String,
    pub(super) target_generation: String,
    pub(super) timeout_ms: Option<u64>,
    pub(super) workspace_write: bool,
    pub(super) workspace_delete: bool,
    pub(super) unsafe_mode: bool,
}

pub(super) fn normalize_request(
    request: ExternalLuaVmRunRequestDto,
) -> Result<NormalizedRun, String> {
    let name = request.name.trim();
    if name.is_empty() {
        return Err("external LuaVM run name is required".to_string());
    }
    if name.chars().count() > __name_limit {
        return Err(format!(
            "external LuaVM run name exceeds {__name_limit} characters"
        ));
    }
    if request.source.trim().is_empty() {
        return Err("external LuaVM source is required".to_string());
    }
    if request.source.len() > __source_limit {
        return Err(format!(
            "external LuaVM source exceeds {__source_limit} bytes"
        ));
    }
    let target_generation = request.target_generation.trim();
    if target_generation.is_empty() || target_generation.len() > __generation_limit {
        return Err("external LuaVM target generation is invalid".to_string());
    }
    if request.workspace_delete && !request.workspace_write {
        return Err(
            "external LuaVM Workspace delete requires Workspace write for the same run".to_string(),
        );
    }

    Ok(NormalizedRun {
        name: name.to_string(),
        source: request.source,
        target_generation: target_generation.to_string(),
        timeout_ms: request.timeout_ms.and_then(|timeout_ms| {
            (timeout_ms != 0).then(|| timeout_ms.clamp(__minimum_timeout_ms, __maximum_timeout_ms))
        }),
        workspace_write: request.workspace_write,
        workspace_delete: request.workspace_delete,
        unsafe_mode: request.unsafe_mode,
    })
}
pub(super) struct RunOutcome {
    pub(super) status: ExternalLuaVmRunStatus,
    used_memory_bytes: Option<usize>,
    pub(super) error: Option<String>,
}

impl RunOutcome {
    fn failed(error: impl Into<String>) -> Self {
        Self {
            status: ExternalLuaVmRunStatus::Failed,
            used_memory_bytes: None,
            error: Some(error.into()),
        }
    }
}

fn run_worker(app: AppHandle, state: Arc<Mutex<ControlState>>, worker: WorkerRun) {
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

fn finish_run(state: &Mutex<ControlState>, run_id: &str, outcome: RunOutcome) {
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
            let message = message
                .trim_end_matches(['\r', '\n'])
                .chars()
                .take(__output_line_limit)
                .collect::<String>();
            let sequence = run
                .dto
                .output_dropped
                .saturating_add(run.dto.output.len() as u64)
                .saturating_add(1);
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

fn emit_state(app: &AppHandle, state: &Mutex<ControlState>) {
    let snapshot = state.lock().snapshot();
    let _ = app.emit("app://external-luavm-state", snapshot);
}

pub(super) fn run_script(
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

fn finish_input_cleanup(mut outcome: RunOutcome, input_release: Result<(), String>) -> RunOutcome {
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

#[cfg(test)]
mod cleanup_tests {
    use super::*;

    #[test]
    fn cleanup_errors_cannot_hide_behind_a_successful_run() {
        let succeeded = RunOutcome {
            status: ExternalLuaVmRunStatus::Succeeded,
            used_memory_bytes: Some(42),
            error: None,
        };
        let outcome = finish_input_cleanup(succeeded, Err("release failed".to_string()));
        assert_eq!(outcome.status, ExternalLuaVmRunStatus::Failed);
        assert_eq!(
            outcome.error.as_deref(),
            Some("input cleanup failed: release failed")
        );

        let failed = RunOutcome {
            status: ExternalLuaVmRunStatus::Failed,
            used_memory_bytes: Some(42),
            error: Some("script failed".to_string()),
        };
        let outcome = finish_input_cleanup(failed, Err("release failed".to_string()));
        assert_eq!(
            outcome.error.as_deref(),
            Some("script failed; input cleanup failed: release failed")
        );
    }
}
