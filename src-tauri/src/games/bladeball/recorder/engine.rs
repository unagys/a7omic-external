use super::*;

impl GameplayRecorder {
    pub fn state(&mut self) -> RecorderStateDto {
        if let Some(active) = self.active.as_mut() {
            self.state.elapsed_ms = active.started.elapsed().as_millis() as u64;
            self.state.video_running = false;
        }
        self.state.clone()
    }

    pub fn is_recording(&self) -> bool {
        self.active.is_some()
    }

    pub fn set_error(&mut self, error: String) {
        self.state.status = RecorderStatus::Error;
        self.state.error = Some(error);
        self.state.video_running = false;
    }

    pub fn start<S: RecorderSource + ?Sized>(
        &mut self,
        session: &S,
    ) -> Result<RecorderStateDto, String> {
        if self.active.is_some() {
            return Err("gameplay recording is already active".to_string());
        }
        let started_at_ms = unix_ms();
        let id = format!("session-{started_at_ms}");
        let directory = recordings_dir()?.join(&id);
        fs::create_dir_all(&directory).map_err(|error| error.to_string())?;

        let workspace = session.scan_workspace()?;
        write_workspace(&directory.join("workspace_start.json"), &workspace)?;
        let writer = File::create(directory.join("telemetry.jsonl"))
            .map(BufWriter::new)
            .map_err(|error| error.to_string())?;
        let death_writer = File::create(directory.join("deaths.jsonl"))
            .map(BufWriter::new)
            .map_err(|error| error.to_string())?;

        self.active = Some(ActiveRecording {
            id: id.clone(),
            directory: directory.clone(),
            started_at_ms,
            started: Instant::now(),
            target_pid: session.target_pid(),
            target_path: session.target_path(),
            target_version: session.target_version(),
            writer,
            death_writer,
            samples: VecDeque::new(),
            parry_events: Vec::new(),
            recent_events: VecDeque::new(),
            input_state: HashMap::new(),
            last_action_sequence: None,
            last_auto_action_ms: None,
            death: DeathTracker::default(),
            last_flush_at_ms: 0,
            last_sync_at_ms: 0,
            sample_count: 0,
            event_count: 0,
            death_count: 0,
            bytes_written: 0,
        });
        self.state = RecorderStateDto {
            status: RecorderStatus::Recording,
            session_id: Some(id),
            directory: Some(directory.to_string_lossy().into_owned()),
            started_at_ms: Some(started_at_ms),
            video_running: false,
            ..Default::default()
        };
        Ok(self.state())
    }

    pub fn observe(
        &mut self,
        telemetry: &BallTelemetryDto,
        world: RecorderWorldDto,
        focused: bool,
        parry_key: u16,
        mouse_parry: bool,
    ) -> Result<(), String> {
        let Some(active) = self.active.as_mut() else {
            return Ok(());
        };
        let at_ms = active.started.elapsed().as_millis() as u64;
        let sample = RecorderSample {
            at_ms,
            focused,
            ball: telemetry.clone(),
            world,
        };
        write_row(
            &mut active.writer,
            &RecorderRow::Sample { data: &sample },
            &mut active.bytes_written,
        )?;
        active.sample_count += 1;
        if active.samples.len() == __MAX_ANALYSIS_SAMPLES {
            active.samples.pop_front();
        }
        active.samples.push_back(sample.clone());

        let new_auto_action = telemetry.action_sequence.filter(|sequence| {
            active.last_action_sequence != Some(*sequence)
                && matches!(
                    telemetry.decision.as_str(),
                    "fired" | "input_unconfirmed" | "input_retry_fired" | "clash_spam"
                )
        });
        if let Some(sequence) = new_auto_action {
            let event = InputEvent {
                at_ms,
                action: format!(
                    "{}:{sequence}",
                    if telemetry.decision == "clash_spam" {
                        "auto_clash"
                    } else {
                        "auto_parry"
                    }
                ),
                down: true,
            };
            write_row(
                &mut active.writer,
                &RecorderRow::Input { data: &event },
                &mut active.bytes_written,
            )?;
            active.event_count += 1;
            remember_event(active, event.clone(), at_ms);
            active.last_action_sequence = Some(sequence);
            active.last_auto_action_ms = Some(at_ms);
        }

        if focused {
            for (key, action) in __INPUTS {
                let down = key_down(*key);
                let previous = active.input_state.insert(*key, down).unwrap_or(down);
                if previous == down {
                    continue;
                }
                let manual_parry = *key == 0x01 || *key == 0x46 || *key == parry_key;
                let event = InputEvent {
                    at_ms,
                    action: if (mouse_parry && *key == 0x01) || (!mouse_parry && *key == parry_key)
                    {
                        "parry".to_string()
                    } else {
                        (*action).to_string()
                    },
                    down,
                };
                write_row(
                    &mut active.writer,
                    &RecorderRow::Input { data: &event },
                    &mut active.bytes_written,
                )?;
                active.event_count += 1;
                remember_event(active, event.clone(), at_ms);
                let automatic_recent = active
                    .last_auto_action_ms
                    .is_some_and(|automatic| at_ms.saturating_sub(automatic) <= 30);
                if manual_parry && event.down && !automatic_recent {
                    active.parry_events.push(event);
                }
            }
        }
        if let Some(death_at_ms) = active.death.update(telemetry.local_alive, at_ms) {
            write_death_report(active, death_at_ms, at_ms)?;
        }
        if at_ms.saturating_sub(active.last_flush_at_ms) >= __DISK_FLUSH_MS {
            active.writer.flush().map_err(|error| error.to_string())?;
            active
                .death_writer
                .flush()
                .map_err(|error| error.to_string())?;
            active.last_flush_at_ms = at_ms;
        }
        if at_ms.saturating_sub(active.last_sync_at_ms) >= __DISK_SYNC_MS {
            active.writer.flush().map_err(|error| error.to_string())?;
            active
                .death_writer
                .flush()
                .map_err(|error| error.to_string())?;
            active
                .writer
                .get_ref()
                .sync_data()
                .map_err(|error| error.to_string())?;
            active
                .death_writer
                .get_ref()
                .sync_data()
                .map_err(|error| error.to_string())?;
            active.last_sync_at_ms = at_ms;
        }
        self.state.sample_count = active.sample_count;
        self.state.event_count = active.event_count;
        self.state.death_count = active.death_count;
        self.state.bytes_written = active.bytes_written;
        self.state.elapsed_ms = at_ms;
        Ok(())
    }

    pub fn stop<S: RecorderSource + ?Sized>(
        &mut self,
        session: Option<&S>,
    ) -> Result<RecorderStateDto, String> {
        let Some(mut active) = self.active.take() else {
            return Ok(self.state());
        };
        self.state.status = RecorderStatus::Finalizing;
        active.writer.flush().map_err(|error| error.to_string())?;
        active
            .death_writer
            .flush()
            .map_err(|error| error.to_string())?;

        let mut errors = Vec::new();
        let workspace_end = session
            .ok_or_else(|| "target detached before the final workspace scan".to_string())
            .and_then(RecorderSource::scan_workspace)
            .and_then(|workspace| {
                write_workspace(&active.directory.join("workspace_end.json"), &workspace)
            });
        if let Err(error) = workspace_end {
            errors.push(error.clone());
            write_json(
                &active.directory.join("workspace_end.json"),
                &serde_json::json!({ "error": error }),
            )?;
        }
        let profile = analyze(&active.id, &active.samples, &active.parry_events);
        write_json(&active.directory.join("learned_profile.json"), &profile)?;
        let manifest = RecorderManifest {
            session_id: &active.id,
            started_at_ms: active.started_at_ms,
            stopped_at_ms: unix_ms(),
            target_pid: active.target_pid,
            target_path: &active.target_path,
            target_version: &active.target_version,
            offsets_version: offsets::CLIENT_VERSION,
            sample_count: active.sample_count,
            event_count: active.event_count,
            death_count: active.death_count,
            recording_mode: "telemetry_only",
            video_file: None,
            telemetry_file: "telemetry.jsonl",
            deaths_file: "deaths.jsonl",
            learned_profile_file: "learned_profile.json",
            workspace_start_file: "workspace_start.json",
            workspace_end_file: "workspace_end.json",
            errors: errors.clone(),
        };
        write_json(&active.directory.join("manifest.json"), &manifest)?;

        self.state.status = RecorderStatus::Ready;
        self.state.elapsed_ms = active.started.elapsed().as_millis() as u64;
        self.state.sample_count = active.sample_count;
        self.state.event_count = active.event_count;
        self.state.death_count = active.death_count;
        self.state.bytes_written = active.bytes_written;
        self.state.video_running = false;
        self.state.error = (!errors.is_empty()).then(|| errors.join("; "));
        Ok(self.state.clone())
    }
}
