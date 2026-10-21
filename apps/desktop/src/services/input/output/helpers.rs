use super::*;

pub(super) fn mouse_button_input(released: bool) -> INPUT {

    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: if released {
                    MOUSEEVENTF_LEFTUP
                } else {
                    MOUSEEVENTF_LEFTDOWN
                },
                dwExtraInfo: synthetic_mouse_marker,
                ..Default::default()
            },
        },
    }

}

pub(super) fn primary_down_gate(held_left: bool, replay_left: bool) -> Result<(), PrimaryAcquireOutcome> {

    if held_left || replay_left {
        Err(PrimaryAcquireOutcome::Held)
    } else {
        Ok(())
    }

}

pub(super) fn claim_primary(
    release: &PrimaryRelease,
    owner: PrimaryInputOwner,
    held_left: bool,
    replay_left: bool,
) -> PrimaryAcquireOutcome {

    if primary_down_gate(held_left, replay_left).is_err() {
        return PrimaryAcquireOutcome::Held;
    }

    release.claim(owner)

}

#[cfg(test)]
pub(super) fn replay_left_down_gate(primary_busy: bool) -> Result<(), &'static str> {

    if primary_busy {
        Err("primary mouse input is already held")
    } else {
        Ok(())
    }

}

pub(super) fn send_count(inputs: &[INPUT]) -> u32 {

    unsafe { SendInput(inputs, size_of::<INPUT>() as i32) }

}

pub(super) fn send_count_authorized(inputs: &[INPUT], permit: &CorePermit) -> Result<u32, String> {

    permit
        .run_if_valid(CoreCapability::Input, || send_count(inputs))
        .ok_or_else(|| "authentication expired before input dispatch".to_string())

}
