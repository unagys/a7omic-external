use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crate::platform::platform_input::{InputSink, WindowsInput};
use crate::process::TargetProcess;
use crate::settings::BladeBallAutoParrySettings;

use super::ability::{AbilitySignalWorker, AerodynamicRuntime};
use super::binding::BindingSet;
use super::core::{AutoParryCore, CoreDecisionStatus, CoreSettings};
use super::curve::CurveRuntime;
use super::reader::BallReader;
use super::reader_types::{ReaderRequest, ReaderSignals};
use super::recheck::recheck_candidate;
use super::worker::{
    decision_precedes, dispatch, dispatch_key, observation, record_aerodynamic, record_candidate,
    record_decision, target_foreground,
};
use super::{AutoParryDecisionReceipt, AutoParryDecisionStatus};

#[allow(clippy::too_many_arguments)]
pub(super) fn scan_and_dispatch(
    process: &TargetProcess,
    ability: &AbilitySignalWorker,
    aerodynamic: &mut AerodynamicRuntime,
    reader: &mut BallReader,
    core: &mut AutoParryCore,
    curve: &mut CurveRuntime,
    input: &mut WindowsInput,
    bindings: &mut BindingSet,
    request: ReaderRequest,
    settings: &BladeBallAutoParrySettings,
    armed: &AtomicBool,
    sequence: u64,
) -> AutoParryDecisionReceipt {
    let now = Instant::now();
    let activation_active =
        bindings
            .auto_parry
            .active(settings.enabled, settings.keybind, settings.mode);
    let singularity_check_active = bindings
        .singularity
        .active_bound(&settings.singularity_check);
    let cooldown_protection_active = bindings
        .cooldown
        .active_bound(&settings.cooldown_protection);
    let randomized_curve_multiplier = bindings
        .randomized_curve
        .active_bound(&settings.randomized_curve_multiplier);
    let auto_curve_active = bindings
        .auto_curve
        .active_bound(&settings.auto_curve.binding);
    curve.observe_active(auto_curve_active);
    let input_armed = armed.load(Ordering::Acquire);
    if !input_armed || !activation_active {
        input.release_keyboard();
        input.release_mouse();
    }
    let mut receipt = AutoParryDecisionReceipt {
        sequence,
        enabled: settings.enabled,
        activation_active,
        foreground: target_foreground(process),
        singularity_check_active,
        aerodynamic_detection_active: true,
        cooldown_protection_active,
        dot_protection: settings.dot_protection,
        stationary_ball_protection: settings.stationary_ball_protection,
        randomized_curve_multiplier,
        auto_curve_active,
        ..Default::default()
    };
    if let Some(error) = input.take_error() {
        input.release_keyboard();
        input.release_mouse();
        core.reset();
        aerodynamic.reset();
        receipt.status = AutoParryDecisionStatus::InputRejected;
        receipt.error = Some(error);
        return receipt;
    }
    aerodynamic.refresh_scope(request);
    ability.request(request);
    let Some(generation) = reader.scan(
        process,
        request,
        ReaderSignals {
            cooldown: cooldown_protection_active,
            nearest_alive: false,
        },
        now,
    ) else {
        core.reset();
        aerodynamic.reset();
        receipt.status = AutoParryDecisionStatus::NoValidBall;
        return receipt;
    };
    receipt.candidate_count = generation.balls.len();
    receipt.local_player = Some(generation.local_player.clone());
    receipt.cooldown_active = generation.cooldown_active;
    let Some(ability_signals) = ability.poll(request) else {
        core.reset();
        receipt.status = AutoParryDecisionStatus::SignalUnavailable;
        receipt.error = Some("ability signal cache is unavailable".to_string());
        return receipt;
    };
    receipt.ability_cache_ready = true;
    receipt.singularity_active = ability_signals.singularity_active;
    receipt.tornado_present = ability_signals.tornado.is_some();
    if singularity_check_active {
        match ability_signals.singularity_active {
            None => {
                receipt.status = AutoParryDecisionStatus::SignalUnavailable;
                receipt.error = Some("singularity signal is unavailable".to_string());
                return receipt;
            }
            Some(true) => {
                receipt.status = AutoParryDecisionStatus::SingularityBlocked;
                return receipt;
            }
            Some(false) => {}
        }
    }

    let core_settings = CoreSettings {
        curve_multiplier: settings.curve_multiplier,
        dot_protection: settings.dot_protection,
        stationary_ball_protection: settings.stationary_ball_protection,
        randomized_curve_multiplier,
        min_curve_multiplier: settings.min_curve_multiplier,
        max_curve_multiplier: settings.max_curve_multiplier,
    };
    core.begin_generation();
    aerodynamic.begin_generation();
    let mut selected = None;
    let mut aerodynamic_blocked = None;
    let mut aerodynamic_unavailable = None;
    for snapshot in &generation.balls {
        let aerodynamic_decision =
            aerodynamic.evaluate(process, snapshot.ball, ability_signals.tornado, now);
        if aerodynamic_decision.active.is_none() {
            aerodynamic_unavailable.get_or_insert((snapshot, aerodynamic_decision));
            continue;
        }
        if aerodynamic_decision.protected {
            aerodynamic_blocked.get_or_insert((snapshot, aerodynamic_decision));
            continue;
        }
        let decision = core.evaluate(observation(snapshot, generation), core_settings, now);
        let replace = match selected.as_ref() {
            None => true,
            Some((_, current, _)) => decision_precedes(&decision, current),
        };
        if replace {
            selected = Some((snapshot, decision, aerodynamic_decision));
        }
    }
    core.finish_generation();
    aerodynamic.finish_generation();
    if let Some((snapshot, aerodynamic_decision)) = aerodynamic_unavailable {
        record_candidate(&mut receipt, snapshot, generation);
        record_aerodynamic(&mut receipt, aerodynamic_decision);
        receipt.status = AutoParryDecisionStatus::SignalUnavailable;
        receipt.error = Some("aerodynamic signal is unavailable".to_string());
        return receipt;
    }
    let Some((snapshot, decision, aerodynamic_decision)) = selected else {
        if let Some((snapshot, aerodynamic_decision)) = aerodynamic_blocked {
            record_candidate(&mut receipt, snapshot, generation);
            record_aerodynamic(&mut receipt, aerodynamic_decision);
            receipt.status = AutoParryDecisionStatus::AerodynamicBlocked;
            return receipt;
        }
        receipt.status = AutoParryDecisionStatus::NoValidBall;
        return receipt;
    };

    record_decision(
        &mut receipt,
        snapshot,
        generation,
        decision,
        aerodynamic_decision,
    );
    if decision.status != CoreDecisionStatus::Ready {
        return receipt;
    }
    if let Err((status, error)) = recheck_candidate(
        process,
        request,
        snapshot,
        generation,
        ability_signals.tornado,
        aerodynamic,
        core,
        core_settings,
        &mut receipt,
        "before decision receipt",
    ) {
        receipt.status = status;
        receipt.error = error;
        return receipt;
    }
    receipt.valid_decision = true;
    if !settings.enabled {
        receipt.status = AutoParryDecisionStatus::ReadyDisabled;
        return receipt;
    }
    if !activation_active {
        receipt.status = AutoParryDecisionStatus::BindingInactive;
        return receipt;
    }
    if !input_armed || !armed.load(Ordering::Acquire) {
        receipt.status = AutoParryDecisionStatus::ReadyDisarmed;
        return receipt;
    }
    let input_snapshot = match recheck_candidate(
        process,
        request,
        snapshot,
        generation,
        ability_signals.tornado,
        aerodynamic,
        core,
        core_settings,
        &mut receipt,
        "before input",
    ) {
        Ok(snapshot) => snapshot,
        Err((status, error)) => {
            receipt.valid_decision = false;
            receipt.status = status;
            receipt.error = error;
            return receipt;
        }
    };
    let input_now = Instant::now();
    let activation_active =
        bindings
            .auto_parry
            .active(settings.enabled, settings.keybind, settings.mode);
    receipt.activation_active = activation_active;
    if !activation_active {
        input.release_keyboard();
        input.release_mouse();
        receipt.status = AutoParryDecisionStatus::BindingInactive;
        return receipt;
    }
    if !armed.load(Ordering::Acquire) {
        input.release_keyboard();
        input.release_mouse();
        receipt.status = AutoParryDecisionStatus::ReadyDisarmed;
        return receipt;
    }
    receipt.foreground = target_foreground(process);
    if !receipt.foreground {
        input.release_keyboard();
        input.release_mouse();
        receipt.status = AutoParryDecisionStatus::NotForeground;
        return receipt;
    }
    if let Some(error) = input.take_error() {
        input.release_keyboard();
        input.release_mouse();
        core.reset();
        receipt.valid_decision = false;
        receipt.status = AutoParryDecisionStatus::InputRejected;
        receipt.error = Some(error);
        return receipt;
    }

    let cooldown_protection_active = bindings
        .cooldown
        .active_bound(&settings.cooldown_protection);
    receipt.cooldown_protection_active = cooldown_protection_active;
    receipt.cooldown_active = reader.recheck_cooldown(process, cooldown_protection_active);
    if cooldown_protection_active && receipt.cooldown_active.is_none() {
        receipt.status = AutoParryDecisionStatus::SignalUnavailable;
        receipt.error = Some("cooldown signal is unavailable".to_string());
        return receipt;
    }
    let current_observation = observation(&input_snapshot, generation);
    let cooldown_q = cooldown_protection_active && receipt.cooldown_active == Some(true);
    receipt.input_kind = Some(
        if cooldown_q {
            "cooldown_q"
        } else if auto_curve_active {
            "curve_parry"
        } else {
            "parry"
        }
        .to_string(),
    );
    let dispatched = if cooldown_q {
        dispatch_key(input, process, 0x51)
    } else if !auto_curve_active {
        dispatch(input, process, settings)
    } else {
        let outcome = curve.execute(
            input,
            &settings.auto_curve,
            |input| {
                let activation =
                    bindings
                        .auto_parry
                        .active(settings.enabled, settings.keybind, settings.mode);
                let curve_active = bindings
                    .auto_curve
                    .active_bound(&settings.auto_curve.binding);
                receipt.activation_active = activation;
                receipt.auto_curve_active = curve_active;
                if !activation || !curve_active {
                    return Err((AutoParryDecisionStatus::BindingInactive, None));
                }
                if !armed.load(Ordering::Acquire) {
                    return Err((AutoParryDecisionStatus::ReadyDisarmed, None));
                }
                receipt.foreground = target_foreground(process);
                if !receipt.foreground {
                    return Err((AutoParryDecisionStatus::NotForeground, None));
                }
                if let Some(error) = input.take_error() {
                    core.reset();
                    return Err((AutoParryDecisionStatus::InputRejected, Some(error)));
                }
                recheck_candidate(
                    process,
                    request,
                    &input_snapshot,
                    generation,
                    ability_signals.tornado,
                    aerodynamic,
                    core,
                    core_settings,
                    &mut receipt,
                    "during curve wait",
                )
            },
            |input| dispatch(input, process, settings),
        );
        if let Some(plan) = outcome.plan {
            receipt.effective_curve_mode = Some(plan.mode);
            receipt.curve_x = Some(plan.x);
            receipt.curve_y = Some(plan.y);
        }
        receipt.curve_moved = outcome.moved;
        receipt.curve_wait_ns = outcome.wait_ns;
        receipt.curve_inverse_inserted = outcome.inverse_inserted;
        receipt.curve_error = outcome.error();
        if let Some(status) = outcome.blocked {
            receipt.status = status;
            receipt.error = outcome.error();
            return receipt;
        }
        if outcome.parry_accepted {
            receipt.input_dispatched = true;
            let Some(snapshot) = outcome.revalidated.as_ref() else {
                receipt.status = AutoParryDecisionStatus::InputRejected;
                receipt.error = Some("curve parry receipt lost its candidate".to_string());
                return receipt;
            };
            core.mark_dispatched(observation(snapshot, generation), Instant::now());
            receipt.status = if outcome.inverse_inserted {
                AutoParryDecisionStatus::ParrySent
            } else {
                AutoParryDecisionStatus::CurveInverseFailed
            };
            receipt.error = outcome.error();
        } else {
            receipt.status = AutoParryDecisionStatus::InputRejected;
            receipt.error = outcome.error();
        }
        return receipt;
    };
    match dispatched {
        Ok(true) => {
            receipt.input_dispatched = true;
            if cooldown_q {
                receipt.status = AutoParryDecisionStatus::CooldownQSent;
            } else {
                core.mark_dispatched(current_observation, input_now);
                receipt.status = AutoParryDecisionStatus::ParrySent;
            }
        }
        Ok(false) => {
            receipt.status = AutoParryDecisionStatus::InputRejected;
            receipt.error = Some("input down event was not accepted".to_string());
        }
        Err(error) => {
            receipt.status = AutoParryDecisionStatus::InputRejected;
            receipt.error = Some(error);
        }
    }
    receipt
}
