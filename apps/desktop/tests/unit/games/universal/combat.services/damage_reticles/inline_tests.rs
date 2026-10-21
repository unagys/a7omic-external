use super::*;

fn player(health: f32, generation: u64) -> PlayerData {

    PlayerData {
        key: PlayerKey { player_address: 10, generation },
        health,
        max_health: 100.0,
        position: Some(Vec3 { x: 1.0, y: 2.0, z: 3.0 }),
        ..Default::default()
    }

}

#[test]
fn emits_only_same_generation_health_loss_and_expires_it() {

    let now = Instant::now();
    let mut reticles = DamageReticles::default();
    reticles.update(&[player(100.0, 1)], true, now);
    reticles.update(&[player(72.5, 1)], true, now + Duration::from_millis(10));

    let active = reticles.active().copied().collect::<Vec<_>>();
    assert_eq!(active.len(), 1);
    assert!((active[0].damage - 27.5).abs() < 0.001);

    reticles.update(&[player(50.0, 2)], true, now + Duration::from_millis(20));
    assert_eq!(reticles.active().count(), 1);

    reticles.update(&[], true, now + Duration::from_millis(10) + __lifetime);
    assert_eq!(reticles.active().count(), 0);

}

#[test]
fn disable_clears_events_and_resets_the_health_baseline() {

    let now = Instant::now();
    let mut reticles = DamageReticles::default();
    reticles.update(&[player(100.0, 1)], true, now);
    reticles.update(&[player(80.0, 1)], true, now + Duration::from_millis(10));
    reticles.update(&[player(60.0, 1)], false, now + Duration::from_millis(20));
    reticles.update(&[player(40.0, 1)], true, now + Duration::from_millis(30));

    assert_eq!(reticles.active().count(), 0);

}
