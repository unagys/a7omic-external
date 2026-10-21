mod detection;

use std::collections::HashMap;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};

use crate::process::{ProcessIo, read_value};
use crate::sdk::{AttributeCatalog, Instance};
use crate::services::players::{PlayerKey, PlayerSnapshot};
use crate::settings::{AssistSettings, SingularityResponse};

use super::{AssistState, BallTelemetryDto, Scope};
use super::types::DetectedPlayer;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RequestScope {
    local: Scope,
    workspace: usize,
    alive: usize,
    singularity: bool,
    dribble: bool,
    response: SingularityResponse,
}

struct Request {
    scope: RequestScope,
    epoch: u64,
    players: Arc<[PlayerSnapshot]>,
}

#[derive(Clone, Debug)]
struct Cast {
    player: DetectedPlayer,
    name: String,
    ability: Option<String>,
    ability_missing: bool,
    orbit: Option<bool>,
    locked: Option<bool>,
}

#[derive(Clone)]
struct Sample {
    epoch: u64,
    at: Instant,
    unix_ms: u64,
    casts: Vec<Cast>,
}

#[derive(Default)]
struct Slot {
    epoch: u64,
    stopped: bool,
    pending: Option<Request>,
    result: Option<Arc<Sample>>,
}

#[derive(Default)]
struct Cache {
    catalog: Option<AttributeCatalog>,
    retry: Option<Instant>,
    tags: HashMap<&'static str, usize>,
}

impl Cache {
    fn read(&mut self, process: &dyn ProcessIo, player: &PlayerSnapshot, scope: RequestScope) -> Cast {

        let mut cast = Cast {
            player: DetectedPlayer::from_player(player),
            name: player.name.clone(),
            ability: None,
            ability_missing: false,
            orbit: None,
            locked: None,
        };
        let character = Instance::new(process, player.character_address);
        let owned = || {
            player.character_address != 0
                && player.health.is_finite()
                && player.health > 0.0
                && crate::shared::time::unix_ms().saturating_sub(player.updated_at_ms) <= 100
                && character.parent().ok().flatten().map(|parent| parent.address) == Some(scope.alive)
                && Instance::new(process, scope.alive).parent().ok().flatten().map(|parent| parent.address)
                    == Some(scope.workspace)
                && Instance::new(process, player.key.player_address).model().ok().flatten().map(|model| model.address)
                    == Some(player.character_address)
        };
        if !owned() {

            self.catalog = None;
            self.tags.clear();
            return cast;

        }
        if self.catalog.as_ref().is_some_and(|catalog| !catalog.current(&character)) {

            self.catalog = None;
            self.retry = None;

        }
        if self.catalog.is_none() {

            let now = Instant::now();
            if self.retry.is_some_and(|retry| now < retry) {
                return cast;
            }
            self.catalog = character.attribute_catalog().ok().flatten();
            self.retry = Some(now + Duration::from_millis(250));

        }
        let Some(catalog) = &self.catalog else {
            return cast;
        };
        let mut typed = |name: &'static str, address: usize| {

            let tag = address.checked_add(0x10).and_then(|address| read_value::<usize>(process, address).ok())?;
            if tag == 0 || self.tags.get(name).is_some_and(|previous| *previous != tag) {
                return None;
            }
            self.tags.insert(name, tag);
            Some(address)

        };
        cast.ability = match catalog.address("Ability") {

            Some(address) => typed("Ability", address).and_then(|address| character.attribute_string_at(address).ok()),
            None => {

                cast.ability_missing = true;
                None

            },

        };
        if scope.singularity {

            let mut boolean = |name| match catalog.address(name) {

                Some(address) => typed(name, address)
                    .and_then(|address| address.checked_add(0x18))
                    .and_then(|address| read_value::<u8>(process, address).ok())
                    .filter(|value| *value <= 1)
                    .map(|value| value != 0),
                None => Some(false),

            };
            cast.orbit = boolean("SingularityInOrbit");
            cast.locked = boolean("PassiveLock_Singularity");

        }
        let typed =
            self.tags
                .iter()
                .filter(|(name, _)| **name == "Ability" || scope.singularity)
                .all(|(name, expected)| catalog.address(name).is_none_or(|address| {
                address.checked_add(0x10).and_then(|address| read_value::<usize>(process, address).ok()) == Some(*expected)
            }));
        if !owned() || !catalog.current(&character) || !typed {

            cast.ability = None;
            cast.ability_missing = false;
            cast.orbit = None;
            cast.locked = None;
            self.catalog = None;
            self.retry = None;

        }
        cast

    }
}

pub(super) struct SignalWorker {
    mailbox: Arc<(Mutex<Slot>, Condvar)>,
    scope: Option<RequestScope>,
}

impl SignalWorker {
    pub(super) fn start(process: Box<dyn ProcessIo>) -> Result<Self, String> {

        let mailbox = Arc::new((Mutex::new(Slot::default()), Condvar::new()));
        let shared = Arc::clone(&mailbox);
        thread::Builder::new()
            .name("assist-signals".into())
            .spawn(move || {

                let mut caches = HashMap::<(PlayerKey, usize), Cache>::new();
                let mut previous = None;
                loop {

                    let request = {

                        let mut slot = shared.0.lock();
                        while slot.pending.is_none() && !slot.stopped {
                            shared.1.wait(&mut slot);
                        }
                        if slot.stopped {
                            break;
                        }
                        slot.pending.take().unwrap()

                    };
                    if previous != Some(request.epoch) {

                        caches.clear();
                        previous = Some(request.epoch);

                    }
                    caches.retain(|(key, character), _| request.players.iter().any(|player| {
                        player.key == *key && player.character_address == *character
                    }));
                    let at = Instant::now();
                    let unix_ms = crate::shared::time::unix_ms();
                    let mut casts = Vec::with_capacity(request.players.len().min(64));
                    // all selected actors belong to this capture, never round-robin generations.
                    for player in request.players.iter().take(64) {

                        if shared.0.lock().epoch != request.epoch {
                            break;
                        }
                        if player.key.player_address == request.scope.local.0 || player.bot {
                            continue;
                        }
                        casts.push(caches.entry((player.key, player.character_address)).or_default().read(
                            &*process, player, request.scope,
                        ));

                    }
                    let mut slot = shared.0.lock();
                    if slot.epoch == request.epoch && !slot.stopped && at.elapsed() <= Duration::from_millis(50) {
                        slot.result = Some(Arc::new(Sample { epoch: request.epoch, at, unix_ms, casts }));
                    }

                }

            })
            .map_err(|error| format!("Assist signal reader could not start: {error}"))?;
        Ok(Self { mailbox, scope: None })

    }

    fn request(&mut self, scope: RequestScope, players: Arc<[PlayerSnapshot]>, now: Instant) -> Option<Arc<Sample>> {

        let mut slot = self.mailbox.0.try_lock()?;
        if players.len() > 64 {

            slot.epoch = slot.epoch.wrapping_add(1);
            slot.pending = None;
            slot.result = None;
            return None;

        }
        if self.scope != Some(scope) {

            slot.epoch = slot.epoch.wrapping_add(1);
            slot.result = None;
            self.scope = Some(scope);

        }
        let epoch = slot.epoch;
        slot.pending = Some(Request { scope, epoch, players });
        let result = slot
            .result
            .as_ref()
            .filter(|sample| {
                sample.epoch == epoch && now.saturating_duration_since(sample.at) <= Duration::from_millis(50)
            })
            .cloned();
        self.mailbox.1.notify_one();
        result

    }

    pub(super) fn cancel(&mut self) {

        self.scope = None;
        let mut slot = self.mailbox.0.lock();
        slot.epoch = slot.epoch.wrapping_add(1);
        slot.pending = None;
        slot.result = None;

    }
}

impl Drop for SignalWorker {
    fn drop(&mut self) {

        let mut slot = self.mailbox.0.lock();
        slot.stopped = true;
        slot.pending = None;
        self.mailbox.1.notify_one();

    }
}

struct Release {
    caster: DetectedPlayer,
    name: String,
    ball: String,
    released: bool,
    pass: Option<u64>,
    updated_at_ms: u64,
}

#[derive(Default)]
pub(super) struct Detection {
    scope: Option<RequestScope>,
    active: Vec<DetectedPlayer>,
    release: Option<Release>,
    sampled_at_ms: u64,
}

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/assist/signals.rs"]
mod tests;
