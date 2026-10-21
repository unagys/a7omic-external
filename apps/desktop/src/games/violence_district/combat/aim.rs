use crate::services::players::PlayerSnapshot;

pub(crate) fn nearest_threat(players: &[PlayerSnapshot]) -> Option<&PlayerSnapshot> {

    players
        .iter()
        .filter(|player| player.health > 0.0 && !player.teammate)
        .filter_map(|player| {
            player.distance.filter(|distance| distance.is_finite()).map(|distance| (player, distance))
        })
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(player, _)| player)

}
