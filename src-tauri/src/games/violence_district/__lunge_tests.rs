use super::*;

#[test]
fn lunge_rejects_expired_and_future_views_even_with_an_old_control_tick() {
    for future in [false, true] {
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
        let bounds = host.source.bounds;
        runtime.render(&mut host, &settings, bounds).unwrap();
        let now = Instant::now();
        let expired = now - Duration::from_millis(60);
        runtime.target_view.as_mut().unwrap().1 = if future {
            now + Duration::from_secs(60)
        } else {
            expired
        };
        runtime
            .update_modifiers(&mut host, &settings, true, expired)
            .unwrap();
        assert!(host.holds.is_empty());
        assert!(host.clicks.is_empty());
    }
}

#[test]
fn an_active_lunge_releases_when_its_view_is_no_longer_current() {
    for future in [false, true] {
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
        let now = Instant::now();
        let expired = now - Duration::from_millis(60);
        runtime.target_view.as_mut().unwrap().1 = if future {
            now + Duration::from_secs(60)
        } else {
            expired
        };
        runtime
            .update_modifiers(&mut host, &settings, true, expired)
            .unwrap();
        assert_eq!(host.released, [1]);
        assert_eq!(host.holds, [(1, 0x01)]);
    }
}
