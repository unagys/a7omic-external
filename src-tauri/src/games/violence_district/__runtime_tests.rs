use super::*;

fn target_view(runtime: &mut Runtime, host: &Host) {
    runtime.target_view = Some((host.source.clone(), Instant::now()));
}

#[test]
fn input_pause_releases_the_owned_action_without_reads_or_resetting_the_world() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.combat.auto_attack = false;
    settings.violence_district.combat.lunge_assist = true;
    Arc::make_mut(&mut host.source.roster.players)[0]
        .position
        .as_mut()
        .unwrap()
        .z = -14.0;
    tick(&mut runtime, &mut host, &settings, true);
    assert_eq!(host.holds, [(1, 0x01)]);
    runtime.latest_world = Some(crate::services::world::WorldSnapshot::default());
    let last_attack = Instant::now();
    runtime.last_attack = Some(last_attack);
    settings.violence_district.combat.auto_attack = true;
    settings.violence_district.world.auto_skill_check = true;
    let reads = host.reader_calls.get();
    let depth = host.depth_requests;

    runtime
        .pause_input(&mut host, &settings, Instant::now())
        .unwrap();

    assert_eq!(host.released, [1]);
    assert!(!runtime.actions.busy());
    assert!(runtime.latest_world.is_some());
    assert!(runtime.target_view.is_none());
    assert_eq!(runtime.last_attack, Some(last_attack));
    assert_eq!(host.reader_calls.get(), reads);
    assert_eq!(host.depth_requests, depth);
    assert!(host.clicks.is_empty());
    assert!(runtime.action_note().unwrap().contains("Actions: Paused:"));
    assert!(
        runtime
            .action_note()
            .unwrap()
            .contains("Skill check: Paused:")
    );
}

#[test]
fn failed_window_pause_retains_action_ownership_for_the_existing_recovery_path() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.combat.auto_attack = false;
    settings.violence_district.combat.lunge_assist = true;
    Arc::make_mut(&mut host.source.roster.players)[0]
        .position
        .as_mut()
        .unwrap()
        .z = -14.0;
    tick(&mut runtime, &mut host, &settings, true);
    host.fail_release = true;

    let error = runtime
        .pause_input(&mut host, &settings, Instant::now())
        .unwrap_err();
    assert!(error.contains("release failed"));
    assert!(runtime.actions.busy());
    assert!(runtime.input_pending);
    assert!(host.released.is_empty());

    host.fail_release = false;
    settings.violence_district.combat.lunge_assist = false;
    settings.violence_district.combat.auto_attack = true;
    Arc::make_mut(&mut host.source.roster.players)[0]
        .position
        .as_mut()
        .unwrap()
        .z = -6.0;
    target_view(&mut runtime, &host);
    runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap();
    assert!(!runtime.actions.busy());
    assert!(!runtime.input_pending);
    assert_eq!(host.released, [1]);
    assert!(
        host.clicks.is_empty(),
        "recovery cannot submit an attack in the same pass"
    );
}

#[test]
fn independent_observer_failures_do_not_skip_later_features_or_their_notes() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
    local.team_name = Some("Survivors".into());
    local.equipped_tool = Some("Parrying Dagger".into());
    Arc::make_mut(&mut host.source.roster.players)[0].team_name = Some("Killer".into());
    settings.violence_district.combat.auto_parry = true;
    settings.violence_district.world.auto_self_heal = true;
    settings.violence_district.world.auto_heal_skill_check = true;
    settings.violence_district.visuals.generators = true;
    target_view(&mut runtime, &host);

    runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap();

    assert_eq!(host.reader_calls.get(), 3);
    assert_eq!(host.depth_requests, 1);
    assert!(host.clicks.is_empty());
    assert!(host.holds.is_empty());
    let note = runtime.action_note().unwrap();
    for label in ["Parry", "Actions", "Skill check"] {
        assert!(note.contains(&format!(
            "{label}: Observer unavailable: no process reader in this fixture"
        )));
    }
    assert!(note.contains("Attack: Killer only"));
}

#[test]
fn an_action_observer_failure_does_not_block_an_independent_attack() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.world.auto_self_heal = true;
    settings.violence_district.visuals.generators = true;
    target_view(&mut runtime, &host);

    runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap();

    assert_eq!(host.clicks, [15]);
    assert_eq!(host.depth_requests, 1);
    let note = runtime.action_note().unwrap();
    assert!(note.contains("Actions: Observer unavailable:"));
    assert!(note.contains("Attack: Click submitted; hit result is unconfirmed"));
}

#[test]
fn failed_owned_release_blocks_later_input_but_keeps_cleanup_and_visuals_running() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.combat.auto_attack = false;
    settings.violence_district.combat.lunge_assist = true;
    Arc::make_mut(&mut host.source.roster.players)[0]
        .position
        .as_mut()
        .unwrap()
        .z = -14.0;
    tick(&mut runtime, &mut host, &settings, true);
    assert_eq!(host.holds, [(1, 0x01)]);

    settings.violence_district.combat.auto_attack = true;
    settings.violence_district.world.auto_skill_check = true;
    settings.violence_district.visuals.generators = true;
    Arc::make_mut(&mut host.source.roster.players)[0]
        .position
        .as_mut()
        .unwrap()
        .z = -6.0;
    host.fail_release = true;
    target_view(&mut runtime, &host);
    for attempts in 1..=2 {
        let error = runtime
            .update_modifiers(&mut host, &settings, true, Instant::now())
            .unwrap_err();
        assert!(error.starts_with(if attempts == 1 {
            "Actions input failed:"
        } else {
            "Input recovery failed:"
        }));
        assert!(error.contains("release failed"));
        assert_eq!(host.release_attempts.len(), attempts);
        assert_eq!(host.depth_requests, attempts);
        assert_eq!(
            host.reader_calls.get(),
            attempts,
            "skill checks must not request new input after release failure"
        );
        assert!(runtime.actions.busy());
        assert!(host.released.is_empty());
        assert!(host.clicks.is_empty());
        let note = runtime.action_note().unwrap();
        assert!(note.contains("Actions: Input failed:"));
        assert!(note.contains("Skill check: Paused:"));
    }

    host.fail_release = false;
    settings.violence_district.combat.lunge_assist = false;
    settings.violence_district.world.auto_skill_check = false;
    target_view(&mut runtime, &host);
    runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap();
    assert!(!runtime.actions.busy());
    assert_eq!(host.released, [1]);
    assert!(
        host.clicks.is_empty(),
        "the recovery pass must not dispatch input"
    );
    assert!(!runtime.action_note().unwrap().contains("Input failed:"));
    assert!(!runtime.input_pending);
    target_view(&mut runtime, &host);
    runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap();
    assert_eq!(host.clicks, [15]);
}

#[test]
fn an_observer_failure_releases_an_existing_hold_before_other_input() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.combat.auto_attack = false;
    settings.violence_district.combat.lunge_assist = true;
    Arc::make_mut(&mut host.source.roster.players)[0]
        .position
        .as_mut()
        .unwrap()
        .z = -14.0;
    tick(&mut runtime, &mut host, &settings, true);

    settings.violence_district.combat.auto_attack = true;
    settings.violence_district.world.auto_self_heal = true;
    Arc::make_mut(&mut host.source.roster.players)[0]
        .position
        .as_mut()
        .unwrap()
        .z = -6.0;
    target_view(&mut runtime, &host);
    runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap();

    assert_eq!(host.release_attempts, [1]);
    assert_eq!(host.released, [1]);
    assert!(!runtime.actions.busy());
    assert_eq!(host.clicks, [15]);
    assert!(
        runtime
            .action_note()
            .unwrap()
            .contains("Actions: Observer unavailable:")
    );
}

#[test]
fn attack_input_failure_pauses_skill_checks_without_skipping_depth_or_status() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.world.auto_skill_check = true;
    settings.violence_district.visuals.generators = true;
    host.fail_click = true;
    target_view(&mut runtime, &host);

    let error = runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap_err();

    assert_eq!(error, "Attack input failed: click receipt failed");
    assert_eq!(host.reader_calls.get(), 1);
    assert_eq!(host.depth_requests, 1);
    assert!(host.clicks.is_empty());
    assert!(runtime.last_attack.is_none());
    assert!(runtime.last_attack_attempt.is_some());
    let note = runtime.action_note().unwrap();
    assert!(note.contains("Attack: Input failed: click receipt failed"));
    assert!(note.contains("Skill check: Paused:"));
    assert!(note.contains("Actions: Observer unavailable:"));
}

#[test]
fn avatar_and_depth_errors_do_not_hide_gameplay_status_and_clear_when_disabled() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.visuals.esp = true;
    settings.violence_district.visuals.survivor_esp = true;
    settings.violence_district.visuals.generators = true;
    host.fail_depth = true;
    target_view(&mut runtime, &host);
    let now = Instant::now();

    runtime
        .update_modifiers(&mut host, &settings, true, now)
        .unwrap();

    assert_eq!(host.clicks, [15]);
    assert_eq!(host.reader_calls.get(), 1);
    assert_eq!(host.depth_requests, 1);
    let note = runtime.action_note().unwrap();
    assert!(note.contains("Attack: Click submitted; hit result is unconfirmed"));
    assert!(note.contains("Avatar: no process reader in this fixture"));
    assert!(note.contains("World depth: depth reader failed"));

    settings.violence_district.visuals.esp = false;
    settings.violence_district.visuals.generators = false;
    runtime
        .update_modifiers(&mut host, &settings, true, now)
        .unwrap();
    let note = runtime.action_note().unwrap();
    assert!(note.contains("Attack:"));
    assert!(!note.contains("Avatar:"));
    assert!(!note.contains("World depth:"));
}

#[test]
fn killer_only_silhouettes_still_request_world_depth_with_world_markers_disabled() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = AppSettings::default();
    settings.violence_district.visuals.esp = true;
    settings.violence_district.visuals.survivor_esp = false;
    settings.violence_district.visuals.killer_esp = true;
    settings.violence_district.visuals.killer_avatar = false;
    runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap();
    assert_eq!(host.depth_requests, 1);
    settings.violence_district.visuals.killer_esp = false;
    runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap();
    assert_eq!(host.depth_requests, 1);
}

#[test]
fn an_input_fault_blocks_later_passes_until_owned_input_is_confirmed_released() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.visuals.generators = true;
    host.fail_click = true;
    target_view(&mut runtime, &host);
    assert!(
        runtime
            .update_modifiers(&mut host, &settings, true, Instant::now())
            .is_err()
    );
    assert!(runtime.input_pending);
    host.fail_click = false;
    host.fail_recovery = true;
    for attempt in 1..=2 {
        target_view(&mut runtime, &host);
        let error = runtime
            .update_modifiers(&mut host, &settings, true, Instant::now())
            .unwrap_err();
        assert_eq!(error, "Input recovery failed: release failed");
        assert_eq!(host.recovery_calls, attempt);
        assert_eq!(host.depth_requests, attempt + 1);
        assert!(host.clicks.is_empty());
        assert!(
            runtime
                .action_note()
                .unwrap()
                .contains("Input recovery: release failed")
        );
    }
    host.fail_recovery = false;
    target_view(&mut runtime, &host);
    runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap();
    assert!(!runtime.input_pending);
    assert!(
        host.clicks.is_empty(),
        "successful recovery does not dispatch in the same pass"
    );
    assert!(!runtime.action_note().unwrap().contains("Input recovery:"));
    target_view(&mut runtime, &host);
    runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap();
    assert!(
        host.clicks.is_empty(),
        "an unknown click still consumes the configured attempt interval"
    );
    runtime.last_attack_attempt = Some(
        Instant::now()
            - Duration::from_millis(u64::from(
                settings.violence_district.combat.attack_interval_ms,
            )),
    );
    target_view(&mut runtime, &host);
    runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap();
    assert_eq!(host.clicks, [15]);
}

#[test]
fn a_prompt_observer_failure_does_not_restart_or_block_an_independent_lunge() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.combat.auto_attack = false;
    settings.violence_district.combat.lunge_assist = true;
    settings.violence_district.world.auto_self_heal = true;
    Arc::make_mut(&mut host.source.roster.players)[0]
        .position
        .as_mut()
        .unwrap()
        .z = -14.0;
    for _ in 0..2 {
        target_view(&mut runtime, &host);
        runtime
            .update_modifiers(&mut host, &settings, true, Instant::now())
            .unwrap();
        assert_eq!(host.holds, [(1, 0x01)]);
        assert!(host.released.is_empty());
        assert!(runtime.actions.busy());
        assert!(!runtime.input_pending);
        assert!(
            runtime
                .action_note()
                .unwrap()
                .contains("Actions: Observer unavailable:")
        );
    }
    settings.violence_district.combat.lunge_assist = false;
    target_view(&mut runtime, &host);
    runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap();
    assert_eq!(host.released, [1]);
    assert!(!runtime.actions.busy());
}

#[test]
fn an_unknown_lunge_is_not_retried_immediately_after_input_recovery() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.combat.auto_attack = false;
    settings.violence_district.combat.lunge_assist = true;
    Arc::make_mut(&mut host.source.roster.players)[0]
        .position
        .as_mut()
        .unwrap()
        .z = -14.0;
    host.lose_hold_receipt = true;
    target_view(&mut runtime, &host);
    assert!(
        runtime
            .update_modifiers(&mut host, &settings, true, Instant::now())
            .is_err()
    );
    assert_eq!(host.holds, [(1, 0x01)]);
    host.lose_hold_receipt = false;
    for _ in 0..2 {
        target_view(&mut runtime, &host);
        runtime
            .update_modifiers(&mut host, &settings, true, Instant::now())
            .unwrap();
        assert_eq!(host.holds, [(1, 0x01)]);
        assert_eq!(host.released, [1]);
        assert!(!runtime.actions.busy());
        assert!(!runtime.input_pending);
    }
}

#[test]
fn recovery_drains_a_hold_even_when_its_dispatch_receipt_never_reached_the_action() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.combat.auto_attack = false;
    settings.violence_district.combat.lunge_assist = true;
    Arc::make_mut(&mut host.source.roster.players)[0]
        .position
        .as_mut()
        .unwrap()
        .z = -14.0;
    host.lose_hold_receipt = true;
    target_view(&mut runtime, &host);
    let error = runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap_err();
    assert!(error.contains("hold receipt lost"));
    assert_eq!(host.holds, [(1, 0x01)]);
    assert!(!runtime.actions.busy());
    assert!(runtime.input_pending);

    host.lose_hold_receipt = false;
    host.fail_recovery = true;
    settings.violence_district.combat.lunge_assist = false;
    assert!(
        runtime
            .update_modifiers(&mut host, &settings, true, Instant::now())
            .is_err()
    );
    assert_eq!(host.holds, [(1, 0x01)]);
    assert!(host.released.is_empty());
    host.fail_recovery = false;
    runtime
        .update_modifiers(&mut host, &settings, true, Instant::now())
        .unwrap();
    assert_eq!(host.released, [1]);
    assert!(!runtime.input_pending);
}

#[test]
fn restoration_keeps_the_input_barrier_until_cleanup_is_confirmed() {
    let mut runtime = Runtime::default();
    let mut host = host();
    runtime.input_pending = true;
    host.fail_recovery = true;
    assert!(runtime.restore_modifiers(&mut host).is_err());
    assert!(runtime.input_pending);
    host.fail_recovery = false;
    runtime.restore_modifiers(&mut host).unwrap();
    assert!(!runtime.input_pending);
    assert_eq!(host.recovery_calls, 2);
}
