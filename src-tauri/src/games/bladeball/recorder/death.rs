use super::*;

pub(super) fn remember_event(active: &mut ActiveRecording, event: InputEvent, at_ms: u64) {
    active.recent_events.push_back(event);
    let keep_after = at_ms.saturating_sub(__DEATH_CONTEXT_MS + 1_000);
    while active
        .recent_events
        .front()
        .is_some_and(|event| event.at_ms < keep_after)
    {
        active.recent_events.pop_front();
    }
}

pub(super) fn write_death_report(
    active: &mut ActiveRecording,
    death_at_ms: u64,
    confirmed_at_ms: u64,
) -> Result<(), String> {
    let context_start_ms = death_at_ms.saturating_sub(__DEATH_CONTEXT_MS);
    let samples = active
        .samples
        .iter()
        .filter(|sample| sample.at_ms >= context_start_ms)
        .cloned()
        .collect::<Vec<_>>();
    let inputs = active
        .recent_events
        .iter()
        .filter(|event| event.at_ms >= context_start_ms && event.at_ms <= death_at_ms)
        .cloned()
        .collect::<Vec<_>>();
    let trigger = active
        .samples
        .iter()
        .find(|sample| sample.at_ms >= death_at_ms)
        .cloned()
        .ok_or_else(|| "death report has no trigger sample".to_string())?;
    let last_alive = samples
        .iter()
        .rev()
        .find(|sample| sample.ball.local_alive)
        .cloned();
    let last_parry_at = inputs
        .iter()
        .rev()
        .find(|event| {
            event.down
                && (event.action == "parry"
                    || event.action == "primary_action"
                    || event.action.starts_with("auto_parry:")
                    || event.action.starts_with("auto_clash:"))
        })
        .map(|event| event.at_ms);
    let last_parry_ms_ago = last_parry_at.map(|parry| death_at_ms.saturating_sub(parry));
    let (classification, explanation) = classify_death(last_alive.as_ref(), last_parry_ms_ago);
    active.death_count += 1;
    let report = DeathReport {
        death_id: active.death_count,
        at_ms: death_at_ms,
        confirmed_at_ms,
        classification,
        explanation,
        last_alive_at_ms: last_alive.as_ref().map(|sample| sample.at_ms),
        last_parry_ms_ago,
        context_start_ms,
        trigger,
        samples,
        inputs,
    };
    write_row(&mut active.death_writer, &report, &mut active.bytes_written)?;
    active.writer.flush().map_err(|error| error.to_string())?;
    active
        .death_writer
        .flush()
        .map_err(|error| error.to_string())
}

pub(super) fn classify_death(
    last_alive: Option<&RecorderSample>,
    last_parry_ms_ago: Option<u64>,
) -> (String, String) {
    let Some(sample) = last_alive else {
        return (
            "missing_alive_context".to_string(),
            "No valid alive sample was available immediately before the death transition."
                .to_string(),
        );
    };
    let ball = &sample.ball;
    let classification = if !sample.focused {
        "roblox_not_focused"
    } else if !ball.real_ball {
        "ball_state_unavailable"
    } else if !ball.local_target {
        "target_changed_before_death"
    } else if matches!(ball.decision.as_str(), "input_blocked") {
        "parry_input_blocked"
    } else if matches!(
        ball.decision.as_str(),
        "input_error" | "clash_input_error" | "input_failed_generation"
    ) {
        "parry_input_failed"
    } else if ball.decision == "triggerbot_override" {
        "feature_conflict"
    } else if last_parry_ms_ago.is_none_or(|age| age > 500) {
        "no_parry_before_impact"
    } else if matches!(
        ball.decision.as_str(),
        "tracking" | "collecting_motion" | "curve_hold" | "invalid_trajectory"
    ) {
        "predictor_waited_past_impact"
    } else if matches!(
        ball.decision.as_str(),
        "fired"
            | "input_unconfirmed"
            | "input_retry_ready"
            | "input_retry_fired"
            | "input_retry_exhausted"
            | "input_acknowledged"
            | "clash_spam"
            | "clash_wait"
    ) {
        "parry_sent_but_not_accepted"
    } else {
        "targeted_ball_reached_player"
    };
    let explanation = format!(
        "Heuristic classification from the final alive sample: decision={}, acknowledgement={}, retry_count={}, target_local={}, distance={:?}, derived_speed={:?}, reported_speed={:?}, closing_speed={:?}, tti_ms={:?}, required_lead_ms={:?}, preferred_lead_ms={:?}, context_cushion_ms={:?}, timing_pressure={:?}, timing_reason={}, stationary_fallback={}, phase={}, generation={}, action_sequence={:?}, input_result={:?}, last_parry_ms_ago={:?}.",
        ball.decision,
        ball.input_ack_state,
        ball.input_retry_count,
        ball.local_target,
        ball.distance,
        ball.derived_speed,
        ball.speed,
        ball.closing_speed,
        ball.conservative_tti_ms,
        ball.required_lead_ms,
        ball.preferred_lead_ms,
        ball.context_cushion_ms,
        ball.timing_pressure,
        ball.timing_reason,
        ball.stationary_fallback,
        ball.pass_phase,
        ball.pass_generation,
        ball.action_sequence,
        ball.last_input_result,
        last_parry_ms_ago,
    );
    (classification.to_string(), explanation)
}
