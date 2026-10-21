use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::auth_services::AuthService;
use crate::games::violence_district::combat::{aim, attack, parry, skill_check};
use crate::games::violence_district::input::ViolenceDistrictInput;
use crate::games::violence_district::player::WorldLeaseEngine;
use crate::games::violence_district::reader::ReaderCache;
use crate::games::violence_district::types::{ObjectSnapshot, ViolenceDistrictRole};
use crate::games::violence_district::{vd_place_id, vd_universe_id, ViolenceDistrictStateDto};
use crate::offsets;
use crate::process::TargetProcess;
use crate::sdk::Instance;
use crate::services::players::PlayerRosterSnapshot;
use crate::settings::ViolenceDistrictSettings;
use crate::shared::math::Vec3;

mod update;

pub(crate) struct RuntimeEngine {
    reader: ReaderCache,
    input: ViolenceDistrictInput,
    world: WorldLeaseEngine,
    state: ViolenceDistrictStateDto,

    last_attack: Option<Instant>,
    attack_generation: Option<(usize, u64)>,
    last_parry: Option<Instant>,
    qte_fired: bool,
}

struct InputFrame<'a> {
    allowed: bool,
    sampled_at: &'a [Option<Instant>],
    max_age: Duration,
}

impl InputFrame<'_> {
    fn is_fresh(&self, now: Instant) -> bool {

        self.allowed
            && !self.sampled_at.is_empty()
            && self.sampled_at.iter().all(|sampled| {
                // windows duration conversion can round a future tick to zero.
                sampled
                    .filter(|sampled| *sampled <= now)
                    .and_then(|sampled| now.checked_duration_since(sampled))
                    .is_some_and(|age| age <= self.max_age)
            })

    }

    fn run_if_fresh<T>(&self, now: Instant, dispatch: impl FnOnce() -> T) -> Option<T> {

        self.is_fresh(now).then(dispatch)

    }
}

impl RuntimeEngine {
    pub(crate) fn new(auth: AuthService) -> Self {

        Self {
            reader: ReaderCache::default(),
            input: ViolenceDistrictInput::new(auth),
            world: WorldLeaseEngine::default(),
            state: ViolenceDistrictStateDto::default(),

            last_attack: None,
            attack_generation: None,
            last_parry: None,
            qte_fired: false,
        }

    }

    pub(crate) fn objects(&self) -> &[ObjectSnapshot] {

        self.reader.objects()

    }

    pub(crate) fn state(&self) -> ViolenceDistrictStateDto {

        self.state.clone()

    }

    pub(crate) fn reset(&mut self) {

        self.reader = ReaderCache::default();
        self.state = ViolenceDistrictStateDto::default();

        self.last_attack = None;
        self.attack_generation = None;
        self.last_parry = None;
        self.qte_fired = false;

    }

    pub(crate) fn restore(&mut self, process: &dyn crate::process::ProcessMemory) -> Result<(), String> {

        self.world.restore(process)

    }

    fn dispatch_key(&mut self, action: &str, key: u16, input: &InputFrame<'_>) -> bool {

        let result = input.run_if_fresh(Instant::now(), || self.input.send_key(key));
        self.finish_dispatch(action, result)

    }

    fn dispatch_binding(&mut self, action: &str, key: u16, input: &InputFrame<'_>) -> bool {

        match key {

            1 => self.dispatch_left_mouse(action, input),
            2 => self.dispatch_right_mouse(action, input),
            _ => self.dispatch_key(action, key, input),

        }

    }

    fn dispatch_left_mouse(&mut self, action: &str, input: &InputFrame<'_>) -> bool {

        let result = input.run_if_fresh(Instant::now(), || self.input.send_left_mouse());
        self.finish_dispatch(action, result)

    }

    fn dispatch_right_mouse(&mut self, action: &str, input: &InputFrame<'_>) -> bool {

        let result = input.run_if_fresh(Instant::now(), || self.input.send_right_mouse());
        self.finish_dispatch(action, result)

    }

    fn finish_dispatch(&mut self, action: &str, result: Option<Result<String, String>>) -> bool {

        let Some(result) = result else {

            self.state.runtime_status = "input_blocked".to_string();
            return false;

        };

        self.state.last_action = Some(action.to_string());
        match result {

            Ok(receipt) => {

                self.state.input_dispatched = true;
                self.state.last_action_reason = receipt;
                self.state.runtime_status = "action_dispatched".to_string();
                true

            }
            Err(error) => {

                self.state.input_dispatched = false;
                self.state.last_action_reason = error;
                self.state.runtime_status = "input_dispatch_failed".to_string();
                false

            }

        }

    }
}

fn unix_ms() -> u64 {

    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64

}

#[cfg(test)]
#[path = "../../../tests/unit/games/violence_district/runtime.rs"]
mod tests;
