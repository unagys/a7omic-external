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
