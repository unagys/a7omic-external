#![allow(non_upper_case_globals)]

use std::sync::Arc;

pub(super) use super::visibility_geometry::{VisibilityObb, segment_intersects_obb};
use super::visibility_geometry::{VisibilityRayFrame, VisibilityRays, instance_primitive, read_obb};
use super::*;

const scan_budget: Duration = Duration::from_micros(500);
const refresh_budget: Duration = Duration::from_micros(500);
const locked_refresh_interval: Duration = Duration::from_millis(4);
const scan_retry: Duration = Duration::from_millis(250);
const refresh_interval: Duration = Duration::from_millis(100);
const snapshot_stale: Duration = Duration::from_millis(750);
const max_parts: usize = 25_000;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VisibilityCapability {
    Scanning,
    Ready,
    Stale,
    Overflow,
    #[default]
    Unsupported,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct VisibilityStatus {
    pub(super) capability: VisibilityCapability,
    pub(super) generation: u64,
    pub(super) age_ms: Option<u64>,
}

struct VisibilityScan {
    queue: VecDeque<usize>,
    seen: HashSet<usize>,
    ignored: HashSet<usize>,
    ignored_roots: HashSet<usize>,
    parts: Vec<VisibilityObb>,
}

struct VisibilityRefresh {
    cursor: usize,
    parts: Vec<VisibilityObb>,
}

#[derive(Clone, Debug)]
struct PlayerVisibility {
    visible: Option<bool>,
    parts: HashMap<String, bool>,
}

#[derive(Default)]
pub(crate) struct VisibilityCache {
    rays: VisibilityRays,
    scan: Option<VisibilityScan>,
    refresh: Option<VisibilityRefresh>,
    snapshot: Vec<VisibilityObb>,
    published_at: Option<Instant>,
    next_update_at: Option<Instant>,
    generation: u64,
    capability: VisibilityCapability,
    player_visibility: HashMap<PlayerKey, PlayerVisibility>,
    player_layout: Vec<(PlayerKey, usize, u64)>,
    ignored_parts: HashSet<usize>,
    valid_players: HashSet<PlayerKey>,
    player_cursor: usize,
    last_background_check: Option<Instant>,
    last_locked_check: Option<(PlayerKey, Instant)>,
}

impl VisibilityCache {
    pub(super) fn exact_geometry(&self) -> (&[VisibilityObb], u64) {

        (&self.snapshot, self.generation)

    }

    pub(super) fn idle(&mut self, players: &Arc<[PlayerData]>, now: Instant) -> (Arc<[PlayerData]>, VisibilityStatus) {

        self.rays.clear();
        (unknown(players), self.status(now))

    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn update(
        &mut self,
        process: &TargetProcess,
        workspace: usize,
        local_root_address: usize,
        players: &Arc<[PlayerData]>,
        camera_position: Option<Vec3>,
        locked: Option<PlayerKey>,
        background_interval: Duration,
        now: Instant,
    ) -> (Arc<[PlayerData]>, VisibilityStatus) {

        if workspace == 0 || camera_position.is_none() {

            self.rays.clear();
            self.scan = None;
            self.refresh = None;
            self.capability = VisibilityCapability::Unsupported;
            return (unknown(players), self.status(now));

        }
        if self.published_at.is_none() && self.scan.is_none() && self.next_update_at.is_none_or(|next| now >= next) {

            let ignored = players.iter().flat_map(|player| player.part_addresses.values().copied()).collect();
            let mut ignored_roots = players
                .iter()
                .map(|player| player.character_address)
                .filter(|address| *address != 0)
                .collect::<HashSet<_>>();
            if local_root_address != 0
                && let Ok(Some(character)) = Instance::new(process, local_root_address).parent()
            {
                ignored_roots.insert(character.address);
            }
            self.scan = Some(VisibilityScan {
                queue: VecDeque::from([workspace]),
                seen: HashSet::new(),
                ignored,
                ignored_roots,
                parts: Vec::new(),
            });
            if self.published_at.is_none() {
                self.capability = VisibilityCapability::Scanning;
            }

        }
        if self.published_at.is_some() && self.refresh.is_none() && self.next_update_at.is_none_or(|next| now >= next) {
            self.refresh = Some(VisibilityRefresh { cursor: 0, parts: Vec::with_capacity(self.snapshot.len()) });
        }
        if self.scan.is_some() {
            self.scan_step(process, now);
        } else {
            self.refresh_step(process, now);
        }

        let status = self.status(now);
        if status.capability != VisibilityCapability::Ready {

            self.rays.clear();
            return (unknown(players), status);

        }
        let camera = camera_position.unwrap_or_default();
        self.refresh_players(players);
        self.player_visibility.retain(|key, _| self.valid_players.contains(key));
        let mut rays = self.rays.frame(&self.snapshot, camera, self.generation);
        if let Some(key) = locked {

            let locked_due = self.last_locked_check.is_none_or(|(previous, sampled)| {
                previous != key || now.saturating_duration_since(sampled) >= locked_refresh_interval
            });
            if locked_due && let Some(player) = players.iter().find(|player| player.key == key) {

                let visibility = sample_player_visibility(&mut rays, &self.ignored_parts, player);
                self.player_visibility.insert(key, visibility);
                self.last_locked_check = Some((key, now));

            }

        } else {
            self.last_locked_check = None;
        }
        let background_due = self
            .last_background_check
            .is_none_or(|sampled| now.saturating_duration_since(sampled) >= background_interval);
        if background_due && !players.is_empty() {

            self.last_background_check = Some(now);
            let mut sampled = None;
            for offset in 0..players.len() {

                let index = (self.player_cursor + offset) % players.len();
                if Some(players[index].key) != locked {

                    sampled = Some(index);
                    break;

                }

            }
            if let Some(index) = sampled {

                let player = &players[index];
                let visibility = sample_player_visibility(&mut rays, &self.ignored_parts, player);
                self.player_visibility.insert(player.key, visibility);
                self.player_cursor = (index + 1) % players.len();

            }

        }
        let players = players
            .iter()
            .cloned()
            .map(|mut player| {

                if let Some(visibility) = self.player_visibility.get(&player.key) {

                    player.part_visibility = visibility.parts.clone();
                    player.visible = visibility.visible;

                } else {

                    player.part_visibility.clear();
                    player.visible = None;

                }
                player

            })
            .collect::<Vec<_>>();
        (Arc::from(players), status)

    }

    fn refresh_players(&mut self, players: &[PlayerData]) {

        // discovery owns address generations; motion only updates values.
        let layout = |player: &PlayerData| (player.key, player.character_address, player.parts_generation);
        if self.player_layout.len() == players.len()
            && self.player_layout.iter().zip(players).all(|(cached, player)| *cached == layout(player))
        {
            return;
        }

        self.player_layout.clear();
        self.player_layout.extend(players.iter().map(layout));
        self.ignored_parts.clear();
        self.ignored_parts.extend(players.iter().flat_map(|player| player.part_addresses.values().copied()));
        self.valid_players.clear();
        self.valid_players.extend(players.iter().map(|player| player.key));

    }

    fn scan_step(&mut self, process: &TargetProcess, now: Instant) {

        let Some(scan) = self.scan.as_mut() else {
            return;
        };
        let started = Instant::now();
        while let Some(address) = scan.queue.pop_front() {

            if !scan.seen.insert(address) {
                continue;
            }
            if scan.ignored_roots.contains(&address) {
                continue;
            }
            let instance = Instance::new(process, address);
            if let Ok(children) = instance.children() {
                scan.queue.extend(children.into_iter().map(|child| child.address));
            }
            if !scan.ignored.contains(&address)
                && let Some(primitive) = instance_primitive(process, address)
                && let Some(part) = read_obb(process, address, primitive)
            {

                scan.parts.push(part);
                if scan.parts.len() > max_parts {

                    self.scan = None;
                    self.snapshot.clear();
                    self.published_at = None;
                    self.next_update_at = Some(now + scan_retry);
                    self.capability = VisibilityCapability::Overflow;
                    return;

                }

            }
            if started.elapsed() >= scan_budget {
                return;
            }

        }

        let Some(scan) = self.scan.take() else {
            return;
        };
        self.snapshot = scan.parts;
        self.published_at = Some(now);
        self.next_update_at = Some(now + refresh_interval);
        self.generation = self.generation.wrapping_add(1).max(1);
        self.capability = VisibilityCapability::Ready;

    }

    fn refresh_step(&mut self, process: &TargetProcess, now: Instant) {

        let Some(refresh) = self.refresh.as_mut() else {
            return;
        };
        let started = Instant::now();
        while let Some(part) = self.snapshot.get(refresh.cursor).copied() {

            refresh.cursor += 1;
            if part.anchored() {
                refresh.parts.push(part);
            } else if let Some(part) = read_obb(process, part.address(), part.primitive()).or_else(|| {
                instance_primitive(process, part.address())
                    .and_then(|primitive| read_obb(process, part.address(), primitive))
            }) {
                refresh.parts.push(part);
            }
            if started.elapsed() >= refresh_budget {
                return;
            }

        }
        let Some(refresh) = self.refresh.take() else {
            return;
        };
        self.snapshot = refresh.parts;
        self.published_at = Some(now);
        self.next_update_at = Some(now + refresh_interval);
        self.generation = self.generation.wrapping_add(1).max(1);
        self.capability = VisibilityCapability::Ready;

    }

    fn status(&mut self, now: Instant) -> VisibilityStatus {

        let age_ms = self.published_at.map(|published| now.saturating_duration_since(published).as_millis() as u64);
        if age_ms.is_some_and(|age| age > snapshot_stale.as_millis() as u64)
            && self.capability == VisibilityCapability::Ready
        {
            self.capability = VisibilityCapability::Stale;
        }
        VisibilityStatus {
            capability: self.capability,
            generation: self.generation,
            age_ms,
        }

    }
}

fn sample_player_visibility(
    rays: &mut VisibilityRayFrame<'_>,
    ignored: &HashSet<usize>,
    player: &PlayerData,
) -> PlayerVisibility {

    let parts = player
        .parts
        .iter()
        .map(|(name, target)| {

            let visible = !rays.occluded(*target, ignored);
            (name.clone(), visible)

        })
        .collect::<HashMap<_, _>>();
    let visible = parts.get("Head").or_else(|| parts.get("HumanoidRootPart")).copied();
    PlayerVisibility { visible, parts }

}

pub(super) fn visibility_required(settings: &UniversalSettings, activity: UniversalActivity) -> bool {

    let legacy = settings.combat_v2.runtime_mode != UniversalCombatRuntimeMode::V2
        && ((activity.aimbot && settings.aimbot.wallcheck)
            || (activity.silent_aim && settings.silent_aim.wallcheck)
            || (activity.triggerbot && settings.triggerbot.wallcheck));
    let v2 = settings.combat_v2.runtime_mode != UniversalCombatRuntimeMode::Legacy
        && ((activity.aimbot && settings.combat_v2.aimbot.targeting.wallcheck)
            || (activity.silent_aim && settings.combat_v2.silent.targeting.wallcheck)
            || (activity.triggerbot && settings.combat_v2.trigger.targeting.wallcheck));
    legacy || v2 || (settings.esp.enabled && settings.esp.wallcheck)

}

fn unknown(players: &Arc<[PlayerData]>) -> Arc<[PlayerData]> {

    if players.iter().all(|player| player.visible.is_none() && player.part_visibility.is_empty()) {
        return players.clone();
    }
    let mut players = players.clone();
    for player in Arc::make_mut(&mut players) {

        player.visible = None;
        player.part_visibility.clear();

    }
    players

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/engine/visibility_sharing.rs"]
mod sharing_tests;
