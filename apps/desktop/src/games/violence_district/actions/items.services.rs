mod item {
    use crate::process::ProcessIo;
    use crate::sdk::{Attributes, Instance};

    pub(super) struct Item {
        pub name: String,
        pub address: usize,
    }

    pub(super) fn read(process: &dyn ProcessIo, player: usize, character: usize) -> Option<Item> {

        if player == 0 || character == 0 {
            return None;
        }
        let player = Instance::new(process, player);
        let character = Instance::new(process, character);
        if player.model().ok()??.address != character.address {
            return None;
        }

        let character_attributes = character.typed_attributes().ok().flatten();
        let player_attributes = player.typed_attributes().ok().flatten();
        let declared = character_attributes
            .as_ref()
            .and_then(declaration)
            .map(|value| (character, value))
            .or_else(|| player_attributes.as_ref().and_then(declaration).map(|value| (player, value)));
        let expected = match declared {

            Some((_, value)) => Some(value.ok()?),
            None => None,

        };
        if expected.is_some_and(|name| name.is_empty() || name.chars().any(char::is_control)) {
            return None;
        }
        let mut selected = None;
        for child in character.children_complete(256).ok()? {

            let class = child.class().ok()?;
            if class != "Tool" && !(class == "Model" && expected.is_some()) {
                continue;
            }
            let name = child.name().ok()?;
            if expected.is_some_and(|expected| expected != name)
                || name.is_empty()
                || name.chars().any(char::is_control)
            {
                continue;
            }
            if selected.is_some() || child.parent().ok()??.address != character.address {
                return None;
            }
            selected = Some((child, name, class));

        }
        let (child, name, class) = selected?;
        if player.model().ok()??.address != character.address
            || child.parent().ok()??.address != character.address
            || child.name().ok()? != name
            || child.class().ok()? != class
        {
            return None;
        }
        if let Some((owner, _)) = declared
            && declaration(&owner.typed_attributes().ok()??) != Some(Ok(name.as_str()))
        {
            return None;
        }
        Some(Item { name, address: child.address })

    }

    fn declaration(attributes: &Attributes) -> Option<Result<&str, ()>> {

        let primary = attributes.get("EquippedItem").is_some();
        let alias = attributes.get("Equippedltem").is_some();
        if !primary && !alias {
            return None;
        }
        let name = attributes.string(if primary { "EquippedItem" } else { "Equippedltem" });
        if name.is_none() || (primary && alias && attributes.string("Equippedltem") != name) {
            return Some(Err(()));
        }
        Some(name.ok_or(()))

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/items.services/item/inline_tests.rs"]
    mod tests;
}

mod item_readiness {
    use crate::services::players::PlayerSnapshot;

    use super::player_role::{ViolenceDistrictRole, can_act, detect_player_role};

    const __max_age_ms: u64 = 500;

    pub(super) fn label(player: &PlayerSnapshot, now_ms: u64) -> String {

        let fresh = player.state_updated_at_ms != 0
            && player.state_updated_at_ms <= now_ms
            && now_ms - player.state_updated_at_ms <= __max_age_ms;
        if !fresh || !can_act(player) || detect_player_role(player) != ViolenceDistrictRole::Killer {
            return "Readiness unknown".into();
        }
        if player.control.spear_count.is_none() && player.control.spear_passive.is_none() {
            return "Readiness unknown".into();
        }
        let count = player.control.spear_count.map_or_else(|| "unknown".into(), |count| count.to_string());
        let passive = match player.control.spear_passive {

            Some(true) => "Passive ready",
            Some(false) => "Passive inactive",
            None => "Passive unknown",

        };
        format!("Spears {count} · {passive}")

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/actions/items.services/item_readiness/inline_tests.rs"]
    mod tests;
}
