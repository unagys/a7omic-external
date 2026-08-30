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
    pub hooked: Option<bool>,
    pub carried: Option<bool>,
    pub can_get_healed: Option<bool>,
}

pub(crate) fn detect_state(evidence: ViolenceDistrictStateEvidence) -> ViolenceDistrictPlayerState {
    let (Some(knocked), Some(hooked), Some(carried)) =
        (evidence.knocked, evidence.hooked, evidence.carried)
    else {
        return ViolenceDistrictPlayerState::Unknown;
    };
    if hooked {
        return ViolenceDistrictPlayerState::Hooked;
    }
    if carried {
        return ViolenceDistrictPlayerState::Carried;
    }
    if knocked {
        return ViolenceDistrictPlayerState::Downed;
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
    if evidence.can_get_healed == Some(true) || health < max_health {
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
            hooked: Some(false),
            carried: Some(false),
            can_get_healed: Some(false),
        }
    }

    #[test]
    fn resolves_live_status_signals_in_precedence_order() {
        assert_eq!(detect_state(survivor()), ViolenceDistrictPlayerState::Alive);

        let mut injured = survivor();
        injured.health = Some(60.0);
        assert_eq!(detect_state(injured), ViolenceDistrictPlayerState::Injured);

        let mut downed = survivor();
        downed.health = Some(20.0);
        downed.knocked = Some(true);
        assert_eq!(detect_state(downed), ViolenceDistrictPlayerState::Downed);

        let mut carried = downed;
        carried.carried = Some(true);
        assert_eq!(detect_state(carried), ViolenceDistrictPlayerState::Carried);

        let mut hooked = carried;
        hooked.hooked = Some(true);
        assert_eq!(detect_state(hooked), ViolenceDistrictPlayerState::Hooked);
    }

    #[test]
    fn healing_signal_marks_injured_even_when_health_is_full() {
        let mut evidence = survivor();
        evidence.can_get_healed = Some(true);

        assert_eq!(detect_state(evidence), ViolenceDistrictPlayerState::Injured);
    }

    #[test]
    fn unreadable_or_invalid_evidence_fails_closed() {
        let mut missing_signal = survivor();
        missing_signal.carried = None;
        assert_eq!(
            detect_state(missing_signal),
            ViolenceDistrictPlayerState::Unknown
        );

        let mut downed_with_missing_higher_state = survivor();
        downed_with_missing_higher_state.knocked = Some(true);
        downed_with_missing_higher_state.hooked = None;
        assert_eq!(
            detect_state(downed_with_missing_higher_state),
            ViolenceDistrictPlayerState::Unknown
        );

        let mut invalid_health = survivor();
        invalid_health.health = Some(f32::NAN);
        assert_eq!(
            detect_state(invalid_health),
            ViolenceDistrictPlayerState::Unknown
        );

        let mut dead = survivor();
        dead.health = Some(0.0);
        assert_eq!(detect_state(dead), ViolenceDistrictPlayerState::Unknown);
    }
}
