use super::*;

#[cfg(test)]
mod tests {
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
}
