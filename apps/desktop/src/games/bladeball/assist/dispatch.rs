use super::*;
use super::decision::input_clear;
use super::hotbar::HotbarMemory;
use crate::services::input::output::{InputDispatchReceipt, InputRequest};

impl AssistService {
    pub(crate) fn dispatch_parry(
        &mut self,
        process: &dyn ProcessIo,
        key: u16,
        ball: &BallTelemetryDto,
        guard: Option<&Arc<dyn Fn() -> bool + Send + Sync>>,
        valid: &dyn Fn() -> bool,
    ) -> Result<Option<output::KeyPulseReceipt>, String> {

        if !self.singularity_parry(ball) {
            return Ok(None);
        }
        let pulse_key = output::physical_key(key)?;
        let sample = self.sample.as_ref();
        let observed = self.state.detection_at_ms;
        let check = || {
            guard.is_some_and(|guard| guard())
                && crate::shared::time::unix_ms().saturating_sub(observed) <= 50
                && sample.is_some_and(|sample| sample.parry_ready(&HotbarMemory(process), Instant::now()))
                && !output::key_down(key)
                && process.target_foreground() == Some(true)
                && valid()
                && guard.is_some_and(|guard| guard())
        };
        let Some(input) = &mut self.input else {
            return Ok(None);
        };
        // reserve before sending; even a partial key-down spends this release.
        self.detection.consume();
        let result = match input
            .send_checked(InputRequest::KeyPulse { key: pulse_key, target_hwnd: self.target_hwnd }, &check)
        {

            Ok(Some(InputDispatchReceipt::KeyPulse(receipt))) => Ok(Some(receipt)),
            Ok(None) => Ok(None),
            Ok(Some(_)) => Err("Assist received an unexpected parry receipt".into()),
            Err(error) => Err(error),

        };
        self.state.singularity_parry = match &result {

            Ok(Some(receipt)) if receipt.complete => "submitted",
            Ok(None) => "cancelled",
            _ => "submission_unknown",

        }
        .into();
        result

    }

    pub(crate) fn dispatch(
        &mut self,
        process: &dyn ProcessIo,
        key: u16,
        parry_key: u16,
        guard: Option<&Arc<dyn Fn() -> bool + Send + Sync>>,
        valid: &dyn Fn() -> bool,
        now: Instant,
    ) -> Result<Option<output::KeyPulseReceipt>, String> {

        if !guard.is_some_and(|guard| guard()) {
            return Ok(None);
        }
        let pulse_key = output::physical_key(key)?;
        let sample = self.sample.as_ref();
        let state = &self.state;
        let margin = self.hard_margin();
        let check = || {

            if !guard.is_some_and(|guard| guard()) {
                return false;
            }
            let at = Instant::now().max(now);
            let elapsed = crate::shared::time::unix_ms().saturating_sub(state.updated_at_ms) as f32;
            elapsed <= 50.0
                && state.deadline_ms.is_some()
                && sample.is_some_and(|sample| {
                    sample.key == Some(key)
                        && sample.remaining(at).zip(margin.zip(state.tti_ms)).is_some_and(
                            |(remaining, (margin, tti))| {
                                remaining > 0.0 && remaining + margin >= (tti - elapsed).max(0.0)
                            },
                        )
                        && sample.revalidate(&HotbarMemory(process), at)
                })
                && valid()
                && process.target_foreground() == Some(true)
                && input_clear(key, parry_key, crate::services::input::output::key_down(key))
                && guard.is_some_and(|guard| guard())

        };
        let Some(input) = &mut self.input else {
            return Ok(None);
        };
        match input.send_checked(InputRequest::KeyPulse { key: pulse_key, target_hwnd: self.target_hwnd }, &check) {

            Ok(Some(InputDispatchReceipt::KeyPulse(receipt))) => {

                self.state.rescue_result = if receipt.complete { "submitted" } else { "unknown" }.into();
                if receipt.complete {
                    self.state.status = Cue::Ability;
                }
                Ok(Some(receipt))

            }
            Ok(None) => Ok(None),
            Ok(Some(_)) => {

                self.state.rescue_result = "unknown".into();
                Err("Assist received an unexpected input receipt".into())

            }
            Err(error) => {

                self.state.rescue_result = if error == "SendInput transferred 0/2 key pulse events" {

                    self.zero_failures = self.zero_failures.saturating_add(1);
                    "not_inserted"

                } else {
                    "unknown"
                }
                .into();
                Err(error)

            }

        }

    }

    pub(super) fn hard_margin(&self) -> Option<f32> {

        self.state
            .hard_lead_ms
            .filter(|lead| lead.is_finite() && *lead >= 0.0)
            .zip(self.frame_ms())
            .map(|(lead, frame)| lead + frame)

    }
}
