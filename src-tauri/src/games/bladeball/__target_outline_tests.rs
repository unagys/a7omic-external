use super::*;

fn rectangle(x: f32, y: f32, w: f32, h: f32) -> Vec<Vec2> {
    vec![
        Vec2 { x, y },
        Vec2 { x: x + w, y },
        Vec2 { x: x + w, y: y + h },
        Vec2 { x, y: y + h },
    ]
}

#[test]
fn union_removes_internal_and_touching_seams() {
    for offset in [1.0, 2.0] {
        let edges = boundary(&[
            rectangle(0.0, 0.0, 2.0, 2.0),
            rectangle(offset, 0.0, 2.0, 2.0),
        ]);
        let perimeter: f32 = edges
            .iter()
            .map(|(a, b)| (b.x - a.x).hypot(b.y - a.y))
            .sum();
        assert!((perimeter - (8.0 + 2.0 * offset)).abs() < 0.01, "{edges:?}");
    }
}

#[test]
fn union_preserves_concavity_instead_of_avatar_box() {
    let edges = boundary(&[rectangle(0.0, 0.0, 1.0, 3.0), rectangle(1.0, 0.0, 2.0, 1.0)]);
    assert!(
        edges
            .iter()
            .any(|(a, b)| a.y == 1.0 && b.y == 1.0 && a.x >= 1.0 && b.x >= 1.0)
    );
    let duplicate = boundary(&[rectangle(0.0, 0.0, 2.0, 2.0), rectangle(0.0, 0.0, 2.0, 2.0)]);
    assert_eq!(duplicate.len(), 4);
}

#[test]
fn no_geometry_means_no_outline_or_box() {
    assert!(
        outline(
            &PlayerSnapshot::default(),
            Mat4::default(),
            WindowBounds {
                x: 0,
                y: 0,
                width: 800,
                height: 600
            }
        )
        .is_empty()
    );
}
