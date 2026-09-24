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
            a7omic_luau_decompiler::decompile(bytecode)
                .map_err(|error| format!("Luau decompile failed: {error}"))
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
        self.sender
            .try_send(DecompileJob {
                bytecode,
                deadline,
                reply,
            })
            .map_err(|error| match error {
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
mod tests {

    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn worker_serves_the_next_script_after_an_engine_panic() {
        let worker = DecompileWorker::start(|bytecode| {
            if bytecode == [0] {
                panic!("fabricated decompiler failure");
            }
            Ok("return 7".to_string())
        });

        let error = worker.submit(vec![0], Duration::from_secs(1)).unwrap_err();
        assert!(error.contains("panicked"), "{error}");
        assert_eq!(
            worker
                .submit(vec![1], Duration::from_secs(1))
                .expect("worker survives"),
            "return 7"
        );
    }

    #[test]
    fn worker_rejects_invalid_source_without_executing_valid_source() {
        let worker = DecompileWorker::start(|bytecode| {
            Ok(match bytecode {
                [0] => "local =",
                [1] => "   ",
                _ => "error('this script must never execute')",
            }
            .to_string())
        });

        let error = worker.submit(vec![0], Duration::from_secs(1)).unwrap_err();
        assert!(error.contains("invalid source"), "{error}");
        let error = worker.submit(vec![1], Duration::from_secs(1)).unwrap_err();
        assert!(error.contains("empty source"), "{error}");
        assert_eq!(
            worker.submit(vec![2], Duration::from_secs(1)).unwrap(),
            "error('this script must never execute')"
        );
    }

    #[test]
    fn worker_skips_expired_queued_jobs() {
        let calls = Arc::new(AtomicUsize::new(0));
        let observed = Arc::clone(&calls);
        let worker = DecompileWorker::start(move |_| {
            observed.fetch_add(1, Ordering::Relaxed);
            Ok("return 7".to_string())
        });
        let (reply, receiver) = mpsc::sync_channel(1);
        worker
            .sender
            .send(DecompileJob {
                bytecode: vec![0],
                deadline: Instant::now(),
                reply,
            })
            .unwrap();

        assert_eq!(
            receiver
                .recv_timeout(Duration::from_secs(1))
                .unwrap()
                .unwrap_err(),
            "Luau decompile timed out"
        );
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        assert_eq!(
            worker.submit(vec![1], Duration::from_secs(1)).unwrap(),
            "return 7"
        );
        assert_eq!(calls.load(Ordering::Relaxed), 1);
    }

    fn evaluate_fixture(source: &str) -> i64 {
        let lua = mlua::Lua::new();
        lua.set_memory_limit(8 * 1_024 * 1_024).unwrap();
        lua.sandbox(true).unwrap();
        let deadline = Instant::now() + Duration::from_secs(1);
        lua.set_interrupt(move |_| {
            if Instant::now() >= deadline {
                return Err(mlua::Error::RuntimeError("fixture timed out".to_string()));
            }
            Ok(mlua::VmState::Continue)
        });
        lua.load(source)
            .eval()
            .unwrap_or_else(|error| panic!("evaluate fabricated fixture: {error}\n{source}"))
    }

    #[test]
    fn decompile_round_trip_preserves_fabricated_program_results() {
        let fixtures = [
            (
                "nested branches and loops",
                r#"
                local sum = 0
                for i = 1, 8 do
                    if i % 2 == 0 then
                        if i > 4 then
                            for _, value in ipairs({2, 3}) do sum += value * i end
                        else
                            sum += i
                        end
                    else
                        sum -= 1
                    end
                end
                return sum
            "#,
            ),
            (
                "captured mutable upvalue",
                r#"
                local function counter(start)
                    return function(step)
                        start += step
                        return start
                    end
                end
                local next = counter(4)
                return next(2) * 100 + next(3)
            "#,
            ),
            (
                "while and repeat",
                r#"
                local value = 1
                while value < 8 do value *= 2 end
                repeat value -= 1 until value <= 5
                return value
            "#,
            ),
            (
                "table methods and varargs",
                r#"
                local object = {value = 3}
                function object:add(...)
                    for _, value in ipairs({...}) do self.value += value end
                    return self.value
                end
                return object:add(2, 4, 7)
            "#,
            ),
            (
                "boolean operators and length",
                r#"
                local values = {1, 2, 3}
                local value = (not false and #values) or 9
                return -value + 20
            "#,
            ),
        ];
        for (name, original) in fixtures {
            let expected = evaluate_fixture(original);
            for optimization in [0, 1, 2] {
                let bytecode = mlua::chunk::Compiler::new()
                    .set_optimization_level(optimization)
                    .set_debug_level(2)
                    .compile(original)
                    .unwrap();
                let source = decompile(bytecode, Duration::from_secs(5))
                    .unwrap_or_else(|error| panic!("{name}, optimization {optimization}: {error}"));
                assert_eq!(
                    evaluate_fixture(&source),
                    expected,
                    "{name}, optimization {optimization}:\n{source}"
                );
            }
        }
    }
}
