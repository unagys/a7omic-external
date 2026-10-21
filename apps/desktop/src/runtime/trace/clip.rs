use super::*;

const clip_duration: Duration = Duration::from_secs(60);

pub(super) struct DiagnosticClip {
    pending: Option<mpsc::Receiver<Result<AutoParryTrace, String>>>,
    pub(super) trace: Option<Box<AutoParryTrace>>,
    deadline: Option<Instant>,
    target_pid: u32,
    target_generation: String,
    closing: bool,
    retire_reason: Option<&'static str>,
    last_status: AutoParryTraceStatus,
}

impl DiagnosticClip {
    pub(super) fn busy(&self) -> bool {

        self.pending.is_some() || self.trace.is_some()

    }

    pub(super) fn enabled(&self) -> bool {

        self.trace.as_ref().is_some_and(|trace| trace.sender.is_some())

    }

    pub(super) fn status(&self) -> AutoParryTraceStatus {

        self.trace.as_ref().map(|trace| trace.status()).unwrap_or_else(|| self.last_status.clone())

    }

    pub(super) fn close(&mut self) {

        if let Some(trace) = &mut self.trace {
            trace.close();
        }
        if let Some(pending) = self.pending.take()
            && let Ok(Ok(mut trace)) = pending.recv()
        {
            trace.close();
        }

    }

    fn poll(&mut self, now: Instant, target: Option<(u32, &str)>) {

        if target != Some((self.target_pid, self.target_generation.as_str())) {
            self.retire_reason = Some("target_session_changed");
        }
        if let Some(pending) = &self.pending {
            match pending.try_recv() {

                Ok(Ok(trace)) => {

                    self.pending = None;
                    self.last_status = trace.status();
                    if !self.closing {

                        self.deadline = Some(now + clip_duration);
                        self.trace = Some(Box::new(trace));

                    }

                }
                Ok(Err(error)) => {

                    self.pending = None;
                    self.last_status.error = Some(error);

                }
                Err(mpsc::TryRecvError::Disconnected) => {

                    self.pending = None;
                    self.last_status.error = Some("diagnostic clip worker disconnected".to_string());

                }
                Err(mpsc::TryRecvError::Empty) => {}

            }
        }
        let reason = self
            .retire_reason
            .or_else(|| {
                self.deadline.filter(|deadline| now >= *deadline).map(|_| "duration_elapsed")
            });
        if let Some(reason) = reason
            && let Some(mut trace) = self.trace.take()
        {

            trace.write("diagnostic_clip_finished", reason, now, true);
            self.last_status = trace.status();
            self.last_status.enabled = false;
            self.closing = true;
            let (sender, receiver) = mpsc::sync_channel(1);
            self.pending = Some(receiver);
            if let Err(error) = thread::Builder::new().name("diagnostic-clip-finish".to_string()).spawn(move || {

                trace.close();
                let _ = sender.send(Ok(*trace));

            }) {

                self.pending = None;
                self.last_status.error = Some(error.to_string());

            }

        }

    }
}

impl AutoParryTrace {
    pub(crate) fn start_clip(&mut self, target_pid: u32, generation: &str) -> Result<bool, String> {

        if self.clip.as_ref().is_some_and(DiagnosticClip::busy) {
            return Ok(false);
        }
        let (sender, receiver) = mpsc::sync_channel(1);
        let target_generation = generation.to_string();
        let recorded_generation = target_generation.clone();
        thread::Builder::new()
            .name("diagnostic-clip-start".to_string())
            .spawn(move || {

                let result = (|| {

                    let directory = super::writer::default_trace_directory()?.join("recordings").join(format!("diagnostic-{}-{}", unix_ms(), uuid::Uuid::new_v4()));
                    let path = directory.join("diagnostics.jsonl");
                    let mut trace = AutoParryTrace::open_with_mode(
                        &path,
                        TraceMode::Clip { directory, segment_limit: trace_rolling_segment_limit },
                    )?;
                    trace.record_provenance();
                    trace.write(
                        "diagnostic_clip_started",
                        &serde_json::json!({
                    "target_pid": target_pid,
                    "target_generation": recorded_generation,
                    "duration_ms": clip_duration.as_millis(),
                    "key": "Delete",
                })
                        .to_string(),
                        Instant::now(),
                        true,
                    );
                    Ok(trace)

                })();
                let _ = sender.send(result);

            })
            .map_err(|error| error.to_string())?;
        self.clip = Some(DiagnosticClip {
            pending: Some(receiver),
            trace: None,
            deadline: None,
            target_pid,
            target_generation,
            closing: false,
            retire_reason: None,
            last_status: AutoParryTraceStatus::default(),
        });
        Ok(true)

    }

    pub(crate) fn poll_clip(&mut self, now: Instant, target: Option<(u32, &str)>) {

        if let Some(clip) = &mut self.clip {

            let was_recording = clip.trace.is_some();
            clip.poll(now, target);
            if !was_recording && clip.trace.is_some() {
                self.last_settings_revision = None;
            }

        }

    }
}

#[derive(Clone, Serialize)]
struct DeathContext {
    at_us: u64,
    focused: bool,
    input_allowed: bool,
    input_gate_reason: &'static str,
    ball: Box<BallTelemetryDto>,
    balls: Vec<BallTelemetryDto>,
    combat: Box<CombatStateDto>,
}

#[derive(Default, Serialize)]
pub(super) struct ClipSummary {
    combat_samples: u64,
    elapsed_ms: u64,
    stop_reason: Option<String>,
    deaths: Vec<serde_json::Value>,
    #[serde(skip)]
    alive_since: Option<u64>,
    #[serde(skip)]
    dead_since: Option<u64>,
    #[serde(skip)]
    armed: bool,
    #[serde(skip)]
    last_alive: Option<DeathContext>,
}

impl ClipSummary {
    pub(super) fn observe(&mut self, record: &TraceRecord) {

        self.elapsed_ms = record.at_us / 1_000;
        if let TracePayload::Lifecycle { state, details } = &record.payload
            && state == "diagnostic_clip_finished"
        {
            self.stop_reason = Some(details.clone());
        }
        let TracePayload::Combat {
            focused,
            input_allowed,
            input_gate_reason,
            ball,
            balls,
            combat,
            ..
        } = &record.payload
        else {
            return;
        };
        self.combat_samples += 1;
        if ball.local_alive {

            self.dead_since = None;
            let alive_since = self.alive_since.get_or_insert(record.at_us);
            self.armed |= record.at_us.saturating_sub(*alive_since) >= 250_000;
            self.last_alive = Some(DeathContext {
                at_us: record.at_us,
                focused: *focused,
                input_allowed: *input_allowed,
                input_gate_reason,
                ball: ball.clone(),
                balls: balls.clone(),
                combat: combat.clone(),
            });
            return;

        }
        self.alive_since = None;
        if !self.armed {
            return;
        }
        let death_at = *self.dead_since.get_or_insert(record.at_us);
        if record.at_us.saturating_sub(death_at) < 60_000 {
            return;
        }
        self.armed = false;
        let Some(context) = &self.last_alive else {
            return;
        };
        let pending_balls: Vec<_> = context
            .balls
            .iter()
            .filter(|candidate| candidate.real_ball && candidate.local_target && candidate.would_fire
                && candidate.ball_id != context.ball.ball_id)
            .map(|candidate| candidate.ball_id.clone())
            .collect();
        let reason = if !context.focused || !context.input_allowed {
            context.input_gate_reason
        } else if !pending_balls.is_empty() {
            "another_incoming_ball_was_ready"
        } else if matches!(context.ball.decision.as_str(),
            "block_already_active" | "duplicate_generation" | "curve_hold" | "cooldown_hold" | "cooldown_q_wait"
                | "input_busy" | "input_error" | "input_blocked" | "invalid_trajectory" | "collecting_motion") {
            context.ball.decision.as_str()
        } else if context.ball.input_receipt.is_some_and(|receipt| receipt.sent > 0) {
            "input_sent_without_proven_server_acceptance"
        } else {
            "no_input_receipt_before_death"
        };
        self.deaths.push(serde_json::json!({
            "at_ms": death_at / 1_000, "confirmed_at_ms": record.at_us / 1_000,
            "last_alive_age_ms": death_at.saturating_sub(context.at_us) / 1_000,
            "suspected_reason": reason, "confidence": "heuristic_external_observation",
            "other_ready_ball_ids": pending_balls, "last_alive": context,
        }));

    }

    pub(super) fn finish(&self, directory: &Path, health: &TraceHealth) -> Result<(), String> {

        let result = serde_json::json!({
            "recording_mode": "diagnostic_logs_only", "requested_duration_ms": 60_000,
            "complete": self.stop_reason.as_deref() == Some("duration_elapsed")
                && health.dropped.load(Ordering::Relaxed) == 0 && !health.failed.load(Ordering::Acquire),
            "written": health.written.load(Ordering::Relaxed), "dropped": health.dropped.load(Ordering::Relaxed),
            "error": health.error.lock().clone(), "summary": self,
        });
        let bytes = serde_json::to_vec_pretty(&result).map_err(|error| error.to_string())?;
        fs::write(directory.join("summary.json"), bytes).map_err(|error| error.to_string())

    }
}

#[cfg(test)]
#[path = "../../../tests/unit/runtime/trace/clip.rs"]
mod tests;
