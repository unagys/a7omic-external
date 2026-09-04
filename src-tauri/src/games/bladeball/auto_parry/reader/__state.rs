use super::*;

impl BallReader {
    pub(super) fn read_local_player(&mut self, process: &TargetProcess) -> Option<(String, Vec3)> {
        if self.local_player == 0 {
            let data_model = Instance::new(process, self.data_model);
            let players = data_model.find_class("Players").ok().flatten()?;
            self.local_player = read_value(
                process,
                players.address.checked_add(offsets::player::LOCAL_PLAYER)?,
            )
            .ok()?;
        }
        if self.local_name.is_empty() {
            self.local_name = Instance::new(process, self.local_player).name().ok()?;
        }
        let character = Instance::new(process, self.local_player)
            .model()
            .ok()
            .flatten()?;
        if self.local_character != character.address {
            self.local_character = character.address;
            self.local_root = 0;
            self.local_root_primitive = 0;
            self.cooldown_gradient = 0;
            self.cooldown_checked_at = None;
        }
        if self.local_root_primitive == 0 {
            let root = character.find_child("HumanoidRootPart").ok().flatten()?;
            self.local_root = root.address;
            self.local_root_primitive = root.primitive().ok().flatten()?;
        }
        let position = self
            .local_root_primitive
            .checked_add(offsets::primitive::POSITION)
            .and_then(|address| process.read::<Vec3>(address).ok())
            .filter(|position| valid_vec(*position));
        let Some(position) = position else {
            self.local_root_primitive = 0;
            return None;
        };
        Some((self.local_name.clone(), position))
    }

    pub(super) fn read_ping(&mut self, process: &TargetProcess) -> f32 {
        if self.ping_item == 0 {
            self.ping_item = find_ping_item(process, self.data_model).unwrap_or_default();
        }
        let Some(ping_ms) = read_ping(process, self.ping_item) else {
            self.ping_item = 0;
            return 0.0;
        };
        ping_ms
    }

    pub(super) fn read_cooldown(
        &mut self,
        process: &TargetProcess,
        enabled: bool,
        now: Instant,
    ) -> Option<bool> {
        if !enabled {
            return None;
        }
        let stale = self
            .cooldown_checked_at
            .is_none_or(|checked| now.saturating_duration_since(checked) >= __COOLDOWN_REFRESH);
        if self.cooldown_gradient == 0 && stale {
            self.cooldown_gradient =
                find_block_gradient(process, self.local_player).unwrap_or_default();
            self.cooldown_checked_at = Some(now);
        }
        if self.cooldown_gradient == 0 {
            return None;
        }
        let component = self
            .cooldown_gradient
            .checked_add(offsets::ui_gradient::OFFSET + size_of::<f32>())
            .and_then(|address| process.read::<f32>(address).ok())
            .filter(|value| value.is_finite() && (-1.0..=1.0).contains(value));
        let Some(component) = component else {
            self.cooldown_gradient = 0;
            return None;
        };
        Some(component < __COOLDOWN_THRESHOLD)
    }
}
