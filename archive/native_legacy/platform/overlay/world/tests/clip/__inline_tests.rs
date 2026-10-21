use super::*;

#[test]
fn clip_bounds_contain_projected_corners_and_keep_near_crossings() {

    let bounds = [
        Vec3 {
            x: -0.4,
            y: -0.7,
            z: -0.2,
        },
        Vec3 {
            x: 0.5,
            y: 0.9,
            z: 0.3,
        },
    ];
    let camera = Mat4 {
        data: [
            1.4, 0.0, 0.0, 0.0, 0.0, 1.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 1.0, 0.0,
        ],
    };
    let project = |matrix: Mat4, point: [f32; 4]| -> [f32; 4] {
        std::array::from_fn(|row| {
            (0..4)
                .map(|column| matrix.data[row * 4 + column] * point[column])
                .sum()
        })
    };
    let mut kept = 0;
    let mut crossings = 0;
    for index in 0..128 {
        let angle = index as f32 * 0.15;
        let model = Mat4 {
            data: [
                angle.cos(),
                0.0,
                angle.sin(),
                angle.sin() * 4.0,
                0.0,
                1.0,
                0.0,
                angle.cos() * 3.0,
                -angle.sin(),
                0.0,
                angle.cos(),
                (index % 8) as f32 * 0.3,
                0.0,
                0.0,
                0.0,
                1.0,
            ],
        };
        let region = projected_bounds(bounds, model, camera);
        let mut crosses = false;
        for x in [bounds[0].x, bounds[1].x] {
            for y in [bounds[0].y, bounds[1].y] {
                for z in [bounds[0].z, bounds[1].z] {
                    let clip = project(camera, project(model, [x, y, z, 1.0]));
                    crosses |= clip[3] <= 0.0001;
                    if let Some([left, bottom, right, top]) = region {
                        let x = clip[0] / clip[3];
                        let y = clip[1] / clip[3];
                        assert!(x >= left - 0.001 && x <= right + 0.001);
                        assert!(y >= bottom - 0.001 && y <= top + 0.001);
                    }
                }
            }
        }
        if crosses {
            assert!(region.is_none());
            crossings += 1;
        } else {
            assert!(region.is_some());
            kept += 1;
        }
    }
    assert!(kept > 0 && crossings > 0);

}
