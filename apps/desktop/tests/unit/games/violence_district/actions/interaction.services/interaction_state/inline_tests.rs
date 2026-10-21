use super::*;

#[test]
fn active_flags_survive_hidden_ui_without_inventing_completion() {

    for (name, action) in __flags {

        let active = classify(|key| Ok(Some(key == name))).unwrap();
        assert_eq!(
            merge(Progress::Hidden, Some(active)),
            Progress::Active(Some(action))
        );
        assert_eq!(
            merge(Progress::Active(Some(action)), Some(Progress::Hidden)),
            Progress::Active(Some(action))
        );

    }
    assert_eq!(classify(|_| Ok(None)), Some(Progress::Hidden));
    assert_eq!(
        classify(|name| Ok(Some(name == "action"))),
        Some(Progress::Active(None))
    );
    assert_eq!(
        classify(|name| Ok(Some(matches!(name, "isHealing" | "isRepairing")))),
        Some(Progress::Active(None))
    );
    assert_eq!(
        merge(
            Progress::Active(Some(Action::Repair)),
            Some(Progress::Active(Some(Action::Heal)))
        ),
        Progress::Active(None)
    );
    assert_eq!(
        merge(
            Progress::Active(Some(Action::SelfHeal)),
            Some(Progress::Active(Some(Action::Heal)))
        ),
        Progress::Active(Some(Action::SelfHeal))
    );

}

#[test]
fn malformed_relevant_fields_are_unknown_but_absent_optional_fields_are_valid() {

    assert_eq!(classify(|_| Ok(None)), Some(Progress::Hidden));
    for malformed in std::iter::once("action").chain(__flags.map(|(name, _)| name)) {
        assert_eq!(
            classify(|name| if name == malformed { Err(()) } else { Ok(None) }),
            None,
            "{malformed}"
        );
    }

}
