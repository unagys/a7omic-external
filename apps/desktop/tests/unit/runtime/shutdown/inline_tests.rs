use super::*;

#[test]
fn tick_deadline_keeps_the_display_phase_after_a_small_overshoot() {

    let origin = Instant::now();
    let interval = Duration::from_nanos(2_083_333);
    let deadline = origin + interval;
    let now = deadline + Duration::from_micros(70);

    assert_eq!(
        next_tick_deadline(deadline, now, interval),
        deadline + interval
    );

}

fn thread_cpu_time() -> Duration {

    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};

    let mut created = FILETIME::default();
    let mut exited = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // the current-thread pseudo handle is borrowed and must not be closed.
    unsafe { GetThreadTimes(GetCurrentThread(), &mut created, &mut exited, &mut kernel, &mut user) }.unwrap();
    let kernel = (u64::from(kernel.dwHighDateTime) << 32) | u64::from(kernel.dwLowDateTime);
    let user = (u64::from(user.dwHighDateTime) << 32) | u64::from(user.dwLowDateTime);
    Duration::from_nanos((kernel + user) * 100)

}

#[test]
fn short_input_deadlines_wait_without_a_busy_spin_tail() {

    let timer = HighResolutionTimer::new().expect("a high-resolution waitable timer is required");
    let interval = Duration::from_micros(100);
    let mut deadline = Instant::now() + interval;
    let cpu_before = thread_cpu_time();
    let started = Instant::now();
    for _ in 0..512 {
        wait_for_next_tick(Some(&timer), &mut deadline, interval);
    }
    let wall = started.elapsed();
    let cpu = thread_cpu_time().saturating_sub(cpu_before);
    eprintln!("deadline wait: interval={interval:?} cpu={cpu:?} wall={wall:?}");
    assert!(cpu < wall / 10, "wait consumed {cpu:?} CPU in {wall:?}");

}
