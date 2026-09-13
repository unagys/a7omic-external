use super::*;

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn fly_uses_camera_basis_and_recovered_idle_velocity() {
        let camera = Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0],
        };
        assert_eq!(
            calculate_fly_velocity(camera, MovementKeys::default(), 50.0),
            Vec3 {
                x: 0.0,
                y: 2.6,
                z: 0.0,
            }
        );
        let forward = calculate_fly_velocity(
            camera,
            MovementKeys {
                forward: true,
                ..Default::default()
            },
            50.0,
        );
        assert!((magnitude(forward) - 50.0).abs() < 0.001);
    }

    #[test]
    fn spin_rotates_the_cached_basis() {
        let initial = Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        };
        let rotated = rotate_yaw(initial, std::f32::consts::FRAC_PI_2);

        assert!(rotated.data[0].abs() < 0.001);
        assert!((rotated.data[2] - 1.0).abs() < 0.001);
    }

    #[test]
    fn static_mods_verify_periodically_instead_of_rewriting_every_frame() {
        let now = Instant::now();
        let settings = PlayerModsSettings {
            walkspeed_enabled: true,
            noclip_enabled: true,
            ..Default::default()
        };

        let steady = mod_demand(
            &settings,
            &settings,
            Some(now),
            now + Duration::from_millis(16),
        );
        let verify = mod_demand(
            &settings,
            &settings,
            Some(now),
            now + Duration::from_millis(500),
        );

        assert!(!steady.static_due);
        assert!(!steady.noclip_due);
        assert!(verify.static_due);
        assert!(verify.noclip_due);

        let power = PlayerModsSettings {
            jump: PlayerJump::Power(50.0),
            ..settings.clone()
        };
        let height = PlayerModsSettings {
            jump: PlayerJump::Height(7.2),
            ..settings
        };
        let switched = mod_demand(&height, &power, Some(now), now + Duration::from_millis(16));
        assert!(switched.static_due);

        let fall_guard = PlayerModsSettings {
            fall_guard_enabled: true,
            ..Default::default()
        };
        let fall_tick = mod_demand(
            &fall_guard,
            &fall_guard,
            Some(now),
            now + Duration::from_millis(16),
        );
        assert!(fall_tick.dynamic);
        assert!(!fall_tick.static_due);
    }

    #[test]
    fn fly_and_spin_keep_the_dynamic_lane_active() {
        let now = Instant::now();
        let settings = PlayerModsSettings {
            fly_enabled: true,
            ..Default::default()
        };

        assert!(mod_demand(&settings, &settings, Some(now), now).dynamic);
        let settings = PlayerModsSettings {
            float_enabled: true,
            ..Default::default()
        };
        assert!(mod_demand(&settings, &settings, Some(now), now).dynamic);
    }

    #[test]
    fn float_retains_horizontal_motion_and_stops_on_a_changed_root() {
        use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value, write_value};
        use parking_lot::Mutex;

        struct Memory(Mutex<Vec<u8>>);
        impl ProcessIo for Memory {
            fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
                let bytes = self.0.lock();
                let value = bytes
                    .get(address..address + buffer.len())
                    .ok_or(ProcessError::InvalidString)?;
                buffer.copy_from_slice(value);
                Ok(())
            }
        }
        impl ProcessWrite for Memory {
            fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {
                let mut bytes = self.0.lock();
                let value = bytes
                    .get_mut(address..address + buffer.len())
                    .ok_or(ProcessError::WriteUnavailable)?;
                value.copy_from_slice(buffer);
                Ok(())
            }
        }
        let memory = Memory(Mutex::new(vec![0; 0x8000]));
        let player = 0x1000;
        let addresses = PlayerAddresses {
            character: 0x2000,
            root_part: 0x3000,
            root_primitive: 0x4000,
            humanoid: 0x5000,
            camera: 0x6000,
        };
        write_value(
            &memory,
            player + offsets::player::__model_instance,
            &addresses.character,
        )
        .unwrap();
        write_value(
            &memory,
            addresses.root_part + offsets::instance::__parent,
            &addresses.character,
        )
        .unwrap();
        write_value(
            &memory,
            addresses.root_part + offsets::base_part::__primitive,
            &addresses.root_primitive,
        )
        .unwrap();
        let position = addresses.root_primitive + offsets::primitive::__position;
        let velocity = addresses.root_primitive + offsets::primitive::__assembly_linear_velocity;
        write_value(
            &memory,
            position,
            &Vec3 {
                x: 4.0,
                y: 20.0,
                z: 7.0,
            },
        )
        .unwrap();
        write_value(
            &memory,
            velocity,
            &Vec3 {
                x: 8.0,
                y: -9.0,
                z: 10.0,
            },
        )
        .unwrap();
        let mut engine = PlayerModsEngine::default();
        engine.update_float(&memory, player, &addresses, true, 5.0);
        assert!(engine.state.float_applied);
        assert_eq!(
            read_value::<Vec3>(&memory, position).unwrap(),
            Vec3 {
                x: 4.0,
                y: 25.0,
                z: 7.0
            }
        );
        assert_eq!(
            read_value::<Vec3>(&memory, velocity).unwrap(),
            Vec3 {
                x: 8.0,
                y: 0.0,
                z: 10.0
            }
        );
        engine.update_float(&memory, player, &addresses, true, 8.0);
        assert_eq!(read_value::<Vec3>(&memory, position).unwrap().y, 28.0);
        let writes = engine.state.writes;
        write_value(
            &memory,
            addresses.root_part + offsets::base_part::__primitive,
            &0x7000_usize,
        )
        .unwrap();
        engine.update_float(&memory, player, &addresses, true, 8.0);
        assert!(!engine.state.float_applied);
        assert_eq!(engine.state.writes, writes);
        assert!(engine.float_anchor.is_none());
        engine.update_float(&memory, player, &addresses, false, 8.0);
        assert_eq!(engine.state.writes, writes);
        assert_eq!(read_value::<Vec3>(&memory, position).unwrap().y, 28.0);
        assert!(float_position(Vec3::default(), f32::NAN, 0.0).is_err());
        assert!(float_position(Vec3::default(), 0.0, 101.0).is_err());
    }

    #[test]
    fn jump_pulses_and_anti_fling_keep_the_dynamic_lane_active() {
        let now = Instant::now();
        for settings in [
            PlayerModsSettings {
                infinite_jump_enabled: true,
                ..Default::default()
            },
            PlayerModsSettings {
                anti_fling_enabled: true,
                ..Default::default()
            },
        ] {
            assert!(mod_demand(&settings, &settings, Some(now), now).dynamic);
        }
        assert!(velocity_valid(Vec3::default()));
        assert!(!velocity_valid(Vec3 {
            x: f32::NAN,
            ..Default::default()
        }));
    }

    #[test]
    fn camera_fov_keeps_the_dynamic_lane_active() {
        let now = Instant::now();
        let settings = PlayerModsSettings {
            camera_fov_enabled: true,
            ..Default::default()
        };

        let demand = mod_demand(
            &settings,
            &settings,
            Some(now),
            now + Duration::from_millis(2),
        );

        assert!(demand.dynamic);
        assert!(!demand.static_due);
    }

    #[test]
    fn noclip_only_reads_primitive_addresses_from_base_parts() {
        assert!(is_noclip_part("Part"));
        assert!(is_noclip_part("MeshPart"));
        assert!(is_noclip_part("UnionOperation"));
        assert!(!is_noclip_part("Humanoid"));
        assert!(!is_noclip_part("Attachment"));
        assert!(!is_noclip_part("ParticleEmitter"));
    }
}
