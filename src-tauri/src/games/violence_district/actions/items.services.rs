mod __item {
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
    let declared = character_attributes.as_ref()
        .and_then(declaration)
        .map(|value| (character, value))
        .or_else(|| player_attributes.as_ref()
            .and_then(declaration)
            .map(|value| (player, value)));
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
mod tests {
use super::*;
use crate::offsets;
use crate::process::ProcessError;
use bytemuck::{Pod, bytes_of};

struct Memory(Vec<u8>);

impl Memory {
    fn set<T: Pod>(&mut self, address: usize, value: T) {

        let bytes = bytes_of(&value);
        self.0[address..address + bytes.len()].copy_from_slice(bytes);

    }

    fn string(&mut self, address: usize, value: &str) {

        assert!(value.len() < 16);
        self.0[address..address + 16].fill(0);
        self.0[address..address + value.len()].copy_from_slice(value.as_bytes());
        self.set(address + offsets::misc::__string_length, value.len() as u64);

    }

    fn item(&mut self, address: usize, name: &str, class: &str) {

        self.set(address + offsets::instance::__parent, 0x2000_usize);
        self.set(address + offsets::instance::__name_container, address + 0x400);
        self.string(address + 0x408, name);
        self.set(address + offsets::instance::__class_descriptor, address + 0x500);
        self.set(address + 0x500 + offsets::instance::__class_name, address + 0x600);
        self.string(address + 0x600, class);

    }

    fn equipped(&mut self, name: &str) {

        self.set(0x1038, 0xa000_usize);
        self.set(0xa000, [0xa100_usize, 0xa110]);
        self.set(0xa100, [0xa200_usize, 10]);
        self.set(0xa200, [0_u64, 0xa300, 0x100000001, 0, 0, 0]);
        self.set(0xa300, [0xa400_usize, 0xa500, 0]);
        self.string(0xa408, "EquippedItem");
        self.set(0xa508, 0xa600_usize);
        self.string(0xa600, "string");
        self.string(0xa318, name);

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let bytes = self.0.get(address..address + buffer.len()).ok_or(ProcessError::InvalidString)?;
        buffer.copy_from_slice(bytes);
        Ok(())

    }
}

fn fixture() -> Memory {

    let mut memory = Memory(vec![0; 0x20000]);
    memory.set(0x1000 + offsets::player::__model_instance, 0x2000_usize);
    memory.set(0x2000 + offsets::instance::__children_start, 0x3000_usize);
    memory.set(0x3000, [0x3100_usize, 0x3110]);
    memory.set(0x3100, 0x4000_usize);
    memory.item(0x4000, "Twist of Fate", "Model");
    memory

}

#[test]
fn declared_item_requires_the_current_matching_model() {

    let mut memory = fixture();
    assert!(read(&memory, 0x1000, 0x2000).is_none());
    memory.equipped("Twist of Fate");
    let item = read(&memory, 0x1000, 0x2000).unwrap();
    assert_eq!(item.name, "Twist of Fate");
    assert_eq!(item.address, 0x4000);
    memory.equipped("AWP");
    assert!(read(&memory, 0x1000, 0x2000).is_none());
    memory.item(0x4000, "AWP", "Model");
    assert_eq!(read(&memory, 0x1000, 0x2000).unwrap().name, "AWP");

}

#[test]
fn item_drop_respawn_or_ambiguous_children_clear_identity() {

    for changed in 0..5 {
        let mut memory = fixture();
        memory.equipped("Twist of Fate");
        match changed {
            0 => memory.set(0x3000, [0x3100_usize, 0x3100]),
            1 => memory.set(0x1000 + offsets::player::__model_instance, 0x9000_usize),
            2 => memory.set(0x4000 + offsets::instance::__parent, 0x9000_usize),
            3 => memory.equipped(""),
            _ => {
                memory.item(0x5000, "Twist of Fate", "Tool");
                memory.set(0x3000, [0x3100_usize, 0x3120]);
                memory.set(0x3110, 0x5000_usize);
            }
        }
        assert!(read(&memory, 0x1000, 0x2000).is_none(), "case {changed}");
    }

}

#[test]
fn tool_fallback_does_not_treat_cosmetic_models_as_equipped_items() {

    let mut memory = fixture();
    memory.item(0x4000, "Flashlight", "Tool");
    assert_eq!(read(&memory, 0x1000, 0x2000).unwrap().name, "Flashlight");
    memory.item(0x5000, "Cosmetic", "Model");
    memory.set(0x3000, [0x3100_usize, 0x3120]);
    memory.set(0x3110, 0x5000_usize);
    assert_eq!(read(&memory, 0x1000, 0x2000).unwrap().name, "Flashlight");
    memory.item(0x5000, "AWP", "Tool");
    assert!(read(&memory, 0x1000, 0x2000).is_none());

}

}

}

mod __item_readiness {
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
    let count = player
        .control
        .spear_count
        .map_or_else(|| "unknown".into(), |count| count.to_string());
    let passive = match player.control.spear_passive {
        Some(true) => "Passive ready",
        Some(false) => "Passive inactive",
        None => "Passive unknown",
    };
    format!("Spears {count} · {passive}")

}

#[cfg(test)]
mod tests {
use super::*;
use crate::services::players::{PlayerControlState, PlayerKey};

fn killer() -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey {
            player_address: 1,
            generation: 1,
        },
        character_address: 2,
        team_name: Some("Killer".into()),
        health: 100.0,
        max_health: 100.0,
        state_updated_at_ms: 1_000,
        updated_at_ms: 1_100,
        sequence: 8,
        control: PlayerControlState {
            spear_count: Some(3),
            spear_passive: Some(true),
            ..Default::default()
        },
        ..Default::default()
    }

}

#[test]
fn observed_resources_do_not_claim_overall_weapon_readiness() {

    let mut player = killer();
    assert_eq!(label(&player, 1_100), "Spears 3 · Passive ready");
    player.control.spear_count = Some(0);
    assert_eq!(label(&player, 1_100), "Spears 0 · Passive ready");
    player.control.spear_passive = Some(false);
    assert_eq!(label(&player, 1_100), "Spears 0 · Passive inactive");
    player.control.spear_passive = None;
    assert_eq!(label(&player, 1_100), "Spears 0 · Passive unknown");
    player.control.spear_count = None;
    player.control.spear_passive = Some(true);
    assert_eq!(label(&player, 1_100), "Spears unknown · Passive ready");
    player.control.spear_passive = Some(false);
    assert_eq!(label(&player, 1_100), "Spears unknown · Passive inactive");
    player.control.spear_passive = None;
    assert_eq!(label(&player, 1_100), "Readiness unknown");

}

#[test]
fn current_motion_cannot_renew_expired_or_future_resource_state() {

    let mut player = killer();
    player.updated_at_ms = 1_501;
    assert_eq!(label(&player, 1_500), "Spears 3 · Passive ready");
    assert_eq!(label(&player, 1_501), "Readiness unknown");
    for timestamp in [0, 1_502] {
        player.state_updated_at_ms = timestamp;
        assert_eq!(label(&player, 1_501), "Readiness unknown");
    }

}

#[test]
fn replaced_or_ineligible_actors_do_not_retain_a_resource_label() {

    let base = killer();
    let mut player = base.clone();
    player.character_address = 0;
    assert_eq!(label(&player, 1_100), "Readiness unknown");
    player = base.clone();
    player.key.generation = 0;
    assert_eq!(label(&player, 1_100), "Readiness unknown");
    player = base.clone();
    player.health = 0.0;
    assert_eq!(label(&player, 1_100), "Readiness unknown");
    player = base;
    player.team_name = Some("Survivors".into());
    assert_eq!(label(&player, 1_100), "Readiness unknown");

}

#[test]
#[ignore = "reads current verified VD resource attributes without input"]
fn read_live_item_resources() {

    use crate::offsets;
    use crate::process::{TargetProcess, read_value};
    use crate::sdk::Instance;
    use crate::services::players::CharacterHealth;

    let process = TargetProcess::attach(crate::auth_services::AuthService::new(
        crate::auth::AuthControl::default(),
    ))
    .expect("attach verified target");
    let fake = read_value::<usize>(
        &process,
        process.module_base + offsets::fake_data_model::__pointer,
    )
    .expect("read fake model");
    let data_model =
        read_value::<usize>(&process, fake + offsets::fake_data_model::__real_data_model)
            .expect("read data model");
    let players = Instance::new(&process, data_model)
        .find_class("Players")
        .expect("read services")
        .expect("find Players");
    let local = read_value::<usize>(&process, players.address + offsets::player::__local_player)
        .expect("read local player");
    let mut samples = Vec::new();
    for player in players.children().expect("read players") {
        let Some(character) = player.model().expect("read current character") else {
            continue;
        };
        let team = read_value::<usize>(&process, player.address + offsets::player::__team)
            .ok()
            .filter(|address| *address != 0)
            .and_then(|address| Instance::new(&process, address).name().ok());
        let control = super::super::status_reader::read_actor_state(
            &process,
            character.address,
            CharacterHealth {
                current: None,
                maximum: None,
            },
        )
        .1;
        if player.model().ok().flatten().map(|model| model.address) != Some(character.address) {
            continue;
        }
        samples.push(serde_json::json!({
            "player": format!("0x{:x}", player.address),
            "character": format!("0x{:x}", character.address),
            "local": player.address == local,
            "team": team,
            "spear_count": control.spear_count,
            "spear_passive": control.spear_passive,
        }));
    }
    let receipt =
        serde_json::json!({ "at_ms": crate::shared::time::unix_ms(), "samples": samples });
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repository root")
        .join("work/vd_item_resources_live_sep7.json");
    std::fs::write(&path, serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
    assert!(!receipt["samples"].as_array().unwrap().is_empty());
    eprintln!("resource observation receipt={}", path.display());

}

}

}
