use std::mem::size_of;
use std::time::{Duration, Instant};

use bytemuck::{Pod, Zeroable};

use crate::offsets;
use crate::process::{TargetProcess, read_value};
use crate::sdk::Instance;
use crate::shared::shared_math::Vec3;

use super::reader_types::{
    AlivePlayerObservation, BallGeneration, BallSnapshot, BallSource, ReaderRequest, ReaderSignals,
};

const __BLADE_BALL_UNIVERSE_ID: u64 = 4_777_817_887;
const __COOLDOWN_REFRESH: Duration = Duration::from_millis(100);
const __COOLDOWN_THRESHOLD: f32 = 0.4;

#[derive(Clone, Copy, Debug, Pod, Zeroable)]
#[repr(C)]
struct BallMotion {
    position: Vec3,
    velocity: Vec3,
}

#[derive(Debug, Default)]
pub(super) struct BallReader {
    data_model: usize,
    workspace: usize,
    balls: usize,
    training_balls: usize,
    local_player: usize,
    local_character: usize,
    local_root_primitive: usize,
    local_name: String,
    ping_item: usize,
    generation: BallGeneration,
    generation_valid: bool,
    cooldown_gradient: usize,
    cooldown_checked_at: Option<Instant>,
}

impl BallReader {
    pub(super) fn begin_scan(&mut self) {
        self.generation_valid = false;
    }

    pub(super) fn completed_generation(&self) -> Option<&BallGeneration> {
        self.generation_valid.then_some(&self.generation)
    }

    pub(super) fn scan(
        &mut self,
        process: &TargetProcess,
        request: ReaderRequest,
        signals: ReaderSignals,
        now: Instant,
    ) -> Option<&BallGeneration> {
        self.generation_valid = false;
        self.refresh_scope(request);
        self.generation.balls.clear();
        if !blade_ball_loaded(process, request.data_model) {
            self.balls = 0;
            self.training_balls = 0;
            return None;
        }
        let (local_player, player_position) = self.read_local_player(process)?;
        let nearest_alive = signals.nearest_alive.then(|| {
            read_nearest_alive(
                process,
                self.workspace,
                self.local_character,
                player_position,
            )
        });
        let nearest_alive = nearest_alive.flatten();
        let ping_ms = self.read_ping(process);
        let cooldown_active = self.read_cooldown(process, signals.cooldown, now);

        let workspace = self.workspace;
        let normal = read_container_children(process, workspace, &mut self.balls, "Balls");
        let training = read_container_children(
            process,
            workspace,
            &mut self.training_balls,
            "TrainingBalls",
        );
        let mut balls = std::mem::take(&mut self.generation.balls);
        for ball in normal {
            if let Some(snapshot) =
                read_ball_snapshot(process, ball, BallSource::Normal, &local_player)
            {
                balls.push(snapshot);
            }
        }
        for ball in training {
            if let Some(snapshot) =
                read_ball_snapshot(process, ball, BallSource::Training, &local_player)
            {
                balls.push(snapshot);
            }
        }

        self.generation = BallGeneration {
            balls,
            local_player,
            player_position,
            nearest_alive,
            ping_ms,
            cooldown_active,
        };
        self.generation_valid = true;
        Some(&self.generation)
    }

    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    fn refresh_scope(&mut self, request: ReaderRequest) {
        if self.data_model == request.data_model && self.workspace == request.workspace {
            return;
        }
        *self = Self {
            data_model: request.data_model,
            workspace: request.workspace,
            ..Self::default()
        };
    }

    fn read_local_player(&mut self, process: &TargetProcess) -> Option<(String, Vec3)> {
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
            self.local_root_primitive = 0;
            self.cooldown_gradient = 0;
            self.cooldown_checked_at = None;
        }
        if self.local_root_primitive == 0 {
            let root = character.find_child("HumanoidRootPart").ok().flatten()?;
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

    fn read_ping(&mut self, process: &TargetProcess) -> f32 {
        if self.ping_item == 0 {
            self.ping_item = find_ping_item(process, self.data_model).unwrap_or_default();
        }
        let Some(ping_ms) = read_ping(process, self.ping_item) else {
            self.ping_item = 0;
            return 0.0;
        };
        ping_ms
    }

    fn read_cooldown(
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
        if stale {
            self.cooldown_gradient =
                find_block_gradient(process, self.local_player).unwrap_or_default();
            self.cooldown_checked_at = Some(now);
        }
        if self.cooldown_gradient == 0 {
            return None;
        }
        let Some(active) = read_cooldown_gradient(process, self.cooldown_gradient) else {
            self.cooldown_gradient = 0;
            return None;
        };
        Some(active)
    }

    pub(super) fn recheck_cooldown(&self, process: &TargetProcess, enabled: bool) -> Option<bool> {
        if !enabled {
            return None;
        }
        let gradient = find_block_gradient(process, self.local_player)?;
        read_cooldown_gradient(process, gradient)
    }
}

pub(super) fn validate_candidate(
    process: &TargetProcess,
    workspace: usize,
    ball: usize,
    source: BallSource,
    local_player: &str,
) -> Option<BallSnapshot> {
    let workspace = Instance::new(process, workspace);
    let container = workspace
        .find_child(source.container_name())
        .ok()
        .flatten()?;
    let children = container.children().ok()?;
    let candidate = children
        .into_iter()
        .find(|candidate| candidate.address == ball)?;
    read_ball_snapshot(process, candidate, source, local_player)
}

fn read_container_children<'a>(
    process: &'a TargetProcess,
    workspace: usize,
    container: &mut usize,
    name: &str,
) -> Vec<Instance<'a>> {
    if *container == 0 {
        *container = Instance::new(process, workspace)
            .find_child(name)
            .ok()
            .flatten()
            .map(|instance| instance.address)
            .unwrap_or_default();
    }
    if *container == 0 {
        return Vec::new();
    }
    match Instance::new(process, *container).children() {
        Ok(children) => children,
        Err(_) => {
            *container = 0;
            Vec::new()
        }
    }
}

fn read_ball_snapshot(
    process: &TargetProcess,
    ball: Instance<'_>,
    source: BallSource,
    local_player: &str,
) -> Option<BallSnapshot> {
    let target = read_strict_target(&ball, local_player)?;
    let pulsed = ball.attribute_bool("Pulsed").ok().flatten();
    let primitive = ball.primitive().ok().flatten()?;
    let (ball_position, ball_velocity) = read_motion(process, primitive)?;
    Some(BallSnapshot {
        ball: ball.address,
        source,
        real_ball: true,
        pulsed,
        target,
        ball_position,
        ball_velocity,
    })
}

fn read_nearest_alive(
    process: &TargetProcess,
    workspace: usize,
    local_character: usize,
    local_position: Vec3,
) -> Option<AlivePlayerObservation> {
    let alive = Instance::new(process, workspace)
        .find_child("Alive")
        .ok()
        .flatten()?;
    alive
        .children()
        .ok()?
        .into_iter()
        .filter(|character| character.address != local_character)
        .filter_map(|character| {
            let root = character.find_child("HumanoidRootPart").ok().flatten()?;
            let root_primitive = root.primitive().ok().flatten()?;
            let (position, velocity) = read_motion(process, root_primitive)?;
            let distance_to_local = position.distance(local_position);
            distance_to_local.is_finite().then_some(AlivePlayerObservation {
                character: character.address,
                root_primitive,
                position,
                velocity,
                distance_to_local,
            })
        })
        .min_by(|left, right| left.distance_to_local.total_cmp(&right.distance_to_local))
}

fn read_strict_target(ball: &Instance<'_>, local_player: &str) -> Option<String> {
    let (real_ball, target) = ball
        .attribute_bool_string("realBall", "target")
        .ok()
        .unwrap_or_default();
    if real_ball != Some(true) {
        return None;
    }
    target.filter(|target| target == local_player)
}

fn find_block_gradient(process: &TargetProcess, local_player: usize) -> Option<usize> {
    let player = Instance::new(process, local_player);
    let player_gui = player.find_child("PlayerGui").ok().flatten()?;
    let hotbar = player_gui.find_child("Hotbar").ok().flatten()?;
    let block = hotbar.find_child("Block").ok().flatten()?;
    block
        .find_class("UIGradient")
        .ok()
        .flatten()
        .map(|gradient| gradient.address)
}

fn read_cooldown_gradient(process: &TargetProcess, gradient: usize) -> Option<bool> {
    gradient
        .checked_add(offsets::ui_gradient::OFFSET + size_of::<f32>())
        .and_then(|address| process.read::<f32>(address).ok())
        .filter(|value| value.is_finite() && (-1.0..=1.0).contains(value))
        .map(|component| component < __COOLDOWN_THRESHOLD)
}

pub(super) fn blade_ball_loaded(process: &TargetProcess, data_model: usize) -> bool {
    data_model
        .checked_add(offsets::data_model::GAME_ID)
        .and_then(|address| process.read::<u64>(address).ok())
        .is_some_and(|universe_id| universe_id == __BLADE_BALL_UNIVERSE_ID)
}

fn read_motion(process: &TargetProcess, primitive: usize) -> Option<(Vec3, Vec3)> {
    let position = primitive.checked_add(offsets::primitive::POSITION)?;
    let motion = if offsets::primitive::ASSEMBLY_LINEAR_VELOCITY
        == offsets::primitive::POSITION + std::mem::size_of::<Vec3>()
    {
        process.read::<BallMotion>(position).ok()?
    } else {
        BallMotion {
            position: process.read(position).ok()?,
            velocity: process
                .read(primitive.checked_add(offsets::primitive::ASSEMBLY_LINEAR_VELOCITY)?)
                .ok()?,
        }
    };
    (valid_vec(motion.position) && valid_vec(motion.velocity))
        .then_some((motion.position, motion.velocity))
}

fn find_ping_item(process: &TargetProcess, data_model: usize) -> Option<usize> {
    let stats = Instance::new(process, data_model)
        .find_class("Stats")
        .ok()
        .flatten()?;
    find_path(stats, &["Network", "ServerStatsItem", "Data Ping"]).map(|item| item.address)
}

fn find_path<'a>(mut instance: Instance<'a>, path: &[&str]) -> Option<Instance<'a>> {
    for name in path {
        instance = instance.find_child(name).ok().flatten()?;
    }
    Some(instance)
}

fn read_ping(process: &TargetProcess, item: usize) -> Option<f32> {
    let address = item.checked_add(offsets::stats_item::VALUE)?;
    let value = process
        .read::<f64>(address)
        .ok()
        .filter(|value| value.is_finite() && (0.01..=100_000.0).contains(value))
        .map(|value| value as f32)
        .or_else(|| {
            process
                .read::<u64>(address)
                .ok()
                .filter(|value| (1..=100_000).contains(value))
                .map(|value| value as f32)
        })
        .or_else(|| {
            process
                .read::<f32>(address)
                .ok()
                .filter(|value| value.is_finite() && (0.01..=100_000.0).contains(value))
        })?;
    let milliseconds = if value < 1.0 { value * 1_000.0 } else { value };
    (milliseconds <= 2_000.0).then_some(milliseconds)
}

fn valid_vec(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}
