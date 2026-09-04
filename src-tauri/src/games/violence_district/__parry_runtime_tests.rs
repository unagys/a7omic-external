use super::*;

#[test]
fn a_new_local_actor_does_not_inherit_the_previous_parry_interval() {
    for changed in 0..3 {
        let mut runtime = Runtime::default();
        let mut host = host();
        let mut settings = settings();
        settings.violence_district.combat.auto_parry = true;
        let local = host.source.local_player.as_ref().unwrap();
        let mut previous = (
            local.key,
            local.character_address,
            settings.violence_district.combat.parry_key,
        );
        match changed {
            0 => previous.0.player_address += 1,
            1 => previous.0.generation += 1,
            _ => previous.1 += 1,
        }
        runtime.parry_local = Some(previous);
        runtime.last_parry = Some(Instant::now());
        runtime
            .update_parry(
                &mut host,
                settings.violence_district.combat,
                true,
                Instant::now(),
            )
            .unwrap();
        assert!(runtime.last_parry.is_none());
        assert!(host.clicks.is_empty());
        assert!(host.holds.is_empty());
    }
}

#[test]
fn rebinding_or_temporarily_losing_the_same_actor_does_not_bypass_input_spacing() {
    for changed in 0..4 {
        let mut runtime = Runtime::default();
        let mut host = host();
        let mut settings = settings();
        settings.violence_district.combat.auto_parry = true;
        let local = host.source.local_player.as_ref().unwrap();
        runtime.parry_local = Some((
            local.key,
            local.character_address,
            settings.violence_district.combat.parry_key,
        ));
        let submitted_at = Instant::now();
        runtime.last_parry = Some(submitted_at);
        match changed {
            0 => settings.violence_district.combat.parry_key = 0x46,
            1 => host.source.local_player = None,
            2 => settings.violence_district.combat.auto_parry = false,
            _ => {}
        }
        runtime
            .update_parry(
                &mut host,
                settings.violence_district.combat,
                changed != 3,
                Instant::now(),
            )
            .unwrap();
        assert_eq!(runtime.last_parry, Some(submitted_at));
        assert!(host.clicks.is_empty());
        assert!(host.holds.is_empty());
    }
}

#[test]
fn clearing_an_old_parry_clock_does_not_claim_input_ownership_for_the_new_actor() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.combat.auto_attack = false;
    settings.violence_district.combat.auto_parry = true;
    settings.violence_district.combat.lunge_assist = true;
    Arc::make_mut(&mut host.source.roster.players)[0]
        .position
        .as_mut()
        .unwrap()
        .z = -14.0;
    let local = host.source.local_player.as_ref().unwrap();
    runtime.parry_local = Some((
        local.key,
        local.character_address + 1,
        settings.violence_district.combat.parry_key,
    ));
    runtime.last_parry = Some(Instant::now());
    tick(&mut runtime, &mut host, &settings, true);
    assert!(runtime.last_parry.is_none());
    assert_eq!(host.holds, [(1, 0x01)]);
    assert!(host.clicks.is_empty());
}
