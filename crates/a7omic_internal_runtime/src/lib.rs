use std::sync::Mutex;

use a7omic_internal_protocol::{self as protocol, RuntimeStatus, StartReply};

#[derive(Default)]
struct Runtime {
    running: bool,
    session: u64,
}

impl Runtime {
    const fn new() -> Self {

        Self { running: false, session: 0 }

    }

    fn start(&mut self, version: u32) -> StartReply {

        let code = if version != protocol::abi_version {
            protocol::bad_abi
        } else if self.running {
            protocol::busy
        } else if let Some(session) = self.session.checked_add(1) {

            self.session = session;
            self.running = true;
            protocol::ok

        } else {
            protocol::failed
        };

        StartReply {
            code,
            reserved: 0,
            session: if code == protocol::ok { self.session } else { 0 },
        }

    }

    fn stop(&mut self, session: u64) -> u32 {

        if session == 0 || session != self.session {
            return protocol::stale_session;
        }
        self.running = false;
        protocol::ok

    }
}

// explicit exports run after the loader lock is released. no work runs in dllmain.
#[expect(non_upper_case_globals, reason = "project statics use snake_case")]
static lifecycle: Mutex<Runtime> = Mutex::new(Runtime::new());

#[unsafe(no_mangle)]
pub extern "system" fn a7omic_internal_abi() -> u32 {

    protocol::abi_version

}

#[unsafe(no_mangle)]
pub extern "system" fn a7omic_internal_start(version: u32) -> StartReply {

    match lifecycle.lock() {

        Ok(mut runtime) => runtime.start(version),
        Err(_) => StartReply { code: protocol::failed, reserved: 0, session: 0 },

    }

}

#[unsafe(no_mangle)]
pub extern "system" fn a7omic_internal_status() -> RuntimeStatus {

    let mut status = RuntimeStatus {
        abi_version: protocol::abi_version,
        size: std::mem::size_of::<RuntimeStatus>() as u32,
        process_id: std::process::id(),
        state: protocol::faulted,
        session: 0,
        game_features_available: 0,
        error: protocol::failed,
    };
    if let Ok(runtime) = lifecycle.lock() {

        status.state = if runtime.running {
            protocol::running
        } else {
            protocol::stopped
        };
        status.session = runtime.session;
        status.error = protocol::ok;

    }
    status

}

#[unsafe(no_mangle)]
pub extern "system" fn a7omic_internal_stop(session: u64) -> u32 {

    match lifecycle.lock() {

        Ok(mut runtime) => runtime.stop(session),
        Err(_) => protocol::failed,

    }

}

#[cfg(test)]
#[path = "../tests/unit/lifecycle.rs"]
mod tests;
