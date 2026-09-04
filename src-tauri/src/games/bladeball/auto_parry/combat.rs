use super::input_state::DispatchGate;
use std::time::Instant;

use crate::platform::platform_input::{InputSink, WindowsInput};
use crate::process::TargetProcess;
use crate::settings::{BladeBallParryType, BladeBallSettings, BoundFeatureSettings};

use super::AutoParryDecisionReceipt;
use super::combat_types::{CombatReceipt, CombatStatus};
use super::curve::system_random_u32;
use super::reader::{BallGeneration, ReaderRequest, blade_ball_loaded};
use super::spam::{self, SpamCounter};
use super::trigger::TriggerState;
use super::worker::{BindingGate, dispatch_pulse, target_foreground};

#[derive(Default)]
pub(super) struct CombatRuntime {
    pub(super) counter: SpamCounter,
    auto_spam: BindingGate,
    trigger_binding: BindingGate,
    ability_binding: BindingGate,
    trigger: TriggerState,
    ability: TriggerState,
}

impl CombatRuntime {
    pub(super) fn suspend(&mut self) {
        *self = Self::default();
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn update(
        &mut self,
        process: &TargetProcess,
        input: &mut WindowsInput,
        generation: Option<&BallGeneration>,
        request: ReaderRequest,
        settings: &BladeBallSettings,
        armed: &DispatchGate<'_>,
        receipt: &mut AutoParryDecisionReceipt,
    ) {
        if receipt.input_dispatched {
            self.counter.increment();
        }
        let blocked = if !armed.active() {
            Some(CombatStatus::ReadyDisarmed)
        } else if !process.is_alive() || !blade_ball_loaded(process, request.data_model) {
            Some(CombatStatus::SignalUnavailable)
        } else if !target_foreground(process) {
            Some(CombatStatus::NotForeground)
        } else {
            None
        };
        for (state, binding, config, ability, target) in [
            (
                &mut self.trigger,
                &mut self.trigger_binding,
                &settings.triggerbot,
                false,
                &mut receipt.triggerbot,
            ),
            (
                &mut self.ability,
                &mut self.ability_binding,
                &settings.ability_triggerbot,
                true,
                &mut receipt.ability_triggerbot,
            ),
        ] {
            let active = binding.active_bound(&config.binding);
            let mut result = if !config.binding.enabled {
                state.cancel();
                CombatReceipt::default()
            } else if !active || blocked.is_some() {
                state.cancel();
                CombatReceipt {
                    status: blocked.unwrap_or(CombatStatus::BindingInactive),
                    ..Default::default()
                }
            } else {
                state.evaluate(
                    generation,
                    config,
                    settings.trigger_singularity_check,
                    Instant::now(),
                    || system_random_u32().map(|value| (value & 0x7fff) as u16),
                )
            };
            result.counter = Some(self.counter.value);
            result.enabled = config.binding.enabled;
            result.activation_active = active;
            result.sequence = receipt.sequence;
            send_ready(
                &mut result,
                input,
                process,
                armed,
                binding,
                &config.binding,
                if ability {
                    BladeBallParryType::Keyboard
                } else {
                    config.parry_type
                },
                if ability { 0x51 } else { 0x46 },
            );
            if result.input_submitted {
                self.counter.increment();
            }
            result.counter_after = Some(self.counter.value);
            *target = result;
        }
        let config = &settings.auto_spam;
        let active = self.auto_spam.active_bound(&config.binding);
        let mut result = if !config.binding.enabled {
            CombatReceipt::default()
        } else if !active || blocked.is_some() {
            CombatReceipt {
                status: blocked.unwrap_or(CombatStatus::BindingInactive),
                ..Default::default()
            }
        } else if let Some(generation) = generation {
            spam::evaluate(generation, config, &mut self.counter, Instant::now())
        } else {
            CombatReceipt {
                status: CombatStatus::SignalUnavailable,
                ..Default::default()
            }
        };
        result.enabled = config.binding.enabled;
        result.activation_active = active;
        result.sequence = receipt.sequence;
        send_ready(
            &mut result,
            input,
            process,
            armed,
            &mut self.auto_spam,
            &config.binding,
            config.parry_type,
            0x46,
        );
        if result.input_submitted {
            self.counter.increment();
        }
        result.counter_after = Some(self.counter.value);
        receipt.auto_spam = result;
    }
}

#[cfg(test)]
mod tests {
    use super::super::reader::BallSnapshot;
    use super::*;
    use crate::settings::BladeBallTriggerSettings;

    #[test]
    fn suspend_clears_counter_and_trigger_latches() {

        let now = Instant::now();
        let settings = BladeBallTriggerSettings::default();
        let generation = BallGeneration {
            trigger_ball: Some(BallSnapshot {
                ball: 7,
                real_ball: true,
                target: "local".into(),
                ..Default::default()
            }),
            singularity_active: Some(false),
            ..Default::default()
        };
        let mut runtime = CombatRuntime::default();
        runtime.counter.increment();

        assert_eq!(
            runtime
                .trigger
                .evaluate(Some(&generation), &settings, false, now, || Ok(0))
                .status,
            CombatStatus::Ready
        );
        assert_eq!(
            runtime
                .trigger
                .evaluate(Some(&generation), &settings, false, now, || Ok(0))
                .status,
            CombatStatus::Latched
        );

        runtime.suspend();

        assert_eq!(runtime.counter.value, 0);
        assert_eq!(
            runtime
                .trigger
                .evaluate(Some(&generation), &settings, false, now, || Ok(0))
                .status,
            CombatStatus::Ready
        );

    }
}

#[allow(clippy::too_many_arguments)]
fn send_ready(
    receipt: &mut CombatReceipt,
    input: &mut WindowsInput,
    process: &TargetProcess,
    armed: &DispatchGate<'_>,
    binding: &mut BindingGate,
    settings: &BoundFeatureSettings,
    parry_type: BladeBallParryType,
    key: u16,
) {
    if receipt.status != CombatStatus::Ready {
        return;
    }
    if !armed.active() {
        receipt.status = CombatStatus::ReadyDisarmed;
        return;
    }
    if !binding.active_bound(settings) {
        receipt.status = CombatStatus::BindingInactive;
        return;
    }
    if !target_foreground(process) {
        receipt.status = CombatStatus::NotForeground;
        return;
    }
    receipt.input_kind = Some(match parry_type {
        BladeBallParryType::Mouse => "left_mouse_pulse",
        BladeBallParryType::Keyboard if key == 0x51 => "q_key_pulse",
        BladeBallParryType::Keyboard => "f_key_pulse",
    });
    let result = input
        .take_error()
        .map_or_else(|| dispatch_pulse(input, process, parry_type, key), Err);
    match result {
        Ok(true) => {
            receipt.input_submitted = true;
            receipt.status = CombatStatus::Submitted;
        }
        Ok(false) => {
            receipt.status = CombatStatus::InputRejected;
            receipt.error = Some("input pulse was not completed".to_string());
        }
        Err(error) => {
            receipt.status = CombatStatus::InputRejected;
            receipt.error = Some(error);
        }
    }
}
