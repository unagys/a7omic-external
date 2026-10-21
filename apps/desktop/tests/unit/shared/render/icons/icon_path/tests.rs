use super::*;

fn covered(icon: &IconData, x: f32, y: f32) -> bool {

    icon.indices.chunks_exact(3).any(|triangle| {

        let point = Vec2 { x, y };
        let a = icon.points[triangle[0] as usize];
        let b = icon.points[triangle[1] as usize];
        let c = icon.points[triangle[2] as usize];
        let cross = |a: Vec2, b: Vec2| (b.x - a.x) * (point.y - a.y) - (b.y - a.y) * (point.x - a.x);
        let values = [cross(a, b), cross(b, c), cross(c, a)];

        values.iter().all(|value| *value >= -0.00001) || values.iter().all(|value| *value <= 0.00001)

    })

}

#[test]
fn pallet_keeps_all_four_central_icon_panels() {

    let icon =
        load(include_str!(
        "../../../../../../../frontend/src/assets/icons/central-icons-fill/layout-window.svg"
    ));

    for (x, y) in [(7.0, 7.0), (17.0, 7.0), (7.0, 17.0), (17.0, 17.0)] {
        assert!(
            covered(&icon, x, y),
            "pallet panel at ({x}, {y}) is missing"
        );
    }
    assert!(!covered(&icon, 12.0, 7.0));
    assert!(!covered(&icon, 7.0, 12.0));
    assert!(!covered(&icon, 12.0, 12.0));

}

#[test]
fn window_keeps_its_header_cutout_and_inner_details() {

    let icon = load(include_str!(
        "../../../../../../../frontend/src/assets/icons/central-icons-fill/window.svg"
    ));

    assert!(covered(&icon, 3.75, 12.0), "window frame is missing");
    assert!(covered(&icon, 12.0, 15.0), "window body is missing");
    assert!(
        !covered(&icon, 5.25, 8.75),
        "window header cutout is filled"
    );
    assert!(covered(&icon, 7.5, 7.25), "window header dot is missing");
    assert!(covered(&icon, 13.0, 7.25), "window header line is missing");

}

#[test]
fn hook_keeps_its_loop_hole_and_stem() {

    let icon = load(include_str!(
        "../../../../../../../frontend/src/assets/icons/central-icons-fill/hook.svg"
    ));

    assert!(!covered(&icon, 9.25, 5.75), "hook loop hole is filled");
    assert!(covered(&icon, 9.25, 2.75), "hook loop rim is missing");
    assert!(covered(&icon, 9.25, 16.0), "hook stem is missing");

}

#[test]
fn user_keeps_the_separate_head_and_body_paths() {

    let icon = load(include_str!(
        "../../../../../../../frontend/src/assets/icons/central-icons-fill/user.svg"
    ));

    assert!(covered(&icon, 12.0, 7.25), "user head is missing");
    assert!(covered(&icon, 12.0, 18.0), "user body is missing");
    assert!(!covered(&icon, 12.0, 12.7), "head and body gap is filled");

}

#[test]
fn svg_fill_rules_keep_compound_contours_separate() {

    let evenodd = load(r#"<svg><path fill-rule="evenodd" d="M0 0H10V10H0ZM2 2H8V8H2Z"/></svg>"#);
    let nonzero = load(r#"<svg><path d="M0 0H10V10H0ZM2 2H8V8H2Z"/></svg>"#);

    assert!(covered(&evenodd, 1.0, 5.0));
    assert!(!covered(&evenodd, 5.0, 5.0));
    assert!(covered(&nonzero, 5.0, 5.0));

}
