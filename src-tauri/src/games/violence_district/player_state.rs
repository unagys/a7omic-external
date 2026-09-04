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
    pub is_carried: Option<bool>,
    pub is_hooked: Option<bool>,
    pub hook_progress_depleting: Option<bool>,
}

pub(crate) fn detect_state(evidence: ViolenceDistrictStateEvidence) -> ViolenceDistrictPlayerState {
    if evidence.is_hooked == Some(true) || evidence.hook_progress_depleting == Some(true) {
        return ViolenceDistrictPlayerState::Hooked;
    }
    if evidence.is_carried == Some(true) {
        return ViolenceDistrictPlayerState::Carried;
    }
    if evidence.knocked == Some(true) {
        return ViolenceDistrictPlayerState::Downed;
    }

    if evidence.knocked.is_none()
        && evidence.is_carried.is_none()
        && evidence.is_hooked.is_none()
        && evidence.hook_progress_depleting.is_none()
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

#[cfg(test)]
mod tests {
    use super::*;

    fn survivor() -> ViolenceDistrictStateEvidence {
        ViolenceDistrictStateEvidence {
            health: Some(100.0),
            max_health: Some(100.0),
            knocked: Some(false),
            is_carried: Some(false),
            is_hooked: Some(false),
            hook_progress_depleting: Some(false),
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
        carried_by_timer.is_carried = Some(true);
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
        paused_hook.is_hooked = Some(true);
        assert_eq!(
            detect_state(paused_hook),
            ViolenceDistrictPlayerState::Hooked
        );
    }

    #[test]
    fn unreadable_or_invalid_evidence_fails_closed() {
        let mut missing_signal = survivor();
        missing_signal.knocked = None;
        missing_signal.is_carried = None;
        missing_signal.is_hooked = None;
        missing_signal.hook_progress_depleting = None;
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
        carried_with_missing_hook.is_carried = Some(true);
        assert_eq!(
            detect_state(carried_with_missing_hook),
            ViolenceDistrictPlayerState::Carried
        );

        let mut invalid_health = survivor();
        invalid_health.health = Some(f32::NAN);
        assert_eq!(
            detect_state(invalid_health),
            ViolenceDistrictPlayerState::Unknown
        );
    }
}
