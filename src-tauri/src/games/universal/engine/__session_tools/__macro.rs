use super::*;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MacroAction {
    Record,
    Play,
    Stop,
    Clear,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct MacroStateDto {
    pub status: String,
    pub events: usize,
    pub duration_ms: u64,
    pub submitted: usize,
    pub error: Option<String>,
}

impl Default for MacroStateDto {
    fn default() -> Self {
        Self {
            status: "empty".to_string(),
            events: 0,
            duration_ms: 0,
            submitted: 0,
            error: None,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) enum MacroMode {
    #[default]
    Idle,
    ArmedRecord(Instant),
    Recording(Instant),
    ArmedPlay(Instant),
    Playing(Instant),
}

impl SessionTools {
    pub(crate) fn macro_action(
        &mut self,
        input: &mut WindowsInput,
        action: MacroAction,
        excluded: [u16; 2],
    ) -> Result<MacroStateDto, String> {
        self.stop_all(input)?;
        self.macro_excluded = excluded;
        match action {
            MacroAction::Record => {
                self.macro_mode = MacroMode::ArmedRecord(Instant::now());
                self.state.macro_recorder.status = "armed_record".to_string();
                self.state.macro_recorder.error = None;
            }
            MacroAction::Play => {
                if self.macro_clip.events.is_empty() {
                    return Err("record a macro before playing it".to_string());
                }
                self.macro_mode = MacroMode::ArmedPlay(Instant::now());
                self.state.macro_recorder.status = "armed_play".to_string();
                self.state.macro_recorder.submitted = 0;
                self.state.macro_recorder.error = None;
            }
            MacroAction::Clear => {
                self.macro_clip = MacroClip::default();
                self.state.macro_recorder = MacroStateDto::default();
            }
            MacroAction::Stop => {}
        }
        Ok(self.state.macro_recorder.clone())
    }

    pub(crate) fn macro_busy(&self) -> bool {
        !matches!(self.macro_mode, MacroMode::Idle) || self.capture_pending
    }

    pub(super) fn finish_macro(&mut self, input: &mut WindowsInput) -> Result<(), String> {
        if self.capture_pending {
            match raw_input::stop() {
                Ok(clip) => {
                    self.capture_pending = false;
                    self.macro_clip = clip;
                    self.state.macro_recorder.events = self.macro_clip.events.len();
                    self.state.macro_recorder.duration_ms =
                        self.macro_clip.duration.as_millis() as u64;
                }
                Err(error) => {
                    self.state.macro_recorder.status = "failed".to_string();
                    self.state.macro_recorder.error = Some(error.clone());
                    return Err(error);
                }
            }
        }
        if self.owner == Some(Tool::Macro)
            && let Err(error) = input.quiesce()
        {
            self.state.macro_recorder.status = "failed".to_string();
            self.state.macro_recorder.error = Some(error.clone());
            return Err(error);
        }
        self.macro_mode = MacroMode::Idle;
        if self.state.macro_recorder.error.is_none() {
            self.state.macro_recorder.status = if self.macro_clip.events.is_empty() {
                "empty"
            } else {
                "ready"
            }
            .to_string();
        }
        Ok(())
    }

    pub(super) fn update_macro(
        &mut self,
        input: &mut WindowsInput,
        target: usize,
        now: Instant,
    ) -> Result<(), String> {
        match self.macro_mode {
            MacroMode::ArmedRecord(_) => {
                raw_input::start_recording(target, self.macro_excluded)?;
                self.capture_pending = true;
                self.macro_mode = MacroMode::Recording(now);
                self.state.macro_recorder = MacroStateDto {
                    status: "recording".to_string(),
                    ..Default::default()
                };
            }
            MacroMode::Recording(started) => {
                let (events, finished) = raw_input::progress();
                self.state.macro_recorder.events = events;
                self.state.macro_recorder.duration_ms =
                    now.saturating_duration_since(started).as_millis() as u64;
                if finished || now.saturating_duration_since(started) >= raw_input::__MAX_DURATION {
                    self.stop(input)?;
                }
            }
            MacroMode::ArmedPlay(_) => {
                self.macro_mode = MacroMode::Playing(now);
                self.state.macro_recorder.status = "playing".to_string();
            }
            MacroMode::Playing(started) => {
                let elapsed = now.saturating_duration_since(started);
                for _ in 0..128 {
                    let Some(event) = self
                        .macro_clip
                        .events
                        .get(self.state.macro_recorder.submitted)
                    else {
                        break;
                    };
                    if event.at > elapsed {
                        break;
                    }
                    if elapsed.saturating_sub(event.at) > Duration::from_millis(100) {
                        return Err("macro playback fell behind and was stopped".to_string());
                    }
                    input.replay(event.input, target)?;
                    self.state.macro_recorder.submitted += 1;
                }
                if elapsed >= self.macro_clip.duration
                    && self.state.macro_recorder.submitted == self.macro_clip.events.len()
                {
                    self.stop(input)?;
                }
            }
            MacroMode::Idle => {}
        }
        Ok(())
    }

}
