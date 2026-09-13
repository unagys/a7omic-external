use crate::services::players::PlayerSnapshot;

pub(crate) fn nearest_threat(players: &[PlayerSnapshot]) -> Option<&PlayerSnapshot> {
    players
        .iter()
        .filter(|player| player.health > 0.0 && !player.teammate && player.distance.is_finite())
        .min_by(|left, right| left.distance.total_cmp(&right.distance))
}
