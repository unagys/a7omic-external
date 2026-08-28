#![allow(non_upper_case_globals)]

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use bytemuck::{Pod, Zeroable};
use parking_lot::{Condvar, Mutex};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};

use crate::offsets;
use crate::platform::process_session::ResolvedAddresses;
use crate::process::TargetProcess;
use crate::sdk::{Instance, read_string};
use crate::settings::AppSettings;

use super::super::{EngineSession, PlayerData, string_error};
use crate::games::bladeball::ability_esp::{
    read_target_ability, read_target_readiness, refresh_ability_icons,
};
use crate::services::players::{PlayerKey, PlayerMotionSample, PlayerRosterSnapshot};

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

#[derive(Clone, Copy, Debug)]
struct MotionSelection {
    locked: Option<(PlayerKey, &'static [&'static str])>,
    full: bool,
}

#[derive(Debug)]
struct MotionScanRequest {
    local_position: crate::shared::math::Vec3,
    local_root_address: usize,
    players: PlayerRosterSnapshot,
    selection: MotionSelection,
}

#[derive(Debug)]
struct MotionScan {
    local_position: crate::shared::math::Vec3,
    samples: Vec<PlayerMotionSample>,
}

#[derive(Debug, Default)]
struct MotionPrimitiveCache {
    local: Option<(usize, usize)>,
    parts: HashMap<(PlayerKey, usize), usize>,
}

#[derive(Clone, Copy, Debug, Pod, Zeroable)]
#[repr(C)]
struct PrimitiveMotion {
    position: crate::shared::math::Vec3,
    velocity: crate::shared::math::Vec3,
}

#[derive(Debug, Default)]
struct MotionMailboxState {
    request: Option<MotionScanRequest>,
    result: Option<MotionScan>,
}

#[derive(Debug, Default)]
struct MotionMailbox {
    state: Mutex<MotionMailboxState>,
    ready: Condvar,
}

pub(crate) struct MotionWorker {
    mailbox: Arc<MotionMailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Debug)]
struct RosterScanRequest {
    addresses: ResolvedAddresses,
    settings: AppSettings,
}

#[derive(Debug)]
struct RosterScan {
    local_position: crate::shared::math::Vec3,
    local_root_address: usize,
    local_team: usize,
    players: Vec<PlayerData>,
}

#[derive(Debug, Default)]
struct RosterMailboxState {
    request: Option<RosterScanRequest>,
    result: Option<Result<RosterScan, String>>,
}

#[derive(Debug, Default)]
struct RosterMailbox {
    state: Mutex<RosterMailboxState>,
    ready: Condvar,
}

pub(crate) struct RosterWorker {
    mailbox: Arc<RosterMailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl RosterWorker {
    pub(crate) fn spawn(process: TargetProcess) -> Result<Self, String> {
        let mailbox = Arc::new(RosterMailbox::default());
        let worker_mailbox = mailbox.clone();
        let running = Arc::new(AtomicBool::new(true));
        let worker_running = running.clone();
        let thread = thread::Builder::new()
            .name("fatomic-roster".to_string())
            .spawn(move || {
                while worker_running.load(Ordering::Acquire) {
                    let request = {
                        let mut state = worker_mailbox.state.lock();
                        if state.request.is_none() && worker_running.load(Ordering::Acquire) {
                            worker_mailbox
                                .ready
                                .wait_for(&mut state, Duration::from_millis(50));
                        }
                        state.request.take()
                    };
                    let Some(request) = request else {
                        continue;
                    };
                    let result = scan_players(&process, &request.addresses, &request.settings);
                    worker_mailbox.state.lock().result = Some(result);
                }
            })
            .map_err(|error| format!("roster worker could not start: {error}"))?;
        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
        })
    }

    fn request(&self, addresses: ResolvedAddresses, settings: AppSettings) {
        self.mailbox.state.lock().request = Some(RosterScanRequest {
            addresses,
            settings,
        });
        self.mailbox.ready.notify_one();
    }

    fn poll(&self) -> Option<Result<RosterScan, String>> {
        self.mailbox.state.lock().result.take()
    }
}

impl Drop for RosterWorker {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.ready.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl MotionWorker {
    pub(crate) fn spawn(process: TargetProcess) -> Result<Self, String> {
        let mailbox = Arc::new(MotionMailbox::default());
        let worker_mailbox = mailbox.clone();
        let running = Arc::new(AtomicBool::new(true));
        let worker_running = running.clone();
        let thread = thread::Builder::new()
            .name("fatomic-motion".to_string())
            .spawn(move || {
                let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
                let mut primitive_cache = MotionPrimitiveCache::default();
                while worker_running.load(Ordering::Acquire) {
                    let request = {
                        let mut state = worker_mailbox.state.lock();
                        if state.request.is_none() && worker_running.load(Ordering::Acquire) {
                            worker_mailbox
                                .ready
                                .wait_for(&mut state, Duration::from_millis(50));
                        }
                        state.request.take()
                    };
                    let Some(request) = request else {
                        continue;
                    };
                    let result = scan_motion(&process, request, &mut primitive_cache);
                    worker_mailbox.state.lock().result = Some(result);
                }
            })
            .map_err(|error| format!("motion worker could not start: {error}"))?;
        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
        })
    }

    fn request(&self, request: MotionScanRequest) {
        self.mailbox.state.lock().request = Some(request);
        self.mailbox.ready.notify_one();
    }

    fn poll(&self) -> Option<MotionScan> {
        self.mailbox.state.lock().result.take()
    }

    pub(crate) fn clear(&self) {
        let mut state = self.mailbox.state.lock();
        state.request = None;
        state.result = None;
    }
}

impl Drop for MotionWorker {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.ready.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl EngineSession {
    #[cfg(test)]
    pub fn update_players(&mut self, settings: &AppSettings) -> Result<(), String> {
        let scan = scan_players(
            &self.process_session.process,
            &self.process_session.addresses,
            settings,
        )?;
        self.apply_player_scan(scan)
    }

    pub fn request_player_scan(&self, settings: &AppSettings) {
        self.roster_worker
            .request(self.process_session.addresses.clone(), settings.clone());
    }

    pub fn poll_player_scan(&mut self) -> Result<bool, String> {
        let Some(scan) = self.roster_worker.poll() else {
            return Ok(false);
        };
        self.apply_player_scan(scan?)?;
        Ok(true)
    }

    fn apply_player_scan(&mut self, scan: RosterScan) -> Result<(), String> {
        self.local_position = scan.local_position;
        self.local_root_address = scan.local_root_address;
        self.local_team = scan.local_team;
        self.services.players.commit_roster(scan.players, unix_ms())
    }

    pub fn refresh_core_positions(&mut self) {
        self.poll_motion();
        let locked = self.universal.locked_motion_parts();
        self.request_motion(MotionSelection {
            locked,
            full: false,
        });
    }

    pub fn refresh_positions(&mut self) {
        self.request_motion(MotionSelection {
            locked: None,
            full: true,
        });
    }

    fn poll_motion(&mut self) {
        if let Some(scan) = self.motion_worker.poll() {
            self.local_position = scan.local_position;
            self.services
                .players
                .commit_motion(&scan.samples, unix_ms());
        }
    }

    fn request_motion(&self, selection: MotionSelection) {
        self.motion_worker.request(MotionScanRequest {
            local_position: self.local_position,
            local_root_address: self.local_root_address,
            players: self.services.players.snapshot(),
            selection,
        });
    }
}

fn scan_motion(
    process: &TargetProcess,
    request: MotionScanRequest,
    primitive_cache: &mut MotionPrimitiveCache,
) -> MotionScan {
    let live_players = request
        .players
        .players
        .iter()
        .map(|player| player.key)
        .collect::<HashSet<_>>();
    primitive_cache
        .parts
        .retain(|(player, _), _| live_players.contains(player));
    let local_position = read_local_position(
        process,
        primitive_cache,
        request.local_root_address,
        request.local_position,
    );
    let mut samples = Vec::with_capacity(request.players.players.len());
    for player in request.players.players.iter() {
        let mut parts = HashMap::with_capacity(player.part_addresses.len());
        let mut part_rotations = HashMap::with_capacity(player.part_addresses.len());
        let mut root_velocity = None;
        for (name, address) in &player.part_addresses {
            let core = name == "Head" || name == "HumanoidRootPart";
            let locked_part = request
                .selection
                .locked
                .is_some_and(|(key, names)| key == player.key && names.contains(&name.as_str()));
            if !request.selection.full && !core && !locked_part {
                continue;
            }
            let key = (player.key, *address);
            let Some(primitive) = read_part_primitive(process, primitive_cache, key) else {
                continue;
            };
            if name == "HumanoidRootPart" {
                let Some(motion) = read_primitive_motion(process, primitive) else {
                    primitive_cache.parts.remove(&key);
                    continue;
                };
                parts.insert(name.clone(), motion.position);
                root_velocity = Some(motion.velocity);
            } else if let Some(position) = read_primitive_position(process, primitive) {
                parts.insert(name.clone(), position);
            } else {
                primitive_cache.parts.remove(&key);
                continue;
            }
            if request.selection.full {
                let Some(address) = primitive.checked_add(offsets::primitive::ROTATION) else {
                    continue;
                };
                if let Ok(rotation) = process.read(address) {
                    part_rotations.insert(name.clone(), rotation);
                }
            }
        }
        let position = parts.get("HumanoidRootPart").copied();
        let distance = position
            .map(|root| root.distance(local_position))
            .unwrap_or(player.distance);
        samples.push(PlayerMotionSample {
            player_address: player.key.player_address,
            character_address: player.character_address,
            position,
            root_velocity,
            distance,
            health: player.health,
            max_health: player.max_health,
            forcefield: player.forcefield,
            grounded: player.grounded,
            parts,
            part_rotations,
        });
    }
    MotionScan {
        local_position,
        samples,
    }
}

fn read_local_position(
    process: &TargetProcess,
    primitive_cache: &mut MotionPrimitiveCache,
    part: usize,
    fallback: crate::shared::math::Vec3,
) -> crate::shared::math::Vec3 {
    if part == 0 {
        primitive_cache.local = None;
        return fallback;
    }
    let primitive = match primitive_cache.local {
        Some((cached_part, primitive)) if cached_part == part => primitive,
        _ => {
            let Some(primitive) = read_primitive_address(process, part) else {
                primitive_cache.local = None;
                return fallback;
            };
            primitive_cache.local = Some((part, primitive));
            primitive
        }
    };
    let Some(position) = read_primitive_position(process, primitive) else {
        primitive_cache.local = None;
        return fallback;
    };
    position
}

fn read_part_primitive(
    process: &TargetProcess,
    primitive_cache: &mut MotionPrimitiveCache,
    key: (PlayerKey, usize),
) -> Option<usize> {
    if let Some(primitive) = primitive_cache.parts.get(&key).copied() {
        return Some(primitive);
    }
    let primitive = read_primitive_address(process, key.1)?;
    primitive_cache.parts.insert(key, primitive);
    Some(primitive)
}

fn read_primitive_address(process: &TargetProcess, part: usize) -> Option<usize> {
    let address = part.checked_add(offsets::base_part::PRIMITIVE)?;
    process
        .read(address)
        .ok()
        .filter(|primitive| *primitive != 0)
}

fn read_primitive_position(
    process: &TargetProcess,
    primitive: usize,
) -> Option<crate::shared::math::Vec3> {
    let address = primitive.checked_add(offsets::primitive::POSITION)?;
    process.read(address).ok()
}

fn read_primitive_motion(process: &TargetProcess, primitive: usize) -> Option<PrimitiveMotion> {
    let position = primitive.checked_add(offsets::primitive::POSITION)?;
    if offsets::primitive::ASSEMBLY_LINEAR_VELOCITY
        == offsets::primitive::POSITION + std::mem::size_of::<crate::shared::math::Vec3>()
    {
        return process.read(position).ok();
    }
    let velocity = primitive.checked_add(offsets::primitive::ASSEMBLY_LINEAR_VELOCITY)?;
    Some(PrimitiveMotion {
        position: process.read(position).ok()?,
        velocity: process.read(velocity).ok()?,
    })
}

fn scan_players(
    process: &TargetProcess,
    addresses: &ResolvedAddresses,
    settings: &AppSettings,
) -> Result<RosterScan, String> {
    let player_service = Instance::new(process, addresses.players);
    let local = Instance::new(process, addresses.local_player);
    let Some(local_character) = local.model().map_err(string_error)? else {
        return Ok(RosterScan {
            local_position: Default::default(),
            local_root_address: 0,
            local_team: 0,
            players: Vec::new(),
        });
    };
    let Some(local_root) = local_character
        .find_child("HumanoidRootPart")
        .map_err(string_error)?
    else {
        return Ok(RosterScan {
            local_position: Default::default(),
            local_root_address: 0,
            local_team: 0,
            players: Vec::new(),
        });
    };
    let local_position = local_root
        .position()
        .map_err(string_error)?
        .unwrap_or_default();
    let local_team = process
        .read(addresses.local_player + offsets::player::TEAM)
        .map_err(string_error)?;
    if settings.esp.ability_esp {
        refresh_ability_icons(Instance::new(process, addresses.data_model));
    }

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
        let mut part_rotations = HashMap::new();
        let mut part_sizes = HashMap::new();
        read_avatar_parts(
            character,
            &mut parts,
            &mut part_addresses,
            &mut part_rotations,
            &mut part_sizes,
        )?;
        let name = player.name().map_err(string_error)?;
        let (health, max_health) = read_health(process, character);
        let equipped_ability = settings
            .esp
            .ability_esp
            .then(|| read_target_ability(player, addresses.local_player))
            .flatten();
        let readiness = settings
            .esp
            .ability_esp
            .then(|| {
                read_target_readiness(
                    player,
                    character,
                    addresses.local_player,
                    equipped_ability.is_some(),
                    health > 0.0,
                )
            })
            .unwrap_or_default();
        updated.push(PlayerData {
            key: PlayerKey {
                player_address: player.address,
                generation: 0,
            },
            user_id: process
                .read::<u64>(player.address + offsets::player::USER_ID)
                .ok()
                .filter(|value| *value != 0),
            address: character.address,
            character_address: character.address,
            display_name: read_string(process, player.address + offsets::player::DISPLAY_NAME)
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| name.clone()),
            name,
            teammate: team != 0 && team == local_team,
            bot: false,
            health,
            max_health,
            forcefield: character.find_class("ForceField").ok().flatten().is_some(),
            grounded: None,
            visible: None,
            part_visibility: HashMap::new(),
            staff_signal: settings.application.preferences.behavior.staff_detection
                && has_staff_signal(player),
            equipped_ability,
            ability_ready: readiness.ability,
            parry_ready: readiness.parry,
            equipped_tool: (settings.esp.ability_esp || settings.universal.esp.weapons)
                .then(|| read_equipped_tool(character))
                .flatten(),
            distance: root_position.distance(local_position),
            parts,
            part_addresses,
            part_rotations,
            part_sizes,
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
            let mut part_rotations = HashMap::new();
            let mut part_sizes = HashMap::new();
            read_avatar_parts(
                character,
                &mut parts,
                &mut part_addresses,
                &mut part_rotations,
                &mut part_sizes,
            )?;
            let name = character.name().map_err(string_error)?;
            let (health, max_health) = read_health(process, character);
            updated.push(PlayerData {
                key: PlayerKey {
                    player_address: character.address,
                    generation: 0,
                },
                user_id: None,
                address: character.address,
                character_address: character.address,
                display_name: name.clone(),
                name,
                teammate: false,
                bot: true,
                health,
                max_health,
                forcefield: character.find_class("ForceField").ok().flatten().is_some(),
                grounded: None,
                visible: None,
                part_visibility: HashMap::new(),
                staff_signal: false,
                equipped_ability: None,
                ability_ready: false,
                parry_ready: false,
                equipped_tool: (settings.esp.ability_esp || settings.universal.esp.weapons)
                    .then(|| read_equipped_tool(character))
                    .flatten(),
                distance: root_position.distance(local_position),
                parts,
                part_addresses,
                part_rotations,
                part_sizes,
                root_velocity: root.velocity().ok().flatten(),
                position: Some(root_position),
                updated_at_ms: 0,
                sequence: 0,
            });
        }
    }
    Ok(RosterScan {
        local_position,
        local_root_address: local_root.address,
        local_team,
        players: updated,
    })
}

fn read_avatar_parts(
    character: Instance<'_>,
    parts: &mut HashMap<String, crate::shared::math::Vec3>,
    addresses: &mut HashMap<String, usize>,
    rotations: &mut HashMap<String, crate::shared::math::Mat3>,
    sizes: &mut HashMap<String, crate::shared::math::Vec3>,
) -> Result<(), String> {
    for name in __part_names {
        if let Some(part) = character.find_child(name).map_err(string_error)? {
            add_avatar_part(
                part,
                (*name).to_string(),
                parts,
                addresses,
                rotations,
                sizes,
            )?;
        }
    }
    let body_parts = addresses.values().copied().collect::<HashSet<_>>();
    let mut seen = body_parts.clone();
    for (part, _) in character
        .descendants(usize::MAX, u16::MAX)
        .map_err(string_error)?
    {
        if !seen.insert(part.address) {
            continue;
        }
        let class = part.class().map_err(string_error)?;
        let rendered = class == "MeshPart"
            || (class == "Part"
                && part
                    .find_class("SpecialMesh")
                    .map_err(string_error)?
                    .is_some());
        if !rendered {
            continue;
        }
        if !is_avatar_mesh(character, part, &body_parts)? {
            continue;
        }
        let name = part.name().map_err(string_error)?;
        if name == "HumanoidRootPart" {
            continue;
        }
        add_avatar_part(
            part,
            format!("@mesh_{:x}_{name}", part.address),
            parts,
            addresses,
            rotations,
            sizes,
        )?;
    }
    Ok(())
}

fn is_avatar_mesh(
    character: Instance<'_>,
    part: Instance<'_>,
    body_parts: &HashSet<usize>,
) -> Result<bool, String> {
    let mut current = part.parent().map_err(string_error)?;
    let mut accessory = false;
    let mut nested_model = false;
    let mut seen = HashSet::new();
    while let Some(parent) = current {
        if !seen.insert(parent.address) {
            return Ok(false);
        }
        if parent.address == character.address {
            return Ok(accessory || !nested_model);
        }
        if body_parts.contains(&parent.address) {
            return Ok(true);
        }
        match parent.class().map_err(string_error)?.as_str() {
            "Tool" => return Ok(false),
            "Accessory" | "Accoutrement" => accessory = true,
            "Model" => nested_model = true,
            _ => {}
        }
        current = parent.parent().map_err(string_error)?;
    }
    Ok(false)
}

fn add_avatar_part(
    part: Instance<'_>,
    name: String,
    parts: &mut HashMap<String, crate::shared::math::Vec3>,
    addresses: &mut HashMap<String, usize>,
    rotations: &mut HashMap<String, crate::shared::math::Mat3>,
    sizes: &mut HashMap<String, crate::shared::math::Vec3>,
) -> Result<(), String> {
    addresses.insert(name.clone(), part.address);
    if let Some(size) = part.size().map_err(string_error)? {
        sizes.insert(name.clone(), size);
    }
    if let Some(rotation) = part.rotation().map_err(string_error)? {
        rotations.insert(name.clone(), rotation);
    }
    if let Some(position) = part.position().map_err(string_error)? {
        parts.insert(name, position);
    }
    Ok(())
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
