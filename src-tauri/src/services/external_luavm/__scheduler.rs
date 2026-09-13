use std::ffi::c_void;
use std::sync::OnceLock;

use parking_lot::Condvar;

use super::*;

const __task_limit: usize = 128;
static __wait_token: u8 = 0;

struct FrameState {
    generation: String,
    sequence: u64,
    presented_at: Option<Instant>,
    delta: Duration,
}

impl Default for FrameState {
    fn default() -> Self {
        Self {
            generation: String::new(),
            sequence: 0,
            presented_at: None,
            delta: Duration::ZERO,
        }
    }
}

struct FrameClock {
    state: Mutex<FrameState>,
    changed: Condvar,
}

#[derive(Clone, Copy)]
struct FrameTick {
    sequence: u64,
    delta: Duration,
}

impl Default for FrameClock {
    fn default() -> Self {
        Self {
            state: Mutex::new(FrameState::default()),
            changed: Condvar::new(),
        }
    }
}

#[derive(Clone, Copy)]
enum TaskReady {
    Frame(u64),
    At(Instant),
}

enum ResumeValues {
    Empty,
    Values(MultiValue),
    Wait(Instant),
}

struct ScheduledTask {
    thread: Thread,
    ready: TaskReady,
    resume: ResumeValues,
    main: bool,
}

#[derive(Default)]
pub(super) struct SchedulerState {
    tasks: VecDeque<ScheduledTask>,
    frame_sequence: u64,
}

pub(crate) fn tick_scheduler_frame(generation: &str, presented_at: Instant) {
    let clock = frame_clock();
    let mut state = clock.state.lock();
    state.delta = if state.generation == generation {
        state
            .presented_at
            .map(|previous| presented_at.saturating_duration_since(previous))
            .filter(|delta| !delta.is_zero())
            .unwrap_or_else(crate::runtime::display_frame_interval)
    } else {
        crate::runtime::display_frame_interval()
    };
    state.generation.clear();
    state.generation.push_str(generation);
    state.sequence = state.sequence.wrapping_add(1).max(1);
    state.presented_at = Some(presented_at);
    clock.changed.notify_all();
}

pub(super) fn install_scheduler(
    lua: &Lua,
    globals: &mlua::Table,
    host: LuaVmHost,
    output: OutputSink,
) -> mlua::Result<()> {
    let loadstring: mlua::Function = globals.get("loadstring")?;
    let secure = lua.create_function(move |_, source: LuaString| {
        let values: MultiValue = loadstring.call((source, Some("create_run_secure")))?;
        match values.front() {
            Some(Value::Function(function)) => Ok(function.clone()),
            _ => Err(lua_error(
                values
                    .get(1)
                    .and_then(Value::as_string)
                    .map(|value| value.to_string_lossy())
                    .unwrap_or_else(|| "create_run_secure compilation failed".to_string()),
            )),
        }
    })?;
    globals.set("create_run_secure", secure.clone())?;
    globals.set("run_secure", secure)?;

    let resume_host = host.clone();
    let resume_thread =
        lua.create_function(move |lua, (thread, values): (Thread, Variadic<Value>)| {
            let mut values = MultiValue::from_vec(values.to_vec());
            loop {
                resume_host.guard.start_slice();
                let result = thread.resume::<MultiValue>(values);
                let forced = match resume_host.guard.finish_slice() {
                    Ok(forced) => forced,
                    Err(error) => {
                        return Ok(MultiValue::from_vec(vec![
                            Value::Boolean(false),
                            Value::String(lua.create_string(clean_task_error(&error.to_string()))?),
                        ]));
                    }
                };
                match result {
                    Ok(_) if forced && thread.is_resumable() => {
                        values = MultiValue::new();
                    }
                    Ok(result) => {
                        let mut result = result.into_vec();
                        result.insert(0, Value::Boolean(true));

                        return Ok(MultiValue::from_vec(result));
                    }
                    Err(error) => {
                        return Ok(MultiValue::from_vec(vec![
                            Value::Boolean(false),
                            Value::String(lua.create_string(clean_task_error(&error.to_string()))?),
                        ]));
                    }
                }
            }
        })?;
    let yielded_host = host.clone();
    let schedule_yielded =
        lua.create_function(move |_, (thread, values): (Thread, Variadic<Value>)| {
            let task = task_from_yield(
                thread,
                false,
                MultiValue::from_vec(values.to_vec()),
                yielded_host.scheduler.lock().frame_sequence,
            )?;
            push_task(&yielded_host.scheduler, task)
        })?;
    let new_host = host.clone();
    let schedule_new = lua.create_function(
        move |_, (thread, delay, values): (Thread, Option<f64>, Variadic<Value>)| {
            let now = Instant::now();
            let frame_sequence = new_host.scheduler.lock().frame_sequence;
            let ready = match delay {
                None | Some(0.0) => TaskReady::Frame(frame_sequence.wrapping_add(1)),
                Some(seconds) if seconds.is_finite() && seconds > 0.0 => {
                    let delay = Duration::from_secs_f64(seconds);
                    if new_host
                        .guard
                        .remaining()?
                        .is_some_and(|remaining| delay > remaining)
                    {
                        return Err(lua_error("task delay exceeds the remaining runtime"));
                    }
                    TaskReady::At(now + delay)
                }
                Some(_) => {
                    return Err(lua_error("task delay must be a finite non-negative number"));
                }
            };
            push_task(
                &new_host.scheduler,
                ScheduledTask {
                    thread,
                    ready,
                    resume: ResumeValues::Values(MultiValue::from_vec(values.to_vec())),
                    main: false,
                },
            )
        },
    )?;
    let task_output = output;
    let report_error = lua.create_function(move |_, message: String| {
        task_output(ExternalLuaVmOutputLevel::Error, clean_task_error(&message));
        Ok(())
    })?;
    lua.load(
        r#"
            local wait_token, resume_thread, schedule_yielded, schedule_new, report_error = ...
            local pack = table.pack
            local unpack = table.unpack
            local raw_coroutine = coroutine
            local coroutine_api = {}
            for key, value in pairs(raw_coroutine) do coroutine_api[key] = value end
            coroutine_api.resume = resume_thread
            coroutine_api.wrap = function(target)
                if type(target) ~= "function" then error("coroutine target must be a function", 2) end
                local thread = raw_coroutine.create(target)
                return function(...)
                    local result = pack(resume_thread(thread, ...))
                    if not result[1] then error(result[2], 2) end
                    return unpack(result, 2, result.n)
                end
            end
            coroutine = coroutine_api

            local function as_thread(target, level)
                local kind = type(target)
                if kind == "thread" then
                    if coroutine.status(target) == "dead" then
                        error("cannot schedule a dead thread", level)
                    end
                    return target
                end
                if kind ~= "function" then
                    error("task target must be a function or thread", level)
                end
                return coroutine.create(target)
            end

            local function schedule_result(thread, result)
                if not result[1] then
                    report_error(tostring(result[2]))
                    return
                end
                if coroutine.status(thread) ~= "dead" then
                    schedule_yielded(thread, unpack(result, 2, result.n))
                end
            end

            local function wait_for(seconds)
                if seconds == nil then seconds = 0 end
                if type(seconds) ~= "number" or seconds < 0 or seconds ~= seconds or seconds == math.huge then
                    error("wait duration must be a finite non-negative number", 2)
                end
                return coroutine.yield(wait_token, seconds)
            end

            local function spawn_task(target, ...)
                local thread = as_thread(target, 2)
                schedule_result(thread, pack(coroutine.resume(thread, ...)))
                return thread
            end

            local function defer_task(target, ...)
                local thread = as_thread(target, 2)
                schedule_new(thread, nil, ...)
                return thread
            end

            local function delay_task(seconds, target, ...)
                if type(seconds) ~= "number" or seconds < 0 or seconds ~= seconds or seconds == math.huge then
                    error("task delay must be a finite non-negative number", 2)
                end
                local thread = as_thread(target, 2)
                schedule_new(thread, seconds, ...)
                return thread
            end

            wait = wait_for
            spawn = spawn_task
            task = {
                wait = wait_for,
                spawn = spawn_task,
                defer = defer_task,
                delay = delay_task,
            }
        "#,
    )
    .set_name("a7omic_scheduler")
    .call::<()>((
        wait_token(),
        resume_thread,
        schedule_yielded,
        schedule_new,
        report_error,
    ))?;

    Ok(())
}

pub(super) fn run_scheduler(
    lua: &Lua,
    name: &str,
    source: &str,
    host: &LuaVmHost,
    output: &OutputSink,
) -> mlua::Result<()> {
    let function = lua
        .load(source)
        .set_name(name)
        .set_mode(ChunkMode::Text)
        .into_function()?;
    let main = lua.create_thread(function)?;
    let mut main_finished = false;
    let mut observed_frame = observed_frame(&host.target.generation);
    let mut last_frame = Instant::now();
    resume_task(
        ScheduledTask {
            thread: main,
            ready: TaskReady::Frame(0),
            resume: ResumeValues::Empty,
            main: true,
        },
        host,
        output,
        &mut main_finished,
    )?;

    loop {
        host.guard.check()?;
        host.target.require_current().map_err(lua_error)?;
        let task = {
            let mut scheduler = host.scheduler.lock();
            let now = Instant::now();
            let frame_sequence = scheduler.frame_sequence;
            let index = scheduler
                .tasks
                .iter()
                .position(|task| task_ready(task.ready, now, frame_sequence));
            index.and_then(|index| scheduler.tasks.remove(index))
        };
        if let Some(task) = task {
            resume_task(task, host, output, &mut main_finished)?;
            continue;
        }
        __ui::publish(&host.ui);
        if main_finished
            && host.scheduler.lock().tasks.is_empty()
            && !has_frame_signals(host)
            && !has_input_signals(host)
            && !has_player_signals(host)
            && !has_drawings(host)
            && !has_ui(host)
        {
            return Ok(());
        }

        let frame_interval = crate::runtime::display_frame_interval();
        let until_frame = frame_interval.saturating_sub(last_frame.elapsed());
        let wait_for = host.guard.remaining()?.map_or_else(
            || next_wait(host, until_frame),
            |remaining| next_wait(host, until_frame).min(remaining),
        );
        let ticked = wait_for_frame(&host.target.generation, observed_frame, wait_for);
        if let Some(tick) = ticked {
            observed_frame = tick.sequence;
            last_frame = Instant::now();
            advance_frame(lua, host, tick.delta)?;
        } else if last_frame.elapsed() >= frame_interval {
            let delta = last_frame.elapsed();
            last_frame = Instant::now();
            advance_frame(lua, host, delta)?;
        }
    }
}

fn resume_task(
    task: ScheduledTask,
    host: &LuaVmHost,
    output: &OutputSink,
    main_finished: &mut bool,
) -> mlua::Result<()> {
    let ScheduledTask {
        thread,
        resume,
        main,
        ..
    } = task;
    host.guard.start_slice();
    let values = match resume {
        ResumeValues::Empty => MultiValue::new(),
        ResumeValues::Values(values) => values,
        ResumeValues::Wait(started) => {
            MultiValue::from_vec(vec![Value::Number(started.elapsed().as_secs_f64())])
        }
    };
    let result = thread.resume::<MultiValue>(values);
    let forced = host.guard.finish_slice()?;
    match result {
        Ok(yielded) if thread.is_resumable() => {
            let frame_sequence = host.scheduler.lock().frame_sequence;
            if forced {
                return push_task_front(
                    &host.scheduler,
                    ScheduledTask {
                        thread,
                        ready: TaskReady::Frame(frame_sequence),
                        resume: ResumeValues::Empty,
                        main,
                    },
                );
            }
            let task = task_from_yield(thread, main, yielded, frame_sequence)?;
            push_task(&host.scheduler, task)
        }
        Ok(_) => {
            if main {
                *main_finished = true;
            }
            Ok(())
        }
        Err(error) if main => Err(error),
        Err(error) => {
            output(
                ExternalLuaVmOutputLevel::Error,
                clean_task_error(&error.to_string()),
            );
            Ok(())
        }
    }
}

fn task_from_yield(
    thread: Thread,
    main: bool,
    yielded: MultiValue,
    frame_sequence: u64,
) -> mlua::Result<ScheduledTask> {
    let now = Instant::now();
    let wait =
        matches!(yielded.front(), Some(Value::LightUserData(value)) if *value == wait_token());
    if !wait {
        return Ok(ScheduledTask {
            thread,
            ready: TaskReady::Frame(frame_sequence.wrapping_add(1)),
            resume: ResumeValues::Empty,
            main,
        });
    }
    let seconds = match yielded.get(1) {
        Some(Value::Number(seconds)) => *seconds,
        Some(Value::Integer(seconds)) => *seconds as f64,
        _ => return Err(lua_error("wait duration is missing")),
    };
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(lua_error(
            "wait duration must be a finite non-negative number",
        ));
    }
    let ready = if seconds == 0.0 {
        TaskReady::Frame(frame_sequence.wrapping_add(1))
    } else {
        TaskReady::At(now + Duration::from_secs_f64(seconds))
    };

    Ok(ScheduledTask {
        thread,
        ready,
        resume: ResumeValues::Wait(now),
        main,
    })
}

fn push_task(scheduler: &Mutex<SchedulerState>, task: ScheduledTask) -> mlua::Result<()> {
    let mut scheduler = scheduler.lock();
    if scheduler.tasks.len() >= __task_limit {
        return Err(lua_error(format!(
            "external LuaVM task limit of {__task_limit} was reached"
        )));
    }
    scheduler.tasks.push_back(task);

    Ok(())
}

fn push_task_front(scheduler: &Mutex<SchedulerState>, task: ScheduledTask) -> mlua::Result<()> {
    let mut scheduler = scheduler.lock();
    if scheduler.tasks.len() >= __task_limit {
        return Err(lua_error(format!(
            "external LuaVM task limit of {__task_limit} was reached"
        )));
    }
    scheduler.tasks.push_front(task);

    Ok(())
}

pub(super) fn schedule_callback(
    host: &LuaVmHost,
    thread: Thread,
    values: MultiValue,
) -> mlua::Result<()> {
    let frame_sequence = host.scheduler.lock().frame_sequence;
    push_task(
        &host.scheduler,
        ScheduledTask {
            thread,
            ready: TaskReady::Frame(frame_sequence),
            resume: ResumeValues::Values(values),
            main: false,
        },
    )
}

fn task_ready(ready: TaskReady, now: Instant, frame_sequence: u64) -> bool {
    match ready {
        TaskReady::Frame(sequence) => frame_sequence >= sequence,
        TaskReady::At(deadline) => now >= deadline,
    }
}

fn next_wait(host: &LuaVmHost, max_wait: Duration) -> Duration {
    let now = Instant::now();
    host.scheduler
        .lock()
        .tasks
        .iter()
        .filter_map(|task| match task.ready {
            TaskReady::At(deadline) => Some(deadline.saturating_duration_since(now)),
            TaskReady::Frame(_) => None,
        })
        .min()
        .unwrap_or(max_wait)
        .min(max_wait)
}

fn advance_frame(lua: &Lua, host: &LuaVmHost, delta: Duration) -> mlua::Result<()> {
    {
        let mut scheduler = host.scheduler.lock();
        scheduler.frame_sequence = scheduler.frame_sequence.wrapping_add(1);
    }
    dispatch_input_signals(lua, host)?;
    dispatch_player_signals(lua, host)?;
    dispatch_ui(lua, host)?;
    dispatch_frame_signals(lua, host, delta)
}

fn frame_clock() -> &'static FrameClock {
    static __clock: OnceLock<FrameClock> = OnceLock::new();
    __clock.get_or_init(FrameClock::default)
}

fn observed_frame(generation: &str) -> u64 {
    let state = frame_clock().state.lock();
    if state.generation == generation {
        state.sequence
    } else {
        0
    }
}

fn wait_for_frame(generation: &str, after: u64, timeout: Duration) -> Option<FrameTick> {
    let clock = frame_clock();
    let deadline = Instant::now() + timeout;
    let mut state = clock.state.lock();
    loop {
        if state.generation == generation && state.sequence > after {
            return Some(FrameTick {
                sequence: state.sequence,
                delta: state.delta,
            });
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return None;
        }
        clock.changed.wait_for(&mut state, remaining);
    }
}

fn wait_token() -> LightUserData {
    LightUserData(std::ptr::addr_of!(__wait_token).cast_mut().cast::<c_void>())
}

fn clean_task_error(error: &str) -> String {
    error.chars().take(__output_line_limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_tasks_only_run_after_the_requested_frame() {
        let now = Instant::now();

        assert!(!task_ready(TaskReady::Frame(12), now, 11));
        assert!(task_ready(TaskReady::Frame(12), now, 12));
    }
}
