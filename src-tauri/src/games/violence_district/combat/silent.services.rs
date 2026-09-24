pub(crate) mod __silent {
use std::time::{Duration, Instant};

use crate::games::universal::engine::combat::{
    CombatDecision, CombatFrame, CombatInputOwner, DispatchReceipt, SilentDispatchPhase,
};
use crate::process::TargetProcess;
use crate::services::players::{PlayerLifeState, PlayerSnapshot};
use crate::shared::shared_math::Vec2;

pub(super) const __passive_cooldown_color: [u8; 4] = [255, 210, 64, 255];

/**begin current weapon aim mode */
pub(crate) fn aiming(local: Option<&PlayerSnapshot>, now_ms: u64) -> bool {
    input_error(local, now_ms).is_none()
        && local.is_some_and(|player| player.control.weapon_aiming == Some(true))
}

/**begin current spear passive availability */
pub(crate) fn passive(local: Option<&PlayerSnapshot>, now_ms: u64) -> Option<bool> {
    use super::__action_types::{fresh, fresh_state};

    let local = local?;
    if local.character_address == 0
        || local.key.generation == 0
        || !fresh(local.updated_at_ms, now_ms)
        || !fresh_state(local.state_updated_at_ms, now_ms)
        || local.control.weapon_aiming.is_none()
    {
        return None;
    }
    local.control.spear_passive
}

/**begin live spear passive label */
pub(super) fn draw_passive(
    frame: &mut crate::shared::frame::RenderFrame,
    local: Option<&PlayerSnapshot>,
    now_ms: u64,
) {
    use crate::shared::frame::DrawCommand;

    if frame.width < 320 || frame.height < 120 {
        return;
    }
    let (text, color) = match passive(local, now_ms) {
        Some(true) => ("Spear passive ready", [137, 207, 255, 255]),
        Some(false) => ("Spear passive inactive", __passive_cooldown_color),
        None => ("Spear passive unavailable", [168, 174, 183, 255]),
    };
    let width = 220.0;
    let center = frame.width as f32 * 0.5;
    let top = frame.height as f32 - 78.0;
    frame.commands.push(DrawCommand::FilledRoundedRect {
        min: Vec2 {
            x: center - width * 0.5,
            y: top,
        },
        max: Vec2 {
            x: center + width * 0.5,
            y: top + 26.0,
        },
        radius: 5.0,
        color: [8, 13, 16, 210],
    });
    crate::shared::render::push_text_with_outline(
        &mut frame.commands,
        Vec2 {
            x: center,
            y: top + 18.0,
        },
        text.to_string(),
        color,
        true,
        12.0,
        true,
    );
}

/**begin selected character label */
pub(super) fn draw_target(
    frame: &mut crate::shared::frame::RenderFrame,
    player: &PlayerSnapshot,
    matrix: crate::shared::shared_math::Mat4,
    bounds: crate::process::WindowBounds,
    color: [u8; 4],
) {
    use crate::shared::frame::DrawCommand;
    let Some((min, max)) = crate::games::esp::projected_avatar_bounds(player, matrix, bounds)
    else {
        return;
    };
    let text = format!("Selected · {:.0}m", player.distance * 0.28);
    let width = text.chars().count() as f32 * 7.0 + 16.0;
    if bounds.width as f32 <= width + 8.0 || bounds.height < 32 {
        return;
    }
    let left = if max.x + width + 12.0 < bounds.width as f32 {
        max.x + 12.0
    } else {
        min.x - width - 12.0
    }
    .clamp(4.0, bounds.width as f32 - width - 4.0);
    let top = ((min.y + max.y) * 0.5 - 12.0).clamp(4.0, bounds.height as f32 - 28.0);
    frame.commands.push(DrawCommand::FilledRoundedRect {
        min: Vec2 { x: left, y: top },
        max: Vec2 {
            x: left + width,
            y: top + 24.0,
        },
        radius: 5.0,
        color: [8, 13, 16, 200],
    });
    crate::shared::render::push_text_with_outline(
        &mut frame.commands,
        Vec2 {
            x: left + width * 0.5,
            y: top + 17.0,
        },
        text,
        color,
        true,
        12.0,
        true,
    );
}

/**begin local input eligibility */
pub(crate) fn input_error(local: Option<&PlayerSnapshot>, now_ms: u64) -> Option<&'static str> {
    use super::__action_types::{fresh, fresh_state};
    use super::player_role::{ViolenceDistrictRole, can_act, detect_player_role};

    let Some(local) = local else {
        return Some("VD local character is unavailable");
    };
    if local.character_address == 0 || local.position.is_none() {
        Some("VD local character position is unavailable")
    } else if !local.health.is_finite() || local.health <= 0.0 {
        Some("VD local character is not alive")
    } else if matches!(
        local.life_state,
        PlayerLifeState::Downed | PlayerLifeState::Carried | PlayerLifeState::Hooked
    ) {
        Some("VD local character cannot act")
    } else if !matches!(
        detect_player_role(local),
        ViolenceDistrictRole::Killer | ViolenceDistrictRole::Survivor
    ) {
        Some("VD local character role is unavailable")
    } else if !fresh(local.updated_at_ms, now_ms) {
        Some("VD local character snapshot is stale")
    } else if !fresh_state(local.state_updated_at_ms, now_ms) {
        Some("VD local action state is unavailable or stale")
    } else if !can_act(local) {
        Some("VD local character cannot act")
    } else {
        None
    }
}

mod worker {
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::platform::roblox::{Instance, read_string};
use crate::process::{ProcessError, ProcessIo, TargetProcess};
use crate::services::players::PlayerKey;

mod spear {
use std::collections::{HashSet, VecDeque};
use std::time::Instant;

pub(super) const __version: &str = "version-e7d81637d42c4b23";
pub(super) const __sha256: &str =
    "1434af7e4365aaa795ee566a9fde833592cf43d83f62648930d7da4c33319905";
const __item_table: usize = 0x6c27b80;
const __vector: usize = 0x88a8880;
const __double: usize = 0x88a87e0;
const __tuple: usize = 0x88a8e90;

pub(super) trait Memory {
    fn base(&self) -> usize;
    fn read(&self, address: usize, bytes: &mut [u8]) -> Result<(), String>;
    fn image(&self, address: usize, bytes: &mut [u8]) -> Result<(), String>;
    fn writable(&self, address: usize, count: usize) -> Result<(), String>;
    fn write(
        &self,
        address: usize,
        bytes: &[u8],
        check: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String>;
}

/**begin bounded native data copy */
pub(super) fn read<const N: usize>(
    memory: &impl Memory,
    address: usize,
) -> Result<[u8; N], String> {
    let mut bytes = [0; N];
    memory.read(address, &mut bytes)?;
    Ok(bytes)
}

/**begin native pointer copy */
pub(super) fn pointer(memory: &impl Memory, address: usize) -> Result<usize, String> {
    Ok(word(&read::<8>(memory, address)?, 0))
}

pub(super) fn word(bytes: &[u8], offset: usize) -> usize {
    usize::from_le_bytes(
        bytes[offset..offset + 8]
            .try_into()
            .expect("bounded native record"),
    )
}

/**begin native vector copy */
pub(super) fn vector(bytes: &[u8]) -> [f32; 3] {
    std::array::from_fn(|axis| {
        f32::from_le_bytes(
            bytes[axis * 4..axis * 4 + 4]
                .try_into()
                .expect("bounded Vector3"),
        )
    })
}

/**begin native class validation */
pub(super) fn require_class(
    memory: &impl Memory,
    address: usize,
    expected: &str,
) -> Result<(), String> {
    let table = pointer(memory, address)?;
    let mut slot = [0; 8];
    memory.image(
        table.checked_sub(8).ok_or("native vtable underflow")?,
        &mut slot,
    )?;
    let locator = word(&slot, 0);
    let mut info = [0; 24];
    memory.image(locator, &mut info)?;
    let field = |offset| u32::from_le_bytes(info[offset..offset + 4].try_into().unwrap()) as usize;
    if field(0) != 1 || field(4) != 0 || memory.base().checked_add(field(20)) != Some(locator) {
        return Err("native class locator changed".into());
    }
    let mut name = [0; 128];
    let address = memory
        .base()
        .checked_add(field(12))
        .and_then(|address| address.checked_add(16))
        .ok_or("native class address overflow")?;
    memory.image(address, &mut name)?;
    if expected.len() >= name.len()
        || name[..expected.len()] != *expected.as_bytes()
        || name[expected.len()] != 0
    {
        return Err(format!("native object is not {expected}"));
    }
    Ok(())
}

/**begin selected point distance */
pub(super) fn distance(left: [f32; 3], right: [f32; 3]) -> f32 {
    left.iter()
        .zip(right)
        .map(|(left, right)| (left - right).powi(2))
        .sum::<f32>()
        .sqrt()
}

/**begin spear trajectory */
pub(super) fn direction(origin: [f32; 3], point: [f32; 3], speed: f64) -> Result<[f32; 3], String> {
    if !speed.is_finite() || !(100.0..=200.0).contains(&speed) {
        return Err("spear trajectory inputs are unavailable".into());
    }
    // source-tuned compensation; actual hit acceptance is checked separately.
    let gravity = if speed >= 160.0 { 96.5 } else { 96.05 };
    crate::games::violence_district::__prediction::low_arc(origin, point, speed, gravity)
        .map(|prediction| prediction.direction)
        .map_err(|reason| reason.message().into())
}

type Key = (usize, usize, usize);

pub(super) struct Queue {
    replica: usize,
    network: usize,
    remote: usize,
    parent: usize,
    root: usize,
    root_table: usize,
    replica_table: usize,
    remote_table: usize,
    consumed: HashSet<Key>,
    recent: VecDeque<Key>,
    pub(super) attempts: u64,
}

pub(super) struct Candidate {
    captured_at: Instant,
    key: Key,
    begin: usize,
    slot: usize,
    item: [u8; 200],
    outer_at: usize,
    outer: [u8; 80],
    tuple_at: usize,
    tuple: [u8; 24],
    data_at: usize,
    data: [u8; 240],
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Receipt {
    pub(super) attempt: u64,
    pub(super) readback: bool,
    pub(super) origin: [f32; 3],
    pub(super) direction: [f32; 3],
    pub(super) speed: f64,
    pub(super) elapsed_us: u128,
    pub(super) write_us: u128,
    pub(super) commit_us: u128,
}

impl Queue {
    pub(super) fn open(
        memory: &impl Memory,
        replica: usize,
        network: usize,
        remote: usize,
        parent: usize,
    ) -> Result<Self, String> {
        require_class(memory, replica, ".?AVClientReplicator@Network@RBX@@")?;
        require_class(memory, remote, ".?AVRemoteEvent@RBX@@")?;
        let root = pointer(memory, replica + 0x3898)?;
        require_class(memory, root, ".?AVMegaReplicator@Network@RBX@@")?;
        let mut slots = [0; 16];
        memory.image(memory.base() + __item_table - 8, &mut slots)?;
        if word(&slots, 0) != memory.base() + 0x7374138
            || word(&slots, 8) != memory.base() + 0x46195a0
        {
            return Err("spear item metadata does not match the supported client".into());
        }
        let queue = Self {
            replica,
            network,
            remote,
            parent,
            root,
            root_table: pointer(memory, root)?,
            replica_table: pointer(memory, replica)?,
            remote_table: pointer(memory, remote)?,
            consumed: HashSet::new(),
            recent: VecDeque::new(),
            attempts: 0,
        };
        queue.check(memory)?;
        Ok(queue)
    }

    pub(super) fn check(&self, memory: &impl Memory) -> Result<(), String> {
        for (address, value) in [
            (self.replica, self.replica_table),
            (self.replica + 0x68, self.network),
            (self.replica + 0x3898, self.root),
            (self.root, self.root_table),
            (self.remote, self.remote_table),
            (self.remote + 0x68, self.parent),
        ] {
            if pointer(memory, address)? != value {
                return Err("spear native ownership changed".into());
            }
        }
        Ok(())
    }

    pub(super) fn next(&self, memory: &impl Memory) -> Result<Option<Candidate>, String> {
        let bounds = read::<24>(memory, self.root + 0x828)?;
        let (begin, end, capacity) = (word(&bounds, 0), word(&bounds, 8), word(&bounds, 16));
        let span = end.checked_sub(begin).ok_or("spear queue range changed")?;
        if capacity < end || span % 8 != 0 || span > 256 * 8 {
            return Err("spear queue bounds changed".into());
        }
        if span == 0 {
            return Ok(None);
        }
        let mut items = [0; 2048];
        memory.read(begin, &mut items[..span])?;
        for (index, slot) in items[..span].chunks_exact(8).enumerate().rev() {
            let address = word(slot, 0);
            let Ok(item) = read::<200>(memory, address) else {
                continue;
            };
            if word(&item, 0) != memory.base() + __item_table || word(&item, 0x88) != self.remote {
                continue;
            }
            let key = (address, word(&item, 0x50), word(&item, 0x58));
            if self.consumed.contains(&key) {
                continue;
            }
            return Candidate::open(memory, key, begin, begin + index * 8, item).map(Some);
        }
        Ok(None)
    }

    pub(super) fn redirect(
        &mut self,
        memory: &impl Memory,
        candidate: Candidate,
        point: [f32; 3],
        current: impl FnOnce() -> bool,
    ) -> Result<Receipt, String> {
        if self.consumed.contains(&candidate.key) {
            return Err("spear item was already attempted".into());
        }
        let origin = vector(&candidate.data[176..188]);
        let speed = f64::from_le_bytes(candidate.data[96..104].try_into().unwrap());
        let direction = direction(origin, point, speed)?;
        memory.writable(candidate.data_at + 16, 12)?;
        let mut expected = candidate.data;
        for axis in 0..3 {
            expected[16 + axis * 4..20 + axis * 4].copy_from_slice(&direction[axis].to_le_bytes());
        }
        let mut commit_started = None;
        let write_started = Instant::now();
        memory.write(candidate.data_at + 16, &expected[16..28], || {
            // authorization can race serialization; check ownership after it completes.
            candidate.check(memory, self)?;
            if !current() {
                return Err("spear selection changed before write".into());
            }
            commit_started = Some(Instant::now());
            // failed and partial writes are consumed too.
            self.consumed.insert(candidate.key);
            self.recent.push_back(candidate.key);
            if self.recent.len() > 4096
                && let Some(old) = self.recent.pop_front()
            {
                self.consumed.remove(&old);
            }
            self.attempts = self.attempts.saturating_add(1);
            Ok(())
        })?;
        let write_us = write_started.elapsed().as_micros();
        let commit_us = commit_started
            .ok_or("spear write skipped its final validation")?
            .elapsed()
            .as_micros();
        let readback = read::<240>(memory, candidate.data_at).is_ok_and(|bytes| bytes == expected)
            && read::<200>(memory, candidate.key.0).is_ok_and(|bytes| bytes == candidate.item)
            && read::<24>(memory, candidate.tuple_at).is_ok_and(|bytes| bytes == candidate.tuple)
            && read::<80>(memory, candidate.outer_at).is_ok_and(|bytes| bytes == candidate.outer);
        Ok(Receipt {
            attempt: self.attempts,
            readback,
            origin,
            direction,
            speed,
            elapsed_us: candidate.captured_at.elapsed().as_micros(),
            write_us,
            commit_us,
        })
    }
}

impl Candidate {
    fn open(
        memory: &impl Memory,
        key: Key,
        begin: usize,
        slot: usize,
        item: [u8; 200],
    ) -> Result<Self, String> {
        let captured_at = Instant::now();
        if item[0x48] != 0
            || word(&item, 0x60) != 0
            || word(&item, 0x98) != memory.base() + 0x80c7930
        {
            return Err("spear item has already been cached or changed".into());
        }
        let outer_at = word(&item, 0xa0);
        if outer_at.checked_add(80) != Some(word(&item, 0xa8))
            || word(&item, 0xb0) < word(&item, 0xa8)
        {
            return Err("spear outer tuple changed".into());
        }
        let outer = read::<80>(memory, outer_at)?;
        if word(&outer, 0) != memory.base() + __tuple || word(&outer, 8) == 0 {
            return Err("spear tuple type changed".into());
        }
        let tuple_at = word(&outer, 16);
        let tuple = read::<24>(memory, tuple_at)?;
        let data_at = word(&tuple, 0);
        if data_at.checked_add(240) != Some(word(&tuple, 8)) || word(&tuple, 16) < word(&tuple, 8) {
            return Err("spear argument count changed".into());
        }
        let data = read::<240>(memory, data_at)?;
        for (index, kind) in [__vector, __double, __vector].into_iter().enumerate() {
            if word(&data, index * 80) != memory.base() + kind || word(&data, index * 80 + 8) == 0 {
                return Err("spear argument type changed".into());
            }
        }
        let norm = vector(&data[16..28])
            .iter()
            .map(|value| value * value)
            .sum::<f32>()
            .sqrt();
        if !norm.is_finite() || !(0.995..=1.005).contains(&norm) {
            return Err("spear direction is not a unit vector".into());
        }
        Ok(Self {
            captured_at,
            key,
            begin,
            slot,
            item,
            outer_at,
            outer,
            tuple_at,
            tuple,
            data_at,
            data,
        })
    }

    fn check(&self, memory: &impl Memory, queue: &Queue) -> Result<(), String> {
        if pointer(memory, queue.replica + 0x3898)? != queue.root {
            return Err("spear queue owner changed".into());
        }
        let bounds = read::<24>(memory, queue.root + 0x828)?;
        let (begin, end, capacity) = (word(&bounds, 0), word(&bounds, 8), word(&bounds, 16));
        if begin != self.begin
            || end <= self.slot
            || end > capacity
            || end.saturating_sub(begin) > 256 * 8
            || pointer(memory, self.slot)? != self.key.0
        {
            return Err("spear item left its original queue slot".into());
        }
        if read::<24>(memory, self.tuple_at)? != self.tuple
            || read::<80>(memory, self.outer_at)? != self.outer
            || read::<240>(memory, self.data_at)? != self.data
            || read::<200>(memory, self.key.0)? != self.item
        {
            return Err("spear arguments changed before write".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use super::*;

const __base: usize = 0x1_0000_0000;
const __root: usize = 0x10000;
const __replica: usize = 0x20000;
const __remote: usize = 0x30000;
const __slots: usize = 0x40000;
const __item: usize = 0x50000;
const __outer: usize = 0x60000;
const __tuple_at: usize = 0x70000;
const __data: usize = 0x80000;

#[derive(Default)]
struct Bytes {
    bytes: RefCell<BTreeMap<usize, u8>>,
    writable: Cell<bool>,
    partial: Cell<bool>,
    serialize_before_check: Cell<bool>,
    writes: Cell<usize>,
}

impl Bytes {
    fn put(&self, address: usize, value: &[u8]) {
        self.bytes.borrow_mut().extend(
            value
                .iter()
                .enumerate()
                .map(|(index, value)| (address + index, *value)),
        );
    }

    fn word(&self, address: usize, value: usize) {
        self.put(address, &value.to_le_bytes());
    }

    fn class(&self, address: usize, index: usize, name: &str) {
        let table = __base + 0x1000 * index;
        let locator = table + 0x100;
        let descriptor = table + 0x200;
        self.word(address, table);
        self.word(table - 8, locator);
        self.put(locator, &[0; 24]);
        self.put(locator, &1u32.to_le_bytes());
        self.put(locator + 12, &((descriptor - __base) as u32).to_le_bytes());
        self.put(locator + 20, &((locator - __base) as u32).to_le_bytes());
        self.put(descriptor + 16, &[0; 128]);
        self.put(descriptor + 16, name.as_bytes());
    }

    fn event(&self, sequence: usize) {
        self.word(__root + 0x828, __slots);
        self.word(__root + 0x830, __slots + 8);
        self.word(__root + 0x838, __slots + 8);
        self.word(__replica + 0x3898, __root);
        self.word(__slots, __item);
        self.put(__item, &[0; 200]);
        for (offset, value) in [
            (0, __base + __item_table),
            (0x50, sequence),
            (0x58, sequence + 100),
            (0x88, __remote),
            (0x98, __base + 0x80c7930),
            (0xa0, __outer),
            (0xa8, __outer + 80),
            (0xb0, __outer + 80),
        ] {
            self.word(__item + offset, value);
        }
        self.put(__outer, &[0; 80]);
        self.word(__outer, __base + __tuple);
        self.word(__outer + 8, __base + 0x100);
        self.word(__outer + 16, __tuple_at);
        self.word(__tuple_at, __data);
        self.word(__tuple_at + 8, __data + 240);
        self.word(__tuple_at + 16, __data + 240);
        self.put(__data, &[0; 240]);
        for (index, kind) in [__vector, __double, __vector].into_iter().enumerate() {
            self.word(__data + index * 80, __base + kind);
            self.word(__data + index * 80 + 8, __base + 0x100);
        }
        self.put(__data + 16, &1.0f32.to_le_bytes());
        self.put(__data + 96, &142.5f64.to_le_bytes());
    }
}

impl Memory for Bytes {
    fn base(&self) -> usize {
        __base
    }

    fn read(&self, address: usize, output: &mut [u8]) -> Result<(), String> {
        let bytes = self.bytes.borrow();
        for (index, value) in output.iter_mut().enumerate() {
            *value = *bytes
                .get(&(address + index))
                .ok_or("unmapped fixture address")?;
        }
        Ok(())
    }

    fn image(&self, address: usize, bytes: &mut [u8]) -> Result<(), String> {
        if address < __base {
            return Err("not the native image".into());
        }
        self.read(address, bytes)
    }

    fn writable(&self, address: usize, count: usize) -> Result<(), String> {
        if !self.writable.get() || address != __data + 16 || count != 12 {
            return Err("write range rejected".into());
        }
        Ok(())
    }

    fn write(
        &self,
        address: usize,
        bytes: &[u8],
        check: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        if self.serialize_before_check.get() {
            self.word(__item + 0x60, 0xc0000);
        }
        check()?;
        self.writes.set(self.writes.get() + 1);
        if self.partial.get() {
            self.put(address, &bytes[..4]);
            return Err("partial write".into());
        }
        self.put(address, bytes);
        Ok(())
    }
}

fn fixture() -> (Bytes, Queue) {
    let memory = Bytes::default();
    memory.writable.set(true);
    memory.event(1);
    let queue = Queue {
        replica: __replica,
        network: 0x90000,
        remote: __remote,
        parent: 0xa0000,
        root: __root,
        root_table: 0,
        replica_table: 0,
        remote_table: 0,
        consumed: HashSet::new(),
        recent: VecDeque::new(),
        attempts: 0,
    };
    (memory, queue)
}

#[test]
fn native_queue_rejects_wrong_classes_and_changed_remote_ownership() {
    let (memory, _) = fixture();
    memory.class(__replica, 1, ".?AVClientReplicator@Network@RBX@@");
    memory.class(__remote, 2, ".?AVRemoteEvent@RBX@@");
    memory.class(__root, 3, ".?AVMegaReplicator@Network@RBX@@");
    memory.word(__replica + 0x68, 0x90000);
    memory.word(__remote + 0x68, 0xa0000);
    memory.word(__base + __item_table - 8, __base + 0x7374138);
    memory.word(__base + __item_table, __base + 0x46195a0);
    let queue = Queue::open(&memory, __replica, 0x90000, __remote, 0xa0000).unwrap();
    assert!(queue.check(&memory).is_ok());
    memory.word(__remote + 0x68, 0xb0000);
    assert!(queue.check(&memory).is_err());
    assert!(Queue::open(&memory, __replica, 0x90000, __remote, 0xa0000).is_err());
    memory.word(__remote + 0x68, 0xa0000);
    memory.class(__remote, 2, ".?AVFolder@RBX@@");
    assert!(Queue::open(&memory, __replica, 0x90000, __remote, 0xa0000).is_err());
    assert_eq!(memory.writes.get(), 0);
}

#[test]
fn repeated_throws_change_only_each_original_direction_once() {
    let (memory, mut queue) = fixture();
    for sequence in 1..=3 {
        memory.event(sequence);
        let before = read::<240>(&memory, __data).unwrap();
        let candidate = queue.next(&memory).unwrap().unwrap();
        let receipt = queue
            .redirect(&memory, candidate, [170.0, 2.0, 0.0], || true)
            .unwrap();
        assert!(receipt.readback);
        assert_eq!(receipt.attempt, sequence as u64);
        let after = read::<240>(&memory, __data).unwrap();
        assert_eq!(&before[..16], &after[..16]);
        assert_eq!(&before[28..], &after[28..]);
        assert_ne!(&before[16..28], &after[16..28]);
        assert!(queue.next(&memory).unwrap().is_none());
    }
    assert_eq!(memory.writes.get(), 3);
}

#[test]
fn changed_ownership_and_cleared_selection_never_write() {
    for change in 0..5 {
        let (memory, mut queue) = fixture();
        let candidate = queue.next(&memory).unwrap().unwrap();
        match change {
            0 => memory.word(__root + 0x830, __slots),
            1 => memory.word(__slots, __item + 256),
            2 => memory.word(__item + 0x60, 0xc0000),
            3 => memory.writable.set(false),
            _ => {}
        }
        assert!(
            queue
                .redirect(&memory, candidate, [50.0, 0.0, 0.0], || change != 4)
                .is_err()
        );
        assert_eq!(memory.writes.get(), 0);
        assert_eq!(queue.attempts, 0);
        memory.writable.set(true);
        memory.event(2);
        let next = queue.next(&memory).unwrap().unwrap();
        assert!(
            queue
                .redirect(&memory, next, [50.0, 0.0, 0.0], || true)
                .unwrap()
                .readback
        );
    }
}

#[test]
fn serialization_during_write_authorization_is_rejected_without_consuming_the_item() {
    let (memory, mut queue) = fixture();
    let candidate = queue.next(&memory).unwrap().unwrap();
    memory.serialize_before_check.set(true);
    assert!(
        queue
            .redirect(&memory, candidate, [50.0, 0.0, 0.0], || true)
            .is_err()
    );
    assert_eq!(queue.attempts, 0);
    assert_eq!(memory.writes.get(), 0);
    memory.serialize_before_check.set(false);
    memory.event(2);
    let candidate = queue.next(&memory).unwrap().unwrap();
    assert!(
        queue
            .redirect(&memory, candidate, [50.0, 0.0, 0.0], || true)
            .unwrap()
            .readback
    );
    assert_eq!(queue.attempts, 1);
}

#[test]
fn partial_direction_write_is_consumed_without_retry_or_restore() {
    let (memory, mut queue) = fixture();
    memory.partial.set(true);
    let candidate = queue.next(&memory).unwrap().unwrap();
    assert!(
        queue
            .redirect(&memory, candidate, [50.0, 0.0, 0.0], || true)
            .is_err()
    );
    assert_eq!(queue.attempts, 1);
    assert_eq!(memory.writes.get(), 1);
    assert!(queue.next(&memory).unwrap().is_none());
}

#[test]
fn trajectory_has_no_arbitrary_distance_cap_and_rejects_impossible_shots() {
    for (speed, gravity, range) in [(142.5, 96.05, 180.0), (165.0, 96.5, 260.0)] {
        let value = direction([0.0; 3], [range, 0.0, 0.0], speed).unwrap();
        let time = range as f64 / (speed * value[0] as f64);
        assert!((speed * value[1] as f64 * time - 0.5 * gravity * time * time).abs() < 0.0001);
        assert!((value.iter().map(|value| value * value).sum::<f32>() - 1.0).abs() < 0.00001);
    }
    assert!(direction([0.0; 3], [300.0, 0.0, 0.0], 142.5).is_err());
    assert!(direction([0.0; 3], [f32::NAN, 0.0, 0.0], 142.5).is_err());
}

}

}
use spear::{Memory, Queue, distance, pointer, read, require_class, vector, word};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Source {
    pub(super) data_model: usize,
    pub(super) network: usize,
    pub(super) players: usize,
    pub(super) workspace: usize,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Request {
    pub(super) source: Source,
    pub(super) frame: u64,
    pub(super) revision: u64,
    pub(super) key: PlayerKey,
    pub(super) character: usize,
    pub(super) part: usize,
    pub(super) point: [f32; 3],
    pub(super) captured_at: Instant,
}

impl Request {
    fn fresh(&self) -> bool {
        self.captured_at.elapsed() <= Duration::from_millis(50)
            && self.key.player_address >= 0x10000
            && self.key.generation != 0
            && self.character >= 0x10000
            && self.part >= 0x10000
            && self
                .point
                .iter()
                .all(|value| value.is_finite() && value.abs() <= 100_000.0)
    }

    fn matches(&self, other: &Self) -> bool {
        self.source == other.source
            && self.revision == other.revision
            && self.key == other.key
            && self.character == other.character
            && self.part == other.part
            && distance(self.point, other.point) <= 0.5
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct State {
    pub(super) sequence: u64,
    pub(super) ready: bool,
    pub(super) attempts: u64,
    pub(super) confirmed_readbacks: u64,
    pub(super) last: Option<(Instant, PlayerKey, bool)>,
    pub(super) error: Option<String>,
}

#[derive(Default)]
struct Shared {
    request: Mutex<Option<Request>>,
    enabled: AtomicBool,
    stopped: AtomicBool,
    state: Mutex<State>,
}

pub(super) struct Worker {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub(super) fn spawn(process: &TargetProcess) -> Result<Self, String> {
        if process.version != spear::__version
            || !process
                .identity_sha256()
                .eq_ignore_ascii_case(spear::__sha256)
        {
            return Err("VD spear layout is unavailable for this client".into());
        }
        let start = process
            .prepare_clone(true)
            .map_err(|error| error.to_string())?;
        let shared = Arc::new(Shared::default());
        let owned = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("a7omic-vd-spear".into())
            .spawn(move || {
                let result = start
                    .open()
                    .map_err(|error| error.to_string())
                    .and_then(|process| run(&process, &owned));
                owned.enabled.store(false, Ordering::Release);
                if let Err(error) = result {
                    eprintln!("VD spear worker stopped: {error}");
                    let mut state = owned.state.lock();
                    state.ready = false;
                    state.error = Some(error);
                    state.sequence = state.sequence.wrapping_add(1);
                }
            })
            .map_err(|error| format!("VD spear worker could not start: {error}"))?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    pub(super) fn publish(&self, request: Request) {
        if let Some(mut slot) = self.shared.request.try_lock() {
            *slot = Some(request);
            self.shared.enabled.store(true, Ordering::Release);
        }
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
    }

    pub(super) fn clear(&self) {
        self.shared.enabled.store(false, Ordering::Release);
        if let Some(mut slot) = self.shared.request.try_lock() {
            *slot = None;
        }
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
    }

    pub(super) fn state(&self, previous: &mut State) {
        if let Some(state) = self.shared.state.try_lock() {
            previous.clone_from(&state);
        }
    }

    pub(super) fn finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.shared.stopped.store(true, Ordering::Release);
        self.clear();
        if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
            let _ = thread.join();
        }
    }
}

struct Native<'a>(&'a TargetProcess);

impl Memory for Native<'_> {
    fn base(&self) -> usize {
        self.0.module_base
    }

    fn read(&self, address: usize, bytes: &mut [u8]) -> Result<(), String> {
        self.0.check_private_data(address, bytes.len(), false)?;
        self.0
            .read_bytes(address, bytes)
            .map_err(|error| error.to_string())
    }

    fn image(&self, address: usize, bytes: &mut [u8]) -> Result<(), String> {
        let end = self
            .0
            .module_base
            .checked_add(self.0.module_size)
            .ok_or("native image range overflow")?;
        if address < self.0.module_base
            || bytes.is_empty()
            || bytes.len() > 4096
            || address
                .checked_add(bytes.len())
                .is_none_or(|value| value > end)
        {
            return Err("spear metadata is outside the verified native image".into());
        }
        self.0
            .read_bytes(address, bytes)
            .map_err(|error| error.to_string())
    }

    fn writable(&self, address: usize, count: usize) -> Result<(), String> {
        self.0.check_private_data(address, count, true)
    }

    fn write(
        &self,
        address: usize,
        bytes: &[u8],
        check: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        self.0.write_private_data(address, bytes, check)
    }
}

impl ProcessIo for Native<'_> {
    fn read_bytes(&self, address: usize, bytes: &mut [u8]) -> Result<(), ProcessError> {
        let in_image = address >= self.0.module_base
            && address < self.0.module_base.saturating_add(self.0.module_size);
        if in_image {
            self.image(address, bytes)
        } else {
            self.read(address, bytes)
        }
        .map_err(|_| ProcessError::InvalidString)
    }
}

fn child(
    memory: &Native<'_>,
    parent: usize,
    name: &str,
    class: Option<&str>,
) -> Result<usize, String> {
    let children = Instance::new(memory, parent)
        .children_complete(256)
        .map_err(|error| error.to_string())?;
    let mut found = None;
    for child in children {
        if child.name().map_err(|error| error.to_string())? != name {
            continue;
        }
        if pointer(memory, child.address + 0x68)? != parent
            || class.is_some_and(|class| child.class().ok().as_deref() != Some(class))
        {
            return Err(format!("VD {name} ownership or class changed"));
        }
        if found.replace(child.address).is_some() {
            return Err(format!("VD {name} is ambiguous"));
        }
    }
    found.ok_or_else(|| format!("VD {name} is unavailable"))
}

struct Actor {
    source: Source,
    player: usize,
    character: usize,
    map: usize,
    bounds: [u8; 16],
    slot: usize,
    component: [u8; 16],
    header: [u8; 48],
    record: usize,
    metadata: [u8; 24],
}

impl Actor {
    fn open(memory: &Native<'_>, source: Source) -> Result<Self, String> {
        let player = pointer(memory, source.players + 0x130)?;
        require_class(memory, player, ".?AVPlayer@RBX@@")?;
        let character = pointer(memory, player + 0x298)?;
        let map = pointer(memory, character + 0x38)?;
        let bounds = read::<16>(memory, map)?;
        let (begin, end) = (word(&bounds, 0), word(&bounds, 8));
        let span = end
            .checked_sub(begin)
            .ok_or("VD actor components changed")?;
        if span % 16 != 0 || span > 64 * 16 {
            return Err("VD actor component bounds changed".into());
        }
        let mut found = None;
        for slot in (begin..end).step_by(16) {
            let component = read::<16>(memory, slot)?;
            if word(&component, 8) & 0xffff != 10 {
                continue;
            }
            if found.replace((slot, component)).is_some() {
                return Err("VD actor attributes are ambiguous".into());
            }
        }
        let (slot, component) = found.ok_or("VD spear attributes are unavailable")?;
        let header = read::<48>(memory, word(&component, 0))?;
        let (data, counts) = match word(&header, 0) {
            0 => (word(&header, 8), word(&header, 16)),
            1 => (word(&header, 24), word(&header, 8)),
            _ => return Err("VD attribute storage changed".into()),
        };
        let (count, capacity) = (counts & 0xffff_ffff, counts >> 32);
        if count > capacity || capacity > 128 {
            return Err("VD spear attributes exceed their bound".into());
        }
        let mut found = None;
        for index in 0..count {
            let record = data
                .checked_add(index * 0x58)
                .ok_or("VD attribute address overflow")?;
            let metadata = read::<24>(memory, record)?;
            let name =
                read_string(memory, word(&metadata, 0) + 8).map_err(|error| error.to_string())?;
            if name != "Spears" {
                continue;
            }
            let descriptor = word(&metadata, 8) + 8;
            let mut kind = [0; 8];
            memory
                .read_bytes(descriptor, &mut kind)
                .map_err(|error| error.to_string())?;
            if read_string(memory, word(&kind, 0)).map_err(|error| error.to_string())? != "double"
                || found.is_some()
            {
                return Err("VD spear count type changed".into());
            }
            found = Some((record, metadata));
        }
        let (record, metadata) = found.ok_or("VD local character has no spear capability")?;
        let actor = Self {
            source,
            player,
            character,
            map,
            bounds,
            slot,
            component,
            header,
            record,
            metadata,
        };
        actor.check(memory)?;
        Ok(actor)
    }

    fn check(&self, memory: &Native<'_>) -> Result<f64, String> {
        for (address, value) in [
            (self.source.players + 0x130, self.player),
            (self.player + 0x68, self.source.players),
            (self.player + 0x298, self.character),
            (self.character + 0x68, self.source.workspace),
            (self.character + 0x38, self.map),
        ] {
            if pointer(memory, address)? != value {
                return Err("VD local spear character changed".into());
            }
        }
        if read::<16>(memory, self.map)? != self.bounds
            || read::<16>(memory, self.slot)? != self.component
            || read::<48>(memory, word(&self.component, 0))? != self.header
            || read::<24>(memory, self.record)? != self.metadata
        {
            return Err("VD spear attribute ownership changed".into());
        }
        let count = f64::from_le_bytes(read::<8>(memory, self.record + 0x18)?);
        if !count.is_finite() || !(0.0..=16.0).contains(&count) || count.fract() != 0.0 {
            return Err("VD spear count is invalid".into());
        }
        Ok(count)
    }
}

struct Target {
    key: PlayerKey,
    character: usize,
    part: usize,
    root: usize,
    primitive: usize,
    humanoid: usize,
}

impl Target {
    fn open(memory: &Native<'_>, actor: &Actor, request: Request) -> Result<Self, String> {
        if request.key.player_address == actor.player {
            return Err("VD selected target is the local player".into());
        }
        require_class(memory, request.key.player_address, ".?AVPlayer@RBX@@")?;
        let root = child(memory, request.character, "HumanoidRootPart", None)?;
        let humanoid = child(memory, request.character, "Humanoid", Some("Humanoid"))?;
        require_class(memory, humanoid, ".?AVHumanoid@RBX@@")?;
        let primitive = pointer(memory, root + 0x188)?;
        let target = Self {
            key: request.key,
            character: request.character,
            part: request.part,
            root,
            primitive,
            humanoid,
        };
        target.check(memory, actor, request)?;
        Ok(target)
    }

    fn matches(&self, request: Request) -> bool {
        self.key == request.key && self.character == request.character && self.part == request.part
    }

    fn check(&self, memory: &Native<'_>, actor: &Actor, request: Request) -> Result<(), String> {
        if !self.matches(request) {
            return Err("VD selected character generation changed".into());
        }
        for (address, value) in [
            (self.key.player_address + 0x68, actor.source.players),
            (self.key.player_address + 0x298, self.character),
            (self.character + 0x68, actor.source.workspace),
            (self.part + 0x68, self.character),
            (self.root + 0x68, self.character),
            (self.humanoid + 0x68, self.character),
            (self.root + 0x188, self.primitive),
            (self.primitive + 0x210, self.root),
        ] {
            if pointer(memory, address)? != value {
                return Err("VD selected target ownership changed".into());
            }
        }
        let health = f32::from_le_bytes(read::<4>(memory, self.humanoid + 0x190)?);
        let position = vector(&read::<12>(memory, self.primitive + 0xec)?);
        if !health.is_finite()
            || health <= 0.0
            || position.iter().any(|value| !value.is_finite())
            || distance(position, request.point) > 12.0
        {
            return Err("VD selected target is dead or its point is stale".into());
        }
        Ok(())
    }
}

struct Resolved {
    source: Source,
    parents: Vec<(usize, usize)>,
    queue: Queue,
    actor: Option<Actor>,
    target: Option<Target>,
    actor_attempt: Instant,
    checked: Option<(Request, Instant)>,
    last_check: Instant,
}

impl Resolved {
    fn open(memory: &Native<'_>, source: Source) -> Result<Self, String> {
        let mut parents = vec![
            (source.network, source.data_model),
            (source.players, source.data_model),
            (source.workspace, source.data_model),
        ];
        let mut parent = child(
            memory,
            source.data_model,
            "ReplicatedStorage",
            Some("ReplicatedStorage"),
        )?;
        parents.push((parent, source.data_model));
        for name in ["Remotes", "Killers", "Veil"] {
            let next = child(memory, parent, name, None)?;
            parents.push((next, parent));
            parent = next;
        }
        let remote = child(memory, parent, "Spearthrow", Some("RemoteEvent"))?;
        let children = Instance::new(memory, source.network)
            .children_complete(16)
            .map_err(|error| error.to_string())?;
        let mut replica = None;
        for child in children {
            if child.class().map_err(|error| error.to_string())? != "ClientReplicator" {
                continue;
            }
            if replica.replace(child.address).is_some() {
                return Err("VD client replicator is ambiguous".into());
            }
        }
        let replica = replica.ok_or("VD client replicator is unavailable")?;
        let queue = Queue::open(memory, replica, source.network, remote, parent)?;
        let result = Self {
            source,
            parents,
            queue,
            actor: Actor::open(memory, source).ok(),
            target: None,
            actor_attempt: Instant::now(),
            checked: None,
            last_check: Instant::now(),
        };
        result.check(memory)?;
        Ok(result)
    }

    fn check(&self, memory: &Native<'_>) -> Result<(), String> {
        self.queue.check(memory)?;
        for &(child, parent) in &self.parents {
            if pointer(memory, child + 0x68)? != parent {
                return Err("VD spear remote ancestry changed".into());
            }
        }
        Ok(())
    }

    fn prepare(&mut self, memory: &Native<'_>, request: Request) -> Result<(), String> {
        if self.actor.is_none() && self.actor_attempt.elapsed() >= Duration::from_millis(250) {
            self.actor_attempt = Instant::now();
            self.actor = Some(Actor::open(memory, self.source)?);
            self.target = None;
        }
        let actor = self
            .actor
            .as_ref()
            .ok_or("VD local spear character is unavailable")?;
        if let Err(error) = actor.check(memory) {
            self.actor = None;
            self.target = None;
            return Err(error);
        }
        // the last throw can already have reduced the stock to zero.
        let actor = self.actor.as_ref().expect("checked above");
        if self
            .target
            .as_ref()
            .is_none_or(|target| !target.matches(request))
        {
            self.target = Some(Target::open(memory, actor, request)?);
        }
        self.target
            .as_ref()
            .expect("resolved above")
            .check(memory, actor, request)?;
        Ok(())
    }
}

fn focused(pid: u32) -> bool {
    let mut observed = 0;
    // the initialized output is borrowed only for the Win32 call.
    let window = unsafe { GetForegroundWindow() };
    !window.0.is_null()
        && unsafe { GetWindowThreadProcessId(window, Some(&mut observed)) } != 0
        && observed == pid
}

fn publish_state(shared: &Shared, ready: bool, error: Option<String>) {
    let mut state = shared.state.lock();
    if state.ready != ready || state.error != error {
        state.ready = ready;
        state.error = error;
        state.sequence = state.sequence.wrapping_add(1);
    }
}

fn run(process: &TargetProcess, shared: &Shared) -> Result<(), String> {
    let memory = Native(process);
    let mut resolved = None::<Resolved>;
    let mut last_resolve = None::<(Source, Instant)>;
    let mut cached = None::<Request>;
    let mut last_rejection = None::<String>;
    let mut identity_checked = Instant::now();
    while !shared.stopped.load(Ordering::Acquire) {
        if let Some(request) = shared.request.try_lock() {
            cached = *request;
        }
        let request = cached.filter(|request| {
            shared.enabled.load(Ordering::Acquire) && request.fresh() && focused(process.pid)
        });
        let Some(request) = request else {
            if let Some(resolved) = resolved.as_mut() {
                resolved.checked = None;
            }
            thread::park();
            continue;
        };
        if identity_checked.elapsed() >= Duration::from_millis(1) {
            if !process.is_alive() {
                return Err("VD spear process identity changed".into());
            }
            identity_checked = Instant::now();
        }
        if resolved
            .as_ref()
            .is_none_or(|resolved| resolved.source != request.source)
        {
            if last_resolve.is_some_and(|(source, time)| {
                source == request.source && time.elapsed() < Duration::from_millis(250)
            }) {
                thread::park();
                continue;
            }
            last_resolve = Some((request.source, Instant::now()));
            match Resolved::open(&memory, request.source) {
                Ok(value) => {
                    resolved = Some(value);
                    publish_state(shared, true, None);
                }
                Err(error) => {
                    publish_state(shared, false, Some(error));
                    thread::park();
                    continue;
                }
            }
        }
        let context = resolved.as_mut().expect("resolved above");
        if context.last_check.elapsed() >= Duration::from_millis(10) {
            if let Err(error) = context.check(&memory) {
                resolved = None;
                publish_state(shared, false, Some(error));
                continue;
            }
            context.last_check = Instant::now();
        }
        if context.checked.is_none_or(|(last, time)| {
            last.frame != request.frame
                || !last.matches(&request)
                || time.elapsed() >= Duration::from_millis(10)
        }) {
            context.checked = None;
            match context.prepare(&memory, request) {
                Ok(()) => {
                    context.checked = Some((request, Instant::now()));
                    publish_state(shared, true, None);
                }
                Err(error) => {
                    publish_state(shared, false, Some(error));
                    thread::park();
                    continue;
                }
            }
        }
        let Ok(Some(candidate)) = context.queue.next(&memory) else {
            std::hint::spin_loop();
            continue;
        };
        let attempts = context.queue.attempts;
        let checked = context.checked;
        let result = context
            .queue
            .redirect(&memory, candidate, request.point, || {
                !shared.stopped.load(Ordering::Acquire)
                    && shared.enabled.load(Ordering::Acquire)
                    && checked.is_some_and(|(checked, time)| {
                        checked.matches(&request) && time.elapsed() < Duration::from_millis(10)
                    })
                    && shared
                        .request
                        .try_lock()
                        .and_then(|slot| *slot)
                        .is_some_and(|current| current.fresh() && current.matches(&request))
                    && focused(process.pid)
            });
        match result {
            Ok(receipt) => {
                last_rejection = None;
                let mut state = shared.state.lock();
                state.attempts = state.attempts.saturating_add(1);
                state.confirmed_readbacks += u64::from(receipt.readback);
                state.sequence = state.sequence.wrapping_add(1);
                state.last = Some((Instant::now(), request.key, receipt.readback));
                state.error = None;
                eprintln!(
                    "VD spear direction: attempt={} readback={} origin={:?} target={:?} direction={:?} speed={} elapsed_us={} write_us={} commit_us={}; hit acceptance is separate",
                    receipt.attempt,
                    receipt.readback,
                    receipt.origin,
                    request.point,
                    receipt.direction,
                    receipt.speed,
                    receipt.elapsed_us,
                    receipt.write_us,
                    receipt.commit_us,
                );
            }
            Err(error) if context.queue.attempts != attempts => {
                let mut state = shared.state.lock();
                state.attempts = state.attempts.saturating_add(1);
                state.last = None;
                return Err(error);
            }
            Err(error) => {
                if last_rejection.as_ref() != Some(&error) {
                    eprintln!("VD spear direction rejected before write: {error}");
                    last_rejection = Some(error);
                }
            }
        }
    }
    Ok(())
}

}

#[derive(Default)]
pub(crate) struct SpearAim {
    source: worker::Source,
    identity: Option<(u32, u64)>,
    worker: Option<worker::Worker>,
    state: worker::State,
    delivered: u64,
    target: Option<crate::services::players::PlayerKey>,
    failed: bool,
}

impl SpearAim {
    pub(crate) fn set_source(
        &mut self,
        data_model: usize,
        network: usize,
        players: usize,
        workspace: usize,
    ) {
        let source = worker::Source {
            data_model,
            network,
            players,
            workspace,
        };
        if self.source != source {
            self.clear();
            self.worker = None;
            self.state = Default::default();
            self.delivered = 0;
            self.source = source;
        }
    }

    pub(crate) fn clear(&mut self) {
        if let Some(worker) = &self.worker {
            worker.clear();
        }
        if self.worker.as_ref().is_some_and(worker::Worker::finished) {
            self.worker = None;
        }
        self.failed = false;
        self.target = None;
        self.state.ready = false;
        self.state.last = None;
        self.state.error = None;
    }

    pub(crate) fn update(
        &mut self,
        process: &TargetProcess,
        frame: &CombatFrame,
        decision: &CombatDecision,
        now_qpc: Duration,
    ) -> DispatchReceipt {
        let started = Instant::now();
        let mut receipt = DispatchReceipt::default();
        if decision.drop_reason.is_some() || decision.silent.is_none() {
            self.clear();
            return receipt;
        }
        let result = (|| {
            let target = decision.silent.expect("checked above");
            let identity = (process.pid, process.identity_token());
            if self.identity != Some(identity) {
                self.clear();
                self.worker = None;
                self.state = Default::default();
                self.delivered = 0;
                self.identity = Some(identity);
            }
            let age = now_qpc
                .checked_sub(frame.timestamp_qpc)
                .ok_or("VD silent frame is from the future")?;
            if frame.process.pid != process.pid
                || frame.process.generation != process.identity_token()
                || target.settings_revision != frame.settings_revision
                || frame.camera_address == 0
                || age > Duration::from_millis(50)
                || age
                    > frame
                        .control_interval
                        .max(frame.render_interval)
                        .saturating_mul(2)
            {
                return Err("VD silent input context changed".to_string());
            }
            if !frame.players.iter().any(|player| {
                player.key == target.key
                    && player.character_address == target.character_address
                    && player
                        .part_addresses
                        .values()
                        .any(|address| *address == target.part_address)
            }) {
                return Err("VD selected target is absent from the current frame".into());
            }
            if self.failed {
                return Err(self
                    .state
                    .error
                    .clone()
                    .unwrap_or_else(|| "VD spear worker stopped".into()));
            }
            if self.worker.is_none() {
                self.worker = Some(worker::Worker::spawn(process)?);
            }
            let worker = self.worker.as_ref().expect("started above");
            worker.state(&mut self.state);
            if worker.finished() {
                self.failed = true;
                return Err(self
                    .state
                    .error
                    .clone()
                    .unwrap_or_else(|| "VD spear worker stopped".into()));
            }
            self.target = Some(target.key);
            worker.publish(worker::Request {
                source: self.source,
                frame: frame.frame_id,
                revision: frame.settings_revision,
                key: target.key,
                character: target.character_address,
                part: target.part_address,
                point: [
                    target.world_point.x,
                    target.world_point.y,
                    target.world_point.z,
                ],
                captured_at: started
                    .checked_sub(age)
                    .ok_or("VD silent sample age is invalid")?,
            });
            receipt.owner = Some(CombatInputOwner::Silent);
            receipt.error.clone_from(&self.state.error);
            if self.state.attempts > self.delivered {
                self.delivered = self.state.attempts;
                if let Some((time, key, readback)) = self.state.last
                    && key == target.key
                    && time.elapsed() < Duration::from_secs(1)
                {
                    receipt.applied = true;
                    receipt.silent_redirected = readback;
                    if readback {
                        receipt.silent_phase = SilentDispatchPhase::Redirected;
                    }
                }
            }
            Ok::<(), String>(())
        })();
        if let Err(error) = result {
            if let Some(worker) = &self.worker {
                worker.clear();
            }
            self.state.ready = false;
            self.state.error = Some(error.clone());
            receipt.error = Some(error);
        }
        receipt.dispatch_ms = started.elapsed().as_secs_f32() * 1000.0;
        receipt
    }

    pub(crate) fn status(&self) -> &'static str {
        if self.state.error.is_some() {
            return "unavailable";
        }
        if let Some((time, key, readback)) = self.state.last
            && Some(key) == self.target
            && time.elapsed() < Duration::from_secs(1)
        {
            return if readback {
                "direction_written"
            } else {
                "direction_write_unverified"
            };
        }
        if self.state.ready {
            "armed"
        } else {
            "starting"
        }
    }
}

#[cfg(test)]
mod tests {
use super::*;

fn local() -> PlayerSnapshot {
    PlayerSnapshot {
        key: crate::services::players::PlayerKey {
            player_address: 0x10000,
            generation: 1,
        },
        character_address: 0x20000,
        team_name: Some("Survivors".into()),
        position: Some(crate::shared::shared_math::Vec3::default()),
        health: 100.0,
        max_health: 100.0,
        life_state: PlayerLifeState::Alive,
        updated_at_ms: 1_000,
        state_updated_at_ms: 1_000,
        ..Default::default()
    }
}

#[test]
fn silent_input_rejects_incomplete_character_state() {
    let original = local();
    assert_eq!(input_error(Some(&original), 1_000), None);
    for case in 0..5 {
        let mut player = original.clone();
        match case {
            0 => player.life_state = PlayerLifeState::Unknown,
            1 => player.max_health = 0.0,
            2 => player.max_health = f32::NAN,
            3 => player.key.player_address = 0,
            _ => player.key.generation = 0,
        }
        assert!(
            input_error(Some(&player), 1_000).is_some(),
            "ineligible local case {case} still permits silent input"
        );
    }
}

#[test]
fn silent_input_keeps_killer_unknown_state_and_rejects_stale_state() {
    let mut player = local();
    player.team_name = Some("Killer".into());
    player.life_state = PlayerLifeState::Unknown;
    assert_eq!(input_error(Some(&player), 1_000), None);
    player.updated_at_ms = 1_200;
    assert!(
        input_error(Some(&player), 1_000).is_some(),
        "a future sample is not current input evidence"
    );
    player.updated_at_ms = 1_000;
    player.state_updated_at_ms = 0;
    assert!(
        input_error(Some(&player), 1_000).is_some(),
        "fresh motion cannot renew stale action state"
    );
}

#[test]
fn spear_passive_remains_readable_while_idle_but_never_reuses_stale_state() {
    let mut player = local();
    player.control.weapon_aiming = Some(false);
    player.control.spear_passive = Some(true);
    assert_eq!(passive(Some(&player), 1_000), Some(true));
    player.control.spear_passive = Some(false);
    assert_eq!(passive(Some(&player), 1_000), Some(false));
    player.control.spear_passive = None;
    assert_eq!(passive(Some(&player), 1_000), None);
    player.control.spear_passive = Some(true);
    player.state_updated_at_ms = 0;
    assert_eq!(passive(Some(&player), 1_000), None);
    player.state_updated_at_ms = 1_000;
    player.character_address = 0;
    assert_eq!(passive(Some(&player), 1_000), None);
}

}

}
