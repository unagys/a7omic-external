use super::*;

#[path = "visibility/geometry.rs"]
mod geometry;

pub(in crate::games::universal::engine) use geometry::{VisibilityObb, segment_intersects_obb};
use geometry::{instance_primitive, read_obb};

const __SCAN_BUDGET: Duration = Duration::from_micros(500);
const __REFRESH_BUDGET: Duration = Duration::from_micros(500);
const __LOCKED_REFRESH_INTERVAL: Duration = Duration::from_millis(4);
const __SCAN_RETRY: Duration = Duration::from_millis(250);
const __REFRESH_INTERVAL: Duration = Duration::from_millis(100);
const __SNAPSHOT_STALE: Duration = Duration::from_millis(750);
const __MAX_PARTS: usize = 25_000;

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
    pub(in crate::games::universal::engine) capability: VisibilityCapability,
    pub(in crate::games::universal::engine) generation: u64,
    pub(in crate::games::universal::engine) age_ms: Option<u64>,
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
    scan: Option<VisibilityScan>,
    refresh: Option<VisibilityRefresh>,
    snapshot: Vec<VisibilityObb>,
    published_at: Option<Instant>,
    next_update_at: Option<Instant>,
    generation: u64,
    capability: VisibilityCapability,
    player_visibility: HashMap<PlayerKey, PlayerVisibility>,
    player_cursor: usize,
    last_background_check: Option<Instant>,
    last_locked_check: Option<(PlayerKey, Instant)>,
}

impl VisibilityCache {
    pub(in crate::games::universal::engine) fn exact_geometry(&self) -> (&[VisibilityObb], u64) {
        (&self.snapshot, self.generation)
    }

    pub(in crate::games::universal::engine) fn idle(
        &mut self,
        players: &[PlayerData],
        now: Instant,
    ) -> (Vec<PlayerData>, VisibilityStatus) {
        (unknown(players), self.status(now))
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::games::universal::engine) fn update(
        &mut self,
        process: &TargetProcess,
        workspace: usize,
        local_root_address: usize,
        players: &[PlayerData],
        camera_position: Option<Vec3>,
        locked: Option<PlayerKey>,
        background_interval: Duration,
        now: Instant,
    ) -> (Vec<PlayerData>, VisibilityStatus) {
        if workspace == 0 || camera_position.is_none() {
            self.scan = None;
            self.refresh = None;
            self.capability = VisibilityCapability::Unsupported;
            return (unknown(players), self.status(now));
        }
        if self.published_at.is_none()
            && self.scan.is_none()
            && self.next_update_at.is_none_or(|next| now >= next)
        {
            let ignored = players
                .iter()
                .flat_map(|player| player.part_addresses.values().copied())
                .collect();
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
        if self.published_at.is_some()
            && self.refresh.is_none()
            && self.next_update_at.is_none_or(|next| now >= next)
        {
            self.refresh = Some(VisibilityRefresh {
                cursor: 0,
                parts: Vec::with_capacity(self.snapshot.len()),
            });
        }
        if self.scan.is_some() {
            self.scan_step(process, now);
        } else {
            self.refresh_step(process, now);
        }

        let status = self.status(now);
        if status.capability != VisibilityCapability::Ready {
            return (unknown(players), status);
        }
        let camera = camera_position.unwrap_or_default();
        let ignored = players
            .iter()
            .flat_map(|player| player.part_addresses.values().copied())
            .collect::<HashSet<_>>();
        let valid_keys = players
            .iter()
            .map(|player| player.key)
            .collect::<HashSet<_>>();
        self.player_visibility
            .retain(|key, _| valid_keys.contains(key));
        if let Some(key) = locked {
            let locked_due = self.last_locked_check.is_none_or(|(previous, sampled)| {
                previous != key
                    || now.saturating_duration_since(sampled) >= __LOCKED_REFRESH_INTERVAL
            });
            if locked_due && let Some(player) = players.iter().find(|player| player.key == key) {
                let visibility = sample_player_visibility(&self.snapshot, &ignored, player, camera);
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
                let visibility = sample_player_visibility(&self.snapshot, &ignored, player, camera);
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
            .collect();
        (players, status)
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
                scan.queue
                    .extend(children.into_iter().map(|child| child.address));
            }
            if !scan.ignored.contains(&address)
                && let Some(primitive) = instance_primitive(process, address)
                && let Some(part) = read_obb(process, address, primitive)
            {
                scan.parts.push(part);
                if scan.parts.len() > __MAX_PARTS {
                    self.scan = None;
                    self.snapshot.clear();
                    self.published_at = None;
                    self.next_update_at = Some(now + __SCAN_RETRY);
                    self.capability = VisibilityCapability::Overflow;
                    return;
                }
            }
            if started.elapsed() >= __SCAN_BUDGET {
                return;
            }
        }

        let Some(scan) = self.scan.take() else {
            return;
        };
        self.snapshot = scan.parts;
        self.published_at = Some(now);
        self.next_update_at = Some(now + __REFRESH_INTERVAL);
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
            } else if let Some(part) =
                read_obb(process, part.address(), part.primitive()).or_else(|| {
                    instance_primitive(process, part.address())
                        .and_then(|primitive| read_obb(process, part.address(), primitive))
                })
            {
                refresh.parts.push(part);
            }
            if started.elapsed() >= __REFRESH_BUDGET {
                return;
            }
        }
        let Some(refresh) = self.refresh.take() else {
            return;
        };
        self.snapshot = refresh.parts;
        self.published_at = Some(now);
        self.next_update_at = Some(now + __REFRESH_INTERVAL);
        self.generation = self.generation.wrapping_add(1).max(1);
        self.capability = VisibilityCapability::Ready;
    }

    fn status(&mut self, now: Instant) -> VisibilityStatus {
        let age_ms = self
            .published_at
            .map(|published| now.saturating_duration_since(published).as_millis() as u64);
        if age_ms.is_some_and(|age| age > __SNAPSHOT_STALE.as_millis() as u64)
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
    geometry: &[VisibilityObb],
    ignored: &HashSet<usize>,
    player: &PlayerData,
    camera: Vec3,
) -> PlayerVisibility {
    let parts = player
        .parts
        .iter()
        .map(|(name, target)| {
            let visible = !geometry.iter().any(|part| {
                !ignored.contains(&part.address()) && segment_intersects_obb(camera, *target, *part)
            });
            (name.clone(), visible)
        })
        .collect::<HashMap<_, _>>();
    let visible = parts
        .get("Head")
        .or_else(|| parts.get("HumanoidRootPart"))
        .copied();
    PlayerVisibility { visible, parts }
}

pub(in crate::games::universal::engine) fn visibility_required(
    settings: &UniversalSettings,
    activity: UniversalActivity,
) -> bool {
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

fn unknown(players: &[PlayerData]) -> Vec<PlayerData> {
    players
        .iter()
        .cloned()
        .map(|mut player| {
            player.visible = None;
            player.part_visibility.clear();
            player
        })
        .collect()
}
