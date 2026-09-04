use super::*;
use crate::games::violence_district::__parry::{AttackAnimation, ParryDecision, ParryFrame};
use crate::games::violence_district::__parry_observer::ParryObserver;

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

#[test]
fn replacing_a_stopped_observer_resets_parry_generation_history() {

    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.combat.auto_parry = true;
    let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
    local.team_name = Some("Survivors".into());
    local.equipped_tool = Some("Parrying Dagger".into());
    Arc::make_mut(&mut host.source.roster.players)[0].team_name = Some("Killer".into());
    runtime.target_view = Some((host.source.clone(), Instant::now()));

    let historical = parry_frame(7);
    assert_eq!(runtime.parry.update(historical), ParryDecision::Fire);
    runtime
        .parry
        .commit(historical.threat, historical.animation.unwrap());
    runtime.parry_observer = Some(ParryObserver::stopped_for_test());

    assert!(runtime
        .update_parry(
            &mut host,
            settings.violence_district.combat,
            true,
            Instant::now(),
        )
        .is_err());
    assert_eq!(runtime.parry.update(parry_frame(1)), ParryDecision::Fire);
}

fn parry_frame(started_generation: u64) -> ParryFrame {

    ParryFrame {
        animation: Some(AttackAnimation {
            id: 91,
            playing: true,
            time_position: 0.02,
            speed: 1.0,
            started_generation,
        }),
        closing_speed: 4.0,
        contact_time: None,
        dagger_equipped: true,
        distance: 7.0,
        facing_dot: 0.95,
        input_allowed: true,
        local_is_survivor: true,
        max_distance: 18.0,
        network_lead_ms: 0.0,
        now: Instant::now(),
        reaction_delay_ms: 0.0,
        threat: 0xBEEF,
    }
}
