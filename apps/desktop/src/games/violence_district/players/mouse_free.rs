use std::mem::size_of;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{CURSOR_SHOWING, CURSORINFO, GetClipCursor, GetCursorInfo};

use crate::process::{ProcessIo, ProcessMemory, TargetProcess, read_value};
use crate::services::value_lease::ValueLease;
use crate::shared::latest_slot::LatestSlot;

const __layout_version: &str = "version-e7d81637d42c4b23";
const __owner_rvas: [usize; 2] = [0x8d22eb8, 0x8d24288];
const __code_rva: usize = 0x4b32cba;
const __code: [u8; 7] = [0x44, 0x38, 0xb7, 0x41, 0x13, 0x00, 0x00];
const __window_state_offset: usize = 0xc50;
const __data_model_offset: usize = 0xcb8;
const __data_model_control_offset: usize = 0xcc0;
const __force_free_offset: usize = 0x1341;
const __effective_mode_offset: usize = 0x88;
const __instance_from_native_offset: usize = 0x1f0;
const __mouse_service_tree_offset: usize = 0xc8;
const __mouse_service_key_rva: usize = 0xb9c991 + 0x7c55fc7;
const __mouse_service_vtable_rva: usize = 0x6ba6340;
const __mouse_override_offset: usize = 0x238;
const __mouse_override_force_show: u32 = 1;
const __mouse_getter_rva: usize = 0xb55216;
const __mouse_getter_code: [u8; 6] = [0x8b, 0x81, 0x38, 0x02, 0x00, 0x00];
const __mouse_setter_rva: usize = 0x3af5fc6;
const __mouse_setter_code: [u8; 6] = [0x89, 0x91, 0x38, 0x02, 0x00, 0x00];
const __mouse_tree_max_steps: usize = 128;
const __request_max_age: Duration = Duration::from_millis(100);
const __idle_watchdog: Duration = Duration::from_millis(25);
const __resolve_retry: Duration = Duration::from_millis(250);
const __drop_cleanup_timeout: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct CursorState {
    pub released: bool,
    pub visible: bool,
    #[serde(default)]
    pub camera_blocked: bool,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Input {
    data_model: usize,
    enabled: bool,
    right_button: bool,
    input_allowed: bool,
}

#[derive(Clone, Copy, Debug)]
struct Request {
    input: Input,
    generation: u64,
    captured_at: Instant,
}

impl Request {
    fn current(&self, desired: u64) -> bool {

        self.generation == desired && self.captured_at.elapsed() <= __request_max_age

    }

    fn wants_release(&self) -> bool {

        self.input.enabled && self.input.input_allowed && !self.input.right_button

    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct WorkerState {
    generation: u64,
    owned: bool,
    cursor: CursorState,
}

#[derive(Default)]
struct Shared {
    request: LatestSlot<Request>,
    result: LatestSlot<WorkerState>,
    desired: AtomicU64,
    stopping: AtomicBool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Layout {
    owner: usize,
    header: [usize; 2],
    window_state: usize,
    data_model_native: usize,
    data_model_control: usize,
}

#[derive(Default)]
struct Leases {
    release: ValueLease<u8>,
    visibility: ValueLease<u32>,
    mouse_service: Option<usize>,
}

impl Leases {
    fn active(&self) -> bool {

        self.release.active() || self.visibility.active()

    }
}

impl Layout {
    fn flag(self) -> usize {

        self.owner + __force_free_offset

    }

    fn validate_owner(self, memory: &dyn ProcessIo, base: usize) -> Result<(), String> {

        if !self.owner_current(memory, base)? {
            return Err("VD Mouse Free native owner changed".to_string());
        }
        Ok(())

    }

    fn owner_current(self, memory: &dyn ProcessIo, base: usize) -> Result<bool, String> {

        Ok(code_current(memory, base)?
            && read_pair(memory, self.owner)? == self.header
            && read_word(memory, self.owner + __window_state_offset)? == self.window_state)

    }

    fn validate_active(self, memory: &dyn ProcessIo, base: usize, data_model: usize) -> Result<(), String> {

        self.validate_owner(memory, base)?;
        if read_word(memory, self.owner + __data_model_offset)? != self.data_model_native
            || read_word(memory, self.owner + __data_model_control_offset)? != self.data_model_control
            || data_model.checked_sub(__instance_from_native_offset) != Some(self.data_model_native)
        {
            return Err("VD Mouse Free DataModel changed".to_string());
        }
        Ok(())

    }
}

struct Worker {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    fn spawn(process: &TargetProcess) -> Result<Self, String> {

        let start = process.prepare_clone(true).map_err(|error| error.to_string())?;
        let shared = Arc::new(Shared::default());
        let owned = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("a7omic-vd-mouse-free".to_string())
            .spawn(move || match start.open() {

                Ok(process) => {
                    if let Err(state) = run(&process, &owned) {

                        eprintln!(
                            "VD Mouse Free worker stopped: {}",
                            state
                                .cursor
                                .error
                                .as_deref()
                                .unwrap_or("cursor restore failed")
                        );
                        owned.result.publish(state);

                    }
                }
                Err(error) => {

                    let error = error.to_string();
                    eprintln!("VD Mouse Free worker stopped: {error}");
                    let generation = owned.desired.load(Ordering::Acquire);
                    owned.result.publish(WorkerState {
                        generation,
                        cursor: CursorState { error: Some(error), ..Default::default() },
                        ..Default::default()
                    });

                }

            })
            .map_err(|error| format!("VD Mouse Free worker could not start: {error}"))?;
        Ok(Self { shared, thread: Some(thread) })

    }

    fn publish(&self, request: Request) {

        self.shared.desired.store(request.generation, Ordering::Release);
        self.shared.request.publish(request);

    }

    fn take(&self) -> Option<WorkerState> {

        self.shared.result.take()

    }

    fn finished(&self) -> bool {

        self.thread.as_ref().is_none_or(JoinHandle::is_finished)

    }
}

impl Drop for Worker {
    fn drop(&mut self) {

        self.shared.stopping.store(true, Ordering::Release);
        self.shared.desired.fetch_add(1, Ordering::AcqRel);
        self.shared.request.wake();
        if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
            let _ = thread.join();
        }

    }
}

pub(crate) struct Cursor {
    pub(crate) state: CursorState,
    worker: Option<Worker>,
    worker_state: WorkerState,
    worker_state_seen: bool,
    last_input: Option<Input>,
    last_acquire_generation: Option<u64>,
    generation: u64,
    startup_error: Option<String>,
}

impl Default for Cursor {
    fn default() -> Self {

        Self {
            state: CursorState::default(),
            worker: None,
            worker_state: WorkerState::default(),
            worker_state_seen: false,
            last_input: None,
            last_acquire_generation: None,
            generation: 0,
            startup_error: None,
        }

    }
}

impl Cursor {
    pub(crate) fn spawn(process: &TargetProcess) -> Self {

        match Worker::spawn(process) {

            Ok(worker) => Self { worker: Some(worker), ..Default::default() },
            Err(error) => Self { startup_error: Some(error), ..Default::default() },

        }

    }

    pub(crate) fn update(&mut self, data_model: usize, enabled: bool, right_button: bool, input_allowed: bool) {

        self.poll();
        let input = Input { data_model, enabled, right_button, input_allowed };
        self.publish(input);
        if self.worker.is_none() {
            self.state = if enabled {
                CursorState { error: self.startup_error.clone(), ..Default::default() }
            } else {
                CursorState::default()
            };
        } else if enabled && self.worker.as_ref().is_some_and(Worker::finished) {
            self.state = if self.worker_state_seen {
                self.worker_state.cursor.clone()
            } else {
                CursorState {
                    error: Some("VD Mouse Free worker stopped before reporting cleanup state".to_string()),
                    ..Default::default()
                }
            };
        }
        self.poll();

    }

    pub(crate) fn stop(&mut self) -> Result<(), String> {

        self.poll();
        if self.last_input.is_none() {

            self.state = CursorState::default();
            return Ok(());

        }
        let data_model = self.last_input.map_or(0, |input| input.data_model);
        self.publish(Input {
            data_model,
            enabled: false,
            right_button: false,
            input_allowed: false,
        });
        self.poll();
        let worker_finished = self.worker.as_ref().is_some_and(Worker::finished);
        if stop_complete(
            self.worker.is_some(),
            worker_finished,
            self.worker_state_seen,
            &self.worker_state,
            self.last_acquire_generation,
        ) {

            self.state = CursorState::default();
            return Ok(());

        }
        Err(self
            .worker_state
            .cursor
            .error
            .clone()
            .unwrap_or_else(|| "Mouse Free cursor restore is pending".to_string()))

    }

    fn publish(&mut self, input: Input) -> u64 {

        if self.last_input != Some(input) {

            self.generation = self.generation.wrapping_add(1).max(1);
            self.last_input = Some(input);

        }
        if input.enabled && input.input_allowed && !input.right_button {
            self.last_acquire_generation = Some(self.generation);
        }
        if let Some(worker) = &self.worker {
            worker.publish(Request {
                input,
                generation: self.generation,
                captured_at: Instant::now(),
            });
        }
        self.generation

    }

    fn poll(&mut self) {

        if let Some(next) = self.worker.as_ref().and_then(Worker::take) {

            self.state.clone_from(&next.cursor);
            self.worker_state = next;
            self.worker_state_seen = true;

        }

    }
}

fn stop_complete(
    worker_present: bool,
    worker_finished: bool,
    state_seen: bool,
    worker_state: &WorkerState,
    last_acquire_generation: Option<u64>,
) -> bool {

    if !worker_present || last_acquire_generation.is_none() {
        return true;
    }
    state_seen && !worker_state.owned && (worker_finished || worker_state.generation > last_acquire_generation.unwrap())

}

fn run(process: &TargetProcess, shared: &Shared) -> Result<(), WorkerState> {

    let mut request = None::<Request>;
    let mut layout = None::<Layout>;
    let mut leases = Leases::default();
    let mut last_resolve = None::<(usize, Instant)>;
    let mut external_error = None::<(u64, String)>;
    let mut published = WorkerState::default();
    let mut stopping_at = None::<Instant>;

    loop {

        if let Some(next) = shared.request.wait(__idle_watchdog) {
            request = Some(next);
        }
        let desired = shared.desired.load(Ordering::Acquire);
        let stopping = shared.stopping.load(Ordering::Acquire);
        if stopping {
            stopping_at.get_or_insert_with(Instant::now);
        }
        let current = request.filter(|request| request.current(desired));
        let generation = current.map_or(desired, |request| request.generation);
        let wants_release =
            !stopping && current.is_some_and(|request| request.wants_release()) && process.should_show_overlay();
        let mut error = None;

        if !process.is_alive() {
            error = Some("VD Mouse Free target identity is unavailable".to_string());
        }

        if wants_release && error.is_none() {

            let current = current.expect("release requires a current request");
            if layout.is_some_and(|layout| {
                current.input.data_model.checked_sub(__instance_from_native_offset) != Some(layout.data_model_native)
            }) {
                error = Some("VD Mouse Free game session changed".to_string());
            } else if layout.is_none()
                && last_resolve.is_none_or(|(data_model, tried_at)| {
                    data_model != current.input.data_model || tried_at.elapsed() >= __resolve_retry
                })
            {

                last_resolve = Some((current.input.data_model, Instant::now()));
                match resolve_layout(process, current.input.data_model) {

                    Ok(value) => layout = Some(value),
                    Err(value) => error = Some(value),

                }

            }

            if error.is_none() && layout.is_none() {
                error = Some("VD Mouse Free native layout is unavailable".to_string());
            }
            if let Some((generation, value)) = external_error.as_ref()
                && *generation == current.generation
            {
                error = Some(value.clone());
            } else if error.is_none()
                && let Some(active) = layout
            {
                match update_owned(process, shared, current, active, &mut leases) {

                    Ok(()) => external_error = None,
                    Err(OwnedError::External(value)) => {

                        external_error = Some((current.generation, value.clone()));
                        error = Some(value);

                    }
                    Err(OwnedError::Failed(value)) => error = Some(value),

                }
            }

        }

        if !wants_release || error.is_some() {
            if let Some(active) = layout
                && leases.active()
                && let Err(release_error) = release(process, active, &mut leases)
            {
                error = Some(match error {

                    Some(error) => format!("{error}; cursor restore: {release_error}"),
                    None => release_error,

                });
            }
        }

        let cursor = if leases.release.active() {
            match layout.and_then(|layout| observe(process, layout).ok()) {

                Some((released, visible)) => CursorState { released, visible, camera_blocked: released, error },
                None => CursorState {
                    error: error.or_else(|| Some("VD Mouse Free cursor state is unreadable".into())),
                    ..Default::default()
                },

            }
        } else {
            CursorState { error, ..Default::default() }
        };
        publish(shared, &mut published, WorkerState { generation, owned: leases.active(), cursor });
        if stopping && !leases.active() {
            return Ok(());
        }
        if stopping && stopping_at.is_some_and(|started| started.elapsed() >= __drop_cleanup_timeout) {

            let terminal = WorkerState {
                generation,
                owned: leases.active(),
                cursor: CursorState {
                    error: Some(format!(
                        "VD Mouse Free cursor restore timed out: {}",
                        published
                            .cursor
                            .error
                            .as_deref()
                            .unwrap_or("native cursor state is still owned")
                    )),
                    ..published.cursor.clone()
                },
            };
            publish(shared, &mut published, terminal.clone());
            return Err(terminal);

        }

    }

}

#[derive(Debug)]
enum OwnedError {
    External(String),
    Failed(String),
}

fn update_owned(
    process: &TargetProcess,
    shared: &Shared,
    request: Request,
    layout: Layout,
    leases: &mut Leases,
) -> Result<(), OwnedError> {

    if leases.release.active() {

        let observed =
            read_value::<u8>(process, layout.flag()).map_err(|error| OwnedError::Failed(error.to_string()))?;
        if observed != 1 {

            leases.release.commit();
            return Err(OwnedError::External("VD Mouse Free cursor flag changed externally".to_string()));

        }

    }

    layout
        .validate_active(process, process.module_base, request.input.data_model)
        .map_err(OwnedError::Failed)?;
    process
        .check_private_data(layout.window_state, __effective_mode_offset + size_of::<u32>(), false)
        .map_err(OwnedError::Failed)?;
    process.check_private_data(layout.data_model_control, 1, false).map_err(OwnedError::Failed)?;
    let mode = read_value::<u32>(process, layout.window_state + __effective_mode_offset)
        .map_err(|error| OwnedError::Failed(error.to_string()))?;
    if mode > 2 {
        return Err(OwnedError::Failed("VD Mouse Free effective cursor mode is invalid".to_string()));
    }
    let mouse_service = resolve_mouse_service(process, request.input.data_model).map_err(OwnedError::Failed)?;
    let override_address = mouse_service
        .checked_add(__mouse_override_offset)
        .ok_or_else(|| OwnedError::Failed("VD Mouse Free visibility address overflow".into()))?;
    process.check_private_data(override_address, size_of::<u32>(), true).map_err(OwnedError::Failed)?;

    if !request.current(shared.desired.load(Ordering::Acquire))
        || shared.stopping.load(Ordering::Acquire)
        || !process.should_show_overlay()
    {
        return Ok(());
    }
    if !leases.release.active() {
        acquire_flag(process, layout.flag(), &mut leases.release)?;
    }
    if leases.visibility.active() && leases.mouse_service != Some(mouse_service) {
        return Err(OwnedError::Failed("VD Mouse Free MouseService changed while visibility was owned".to_string()));
    }
    leases.mouse_service = Some(mouse_service);
    acquire_visibility(process, mouse_service, &mut leases.visibility)?;
    Ok(())

}

fn acquire_flag(process: &dyn ProcessMemory, address: usize, lease: &mut ValueLease<u8>) -> Result<(), OwnedError> {

    match read_value::<u8>(process, address).map_err(|error| OwnedError::Failed(error.to_string()))? {

        0 => lease.apply(process, address, 1).map(|_| ()).map_err(OwnedError::Failed),
        1 => Err(OwnedError::External("VD Mouse Free cursor flag is already owned externally".to_string())),
        _ => Err(OwnedError::Failed("VD Mouse Free cursor flag is invalid".to_string())),

    }

}

fn acquire_visibility(
    process: &dyn ProcessMemory,
    mouse_service: usize,
    lease: &mut ValueLease<u32>,
) -> Result<(), OwnedError> {

    let address = mouse_service
        .checked_add(__mouse_override_offset)
        .ok_or_else(|| OwnedError::Failed("VD Mouse Free visibility address overflow".into()))?;
    let value = read_value::<u32>(process, address).map_err(|error| OwnedError::Failed(error.to_string()))?;
    if value > 2 {
        return Err(OwnedError::Failed("VD Mouse Free visibility override is invalid".to_string()));
    }
    lease.ensure(process, address, __mouse_override_force_show).map(|_| ()).map_err(OwnedError::Failed)

}

fn release(process: &TargetProcess, layout: Layout, leases: &mut Leases) -> Result<(), String> {

    let mut errors = Vec::new();
    if leases.visibility.active() {

        let bound = leases.mouse_service;
        let data_model = layout
            .data_model_native
            .checked_add(__instance_from_native_offset)
            .ok_or_else(|| "VD Mouse Free DataModel restore address overflow".to_string());
        let current = data_model.and_then(|data_model| resolve_mouse_service(process, data_model));
        if let Err(error) = restore_visibility(&process.cleanup(), bound, current, &mut leases.visibility) {
            errors.push(error);
        }

    }
    if !leases.visibility.active() {
        leases.mouse_service = None;
    }
    if leases.release.active() {
        match layout.owner_current(process, process.module_base) {

            Ok(true) => {
                if let Err(error) = leases.release.restore_if_value(&process.cleanup(), 1) {
                    errors.push(format!("cursor restore: {error}"));
                }
            }
            Ok(false) => {
                errors.push("native owner changed; cursor flag was not changed".to_string())
            }
            Err(error) => errors.push(format!("native owner validation: {error}")),

        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }

}

fn restore_visibility(
    process: &dyn ProcessMemory,
    bound: Option<usize>,
    current: Result<usize, String>,
    lease: &mut ValueLease<u32>,
) -> Result<(), String> {

    match (bound, current) {

        (Some(bound), Ok(current)) if bound == current => lease
            .restore_if_value(process, __mouse_override_force_show)
            .map(|_| ())
            .map_err(|error| format!("visibility restore: {error}")),
        (Some(_), Ok(_)) => {
            Err("visibility restore is pending because MouseService changed".to_string())
        }
        (_, Err(error)) => Err(format!("visibility restore binding: {error}")),
        (None, Ok(_)) => Err("visibility restore binding is unavailable".to_string()),

    }

}

fn observe(process: &TargetProcess, layout: Layout) -> Result<(bool, bool), String> {

    if read_word(process, layout.owner + __window_state_offset)? != layout.window_state
        || read_value::<u8>(process, layout.flag()).map_err(|error| error.to_string())? != 1
    {
        return Ok((false, false));
    }
    let mode =
        read_value::<u32>(process, layout.window_state + __effective_mode_offset).map_err(|error| error.to_string())?;
    let mut info = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
    // win32 only borrows this initialized output structure for the call.
    unsafe { GetCursorInfo(&mut info) }.map_err(|error| error.to_string())?;
    let mut clip = RECT::default();
    // win32 only borrows this initialized output structure for the call.
    unsafe { GetClipCursor(&mut clip) }.map_err(|error| error.to_string())?;
    let released = mode == 0 && clip.right.saturating_sub(clip.left) > 1 && clip.bottom.saturating_sub(clip.top) > 1;
    Ok((released, released && info.flags == CURSOR_SHOWING))

}

fn resolve_mouse_service(process: &TargetProcess, data_model: usize) -> Result<usize, String> {

    if crate::offsets::__client_version != __layout_version || process.version != __layout_version {
        return Err("VD Mouse Free MouseService layout is unavailable for this client".to_string());
    }
    resolve_mouse_service_from(process, process.module_base, process.module_size, data_model, |address, count| process.check_private_data(address, count, false))

}

fn resolve_mouse_service_from(
    memory: &dyn ProcessIo,
    base: usize,
    module_size: usize,
    data_model: usize,
    mut private: impl FnMut(usize, usize) -> Result<(), String>,
) -> Result<usize, String> {

    validate_image_code(memory, base, module_size, __mouse_getter_rva, &__mouse_getter_code, "getter")?;
    validate_image_code(memory, base, module_size, __mouse_setter_rva, &__mouse_setter_code, "setter")?;
    validate_image_range(base, module_size, __mouse_service_key_rva, size_of::<usize>())?;
    validate_image_range(base, module_size, __mouse_service_vtable_rva, size_of::<usize>())?;
    let key_address = base
        .checked_add(__mouse_service_key_rva)
        .ok_or_else(|| "VD Mouse Free MouseService key address overflow".to_string())?;
    let key = read_word(memory, key_address)?;
    let tree_address = data_model
        .checked_add(__mouse_service_tree_offset)
        .ok_or_else(|| "VD Mouse Free MouseService tree address overflow".to_string())?;
    private(tree_address, size_of::<usize>())?;
    let header = read_word(memory, tree_address)?;
    let root_address = header
        .checked_add(size_of::<usize>())
        .ok_or_else(|| "VD Mouse Free MouseService root address overflow".to_string())?;
    private(root_address, size_of::<usize>())?;
    let mut node = read_word(memory, root_address)?;
    for _ in 0..__mouse_tree_max_steps {

        private(node, 0x30)?;
        let nil_address = node
            .checked_add(0x19)
            .ok_or_else(|| "VD Mouse Free MouseService node address overflow".to_string())?;
        if read_value::<u8>(memory, nil_address).map_err(|error| error.to_string())? != 0 {
            break;
        }
        let node_key = read_word(
            memory,
            node.checked_add(0x20)
                .ok_or_else(|| "VD Mouse Free MouseService key binding overflow".to_string())?,
        )?;
        if node_key == key {

            let service = read_word(
                memory,
                node.checked_add(0x28)
                    .ok_or_else(|| {
                        "VD Mouse Free MouseService value binding overflow".to_string()
                    })?,
            )?;
            private(service, __mouse_override_offset + size_of::<u32>())?;
            let expected_vtable = base
                .checked_add(__mouse_service_vtable_rva)
                .ok_or_else(|| "VD Mouse Free MouseService vtable overflow".to_string())?;
            if read_word(memory, service)? != expected_vtable {
                return Err("VD Mouse Free MouseService vtable changed".to_string());
            }
            let override_address = service
                .checked_add(__mouse_override_offset)
                .ok_or_else(|| "VD Mouse Free visibility address overflow".to_string())?;
            let value = read_value::<u32>(memory, override_address).map_err(|error| error.to_string())?;
            if value > 2 {
                return Err("VD Mouse Free visibility override is invalid".to_string());
            }
            return Ok(service);

        }
        let child_offset = if node_key < key { 0x10 } else { 0 };
        node = read_word(
            memory,
            node.checked_add(child_offset)
                .ok_or_else(|| "VD Mouse Free MouseService child binding overflow".to_string())?,
        )?;

    }
    Err("VD Mouse Free MouseService is unavailable".to_string())

}

fn validate_image_code(
    memory: &dyn ProcessIo,
    base: usize,
    module_size: usize,
    rva: usize,
    expected: &[u8],
    name: &str,
) -> Result<(), String> {

    validate_image_range(base, module_size, rva, expected.len())?;
    let address = base.checked_add(rva).ok_or_else(|| format!("VD Mouse Free MouseService {name} address overflow"))?;
    let mut observed = vec![0_u8; expected.len()];
    memory.read_bytes(address, &mut observed).map_err(|error| error.to_string())?;
    if observed != expected {
        return Err(format!("VD Mouse Free MouseService {name} code changed"));
    }
    Ok(())

}

fn resolve_layout(process: &TargetProcess, data_model: usize) -> Result<Layout, String> {

    if crate::offsets::__client_version != __layout_version || process.version != __layout_version {
        return Err("VD Mouse Free native layout is unavailable for this client".to_string());
    }
    resolve_layout_from(process, process.module_base, process.module_size, data_model)

}

fn resolve_layout_from(
    memory: &dyn ProcessIo,
    base: usize,
    module_size: usize,
    data_model: usize,
) -> Result<Layout, String> {

    validate_image_range(base, module_size, __code_rva, __code.len())?;
    validate_code(memory, base)?;
    let data_model_native = data_model
        .checked_sub(__instance_from_native_offset)
        .filter(|value| *value >= 0x10000)
        .ok_or_else(|| "VD Mouse Free DataModel is invalid".to_string())?;
    let mut found = None;
    for rva in __owner_rvas {

        validate_image_range(base, module_size, rva, __force_free_offset + 1)?;
        let owner = base + rva;
        let header = read_pair(memory, owner)?;
        if header[0] != 2 || !in_image(base, module_size, header[1]) {
            continue;
        }
        let model = read_word(memory, owner + __data_model_offset)?;
        let model_control = read_word(memory, owner + __data_model_control_offset)?;
        if model != data_model_native || model_control < 0x10000 {
            continue;
        }
        let window_state = read_word(memory, owner + __window_state_offset)?;
        if window_state < 0x10000 {
            continue;
        }
        let candidate = Layout {
            owner,
            header,
            window_state,
            data_model_native,
            data_model_control: model_control,
        };
        if found.replace(candidate).is_some() {
            return Err("VD Mouse Free native owner is ambiguous".to_string());
        }

    }
    found.ok_or_else(|| "VD Mouse Free native owner is unavailable".to_string())

}

fn validate_code(memory: &dyn ProcessIo, base: usize) -> Result<(), String> {

    if !code_current(memory, base)? {
        return Err("VD Mouse Free native code changed".to_string());
    }
    Ok(())

}

fn code_current(memory: &dyn ProcessIo, base: usize) -> Result<bool, String> {

    let mut code = [0_u8; __code.len()];
    memory.read_bytes(base + __code_rva, &mut code).map_err(|error| error.to_string())?;
    Ok(code == __code)

}

fn validate_image_range(base: usize, module_size: usize, rva: usize, count: usize) -> Result<(), String> {

    let end = rva.checked_add(count).filter(|end| *end <= module_size).and_then(|end| base.checked_add(end));
    if end.is_none() {
        return Err("VD Mouse Free native layout exceeds the client image".to_string());
    }
    Ok(())

}

fn in_image(base: usize, module_size: usize, address: usize) -> bool {

    address >= base && address < base.saturating_add(module_size)

}

fn read_word(memory: &dyn ProcessIo, address: usize) -> Result<usize, String> {

    read_value::<u64>(memory, address).map(|value| value as usize).map_err(|error| error.to_string())

}

fn read_pair(memory: &dyn ProcessIo, address: usize) -> Result<[usize; 2], String> {

    Ok([read_word(memory, address)?, read_word(memory, address + size_of::<u64>())?])

}

fn publish(shared: &Shared, previous: &mut WorkerState, next: WorkerState) {

    if *previous != next {

        previous.clone_from(&next);
        shared.result.publish(next);

    }

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/violence_district/players/mouse_free/inline_tests.rs"]
mod tests;
