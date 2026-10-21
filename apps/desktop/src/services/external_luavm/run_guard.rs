use super::{
    Arc, AtomicBool, AtomicU32, Duration, Instant, LuaError, Mutex, Ordering, __cancelled, __continuous_vm_slice_limit,
    __host_call_limit, __timed_out, __vm_slice_limit, lua_error,
};

pub(in super::super) struct RunGuard {
    pub(in super::super) cancel: Arc<AtomicBool>,
    pub(in super::super) deadline: Option<Instant>,
    pub(in super::super) host_calls: AtomicU32,
    pub(in super::super) slice_started: Mutex<Instant>,
    forced_yield: AtomicBool,
    continuous_vm_slices: AtomicU32,
}

impl RunGuard {
    pub(in super::super) fn new(cancel: Arc<AtomicBool>, deadline: Option<Instant>) -> Self {

        Self {
            cancel,
            deadline,
            host_calls: AtomicU32::new(0),
            slice_started: Mutex::new(Instant::now()),
            forced_yield: AtomicBool::new(false),
            continuous_vm_slices: AtomicU32::new(0),
        }

    }

    pub(in super::super) fn check(&self) -> mlua::Result<()> {

        if self.cancel.load(Ordering::Acquire) {
            return Err(LuaError::RuntimeError(__cancelled.to_string()));
        }
        if self.deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return Err(LuaError::RuntimeError(__timed_out.to_string()));
        }

        Ok(())

    }

    pub(in super::super) fn host_call(&self) -> mlua::Result<()> {

        self.check()?;
        if self.host_calls.fetch_add(1, Ordering::Relaxed) >= __host_call_limit {
            return Err(LuaError::RuntimeError("external LuaVM host-call limit exceeded".to_string()));
        }

        Ok(())

    }

    pub(in super::super) fn remaining(&self) -> mlua::Result<Option<Duration>> {

        self.check()?;
        Ok(self.deadline.map(|deadline| deadline.saturating_duration_since(Instant::now())))

    }

    pub(in super::super) fn bound(&self, limit: Duration) -> mlua::Result<Duration> {

        Ok(self.remaining()?.map_or(limit, |remaining| remaining.min(limit)))

    }

    pub(in super::super) fn start_slice(&self) {

        self.host_calls.store(0, Ordering::Release);
        self.forced_yield.store(false, Ordering::Release);
        *self.slice_started.lock() = Instant::now();

    }

    pub(in super::super) fn slice_due(&self) -> mlua::Result<bool> {

        self.check()?;
        Ok(self.slice_started.lock().elapsed() >= crate::runtime::display_frame_interval().min(__vm_slice_limit))

    }

    pub(in super::super) fn mark_forced_yield(&self) {

        self.forced_yield.store(true, Ordering::Release);

    }

    pub(in super::super) fn finish_slice(&self) -> mlua::Result<bool> {

        let forced = self.forced_yield.swap(false, Ordering::AcqRel);
        if forced {

            let slices = self.continuous_vm_slices.fetch_add(1, Ordering::AcqRel).saturating_add(1);
            if slices >= __continuous_vm_slice_limit {
                return Err(lua_error(format!(
                    "external LuaVM stopped sustained CPU use after {__continuous_vm_slice_limit} continuous VM slices"
                )));
            }

        } else {
            self.continuous_vm_slices.store(0, Ordering::Release);
        }

        Ok(forced)

    }
}
