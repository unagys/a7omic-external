use std::ffi::c_void;
use super::*;

#[path = "scheduler/clock.rs"]
mod clock;
#[path = "scheduler/run.rs"]
mod run;

pub(crate) use clock::tick_scheduler_frame;
pub(super) use run::run_scheduler;
use run::task_from_yield;

#[cfg(test)]
use run::task_ready;

const __task_limit: usize = 128;
static __wait_token: u8 = 0;
static active_schedulers: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct SchedulerUse;

impl Drop for SchedulerUse {
    fn drop(&mut self) {

        active_schedulers.fetch_sub(1, Ordering::AcqRel);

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
    let resume_thread = lua.create_function(move |lua, (thread, values): (Thread, Variadic<Value>)| {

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
    let schedule_yielded = lua.create_function(move |_, (thread, values): (Thread, Variadic<Value>)| {

        let task = task_from_yield(
            thread,
            false,
            MultiValue::from_vec(values.to_vec()),
            yielded_host.scheduler.lock().frame_sequence,
        )?;
        push_task(&yielded_host.scheduler, task)

    })?;
    let new_host = host.clone();
    let schedule_new =
        lua.create_function(move |_, (thread, delay, values): (Thread, Option<f64>, Variadic<Value>)| {

            let now = Instant::now();
            let frame_sequence = new_host.scheduler.lock().frame_sequence;
            let ready = match delay {

                None | Some(0.0) => TaskReady::Frame(frame_sequence.wrapping_add(1)),
                Some(seconds) if seconds.is_finite() && seconds > 0.0 => {

                    let delay = Duration::from_secs_f64(seconds);
                    if new_host.guard.remaining()?.is_some_and(|remaining| delay > remaining) {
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

        })?;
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
    .call::<()>((wait_token(), resume_thread, schedule_yielded, schedule_new, report_error))?;

    Ok(())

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

pub(super) fn schedule_callback(host: &LuaVmHost, thread: Thread, values: MultiValue) -> mlua::Result<()> {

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

fn wait_token() -> LightUserData {

    LightUserData(std::ptr::addr_of!(__wait_token).cast_mut().cast::<c_void>())

}

fn clean_task_error(error: &str) -> String {

    error.chars().take(__output_line_limit).collect()

}

#[cfg(test)]
#[path = "../../../tests/unit/services/external_luavm/scheduler/inline_tests.rs"]
mod tests;
