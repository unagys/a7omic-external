use super::*;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;

struct DecompileJob {
    bytecode: Vec<u8>,
    deadline: Instant,
    reply: SyncSender<Result<String, String>>,
}

struct DecompileWorker {
    sender: SyncSender<DecompileJob>,
}

fn worker() -> &'static DecompileWorker {

    static __worker: OnceLock<DecompileWorker> = OnceLock::new();

    __worker.get_or_init(|| {
        DecompileWorker::start(|bytecode| {
            a7omic_luau_decompiler::decompile(bytecode).map_err(|error| format!("Luau decompile failed: {error}"))
        })
    })

}

fn validate_source(source: String) -> Result<String, String> {

    if source.len() > __source_limit {
        return Err(format!("decompiled source exceeds {__source_limit} bytes"));
    }
    if source.trim().is_empty() {
        return Err("Luau decompiler returned empty source".to_string());
    }

    // compilation checks syntax without executing the recovered script.
    mlua::chunk::Compiler::new()
        .compile(&source)
        .map_err(|error| format!("Luau decompiler produced invalid source: {error}"))?;
    Ok(source)

}

impl DecompileWorker {
    fn start(engine: impl Fn(&[u8]) -> Result<String, String> + Send + 'static) -> Self {

        let (sender, receiver) = mpsc::sync_channel::<DecompileJob>(__decompile_queue);
        thread::Builder::new()
            .name("a7omic-luau-decompiler".to_string())
            .spawn(move || {
                while let Ok(job) = receiver.recv() {

                    if Instant::now() >= job.deadline {

                        let _ = job.reply.send(Err("Luau decompile timed out".to_string()));
                        continue;

                    }
                    // one malformed script must not kill the shared worker.
                    let result = catch_unwind(AssertUnwindSafe(|| {
                        engine(&job.bytecode).and_then(validate_source)
                    }))
                    .unwrap_or_else(|_| {
                        Err("Luau decompiler panicked while reading this script".to_string())
                    });
                    let result = if Instant::now() >= job.deadline {
                        Err("Luau decompile timed out".to_string())
                    } else {
                        result
                    };
                    let _ = job.reply.send(result);

                }
            })
            .expect("failed to start Luau decompiler worker");

        Self { sender }

    }

    fn submit(&self, bytecode: Vec<u8>, timeout: Duration) -> Result<String, String> {

        let deadline = Instant::now()
            .checked_add(timeout)
            .ok_or_else(|| "Luau decompile timeout is out of range".to_string())?;
        let (reply, receiver) = mpsc::sync_channel(1);
        self.sender.try_send(DecompileJob { bytecode, deadline, reply }).map_err(|error| match error {

            mpsc::TrySendError::Full(_) => "Luau decompiler is busy".to_string(),
            mpsc::TrySendError::Disconnected(_) => {
                "Luau decompiler worker is unavailable".to_string()
            }

        })?;
        receiver
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|error| match error {

                mpsc::RecvTimeoutError::Timeout => "Luau decompile timed out".to_string(),
                mpsc::RecvTimeoutError::Disconnected => {
                    "Luau decompiler worker is unavailable".to_string()
                }

            })?

    }
}

/**BEGIN decompile */
pub(crate) fn decompile(bytecode: Vec<u8>, timeout: Duration) -> Result<String, String> {

    if bytecode.is_empty() {
        return Err("Luau bytecode is empty".to_string());
    }
    if bytecode.len() > __bytecode_limit {
        return Err(format!("Luau bytecode exceeds {__bytecode_limit} bytes"));
    }
    if timeout.is_zero() {
        return Err("Luau decompile timed out".to_string());
    }
    worker().submit(bytecode, timeout)

}

#[cfg(test)]
#[path = "../../../tests/unit/services/luau_decompiler/worker/inline_tests.rs"]
mod tests;
