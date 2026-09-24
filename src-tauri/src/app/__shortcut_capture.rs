use std::sync::atomic::{AtomicBool, Ordering};

static __INPUT_CAPTURED: AtomicBool = AtomicBool::new(false);

/**BEGIN input_captured */
pub(crate) fn input_captured() -> bool {

    __INPUT_CAPTURED.load(Ordering::Acquire)

}

/**BEGIN set_input_captured */
pub(crate) fn set_input_captured(captured: bool) {

    __INPUT_CAPTURED.store(captured, Ordering::Release);

}
