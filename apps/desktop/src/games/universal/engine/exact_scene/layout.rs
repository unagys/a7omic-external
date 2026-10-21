use super::*;

impl ExactSceneCache {
    pub(super) fn refresh_parts(&mut self, players: &[PlayerData]) {

        // discovery versions addresses; motion and current eligibility remain separate.
        let identity =
            |player: &PlayerData| (player.key, player.character_address, player.parts_generation, player.bot);
        if self.part_layout.as_ref().is_some_and(|layout| {
            layout.len() == players.len()
                && layout.iter().zip(players).all(|(cached, player)| *cached == identity(player))
        }) {
            return;
        }

        self.parts.cancel();
        let layout = self.part_layout.get_or_insert_with(Vec::new);
        layout.clear();
        layout.extend(players.iter().map(identity));
        self.active_parts.clear();
        self.active_parts.extend(players.iter().flat_map(|player| player.part_addresses.values().copied()));
        self.part_assets.retain(|address, (asset, _)| {
            self.active_parts.contains(address) && (asset.is_none() || self.part_owners.contains_key(address))
        });
        let part_assets = &mut self.part_assets;
        let active_parts = &self.active_parts;
        self.part_owners.retain(|address, owner| {

            let valid = active_parts.contains(address) && players.iter().any(|player| owner.matches(player));
            if !valid {
                part_assets.remove(address);
            }
            valid

        });
        self.next_part_scan = None;
        self.clear_pose();

    }

    pub(super) fn refresh_part_players(&mut self, players: &[PlayerData], settings: &UniversalEspSettings) {

        let visible = settings.enabled && settings.wallcheck;
        let players = players.iter().filter(|player| visible && eligible(player, settings));
        if self.part_players.iter().copied().eq(players.clone().map(|player| player.key)) {
            return;
        }

        self.parts.cancel();
        self.next_part_scan = None;
        self.part_players.clear();
        self.part_players.extend(players.map(|player| player.key));

    }

    pub(super) fn due_part(
        &mut self,
        players: &[PlayerData],
        settings: &UniversalEspSettings,
        now: Instant,
    ) -> Option<(usize, String, usize)> {

        if !settings.enabled || !settings.wallcheck {
            return None;
        }

        if self.next_part_scan.is_some_and(|next| now < next) {
            return None;
        }
        self.next_part_scan = None;
        let mut earliest: Option<Instant> = None;
        for player in players.iter().filter(|player| eligible(player, settings)) {
            for (name, address) in &player.part_addresses {

                let checked = self.part_assets.get(address).map(|(_, checked)| *checked);
                if checked.is_none_or(|checked| now.duration_since(checked) >= part_rescan_delay) {
                    return Some((player.character_address, name.clone(), *address));
                }
                if let Some(next) = checked.and_then(|checked| checked.checked_add(part_rescan_delay)) {
                    earliest = Some(earliest.map_or(next, |previous| previous.min(next)));
                }

            }
        }
        self.next_part_scan = earliest;
        None

    }

    pub(super) fn pose_addresses(&mut self, players: &[PlayerData], settings: &UniversalEspSettings) -> Arc<[usize]> {

        let eligible_players = players.iter().filter(|player| eligible(player, settings));
        if self.pose_players.iter().copied().eq(eligible_players.map(|player| player.key)) {
            return self.pose_addresses.clone();
        }

        self.pose_players.clear();
        let mut addresses = HashSet::new();
        for player in players.iter().filter(|player| eligible(player, settings)) {

            self.pose_players.push(player.key);
            addresses.extend(player.part_addresses.values().copied());

        }
        self.pose_addresses = Arc::from(addresses.into_iter().collect::<Vec<_>>());
        self.pose_addresses.clone()

    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/universal/engine/exact_scene/layout.rs"]
mod tests;
