use super::clock::{observed_frame, wait_for_frame};
use super::*;

pub(in super::super) fn run_scheduler(
    lua: &Lua,
    name: &str,
    source: &str,
    host: &LuaVmHost,
    output: &OutputSink,
) -> mlua::Result<()> {

    active_schedulers.fetch_add(1, Ordering::AcqRel);
    let _scheduler_use = SchedulerUse;
    let function = lua.load(source).set_name(name).set_mode(ChunkMode::Text).into_function()?;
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
            let index = scheduler.tasks.iter().position(|task| task_ready(task.ready, now, frame_sequence));
            index.and_then(|index| scheduler.tasks.remove(index))

        };
        if let Some(task) = task {

            resume_task(task, host, output, &mut main_finished)?;
            continue;

        }
        ui::publish(&host.ui);
        drawing::publish_external_drawings(host)?;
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
        let wait_for = host
            .guard
            .remaining()?
            .map_or_else(|| next_wait(host, until_frame), |remaining| next_wait(host, until_frame).min(remaining));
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

    let ScheduledTask { thread, resume, main, .. } = task;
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

            output(ExternalLuaVmOutputLevel::Error, clean_task_error(&error.to_string()));
            Ok(())

        }

    }

}

pub(super) fn task_from_yield(
    thread: Thread,
    main: bool,
    yielded: MultiValue,
    frame_sequence: u64,
) -> mlua::Result<ScheduledTask> {

    let now = Instant::now();
    let wait = matches!(yielded.front(), Some(Value::LightUserData(value)) if *value == wait_token());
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
        return Err(lua_error("wait duration must be a finite non-negative number"));
    }
    let ready = if seconds == 0.0 {
        TaskReady::Frame(frame_sequence.wrapping_add(1))
    } else {
        TaskReady::At(now + Duration::from_secs_f64(seconds))
    };

    Ok(ScheduledTask { thread, ready, resume: ResumeValues::Wait(now), main })

}

pub(super) fn task_ready(ready: TaskReady, now: Instant, frame_sequence: u64) -> bool {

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
