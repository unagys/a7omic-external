use super::*;
use worker::{emit_state, finish_run, run_worker};

#[path = "control/run.rs"]
mod run;
#[path = "control/worker.rs"]
mod worker;

pub(super) use run::run_script;
#[cfg(test)]
use run::finish_input_cleanup;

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
            queued: self.runs.iter().filter(|run| run.dto.status == ExternalLuaVmRunStatus::Queued).count(),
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
            state.runs.push_back(RunRecord { dto: run.clone(), cancel: Arc::clone(&cancel) });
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

                finish_run(&panic_state, &panic_run_id, RunOutcome::failed("external LuaVM worker panicked"));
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

pub(super) fn normalize_request(request: ExternalLuaVmRunRequestDto) -> Result<NormalizedRun, String> {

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
        return Err("external LuaVM Workspace delete requires Workspace write for the same run".to_string());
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

#[cfg(test)]
#[path = "../../../tests/unit/services/external_luavm/control/inline_cleanup_tests.rs"]
mod cleanup_tests;
