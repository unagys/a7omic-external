use super::*;

const __now_ms: u64 = 10_000;

fn candidate(
    name: &str,
    killer: Option<Killer>,
    root: usize,
    source: usize,
    source_kind: TemplateSource,
) -> TemplateMatch {

    TemplateMatch { name: name.to_string(), killer, root, source, source_kind }

}

fn snapshot(killer_templates: TemplateIdentity) -> Snapshot {

    Snapshot {
        source_character: 0x1000,
        source_data_model: 0x2000,
        updated_at_ms: __now_ms,
        killer_templates,
        ..Default::default()
    }

}

fn track(id: u64, playing: bool) -> super::super::animations::AnimationSample {

    super::super::animations::AnimationSample {
        address: 0x3000 + id as usize % 0x1000,
        node: 0x4000,
        animation: 0x5000,
        id,
        playing,
        looped: false,
        time_position: 0.25,
        speed: 1.0,
        named_attack: false,
    }

}

#[test]
fn unclassified_identity_fields_never_say_verified() {

    let mut snapshot = snapshot(TemplateIdentity::default());
    snapshot.killer = Some(Killer::Stalker);

    assert_eq!(
        snapshot.feature_note_at(Killer::Stalker, __now_ms),
        "Waiting for the matching verified live Killer identity"
    );

    snapshot.killer_identity_source = Some(0x6000);
    assert_eq!(
        snapshot.feature_note_at(Killer::Stalker, __now_ms),
        "Waiting for the matching verified live Killer identity"
    );

}

#[test]
fn chase_state_is_separate_from_killer_identity() {

    let snapshot = Snapshot { chased: Some(true), killer: None, ..Default::default() };

    assert_eq!(snapshot.chased, Some(true));
    assert_eq!(snapshot.killer, None);

}

#[test]
fn stalker_and_cure_shared_music_stays_ambiguous() {

    let identity = classify_template_matches(
        TemplateCoverage::Complete,
        vec![
            candidate(
                "Stalker",
                Some(Killer::Stalker),
                0x1000,
                0x1000,
                TemplateSource::Root,
            ),
            candidate(
                "Cure",
                Some(Killer::Cure),
                0x2000,
                0x2000,
                TemplateSource::Root,
            ),
        ],
    );
    let snapshot = snapshot(identity);

    assert_eq!(snapshot.killer, None);
    assert_eq!(snapshot.killer_identity_source, None);
    assert_eq!(
        snapshot.feature_note_at(Killer::Stalker, __now_ms),
        "Template music matches multiple Killer candidates; live identity remains unverified"
    );
    assert_eq!(
        snapshot.feature_note_at(Killer::Cure, __now_ms),
        "Template music matches multiple Killer candidates; live identity remains unverified"
    );

}

#[test]
fn an_outside_killer_collision_blocks_selected_subtype_uniqueness() {

    let identity = classify_template_matches(
        TemplateCoverage::Complete,
        vec![
            candidate(
                "Stalker",
                Some(Killer::Stalker),
                0x1000,
                0x1000,
                TemplateSource::Root,
            ),
            candidate("Abysswalker", None, 0x2000, 0x2000, TemplateSource::Root),
        ],
    );
    let snapshot = snapshot(identity);

    assert_eq!(snapshot.killer, None);
    assert_eq!(snapshot.killer_templates.candidate_count(), 2);
    assert_eq!(
        snapshot.feature_note_at(Killer::Stalker, __now_ms),
        "Template music matches multiple Killer candidates; live identity remains unverified"
    );

}

#[test]
fn incomplete_coverage_never_promotes_a_single_readable_match() {

    let identity = classify_template_matches(
        TemplateCoverage::Incomplete,
        vec![candidate(
            "Hidden",
            Some(Killer::Hidden),
            0x1000,
            0x1000,
            TemplateSource::Root,
        )],
    );
    let snapshot = snapshot(identity);

    assert_eq!(snapshot.killer, None);
    assert_eq!(
        snapshot.feature_note_at(Killer::Hidden, __now_ms),
        "Template music may match this Killer, but template coverage and live identity are incomplete"
    );

}

#[test]
fn root_and_model_matches_are_one_template_candidate() {

    let identity = classify_template_matches(
        TemplateCoverage::Complete,
        vec![
            candidate(
                "Hidden",
                Some(Killer::Hidden),
                0x1000,
                0x1000,
                TemplateSource::Root,
            ),
            candidate(
                "Hidden",
                Some(Killer::Hidden),
                0x1000,
                0x1100,
                TemplateSource::Model,
            ),
        ],
    );
    let snapshot = snapshot(identity);

    assert_eq!(snapshot.killer_templates.matches.len(), 2);
    assert_eq!(snapshot.killer_templates.candidate_count(), 1);
    assert_eq!(
        snapshot.feature_note_at(Killer::Hidden, __now_ms),
        "Template music matches this Killer, but it is not bound to the live character identity"
    );

}

#[test]
fn a_valid_nonmatching_template_music_keeps_coverage_complete() {

    assert_eq!(compare_music(true, Some(200.0), Some(100.0)), Ok(None));

    let identity = classify_template_matches(TemplateCoverage::Complete, Vec::new());
    assert_eq!(identity.coverage, TemplateCoverage::Complete);
    assert!(identity.matches.is_empty());

}

#[test]
fn a_respawn_cannot_turn_reused_template_music_into_live_identity() {

    let templates = classify_template_matches(
        TemplateCoverage::Complete,
        vec![candidate(
            "Stalker",
            Some(Killer::Stalker),
            0x1000,
            0x1000,
            TemplateSource::Root,
        )],
    );
    let before = snapshot(templates.clone());
    let after = Snapshot { source_character: 0x7000, ..snapshot(templates) };

    assert_eq!(before.killer, None);
    assert_eq!(after.killer, None);
    assert_eq!(before.killer_identity_source, None);
    assert_eq!(after.killer_identity_source, None);

}

#[test]
fn hidden_animation_observation_keeps_only_current_playing_literal_assets() {

    let tracks = [
        track(__hidden_m2, true),
        track(__hidden_lunge_hold, false),
        track(__hidden_attack, true),
        track(123, true),
    ];
    let observations = observe_hidden(&tracks, 0x1000, __now_ms);

    assert_eq!(observations.len(), 2);
    assert_eq!(observations[0].asset, HiddenAsset::HiddenM2);
    assert_eq!(observations[0].source_character, 0x1000);
    assert_eq!(observations[0].observed_at_ms, __now_ms);
    assert_eq!(observations[1].asset, HiddenAsset::HiddenAttack);

}

#[test]
fn hidden_asset_status_never_claims_a_phase_or_subtype() {

    let mut snapshot = snapshot(TemplateIdentity::default());
    snapshot.hidden_animations =
        Some(observe_hidden(&[track(__hidden_lunge_hold, true)], snapshot.source_character, __now_ms));

    assert_eq!(snapshot.killer, None);
    assert_eq!(
        snapshot.feature_note_at(Killer::Hidden, __now_ms),
        "Observed Hiddenlungehold on the local character; Mark/Leap phase and Killer identity remain unverified"
    );

}

#[test]
fn stale_future_or_previous_character_animation_is_not_reported_as_current() {

    let mut snapshot = snapshot(TemplateIdentity::default());
    snapshot.hidden_animations = Some(observe_hidden(&[track(__hidden_attack, true)], 0x9000, __now_ms));
    assert_eq!(
        snapshot.feature_note_at(Killer::Hidden, __now_ms),
        "Waiting for the matching verified live Killer identity"
    );

    snapshot.hidden_animations =
        Some(observe_hidden(&[track(__hidden_attack, true)], snapshot.source_character, __now_ms));
    assert_eq!(
        snapshot.feature_note_at(Killer::Hidden, __now_ms + __snapshot_max_age_ms + 1),
        "Waiting for a current live Killer identity observation"
    );
    assert_eq!(
        snapshot.feature_note_at(Killer::Hidden, __now_ms - 1),
        "Waiting for a current live Killer identity observation"
    );

}
