use super::*;

impl ExactSceneCache {
    pub(super) fn request_part(
        &mut self,
        players: &[PlayerData],
        settings: &UniversalEspSettings,
        due: Option<(usize, String, usize)>,
    ) {

        if !settings.enabled || !settings.wallcheck {
            return;
        }

        let Some((character, name, address)) = due else {
            return;
        };
        let Some(player) = players.iter().find(|player| {
            eligible(player, settings)
                && player.character_address == character
                && player.part_addresses.get(&name) == Some(&address)
        }) else {
            return;
        };
        let wake = self.parts.submit(PartRequest {
            key: player.key,
            character,
            parts_generation: player.parts_generation,
            bot: player.bot,
            name,
            address,
        });
        if wake && !self.request.as_ref().is_some_and(|request| request.send(AssetRequest::Wake).is_ok()) {
            self.stop_workers("mesh asset worker stopped");
        }

    }

    pub(super) fn poll_parts(&mut self, players: &[PlayerData], settings: &UniversalEspSettings) {

        let Some(result) = self.parts.poll() else {
            return;
        };
        self.apply_part(players, settings, result);

    }

    fn apply_part(&mut self, players: &[PlayerData], settings: &UniversalEspSettings, result: PartResult) {

        let PartResult { request, asset, status, sampled_at: now } = result;
        if !settings.enabled
            || !settings.wallcheck
            || !players.iter().any(|player| request.matches(player) && eligible(&player, settings))
        {
            return;
        }

        let character = request.character;
        self.last_scan = status;
        self.part_owners.insert(request.address, request.clone());
        self.part_assets.insert(request.address, (asset, now));
        self.next_part_scan = None;
        let Some(asset) = asset else {
            return;
        };
        let id = asset.id();
        if self.assets.contains_key(&id)
            || self.requested.contains(&id)
            || self.retry_at.get(&id).is_some_and(|retry| now < *retry)
        {
            return;
        }
        if self
            .request
            .as_ref()
            .is_some_and(|request| request.send(AssetRequest::Load { id, character }).is_ok())
        {
            self.requested.insert(id);
        }

    }

    pub(super) fn mapped_part(&self, player: &PlayerData, name: &str, address: usize) -> Option<PartAsset> {

        let owner = self.part_owners.get(&address)?;
        if owner.name != name || !owner.matches(player) {
            return None;
        }
        self.part_assets.get(&address).and_then(|entry| entry.0)

    }
}

impl Drop for ExactSceneCache {
    fn drop(&mut self) {

        self.parts.cancel();

    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/universal/engine/exact_scene/discovery.rs"]
mod tests;
