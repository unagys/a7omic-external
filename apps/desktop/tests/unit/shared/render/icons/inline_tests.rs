use super::*;

#[test]
fn central_icons_keep_their_filled_svg_paths() {

    let heart = heart(Vec2::default(), 12.0);
    let compass = compass_pointer(Vec2::default(), 12.0);
    let hook = hook(Vec2::default(), 12.0);

    assert!(heart.points.len() > 40);
    assert!(compass.points.len() > 15);
    assert!(hook.points.len() > 30);
    assert_eq!(heart.indices.len(), (heart.points.len() - 2) * 3);
    assert_eq!(compass.indices.len(), (compass.points.len() - 2) * 3);
    assert!(!hook.indices.is_empty());

}
