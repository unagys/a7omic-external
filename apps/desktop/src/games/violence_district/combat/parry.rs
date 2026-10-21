use crate::services::players::PlayerSnapshot;
use crate::shared::math::Vec3;

pub(crate) fn should_parry(
    threat: &PlayerSnapshot,
    local_position: Vec3,
    local_forward: Option<Vec3>,
    range: f32,
    angle: f32,
) -> bool {

    let Some(distance) = threat.distance.filter(|distance| distance.is_finite()) else {
        return false;
    };
    if distance > range || distance <= 0.0 {
        return false;
    }

    let Some(position) = threat.position else {
        return false;
    };
    if local_forward.is_none_or(|forward| !is_facing(forward, local_position, position, angle)) {
        return false;
    }

    let Some(velocity) = threat.root_velocity else {
        return distance <= range * 0.45;
    };

    let to_local = Vec3 {
        x: local_position.x - position.x,
        y: local_position.y - position.y,
        z: local_position.z - position.z,
    };
    let length = (to_local.x * to_local.x + to_local.y * to_local.y + to_local.z * to_local.z).sqrt().max(0.001);

    let closing = (velocity.x * to_local.x + velocity.y * to_local.y + velocity.z * to_local.z) / length;
    closing > 2.0 || distance <= range * 0.45

}

pub(crate) fn is_facing(forward: Vec3, origin: Vec3, target: Vec3, maximum_angle: f32) -> bool {

    let direction = Vec3 {
        x: target.x - origin.x,
        y: target.y - origin.y,
        z: target.z - origin.z,
    };
    let forward_length = (forward.x * forward.x + forward.y * forward.y + forward.z * forward.z).sqrt();
    let direction_length = (direction.x * direction.x + direction.y * direction.y + direction.z * direction.z).sqrt();

    if forward_length <= f32::EPSILON || direction_length <= f32::EPSILON {
        return false;
    }

    let dot = (forward.x * direction.x + forward.y * direction.y + forward.z * direction.z)
        / (forward_length * direction_length);
    dot.clamp(-1.0, 1.0).acos().to_degrees() <= maximum_angle

}
