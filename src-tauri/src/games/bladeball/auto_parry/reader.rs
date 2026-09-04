use std::mem::size_of;
use std::time::{Duration, Instant};

use bytemuck::{Pod, Zeroable};

use crate::offsets;
use crate::process::{ProcessIo, TargetProcess, read_value};
use crate::sdk::Instance;
use crate::shared::shared_math::Vec3;

use super::nearest::read_nearest;
pub(super) use super::reader_types::{
    BallGeneration, BallSnapshot, BallSource, ReaderRequest, ReaderSignals,
};

pub(super) const __BLADE_BALL_UNIVERSE_ID: u64 = 4_777_817_887;
const __COOLDOWN_REFRESH: Duration = Duration::from_millis(100);
const __COOLDOWN_THRESHOLD: f32 = 0.4;

#[path = "reader/__state.rs"]
mod __state;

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
    local_root: usize,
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
        let ping_ms = self.read_ping(process);
        let cooldown_active = self.read_cooldown(process, signals.cooldown, now);
        let singularity_active = Instance::new(process, self.local_root)
            .find_child("SingularityCape")
            .ok()
            .map(|marker| marker.is_some());
        let (nearest, nearest_error) = if signals.auto_spam {
            match read_nearest(process, self.workspace, &local_player, player_position) {
                Ok(nearest) => (nearest, None),
                Err(error) => (None, Some(error)),
            }
        } else {
            (None, None)
        };

        let workspace = self.workspace;
        let normal = read_container_children(process, workspace, &mut self.balls, "Balls");
        let training = read_container_children(
            process,
            workspace,
            &mut self.training_balls,
            "TrainingBalls",
        );
        let mut balls = std::mem::take(&mut self.generation.balls);
        let mut normal_local_balls = Vec::new();
        let mut spam_ball = None;
        let mut trigger_ball = None;
        let mut first_normal_real = false;
        let mut first_local = false;
        for (children, source, container) in [
            (&normal, BallSource::Balls, self.balls),
            (&training, BallSource::TrainingBalls, self.training_balls),
        ] {
            for address in children
                .iter()
                .flatten()
                .copied()
                .filter(|address| *address != 0)
            {
                let ball = Instance::new(process, address);
                let Ok((Some(true), target)) = ball.attribute_bool_string("realBall", "target")
                else {
                    continue;
                };
                let target = target.unwrap_or_default();
                let first_trigger = target == local_player && !first_local;
                first_local |= target == local_player;
                if source == BallSource::Balls && target == local_player {
                    normal_local_balls.push(address);
                }
                let first_spam = source == BallSource::Balls && !first_normal_real;
                first_normal_real |= source == BallSource::Balls;
                if target != local_player && !(signals.auto_spam && first_spam) {
                    continue;
                }
                let snapshot = read_ball_snapshot(process, ball, source, container, target);
                if first_trigger {
                    trigger_ball = snapshot.clone();
                }
                if signals.auto_spam && first_spam {
                    spam_ball = snapshot.clone();
                }
                if let Some(snapshot) = snapshot.filter(|snapshot| snapshot.target == local_player)
                {
                    balls.push(snapshot);
                }
            }
        }

        self.generation = BallGeneration {
            balls,
            normal_children: normal,
            normal_local_balls,
            spam_ball,
            trigger_ball,
            nearest,
            nearest_error,
            local_player,
            local_character: self.local_character,
            player_position,
            ping_ms,
            cooldown_active,
            singularity_active,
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

}

pub(super) fn validate_candidate(
    process: &TargetProcess,
    workspace: usize,
    selected: &BallSnapshot,
    local_player: &str,
) -> Option<BallSnapshot> {
    let workspace = Instance::new(process, workspace);
    let container = workspace
        .find_child(selected.source.name())
        .ok()
        .flatten()?;
    if container.address != selected.container {
        return None;
    }
    let candidate = container
        .children()
        .ok()?
        .into_iter()
        .find(|candidate| candidate.address == selected.ball)?;
    let (real, target) = candidate.attribute_bool_string("realBall", "target").ok()?;
    let target = target.filter(|target| target == local_player)?;
    if real != Some(true) {
        return None;
    }
    read_ball_snapshot(
        process,
        candidate,
        selected.source,
        selected.container,
        target,
    )
}

fn read_container_children(
    process: &TargetProcess,
    workspace: usize,
    container: &mut usize,
    name: &str,
) -> Option<Vec<usize>> {
    if *container != 0 {
        let instance = Instance::new(process, *container);
        if instance.name().ok().as_deref() != Some(name)
            || instance
                .parent()
                .ok()
                .flatten()
                .map(|parent| parent.address)
                != Some(workspace)
        {
            *container = 0;
        }
    }
    if *container == 0 {
        *container = Instance::new(process, workspace)
            .find_child(name)
            .ok()
            .flatten()
            .map(|instance| instance.address)
            .unwrap_or_default();
    }
    if *container == 0 {
        return None;
    }
    let result = read_child_addresses(process, *container);
    if result.is_none() {
        *container = 0;
    }
    result
}

fn read_child_addresses(process: &TargetProcess, container: usize) -> Option<Vec<usize>> {
    let list: usize = process
        .read(container.checked_add(offsets::instance::CHILDREN_START)?)
        .ok()?;
    if list == 0 {
        return Some(Vec::new());
    }
    let start: usize = process.read(list).ok()?;
    let end: usize = process
        .read(list.checked_add(offsets::instance::CHILDREN_END)?)
        .ok()?;
    let length = end.checked_sub(start)?;
    if length % 0x10 != 0 || length / 0x10 > 4096 {
        return None;
    }
    (0..length / 0x10)
        .map(|index| process.read(start.checked_add(index * 0x10)?).ok())
        .collect()
}

fn read_ball_snapshot(
    process: &TargetProcess,
    ball: Instance<'_>,
    source: BallSource,
    container: usize,
    target: String,
) -> Option<BallSnapshot> {
    let primitive = ball.primitive().ok().flatten()?;
    let (ball_position, ball_velocity) = read_motion(process, primitive)?;
    Some(BallSnapshot {
        ball: ball.address,
        source,
        container,
        real_ball: true,
        target,
        ball_position,
        ball_velocity,
    })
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

pub(crate) fn blade_ball_loaded<P: ProcessIo + ?Sized>(process: &P, data_model: usize) -> bool {

    if data_model == 0 {
        return false;
    }
    let Some(address) = data_model.checked_add(offsets::data_model::GAME_ID) else {
        return false;
    };
    let mut bytes = [0; std::mem::size_of::<u64>()];
    process.read_bytes(address, &mut bytes).is_ok()
        && u64::from_ne_bytes(bytes) == __BLADE_BALL_UNIVERSE_ID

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
