use super::*;
use parking_lot::Mutex;
use std::time::Instant;

use crate::services::players::{PlayerKey, PlayerSnapshot};

#[derive(PartialEq, Eq)]
pub(in super::super) struct PartRequest {
    pub(in super::super) key: PlayerKey,
    pub(in super::super) character: usize,
    pub(in super::super) parts_generation: u64,
    pub(in super::super) bot: bool,
    pub(in super::super) name: String,
    pub(in super::super) address: usize,
}

impl PartRequest {
    pub(in super::super) fn matches(&self, player: &PlayerSnapshot) -> bool {

        player.key == self.key
            && player.character_address == self.character
            && player.parts_generation == self.parts_generation
            && player.bot == self.bot
            && player.part_addresses.get(&self.name) == Some(&self.address)

    }
}

pub(in super::super) struct PartResult {
    pub(in super::super) request: Arc<PartRequest>,
    pub(in super::super) asset: Option<PartAsset>,
    pub(in super::super) status: &'static str,
    pub(in super::super) sampled_at: Instant,
}

#[derive(Default)]
struct PartState {
    current: Option<Arc<PartRequest>>,
    pending: Option<Arc<PartRequest>>,
    result: Option<PartResult>,
    wake_pending: bool,
}

#[derive(Default)]
pub(in super::super) struct PartQueue {
    state: Mutex<PartState>,
}

impl PartQueue {
    pub(in super::super) fn submit(&self, request: PartRequest) -> bool {

        let request = Arc::new(request);
        let (wake, retired) = {

            let mut state = self.state.lock();
            if state.current.as_deref() == Some(request.as_ref()) {
                return false;
            }
            let retired = (state.current.replace(request.clone()), state.pending.replace(request), state.result.take());
            let wake = !state.wake_pending;
            state.wake_pending = true;
            (wake, retired)

        };
        drop(retired);
        wake

    }

    pub(in super::super) fn busy(&self) -> bool {

        self.state.lock().current.is_some()

    }

    pub(in super::super) fn poll(&self) -> Option<PartResult> {

        let (result, retired) = {

            let mut state = self.state.lock();
            let result = state.result.take()?;
            (result, state.current.take())

        };
        drop(retired);
        Some(result)

    }

    pub(in super::super) fn cancel(&self) {

        let retired = {

            let mut state = self.state.lock();
            (state.current.take(), state.pending.take(), state.result.take())

        };
        drop(retired);

    }

    pub(super) fn wake_received(&self) {

        self.state.lock().wake_pending = false;

    }

    pub(super) fn run_one(&self, scan: impl FnOnce(&PartRequest) -> (Option<PartAsset>, &'static str)) {

        let Some(request) = self.state.lock().pending.take() else {
            return;
        };
        if !self.state.lock().current.as_ref().is_some_and(|current| Arc::ptr_eq(current, &request)) {
            return;
        }
        let sampled_at = Instant::now();
        let (asset, status) = scan(&request);
        let result = PartResult { request, asset, status, sampled_at };
        let retired = {

            let mut state = self.state.lock();
            if state.current.as_ref().is_some_and(|current| Arc::ptr_eq(current, &result.request)) {
                state.result.replace(result)
            } else {
                Some(result)
            }

        };
        drop(retired);

    }
}

fn owned_part(process: &dyn ProcessIo, request: &PartRequest) -> bool {

    if request.character == 0 || request.address == 0 || request.address == request.character {
        return false;
    }
    if request.bot {
        if request.key.player_address != request.character {
            return false;
        }
    } else if Instance::new(process, request.key.player_address).model().ok().flatten().map(|model| model.address)
        != Some(request.character)
    {
        return false;
    }

    let mut address = request.address;
    // match the existing avatar discovery depth without enumerating children.
    for _ in 0..12 {

        let Some(parent) = Instance::new(process, address).parent().ok().flatten() else {
            return false;
        };
        if parent.address == request.character {
            return true;
        }
        address = parent.address;

    }
    false

}

pub(super) fn scan_part(
    process: &dyn ProcessIo,
    request: &PartRequest,
    read: impl FnOnce() -> (Option<PartAsset>, &'static str),
) -> (Option<PartAsset>, &'static str) {

    if !owned_part(process, request) {
        return (None, "part_owner_changed");
    }
    let result = read();
    if !owned_part(process, request) {
        return (None, "part_owner_changed");
    }
    result

}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/universal/engine/exact_scene_assets/discovery.rs"]
mod tests;
