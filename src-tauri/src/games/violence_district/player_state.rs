#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ViolenceDistrictPlayerState {
    Alive,
    Injured,
    Downed,
    Carried,
    Hooked,
    #[default]
    Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ViolenceDistrictStateEvidence {
    pub health: Option<f32>,
    pub max_health: Option<f32>,
    pub knocked: Option<bool>,
    pub hook_progress_depleting: Option<bool>,
    pub hooked_progress: Option<f64>,
    pub remaining_carry_time: Option<f64>,
}

pub(crate) fn detect_state(evidence: ViolenceDistrictStateEvidence) -> ViolenceDistrictPlayerState {
    if evidence.hook_progress_depleting == Some(true) || positive(evidence.hooked_progress) {
        return ViolenceDistrictPlayerState::Hooked;
    }
    if positive(evidence.remaining_carry_time) {
        return ViolenceDistrictPlayerState::Carried;
    }
    if evidence.knocked == Some(true) {
        return ViolenceDistrictPlayerState::Downed;
    }

    let (Some(false), Some(false), Some(hooked_progress), Some(remaining_carry_time)) = (
        evidence.knocked,
        evidence.hook_progress_depleting,
        evidence.hooked_progress,
        evidence.remaining_carry_time,
    ) else {
        return ViolenceDistrictPlayerState::Unknown;
    };
    if !hooked_progress.is_finite()
        || !remaining_carry_time.is_finite()
        || hooked_progress > 0.0
        || remaining_carry_time > 0.0
    {
        return ViolenceDistrictPlayerState::Unknown;
    }

    let (Some(health), Some(max_health)) = (evidence.health, evidence.max_health) else {
        return ViolenceDistrictPlayerState::Unknown;
    };
    if !health.is_finite()
        || !max_health.is_finite()
        || health <= 0.0
        || max_health <= 0.0
        || health > max_health
    {
        return ViolenceDistrictPlayerState::Unknown;
    }
    if health < max_health {
        return ViolenceDistrictPlayerState::Injured;
    }

    ViolenceDistrictPlayerState::Alive
}

fn positive(value: Option<f64>) -> bool {
    value.is_some_and(|value| value.is_finite() && value > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn survivor() -> ViolenceDistrictStateEvidence {
        ViolenceDistrictStateEvidence {
            health: Some(100.0),
            max_health: Some(100.0),
            knocked: Some(false),
            hook_progress_depleting: Some(false),
            hooked_progress: Some(0.0),
            remaining_carry_time: Some(0.0),
        }
    }

    #[test]
    fn resolves_status_and_health_in_precedence_order() {
        assert_eq!(
            detect_state(survivor()),
            ViolenceDistrictPlayerState::Alive
        );

        let mut injured = survivor();
        injured.health = Some(60.0);
        assert_eq!(detect_state(injured), ViolenceDistrictPlayerState::Injured);

        let mut downed = survivor();
        downed.knocked = Some(true);
        assert_eq!(detect_state(downed), ViolenceDistrictPlayerState::Downed);

        let mut carried_by_timer = downed;
        carried_by_timer.remaining_carry_time = Some(8.5);
        assert_eq!(
            detect_state(carried_by_timer),
            ViolenceDistrictPlayerState::Carried
        );

        let mut hook_progress = carried_by_timer;
        hook_progress.hook_progress_depleting = Some(true);
        assert_eq!(
            detect_state(hook_progress),
            ViolenceDistrictPlayerState::Hooked
        );

        let mut paused_hook = survivor();
        paused_hook.hooked_progress = Some(0.4);
        assert_eq!(
            detect_state(paused_hook),
            ViolenceDistrictPlayerState::Hooked
        );
    }

    #[test]
    fn unreadable_or_invalid_evidence_fails_closed() {
        let mut missing_signal = survivor();
        missing_signal.remaining_carry_time = None;
        assert_eq!(
            detect_state(missing_signal),
            ViolenceDistrictPlayerState::Unknown
        );

        let mut downed_with_missing_higher_state = survivor();
        downed_with_missing_higher_state.knocked = Some(true);
        assert_eq!(
            detect_state(downed_with_missing_higher_state),
            ViolenceDistrictPlayerState::Downed
        );

        let mut carried_with_missing_hook = downed_with_missing_higher_state;
        carried_with_missing_hook.remaining_carry_time = Some(4.0);
        assert_eq!(
            detect_state(carried_with_missing_hook),
            ViolenceDistrictPlayerState::Carried
        );

        let mut invalid_timer = survivor();
        invalid_timer.remaining_carry_time = Some(f64::NAN);
        assert_eq!(
            detect_state(invalid_timer),
            ViolenceDistrictPlayerState::Unknown
        );

        let mut invalid_health = survivor();
        invalid_health.health = Some(f32::NAN);
        assert_eq!(
            detect_state(invalid_health),
            ViolenceDistrictPlayerState::Unknown
        );
    }
}
