#![allow(non_upper_case_globals)]

use std::collections::{HashMap, HashSet};

use crate::offsets;
use crate::process::TargetProcess;
use crate::sdk::{Instance, read_string};
use crate::settings::AppSettings;

use super::super::{EngineSession, PlayerData, string_error};
use crate::games::bladeball::ability_esp::read_equipped_ability;
use crate::services::players::{PlayerKey, PlayerMotionSample};

const __part_names: &[&str] = &[
    "Head",
    "HumanoidRootPart",
    "UpperTorso",
    "LowerTorso",
    "Torso",
    "LeftUpperArm",
    "LeftLowerArm",
    "LeftHand",
    "RightUpperArm",
    "RightLowerArm",
    "RightHand",
    "LeftUpperLeg",
    "LeftLowerLeg",
    "LeftFoot",
    "RightUpperLeg",
    "RightLowerLeg",
    "RightFoot",
    "Left Arm",
    "Right Arm",
    "Left Leg",
    "Right Leg",
];

impl EngineSession {
    pub fn update_players(&mut self, settings: &AppSettings) -> Result<(), String> {
        let process = &self.process_session.process;
        let addresses = &self.process_session.addresses;
        let player_service = Instance::new(process, addresses.players);
        let local = Instance::new(process, addresses.local_player);
        let Some(local_character) = local.model().map_err(string_error)? else {
            self.local_root_address = 0;
            self.services.players.clear(unix_ms());
            return Ok(());
        };
        let Some(local_root) = local_character
            .find_child("HumanoidRootPart")
            .map_err(string_error)?
        else {
            self.local_root_address = 0;
            self.services.players.clear(unix_ms());
            return Ok(());
        };
        self.local_root_address = local_root.address;
        self.local_position = local_root
            .position()
            .map_err(string_error)?
            .unwrap_or_default();
        self.local_team = process
            .read(addresses.local_player + offsets::player::TEAM)
            .map_err(string_error)?;

        let mut updated = Vec::new();
        let mut seen_models = HashSet::new();
        for player in player_service.children().map_err(string_error)? {
            if player.address == addresses.local_player {
                continue;
            }
            let Some(character) = player.model().map_err(string_error)? else {
                continue;
            };
            seen_models.insert(character.address);
            let Some(root) = character
                .find_child("HumanoidRootPart")
                .map_err(string_error)?
            else {
                continue;
            };
            let team: usize = process
                .read(player.address + offsets::player::TEAM)
                .map_err(string_error)?;
            let root_position = root.position().map_err(string_error)?.unwrap_or_default();
            let mut parts = HashMap::new();
            let mut part_addresses = HashMap::new();
            for name in __part_names {
                if let Some(part) = character.find_child(name).map_err(string_error)? {
                    part_addresses.insert((*name).to_string(), part.address);
                    if let Some(position) = part.position().map_err(string_error)? {
                        parts.insert((*name).to_string(), position);
                    }
                }
            }
            let name = player.name().map_err(string_error)?;
            let (health, max_health) = read_health(process, character);
            updated.push(PlayerData {
                key: PlayerKey {
                    player_address: player.address,
                    generation: 0,
                },
                address: character.address,
                character_address: character.address,
                display_name: read_string(process, player.address + offsets::player::DISPLAY_NAME)
                    .ok()
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or_else(|| name.clone()),
                name,
                teammate: team != 0 && team == self.local_team,
                bot: false,
                health,
                max_health,
                forcefield: character.find_class("ForceField").ok().flatten().is_some(),
                visible: None,
                staff_signal: settings.misc.staff_detection && has_staff_signal(player),
                equipped_ability: settings
                    .esp
                    .ability_esp
                    .then(|| read_equipped_ability(process, player.address))
                    .flatten(),
                equipped_tool: (settings.esp.ability_esp || settings.universal.esp.weapons)
                    .then(|| read_equipped_tool(character))
                    .flatten(),
                distance: root_position.distance(self.local_position),
                parts,
                part_addresses,
                root_velocity: root.velocity().ok().flatten(),
                position: Some(root_position),
                updated_at_ms: 0,
                sequence: 0,
            });
        }
        let workspace = Instance::new(process, addresses.workspace);
        if let Some(alive) = workspace.find_child("Alive").map_err(string_error)? {
            for character in alive.children().map_err(string_error)? {
                if character.address == local_character.address
                    || seen_models.contains(&character.address)
                {
                    continue;
                }
                let Some(root) = character
                    .find_child("HumanoidRootPart")
                    .map_err(string_error)?
                else {
                    continue;
                };
                let root_position = root.position().map_err(string_error)?.unwrap_or_default();
                let mut parts = HashMap::new();
                let mut part_addresses = HashMap::new();
                for name in __part_names {
                    if let Some(part) = character.find_child(name).map_err(string_error)? {
                        part_addresses.insert((*name).to_string(), part.address);
                        if let Some(position) = part.position().map_err(string_error)? {
                            parts.insert((*name).to_string(), position);
                        }
                    }
                }
                let name = character.name().map_err(string_error)?;
                let (health, max_health) = read_health(process, character);
                updated.push(PlayerData {
                    key: PlayerKey {
                        player_address: character.address,
                        generation: 0,
                    },
                    address: character.address,
                    character_address: character.address,
                    display_name: name.clone(),
                    name,
                    teammate: false,
                    bot: true,
                    health,
                    max_health,
                    forcefield: character.find_class("ForceField").ok().flatten().is_some(),
                    visible: None,
                    staff_signal: false,
                    equipped_ability: None,
                    equipped_tool: (settings.esp.ability_esp || settings.universal.esp.weapons)
                        .then(|| read_equipped_tool(character))
                        .flatten(),
                    distance: root_position.distance(self.local_position),
                    parts,
                    part_addresses,
                    root_velocity: root.velocity().ok().flatten(),
                    position: Some(root_position),
                    updated_at_ms: 0,
                    sequence: 0,
                });
            }
        }
        self.services.players.commit_roster(updated, unix_ms())
    }

    pub fn refresh_positions(&mut self) {
        if self.local_root_address != 0
            && let Ok(Some(position)) =
                Instance::new(&self.process, self.local_root_address).position()
        {
            self.local_position = position;
        }
        let local_position = self.local_position;
        let process = &self.process;
        let snapshot = self.services.players.snapshot();
        let mut samples = Vec::with_capacity(snapshot.players.len());
        for player in snapshot.players.iter() {
            let character = Instance::new(process, player.address);
            let (health, max_health) = read_health(process, character);
            let forcefield = character.find_class("ForceField").ok().flatten().is_some();
            let mut parts = HashMap::with_capacity(player.part_addresses.len());
            for (name, address) in &player.part_addresses {
                if let Ok(Some(position)) = Instance::new(process, *address).position() {
                    parts.insert(name.clone(), position);
                }
            }
            let position = parts.get("HumanoidRootPart").copied();
            let distance = position
                .map(|root| root.distance(local_position))
                .unwrap_or(player.distance);
            let root_velocity = player
                .part_addresses
                .get("HumanoidRootPart")
                .and_then(|address| Instance::new(process, *address).velocity().ok().flatten());
            samples.push(PlayerMotionSample {
                player_address: player.key.player_address,
                character_address: player.character_address,
                position,
                root_velocity,
                distance,
                health,
                max_health,
                forcefield,
                parts,
            });
        }
        self.services.players.commit_motion(&samples, unix_ms());
    }
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn read_equipped_tool(character: Instance<'_>) -> Option<String> {
    character
        .children()
        .ok()?
        .into_iter()
        .find(|child| child.class().ok().as_deref() == Some("Tool"))
        .and_then(|tool| tool.name().ok())
        .filter(|name| !name.trim().is_empty())
}

fn read_health(process: &TargetProcess, character: Instance<'_>) -> (f32, f32) {
    let Some(humanoid) = character.find_class("Humanoid").ok().flatten() else {
        return (100.0, 100.0);
    };
    let health = process
        .read::<f32>(humanoid.address + offsets::humanoid::HEALTH)
        .ok()
        .filter(|value| value.is_finite())
        .unwrap_or(100.0);
    let max_health = process
        .read::<f32>(humanoid.address + offsets::humanoid::MAX_HEALTH)
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(100.0);
    (health, max_health)
}

fn has_staff_signal(player: Instance<'_>) -> bool {
    let Ok(names) = player.attribute_names() else {
        return false;
    };
    names.into_iter().any(|name| {
        let normalized = name
            .chars()
            .filter(|character| character.is_ascii_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>();
        matches!(
            normalized.as_str(),
            "staff"
                | "isstaff"
                | "admin"
                | "isadmin"
                | "moderator"
                | "ismoderator"
                | "developer"
                | "isdeveloper"
        ) && player.attribute_bool(&name).ok().flatten().unwrap_or(false)
    })
}
