use super::*;

type DecompileReply = mpsc::SyncSender<Result<String, String>>;
type DecompileJob = (Vec<u8>, DecompileReply);

struct DecompileWorker {
    sender: SyncSender<DecompileJob>,
}

fn worker() -> &'static DecompileWorker {
    static __worker: OnceLock<DecompileWorker> = OnceLock::new();

    __worker.get_or_init(|| {
        let (sender, receiver) = mpsc::sync_channel::<DecompileJob>(__decompile_queue);
        thread::Builder::new()
            .name("a7omic-luau-decompiler".to_string())
            .spawn(move || {
                while let Ok((bytecode, reply)) = receiver.recv() {
                    let result = luau_core::decompile(&bytecode)
                        .map_err(|error| format!("Luau decompile failed: {error}"))
                        .and_then(|source| {
                            if source.len() > __source_limit {
                                Err(format!("decompiled source exceeds {__source_limit} bytes"))
                            } else {
                                Ok(source)
                            }
                        });
                    let _ = reply.send(result);
                }
            })
            .expect("failed to start Luau decompiler worker");

        DecompileWorker { sender }
    })
}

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
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    worker()
        .sender
        .try_send((bytecode, reply_tx))
        .map_err(|error| match error {
            mpsc::TrySendError::Full(_) => "Luau decompiler is busy".to_string(),
            mpsc::TrySendError::Disconnected(_) => {
                "Luau decompiler worker is unavailable".to_string()
            }
        })?;
    reply_rx
        .recv_timeout(timeout)
        .map_err(|error| match error {
            mpsc::RecvTimeoutError::Timeout => "Luau decompile timed out".to_string(),
            mpsc::RecvTimeoutError::Disconnected => {
                "Luau decompiler worker is unavailable".to_string()
            }
        })?
}
