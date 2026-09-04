use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::platform::platform_input::{
    InputDispatchReceipt, InputRequest, InputSink, MouseButton, WindowsInput, input_idle_for,
    physical_key,
};
use crate::platform::raw_input::{self, MacroClip};
use crate::settings::UniversalUtilitiesSettings;

#[path = "__session_tools/__macro.rs"]
mod macro_tools;

pub(crate) use macro_tools::MacroAction;
pub use macro_tools::MacroStateDto;
use macro_tools::MacroMode;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionToolStatus {
    #[default]
    Disabled,
    Paused,
    Waiting,
    Submitted,
    Failed,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SessionToolStateDto {
    pub status: SessionToolStatus,
    pub submitted: u64,
    pub sequence: Option<u64>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SessionToolsStateDto {
    pub anti_afk: SessionToolStateDto,
    pub auto_clicker: SessionToolStateDto,
    pub macro_recorder: MacroStateDto,
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    AntiAfk,
    AutoClicker,
    Macro,
}

#[derive(Default)]
pub(crate) struct SessionTools {
    owner: Option<Tool>,
    last_click: Option<Instant>,
    last_anti_afk: Option<Instant>,
    retry_at: Option<Instant>,
    macro_mode: MacroMode,
    macro_clip: MacroClip,
    capture_pending: bool,
    macro_excluded: [u16; 2],
    pub(crate) state: SessionToolsStateDto,
}

impl Drop for SessionTools {
    fn drop(&mut self) {
        if self.capture_pending {
            let _ = raw_input::stop();
        }
    }
}

impl SessionTools {
    fn receipt(&mut self, tool: Tool) -> &mut SessionToolStateDto {
        match tool {
            Tool::AntiAfk => &mut self.state.anti_afk,
            Tool::AutoClicker => &mut self.state.auto_clicker,
            Tool::Macro => unreachable!("macro has its own receipt"),
        }
    }

    pub(crate) fn stop(&mut self, input: &mut WindowsInput) -> Result<(), String> {
        let Some(owner) = self.owner else {
            return Ok(());
        };
        if owner == Tool::Macro {
            self.finish_macro(input)?;
            self.owner = None;
            return Ok(());
        }
        if let Err(error) = input.quiesce() {
            let receipt = self.receipt(owner);
            receipt.status = SessionToolStatus::Failed;
            receipt.error = Some(error.clone());
            return Err(error);
        }
        self.owner = None;
        self.last_click = None;
        self.retry_at = None;
        let receipt = self.receipt(owner);
        receipt.status = SessionToolStatus::Paused;
        receipt.error = None;
        Ok(())
    }

    pub(crate) fn stop_all(&mut self, input: &mut WindowsInput) -> Result<(), String> {
        self.finish_macro(input)?;
        self.stop(input)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update(
        &mut self,
        input: &mut WindowsInput,
        settings: &UniversalUtilitiesSettings,
        anti_afk: bool,
        auto_clicker: bool,
        allowed: bool,
        target_hwnd: usize,
        now: Instant,
    ) {
        if matches!(self.macro_mode, MacroMode::ArmedRecord(started) | MacroMode::ArmedPlay(started) if now.saturating_duration_since(started) > Duration::from_secs(10))
        {
            self.macro_mode = MacroMode::Idle;
            self.state.macro_recorder.status = "failed".to_string();
            self.state.macro_recorder.error = Some(
                "macro start expired; focus Roblox with combat disabled and try again".to_string(),
            );
        }
        let selected = if !allowed {
            None
        } else if !matches!(self.macro_mode, MacroMode::Idle) {
            Some(Tool::Macro)
        } else if auto_clicker {
            Some(Tool::AutoClicker)
        } else {
            anti_afk.then_some(Tool::AntiAfk)
        };
        for (tool, enabled) in [(Tool::AntiAfk, anti_afk), (Tool::AutoClicker, auto_clicker)] {
            let receipt = self.receipt(tool);
            if receipt.error.is_none() {
                receipt.status = if !enabled {
                    SessionToolStatus::Disabled
                } else if selected != Some(tool) {
                    SessionToolStatus::Paused
                } else if receipt.sequence.is_some() {
                    SessionToolStatus::Submitted
                } else {
                    SessionToolStatus::Waiting
                };
            }
        }
        if self.owner != selected {
            if self.stop(input).is_err() {
                return;
            }
            if let Some(tool) = selected {
                if let Err(error) = input.quiesce() {
                    if tool == Tool::Macro {
                        self.state.macro_recorder.status = "failed".to_string();
                        self.state.macro_recorder.error = Some(error);
                        return;
                    }
                    let receipt = self.receipt(tool);
                    receipt.status = SessionToolStatus::Failed;
                    receipt.error = Some(error);
                    return;
                }
                self.owner = Some(tool);
            }
        }
        let Some(tool) = selected else {
            return;
        };
        if tool == Tool::Macro {
            if let Err(error) = self.update_macro(input, target_hwnd, now) {
                self.state.macro_recorder.status = "failed".to_string();
                self.state.macro_recorder.error = Some(error);
                let _ = self.stop(input);
            }
            return;
        }
        if self.retry_at.is_some_and(|retry| now < retry) {
            return;
        }
        let result = if let Some(error) = input.take_error() {
            let _ = self.stop(input);
            Err(error)
        } else {
            self.dispatch(input, settings, tool, target_hwnd, now)
        };
        match result {
            Ok(Some(sequence)) => {
                self.retry_at = None;
                let receipt = self.receipt(tool);
                receipt.status = SessionToolStatus::Submitted;
                receipt.sequence = Some(sequence);
                receipt.submitted = receipt.submitted.saturating_add(1);
                receipt.error = None;
            }
            Ok(None) => {}
            Err(error) => {
                self.retry_at = Some(now + Duration::from_secs(1));
                let receipt = self.receipt(tool);
                receipt.status = SessionToolStatus::Failed;
                receipt.error = Some(error);
            }
        }
    }

    fn dispatch(
        &mut self,
        input: &mut WindowsInput,
        settings: &UniversalUtilitiesSettings,
        tool: Tool,
        target_hwnd: usize,
        now: Instant,
    ) -> Result<Option<u64>, String> {
        let request = match tool {
            Tool::Macro => unreachable!("macro playback uses recorded input"),
            Tool::AutoClicker => {
                let rate = settings.auto_clicker.clicks_per_second.clamp(1, 30);
                let interval = Duration::from_secs_f64(1.0 / f64::from(rate));
                if self
                    .last_click
                    .is_some_and(|last| now.saturating_duration_since(last) < interval)
                {
                    return Ok(None);
                }
                // missed clicks are discarded instead of replayed in a burst.
                self.last_click = Some(now);
                InputRequest::TimedMouse {
                    button: MouseButton::Left,
                    release_ms: 10,
                    target_hwnd,
                }
            }
            Tool::AntiAfk => {
                let interval =
                    Duration::from_secs(u64::from(settings.anti_afk.idle_seconds.clamp(60, 900)));
                if self
                    .last_anti_afk
                    .is_some_and(|last| now.saturating_duration_since(last) < interval)
                    || input_idle_for()? < interval
                {
                    return Ok(None);
                }
                InputRequest::TimedKey {
                    key: physical_key(settings.anti_afk.key)?,
                    release_ms: 100,
                    target_hwnd,
                }
            }
        };
        match input.send_input(request)? {
            InputDispatchReceipt::TimedMouse(receipt) => {
                Ok(receipt.down_sent.then_some(receipt.sequence))
            }
            InputDispatchReceipt::TimedKey(receipt) => {
                if receipt.down_sent {
                    self.last_anti_afk = Some(now);
                }
                Ok(receipt.down_sent.then_some(receipt.sequence))
            }
            _ => Err("session tool received an unexpected input receipt".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_arm_survives_menu_input_release_but_not_cleanup() {
        let mut tools = SessionTools::default();
        let mut input = WindowsInput::default();
        let receipt = tools
            .macro_action(&mut input, MacroAction::Record, [45, 123])
            .unwrap();
        assert_eq!(receipt.status, "armed_record");
        tools.stop(&mut input).unwrap();
        assert!(tools.macro_busy());
        tools.stop_all(&mut input).unwrap();
        assert!(!tools.macro_busy());
        assert_eq!(tools.state.macro_recorder.status, "empty");
    }
}
