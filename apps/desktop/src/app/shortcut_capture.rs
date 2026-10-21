use std::sync::atomic::{AtomicBool, Ordering};

#[allow(non_upper_case_globals)]
static input_capture_state: AtomicBool = AtomicBool::new(false);

pub(crate) fn input_captured() -> bool {

    input_capture_state.load(Ordering::Acquire)

}

pub(crate) fn set_input_captured(captured: bool) {

    input_capture_state.store(captured, Ordering::Release);

}
