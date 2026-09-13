use crate::shared::math::Vec3;

#[allow(dead_code)]
pub(crate) fn predict(
    start: Vec3,
    target: Vec3,
    velocity: Vec3,
    speed: f32,
    gravity: f32,
) -> Option<Vec3> {
    if !speed.is_finite() || speed <= 0.0 || !gravity.is_finite() {
        return None;
    }
    let time = start.distance(target) / speed;
    Some(Vec3 {
        x: target.x + velocity.x * time,
        y: target.y + velocity.y * time + 0.5 * gravity * time * time,
        z: target.z + velocity.z * time,
    })
}
