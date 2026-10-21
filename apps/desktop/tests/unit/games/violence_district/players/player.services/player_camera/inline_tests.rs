use super::*;
use crate::process::{ProcessError, ProcessIo, ProcessWrite, TargetProcess, write_value};
use crate::shared::frame::DepthMesh;
use std::sync::{Arc, Mutex};

struct Host {
    bytes: Mutex<Vec<u8>>,
    writes: Mutex<usize>,
    local: Option<Arc<crate::services::players::PlayerSnapshot>>,
}

impl ProcessIo for Host {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        buffer.copy_from_slice(&self.bytes.lock().unwrap()[address..address + buffer.len()]);
        Ok(())

    }
}

impl ProcessWrite for Host {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

        self.bytes.lock().unwrap()[address..address + buffer.len()].copy_from_slice(buffer);
        *self.writes.lock().unwrap() += 1;
        Ok(())

    }
}

impl GameModifierHost for Host {
    fn local_snapshot(&self) -> Option<Arc<crate::services::players::PlayerSnapshot>> {

        self.local.clone()

    }

    fn process(&self) -> &dyn ProcessMemory {

        self

    }

    fn data_model(&self) -> usize {

        panic!("stable camera updates must not rediscover services")

    }

    fn workspace(&self) -> usize {

        0

    }

    fn clone_reader(&self) -> Result<TargetProcess, String> {

        Err("fixture has no native process".into())

    }

    fn refresh_world_depth(&mut self, _: Arc<[usize]>, _: Instant) -> Result<Arc<[DepthMesh]>, String> {

        Ok(Arc::from([]))

    }
}

#[test]
fn camera_reasserts_between_discovery_and_restores_on_disable() {

    let mut host = Host {
        bytes: Mutex::new(vec![0; 0x4000]),
        writes: Mutex::new(0),
        local: None,
    };
    let now = Instant::now();
    let settings = ViolenceDistrictPlayerSettings { third_person: true, ..Default::default() };
    let mut camera = PlayerCamera {
        local_player: 0x1000,
        requested: Some(camera_plan(settings)),
        requested_no_stun: Some(false),
        last_refresh: Some(now),
        ..Default::default()
    };
    let zoom = 0x1000 + offsets::player::__min_zoom_distance;
    write_value(&host, zoom, &0.5_f32).unwrap();
    camera.update(&mut host, settings, now + Duration::from_millis(1)).unwrap();
    assert_eq!(read_value::<f32>(&host, zoom).unwrap(), 8.0);
    let writes = *host.writes.lock().unwrap();
    camera.update(&mut host, settings, now + Duration::from_millis(2)).unwrap();
    assert_eq!(*host.writes.lock().unwrap(), writes);
    write_value(&host, zoom, &1.0_f32).unwrap();
    camera.update(&mut host, settings, now + Duration::from_millis(3)).unwrap();
    assert_eq!(read_value::<f32>(&host, zoom).unwrap(), 8.0);
    camera
        .update(&mut host, ViolenceDistrictPlayerSettings::default(), now + Duration::from_millis(4))
        .unwrap();
    assert_eq!(read_value::<f32>(&host, zoom).unwrap(), 0.5);
    assert!(!camera.active());

}

#[test]
fn camera_disable_preserves_a_new_game_value() {

    let host = Host {
        bytes: Mutex::new(vec![0; 0x4000]),
        writes: Mutex::new(0),
        local: None,
    };
    let mut camera = PlayerCamera { local_player: 0x1000, humanoid: 0x2000, ..Default::default() };
    let zoom = camera.local_player + offsets::player::__min_zoom_distance;
    let offset = camera.humanoid + offsets::humanoid::__camera_offset;
    write_value(&host, zoom, &0.5_f32).unwrap();
    camera
        .apply(
            &host,
            camera_plan(ViolenceDistrictPlayerSettings {
                third_person: true,
                no_camera_shake: true,
                ..Default::default()
            }),
        )
        .unwrap();
    let newer_offset = Vec3 { x: 0.0, y: 2.0, z: 0.0 };
    write_value(&host, zoom, &12.0_f32).unwrap();
    write_value(&host, offset, &newer_offset).unwrap();
    camera.restore(&host).unwrap();
    assert_eq!(read_value::<f32>(&host, zoom).unwrap(), 12.0);
    assert_eq!(read_value::<Vec3>(&host, offset).unwrap(), newer_offset);
    assert!(!camera.active());

}

#[test]
fn stun_assist_excludes_vault_locks_and_invalid_character_state() {

    use crate::services::players::{PlayerKey, PlayerSnapshot};
    let now = crate::shared::time::unix_ms();
    let local = PlayerSnapshot {
        key: PlayerKey { player_address: 0x1000, generation: 1 },
        character_address: 0x2000,
        team_name: Some("Survivors".into()),
        life_state: PlayerLifeState::Alive,
        health: 100.0,
        max_health: 100.0,
        updated_at_ms: now,
        state_updated_at_ms: now,
        ..Default::default()
    };
    let mut camera = PlayerCamera::default();
    let mut host = Host {
        bytes: Mutex::new(vec![]),
        writes: Mutex::new(0),
        local: Some(Arc::new(local.clone())),
    };
    camera.refresh_stun(&host, true);
    assert!(camera.stun_allowed());
    for case in 0..5 {

        let mut next = local.clone();
        match case {

            0 => next.control.immobile = Some(true),
            1 => next.life_state = PlayerLifeState::Carried,
            2 => next.team_name = Some("Killer".into()),
            3 => next.max_health = f32::NAN,
            _ => next.state_updated_at_ms = 1,

        }
        host.local = Some(Arc::new(next));
        camera.refresh_stun(&host, true);
        assert!(!camera.stun_allowed(), "case {case}");

    }

}

#[test]
fn invalid_camera_offset_is_rejected_without_taking_a_lease() {

    let host = Host {
        bytes: Mutex::new(vec![0; 0x4000]),
        writes: Mutex::new(0),
        local: None,
    };
    let mut camera = PlayerCamera { local_player: 0x1000, humanoid: 0x2000, ..Default::default() };
    let offset = camera.humanoid + offsets::humanoid::__camera_offset;
    write_value(&host, offset, &Vec3 { x: f32::NAN, y: 0.0, z: 0.0 }).unwrap();
    assert!(
        camera
            .apply(
                &host,
                camera_plan(ViolenceDistrictPlayerSettings {
                    no_camera_shake: true,
                    ..Default::default()
                })
            )
            .is_err()
    );
    assert!(!camera.active());
    assert_eq!(*host.writes.lock().unwrap(), 1);
    assert!(read_value::<Vec3>(&host, offset).unwrap().x.is_nan());

}
