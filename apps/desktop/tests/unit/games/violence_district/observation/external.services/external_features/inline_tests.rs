use super::*;

#[test]
fn all_features_are_off_by_default() {

    let features = Features::default();
    let state = features.state(Config::default());

    assert_eq!(state.chase_assist, "Off");
    assert_eq!(state.stalker_assist, "Off");
    assert_eq!(state.cure_predictor, "Off");
    assert_eq!(state.hidden_assist, "Off");
    assert_eq!(state.ability_hazard_esp, "Off");
    assert_eq!(state.round_status, "Off");

}

#[test]
fn round_overlay_rejects_expired_future_or_missing_identity() {

    let mut features = Features::default();
    features.mechanic = super::super::mechanic_observer::Snapshot {
        source_character: 10,
        source_data_model: 20,
        updated_at_ms: 1_000,
        round: Some(super::super::action_prompt::round::Round { generators: Some(5), seconds: Some(552) }),
        ..Default::default()
    };
    assert_eq!(
        features.round_label(1_100).as_deref(),
        Some("Generators 5 · 09:12")
    );
    assert_eq!(features.round_label(1_101), None);
    assert_eq!(features.round_label(999), None);
    features.mechanic.source_character = 0;
    assert_eq!(features.round_label(1_000), None);
    features.clear();
    assert_eq!(features.round_label(1_000), None);

}

#[test]
fn identity_without_a_current_source_never_becomes_ability_activation() {

    let features = Features {
        mechanic: super::super::mechanic_observer::Snapshot {
            killer: Some(super::super::mechanic_observer::Killer::Stalker),
            ..Default::default()
        },
        ..Default::default()
    };
    let state = features.state(Config { stalker: true, cure: true, ..Default::default() });

    assert_eq!(
        state.stalker_assist,
        "Waiting for a current live Killer identity observation"
    );
    assert_eq!(
        state.cure_predictor,
        "Waiting for a current live Killer identity observation"
    );

}

#[test]
fn hazard_esp_reports_the_missing_schema_instead_of_relabeling_names() {

    let features = Features::default();
    let state = features.state(Config { ability_hazard: true, ..Default::default() });

    assert_eq!(
        state.ability_hazard_esp,
        "Waiting for a current observed hazard model"
    );

}

#[test]
fn external_observation_uses_fresh_roster_cadence_without_claiming_input() {

    let runtime = super::super::Runtime::default();
    let mut settings = crate::settings::AppSettings::default();
    settings.violence_district.external.chase_assist = true;

    let demand = super::super::game_demand(&runtime, &settings);

    assert!(demand.full_skeleton);
    assert!(demand.full_rate_control);
    assert!(!demand.input_busy);
    assert!(!demand.camera_busy);

}

#[test]
fn dormant_external_toggles_do_not_request_full_rate_player_work() {

    let runtime = super::super::Runtime::default();
    let mut settings = crate::settings::AppSettings::default();
    settings.violence_district.external.stalker_assist = true;
    settings.violence_district.external.cure_predictor = true;
    settings.violence_district.external.hidden_assist = true;

    let demand = super::super::game_demand(&runtime, &settings);

    assert!(!demand.full_skeleton);
    assert!(!demand.full_rate_control);
    assert!(!demand.input_busy);
    assert!(!demand.camera_busy);

}

#[test]
fn observed_hazard_models_request_full_rate_presentation_without_input_or_skeleton_work() {

    let runtime = super::super::Runtime::default();
    let mut settings = crate::settings::AppSettings::default();
    settings.violence_district.external.ability_hazard_esp = true;

    let demand = super::super::game_demand(&runtime, &settings);

    assert!(!demand.full_skeleton);
    assert!(demand.full_rate_control);
    assert!(!demand.input_busy);
    assert!(!demand.camera_busy);

}

#[test]
fn clearing_chase_cancels_but_keeps_the_worker_for_reuse() {

    let mut features = Features {
        chase_worker: Some(super::super::chase_assist::Worker::spawn().expect("chase worker")),
        chase_request: 7,
        chase_source: Some((1, 2, 3, 4, 5, 6, Instant::now())),
        ..Default::default()
    };

    features.clear_chase();

    assert!(features.chase_worker.is_some());
    assert_eq!(features.chase_request, 0);
    assert_eq!(features.chase_source, None);

}

#[test]
fn a_completed_route_reaches_presentation_after_a_new_motion_publication() {

    let source = super::super::chase_assist::tests::request(false);
    let mut features = Features {
        mechanic: super::super::mechanic_observer::Snapshot {
            source_data_model: source.source_data_model,
            source_character: source.local.character_address,
            chased: Some(true),
            updated_at_ms: source.now_ms,
            support: source.support,
            ..Default::default()
        },
        chase_worker: Some(super::super::chase_assist::Worker::completed_for_test(source.clone())),
        ..Default::default()
    };
    let mut current = source.clone();
    current.roster.sequence += 1;
    current.roster.updated_at_ms += 1;
    for player in Arc::make_mut(&mut current.roster.players) {

        player.sequence = current.roster.sequence;
        player.updated_at_ms = current.roster.updated_at_ms;

    }
    Arc::make_mut(&mut current.local).sequence += 1;
    current.world.sequence += 1;
    current.world.updated_at_ms += 1;
    current.world.entities = Arc::from(current.world.entities.to_vec());
    let now_ms = source.now_ms + 1;
    features.update_chase(
        true,
        Some(Arc::clone(&current.local)),
        &current.roster,
        Some(&current.world),
        Arc::clone(&current.depth),
        Some(current.depth_observed_at),
        now_ms,
    );
    let recommendation = features
        .chase(&current.local, &current.roster, &current.world, &current.depth, now_ms)
        .expect("completed route survived the newer request");
    assert_eq!(recommendation.key.address, 40);
    assert_eq!(recommendation.captured_at_ms, source.now_ms);
    let mut frame = crate::shared::frame::RenderFrame::default();
    super::super::external_render::chase(
        &mut frame,
        &recommendation,
        &current.local,
        Some(true),
        source.source_data_model,
        crate::shared::shared_math::Mat4 {
            data: [0.1, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 0.0, 1.0],
        },
        crate::process::WindowBounds { x: 0, y: 0, width: 100, height: 100 },
        now_ms,
    );
    assert_eq!(frame.commands.len(), 3);
    assert!(
        features
            .chase(
                &current.local,
                &current.roster,
                &current.world,
                &current.depth,
                source.now_ms + 101
            )
            .is_none()
    );
    features.update_chase(
        false,
        Some(Arc::clone(&current.local)),
        &current.roster,
        Some(&current.world),
        Arc::clone(&current.depth),
        Some(current.depth_observed_at),
        now_ms,
    );
    assert!(features.chase.is_none());
    assert!(features.chase_evidence.is_none());

}

#[test]
fn chase_requires_current_source_geometry_even_when_filtered_meshes_remain_cached() {

    let source = super::super::chase_assist::tests::request(false);
    let mut features = Features {
        mechanic: super::super::mechanic_observer::Snapshot {
            source_data_model: source.source_data_model,
            source_character: source.local.character_address,
            chased: Some(true),
            updated_at_ms: source.now_ms,
            support: source.support,
            ..Default::default()
        },
        ..Default::default()
    };
    for observed_at in [None, Some(Instant::now() - std::time::Duration::from_millis(751))] {

        features.chase_worker = Some(super::super::chase_assist::Worker::completed_for_test(source.clone()));
        features.update_chase(
            true,
            Some(Arc::clone(&source.local)),
            &source.roster,
            Some(&source.world),
            Arc::clone(&source.depth),
            observed_at,
            source.now_ms,
        );
        assert!(features.chase.is_none());
        assert_eq!(
            features.chase_unavailable,
            Some(super::super::chase_assist::Unavailable::RouteGeometry)
        );
        assert!(features.chase_worker.as_ref().unwrap().take().is_none());

    }

}
