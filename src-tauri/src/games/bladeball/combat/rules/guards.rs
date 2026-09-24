pub(crate) fn auto_parry_guard(
    ball: &BallTelemetryDto,
    guards: AutoParryGuards,
) -> Option<(&'static str, bool)> {
    if guards.singularity_check && ball.singularity_active {
        Some(("singularity_hold", false))
    } else if ball.slashes_fury_active {
        Some(("slashes_fury_hold", false))
    } else if ball.ability_takeover_active {
        Some(("ability_takeover_hold", false))
    } else if guards.bounty_detection && ball.bounty_active {
        Some(("bounty_hold", false))
    } else if guards.aerodynamic_slash_detection && ball.aerodynamic_slash_active {
        Some(("aerodynamic_slash_hold", false))
    } else if guards.telekinesis_detection && ball.telekinesis_active {
        Some(("telekinesis_hold", false))
    } else if guards.freeze_detection && ball.freeze_active {
        Some(("freeze_hold", false))
    } else if guards.martyrdom_detection && ball.martyrdom_active {
        Some(("martyrdom_hold", false))
    } else if guards.anti_phantom && ball.phantom_active {
        Some(("phantom_hold", false))
    } else {
        None
    }
}

pub(crate) fn automatic_target_guard(ball: &BallTelemetryDto) -> Option<&'static str> {
    if !ball.real_ball {
        Some("no_real_ball")
    } else if !ball.local_target {
        Some("wrong_target")
    } else if !ball.snapshot_consistent {
        Some("replication_transition")
    } else {
        None
    }
}

pub(crate) fn auto_parry_target_guard(ball: &BallTelemetryDto) -> Option<&'static str> {
    if !ball.real_ball {
        Some("no_real_ball")
    } else if !ball.local_target && !ball.predictive_return {
        Some("wrong_target")
    } else if !ball.snapshot_consistent {
        Some("replication_transition")
    } else {
        None
    }
}

pub(crate) fn trigger_guard(
    ball: &BallTelemetryDto,
    guards: TriggerbotGuards,
) -> Option<&'static str> {
    if guards.singularity_detection && ball.singularity_active {
        Some("singularity")
    } else if ball.slashes_fury_active {
        Some("slashes_fury")
    } else if ball.ability_takeover_active {
        Some("ability_takeover")
    } else {
        None
    }
}

pub(crate) fn auto_spam_guard(
    ball: &BallTelemetryDto,
    guards: AutoSpamGuards,
) -> Option<&'static str> {
    if guards.singularity_check && ball.singularity_active {
        Some("singularity")
    } else if ball.slashes_fury_active {
        Some("slashes_fury")
    } else if ball.ability_takeover_active {
        Some("ability_takeover")
    } else if guards.pulse_detection && ball.pulse_active {
        Some("pulse")
    } else {
        None
    }
}

pub(crate) fn active_special_signal(ball: &BallTelemetryDto) -> Option<&'static str> {
    if ball.singularity_active {
        Some("singularity")
    } else if ball.slashes_fury_active {
        Some("slashes_fury")
    } else if ball.ability_takeover_active {
        Some("ability_takeover")
    } else if ball.bounty_active {
        Some("bounty")
    } else if ball.aerodynamic_slash_active {
        Some("aerodynamic_slash")
    } else if ball.telekinesis_active {
        Some("telekinesis")
    } else if ball.freeze_active {
        Some("freeze")
    } else if ball.martyrdom_active {
        Some("martyrdom")
    } else if ball.phantom_active {
        Some("phantom")
    } else if ball.pulse_active {
        Some("pulse")
    } else {
        None
    }
}

pub(crate) fn auto_spam_can_own(
    auto_parry_active: bool,
    allow_predictive_return: bool,
    ball: &BallTelemetryDto,
) -> bool {
    auto_spam_can_own_with_cooldown(auto_parry_active, allow_predictive_return, false, ball)
}

pub(crate) fn auto_spam_can_own_with_cooldown(
    auto_parry_active: bool,
    allow_predictive_return: bool,
    allow_cooldown_return: bool,
    ball: &BallTelemetryDto,
) -> bool {
    let target_blocked = if allow_predictive_return {
        auto_parry_target_guard(ball).is_some()
    } else {
        automatic_target_guard(ball).is_some()
    };
    if target_blocked || !ball.local_alive || (ball.block_cooldown_active && !allow_cooldown_return)
    {
        return false;
    }
    if !auto_parry_active {
        return true;
    }
    matches!(ball.pass_phase.as_str(), "armed" | "committed")
        && ball
            .closing_speed
            .is_some_and(|speed| speed.is_finite() && speed > 5.0)
}

#[cfg(test)]
mod ability_takeover_tests {
    use super::*;

    #[test]
    fn ability_takeover_blocks_every_automatic_parry_owner() {
        let ball = BallTelemetryDto {
            ability_takeover_active: true,
            ..Default::default()
        };

        assert_eq!(
            auto_parry_guard(&ball, AutoParryGuards::default()),
            Some(("ability_takeover_hold", false))
        );
        assert_eq!(
            trigger_guard(&ball, TriggerbotGuards::default()),
            Some("ability_takeover")
        );
        assert_eq!(
            auto_spam_guard(&ball, AutoSpamGuards::default()),
            Some("ability_takeover")
        );
        assert_eq!(active_special_signal(&ball), Some("ability_takeover"));
    }
}

#[cfg(test)]
pub(crate) fn post_parry_spam_ready(
    auto_parry_active: bool,
    ball: &BallTelemetryDto,
    rescue: ClashRescue,
    contact_rescue: bool,
    now: Instant,
) -> bool {
    post_parry_spam_ready_with_tuning(
        auto_parry_active,
        ball,
        rescue,
        contact_rescue,
        now,
        &AutoSpamTuningSettings::default(),
    )
}

pub(crate) fn post_parry_spam_ready_with_tuning(
    auto_parry_active: bool,
    ball: &BallTelemetryDto,
    rescue: ClashRescue,
    contact_rescue: bool,
    now: Instant,
    tuning: &AutoSpamTuningSettings,
) -> bool {
    if !auto_parry_active {
        return true;
    }
    if rescue.generation == Some(ball.pass_generation) && !ball.local_target {
        return false;
    }
    if rescue.generation == Some(ball.pass_generation) && !rescue.seeded {
        return false;
    }
    if !ball.local_target || ball.pass_phase != "committed" {
        return true;
    }
    if rescue.generation != Some(ball.pass_generation) {
        return false;
    }
    let grace = if contact_rescue {
        Duration::from_millis(u64::from(tuning.contact_rescue_grace_ms))
    } else {
        Duration::from_millis(u64::from(tuning.post_parry_grace_ms))
    };
    rescue
        .action_at
        .and_then(|action_at| now.checked_duration_since(action_at))
        .is_some_and(|elapsed| elapsed >= grace)
}

pub(crate) fn external_auto_spam_rps(requested: u16) -> u16 {
    requested
}

pub(crate) fn same_generation_spam_blocked(rescue: ClashRescue, generation: u64) -> bool {
    rescue.generation == Some(generation)
}

pub(crate) fn triggerbot_can_override_auto_parry(
    trigger_fire: bool,
    triggerbot_active: bool,
    override_enabled: bool,
) -> bool {
    trigger_fire && triggerbot_active && override_enabled
}

pub(crate) fn auto_spam_yields_to_cooldown_rescue(
    external2_mode: bool,
    auto_parry_ready: bool,
    ball: &BallTelemetryDto,
) -> bool {
    external2_mode
        && auto_parry_ready
        && ball.block_cooldown_active
        && ball.cooldown_rescue_available
}

pub(crate) fn choose_owner(
    manual_spam: bool,
    auto_spam: bool,
    ability_triggerbot: bool,
    triggerbot: bool,
    kill_pre_parry: bool,
    auto_parry: bool,
) -> CombatOwner {
    if manual_spam {
        CombatOwner::ManualSpam
    } else if auto_spam {
        CombatOwner::AutoSpam
    } else if ability_triggerbot {
        CombatOwner::AbilityTriggerbot
    } else if triggerbot {
        CombatOwner::Triggerbot
    } else if kill_pre_parry {
        CombatOwner::KillPreParry
    } else if auto_parry {
        CombatOwner::AutoParry
    } else {
        CombatOwner::None
    }
}

pub(crate) fn input_mode(external2_mode: bool) -> InputMode {
    if external2_mode {
        InputMode::External2
    } else {
        InputMode::Normal
    }
}

pub(crate) fn ability_trigger_input() -> (ParryType, u16) {
    (ParryType::Keyboard, 0x51)
}

pub(crate) fn detector_state(ball: &BallTelemetryDto, input_backoff: bool) -> &'static str {
    if input_backoff {
        "input_backoff"
    } else if !ball.local_alive {
        "local_inactive"
    } else if !ball.real_ball {
        "no_ball"
    } else if !ball.snapshot_consistent {
        "replication_transition"
    } else if ball.clash_ready {
        "clash_confirmed"
    } else if ball.local_target {
        "local_target"
    } else {
        "tracking"
    }
}

pub(crate) fn format_single(receipt: InputReceipt) -> String {
    format!(
        "sent {}/{}{}",
        receipt.sent,
        receipt.requested,
        if receipt.partial { " partial" } else { "" }
    )
}

pub(crate) fn format_spam(receipt: SpamReceipt) -> String {
    if receipt.requested_events == 1 && receipt.sent_events == 1 {
        return format!(
            "batch {} started {}/{} pulses (down sent; release scheduled) in {:.2} ms",
            receipt.sequence,
            receipt.completed_pulses,
            receipt.requested_pulses,
            receipt.dispatch_ms,
        );
    }
    format!(
        "batch {} sent {}/{} pulses ({}/{} events) in {:.2} ms{}",
        receipt.sequence,
        receipt.completed_pulses,
        receipt.requested_pulses,
        receipt.sent_events,
        receipt.requested_events,
        receipt.dispatch_ms,
        if receipt.emergency_release {
            " emergency release"
        } else {
            ""
        }
    )
}

pub(crate) fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
use super::*;
