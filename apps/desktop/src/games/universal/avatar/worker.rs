use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::auth_services::{AuthControl, AuthService};
use crate::platform::process_session::ResolvedAddresses;
use crate::process::TargetProcess;
use crate::services::input::output::{WindowsInput, target_input_ready};
use crate::state::{ConnectionStatus, ProfileStatus, SharedState};

use super::native;
use super::pack::{Installed, Pack};
use super::scene::Scene;

pub(crate) struct AvatarTarget {
    process: TargetProcess,
    addresses: ResolvedAddresses,
    auth: AuthControl,
    auth_service: AuthService,
    state: SharedState,
    generation: String,
}

impl AvatarTarget {
    pub(crate) fn live(
        process: TargetProcess,
        addresses: ResolvedAddresses,
        auth: AuthControl,
        auth_service: AuthService,
        state: SharedState,
        generation: String,
    ) -> Self {

        Self { process, addresses, auth, auth_service, state, generation }

    }

    pub(super) fn check(&self) -> Result<(), String> {

        self.auth.require_active()?;
        if self.process.has_exited().map_err(|error| error.to_string())?
            || self.state.is_cancelled()
            || !self.state.read(|state| {
                state.target_generation.as_deref() == Some(self.generation.as_str())
                    && state.connection == ConnectionStatus::Attached
                    && state.target_identity_verified
                    && state.profile_status == ProfileStatus::Active
                    && state.selected_game.is_some()
                    && !state.panic_stopped
            })
            || !self.process.can_write()
        {
            return Err("Avatar target is no longer the current attached profile".into());
        }
        if self.process.identity_sha256() != super::scene::executable_sha256 {
            return Err("Avatar native layout is unavailable for this executable".into());
        }
        Ok(())

    }

    fn character(&self) -> Result<usize, String> {

        let address = self
            .addresses
            .local_player
            .checked_add(crate::offsets::player::model_instance())
            .ok_or("Avatar character address overflow")?;
        let bytes = native::read(&self.process, address, 8)?;
        usize::try_from(u64::from_le_bytes(bytes.try_into().map_err(|_| "Avatar character is unavailable")?))
            .map_err(|_| "Avatar character address is invalid".into())

    }

    fn distance(&self) -> Result<f32, String> {

        let bytes = native::read(
            &self.process,
            self.addresses
                .workspace
                .checked_add(crate::offsets::workspace::current_camera())
                .ok_or("Avatar camera address overflow")?,
            8,
        )?;
        let camera = u64::from_le_bytes(bytes.try_into().map_err(|_| "Avatar camera is unavailable")?) as usize;
        let mut positions = [[0.0f32; 3]; 2];
        for (position, offset) in positions.iter_mut().zip([0xc8 + 36, 0xf8 + 36]) {

            let bytes =
                native::read(&self.process, camera.checked_add(offset).ok_or("Avatar camera address overflow")?, 12)?;
            for (value, bytes) in position.iter_mut().zip(bytes.chunks_exact(4)) {
                *value = f32::from_le_bytes(bytes.try_into().map_err(|_| "Avatar camera distance is unavailable")?);
            }

        }
        let distance = positions[0].iter().zip(positions[1]).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt();
        if !distance.is_finite() || !(0.0..=128.0).contains(&distance) {
            return Err("Avatar camera distance exceeds its bound".into());
        }
        Ok(distance)

    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AvatarNativeState {
    revision: String,
    status: String,
    user_id: Option<u64>,
    character: Option<String>,
    renderer_refreshed: bool,
    full_avatar_verified: bool,
    assets: Vec<String>,
    error: Option<String>,
    retained_assets: Vec<String>,
    retained_error: Option<String>,
}

impl Default for AvatarNativeState {
    fn default() -> Self {

        Self {
            revision: "0".into(),
            status: "idle".into(),
            user_id: None,
            character: None,
            renderer_refreshed: false,
            full_avatar_verified: false,
            assets: Vec::new(),
            error: None,
            retained_assets: Vec::new(),
            retained_error: None,
        }

    }
}

struct Apply {
    revision: u64,
    target: AvatarTarget,
    directory: PathBuf,
    user_id: u64,
}

#[derive(Default)]
struct Mailbox {
    pending: Option<Apply>,
    state: AvatarNativeState,
}

#[derive(Default)]
struct Inner {
    revision: AtomicU64,
    closing: AtomicBool,
    mailbox: Mutex<Mailbox>,
    wake: Condvar,
}

#[derive(Default)]
pub(super) struct NativeControl {
    inner: Arc<Inner>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl NativeControl {
    pub(super) fn state(&self) -> Result<AvatarNativeState, String> {

        self.inner
            .mailbox
            .lock()
            .map(|mailbox| mailbox.state.clone())
            .map_err(|_| "Avatar worker state is unavailable".into())

    }

    pub(super) fn apply(
        &self,
        target: AvatarTarget,
        directory: PathBuf,
        user_id: u64,
    ) -> Result<AvatarNativeState, String> {

        target.check()?;
        let mut worker = self.worker.lock().map_err(|_| "Avatar worker is unavailable")?;
        if worker.is_none() {

            let inner = self.inner.clone();
            *worker = Some(
                thread::Builder::new()
                    .name("a7mc-avatar".into())
                    .spawn(move || run(inner))
                    .map_err(|_| "Avatar worker could not start")?,
            );

        }
        let mut mailbox = self.inner.mailbox.lock().map_err(|_| "Avatar worker state is unavailable")?;
        let revision = self.inner.revision.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        mailbox.pending = Some(Apply { revision, target, directory, user_id });
        mailbox.state = AvatarNativeState {
            revision: revision.to_string(),
            status: "queued".into(),
            user_id: Some(user_id),
            retained_assets: std::mem::take(&mut mailbox.state.retained_assets),
            retained_error: mailbox.state.retained_error.take(),
            ..Default::default()
        };
        self.inner.wake.notify_one();
        Ok(mailbox.state.clone())

    }

    pub(super) fn cancel(&self, expected: &str) -> Result<AvatarNativeState, String> {

        let mut mailbox = self.inner.mailbox.lock().map_err(|_| "Avatar worker state is unavailable")?;
        if mailbox.state.revision != expected {
            return Err("Avatar native revision changed".into());
        }
        if mailbox.state.status == "idle" && mailbox.pending.is_none() {
            return Ok(mailbox.state.clone());
        }
        let revision = self.inner.revision.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        mailbox.pending = None;
        mailbox.state.revision = revision.to_string();
        mailbox.state.status = "restoring".into();
        self.inner.wake.notify_one();
        Ok(mailbox.state.clone())

    }
}

impl Drop for NativeControl {
    fn drop(&mut self) {

        self.inner.closing.store(true, Ordering::Release);
        self.inner.revision.fetch_add(1, Ordering::AcqRel);
        self.inner.wake.notify_all();
        if let Ok(worker) = self.worker.get_mut() {
            if let Some(worker) = worker.take() {
                let _ = worker.join();
            }
        }

    }
}

struct Active {
    request: Apply,
    pack: Pack,
    installed: Installed,
    scene: Option<Scene>,
    input: WindowsInput,
    zoom: Option<Zoom>,
    restoring: bool,
    expired: bool,
    retry_at: Instant,
    attempts: u8,
    distance: Option<f32>,
    failure: Option<String>,
    discovery_error: Option<String>,
}

struct Zoom {
    stage: u8,
    distance: f32,
    observed_distance: f32,
    deadline: Instant,
    hold: Option<(u16, u64)>,
    sent: u32,
    blocked: u32,
    first_person_seen: bool,
}

impl Zoom {
    fn new(distance: f32) -> Self {

        Self {
            stage: 0,
            distance: distance.max(2.0),
            observed_distance: distance,
            deadline: Instant::now() + Duration::from_secs(15),
            hold: None,
            sent: 0,
            blocked: 0,
            first_person_seen: false,
        }

    }

    fn advance(
        &mut self,
        target: &AvatarTarget,
        scene: &Scene,
        input: &mut WindowsInput,
        current: impl Fn() -> Result<(), String>,
    ) -> Result<bool, String> {

        let first_person = scene.first_person(&target.process)?;
        self.first_person_seen |= first_person;
        if self.stage == 2 && !first_person && scene.refreshed(&target.process)? {

            self.stop(input)?;
            return Ok(true);

        }
        if Instant::now() >= self.deadline {
            return Err(format!(
                "Avatar native camera refresh remains pending at stage {} ({} key holds, {} blocked frames, first person {}, distance {}/{})",
                self.stage, self.sent, self.blocked, self.first_person_seen, self.observed_distance, self.distance
            ));
        }
        target.check()?;
        let hwnd = target.process.hwnd.0 as usize;
        if !target_input_ready(hwnd) {

            self.stop(input)?;
            self.blocked = self.blocked.saturating_add(1);
            return Ok(false);

        }
        current()?;
        target.check()?;
        scene.check(&target.process)?;
        self.observed_distance = target.distance()?;
        let key = self.key(first_person, self.observed_distance);
        if self.hold.is_some_and(|(held, _)| Some(held) != key) {
            self.stop(input)?;
        }
        let Some(key) = key else {
            return Ok(false);
        };
        if let Some((_, token)) = self.hold {

            if input.renew_game_hold(token, hwnd)? {
                return Ok(false);
            }
            self.stop(input)?;

        }
        if let Some(token) = input.begin_game_hold(key, hwnd)? {

            self.hold = Some((key, token));
            self.sent = self.sent.saturating_add(1);

        } else {
            self.blocked = self.blocked.saturating_add(1);
        }
        Ok(false)

    }

    fn key(&mut self, first_person: bool, distance: f32) -> Option<u16> {

        if self.stage == 0 && first_person {
            self.stage = 1;
        }
        // camera coordinates can settle a few float steps below the same zoom limit.
        if self.stage == 1 && !first_person && distance + 0.001 >= self.distance {
            self.stage = 2;
        }
        match self.stage {

            0 => Some(u16::from(b'I')),
            1 => Some(u16::from(b'O')),
            _ => None,

        }

    }

    fn stop(&mut self, input: &mut WindowsInput) -> Result<(), String> {

        if let Some((_, token)) = self.hold {

            input.end_game_hold(token)?;
            self.hold = None;

        }
        Ok(())

    }
}

struct Retained {
    process: TargetProcess,
    installed: Installed,
    error: Option<String>,
}

fn reap_retained(retained: &mut Vec<Retained>, inner: &Inner) {

    let mut index = 0;
    while index < retained.len() {

        let entry = &mut retained[index];
        let result = entry.process.has_exited().map_err(|error| error.to_string()).and_then(|exited| {
            if exited {
                entry.installed.cleanup().map(|()| true)
            } else {
                Ok(false)
            }
        });
        match result {

            Ok(true) => {
                retained.remove(index);
            }
            Ok(false) => {

                entry.error = None;
                index += 1;

            }
            Err(error) => {

                entry.error = Some(error);
                index += 1;

            }

        }

    }
    if let Ok(mut mailbox) = inner.mailbox.lock() {

        mailbox.state.retained_assets = retained.iter().flat_map(|entry| entry.installed.paths()).collect();
        mailbox.state.retained_error = retained.iter().find_map(|entry| entry.error.clone());

    }

}

fn acknowledge_idle(inner: &Inner) {

    if let Ok(mut mailbox) = inner.mailbox.lock() {
        if mailbox.pending.is_none() && mailbox.state.status == "restoring" {

            mailbox.state.status = "idle".into();
            mailbox.state.character = None;
            mailbox.state.renderer_refreshed = false;
            mailbox.state.assets.clear();

        }
    }

}

fn current(inner: &Inner, revision: u64) -> Result<(), String> {

    if inner.closing.load(Ordering::Acquire) || inner.revision.load(Ordering::Acquire) != revision {
        return Err("Avatar apply was cancelled or replaced".into());
    }
    Ok(())

}

fn publish(inner: &Inner, active: &Active, status: &str, error: Option<String>) {

    if let Ok(mut mailbox) = inner.mailbox.lock() {

        if mailbox.state.revision != active.request.revision.to_string()
            && !(active.restoring && mailbox.pending.is_none())
        {
            return;
        }

        mailbox.state.status = status.into();
        mailbox.state.character = active.scene.as_ref().map(|scene| format!("{:x}", scene.character));
        mailbox.state.assets = active.installed.paths();
        mailbox.state.renderer_refreshed = status == "applied";
        mailbox.state.error = error;

    }

}

fn prepare(request: Apply, inner: &Inner) -> Result<Active, String> {

    current(inner, request.revision)?;
    request.target.check()?;
    let mut pack = Pack::load(&request.directory, request.user_id)?;
    current(inner, request.revision)?;
    request.target.check()?;
    let installed = Installed::prepare(Path::new(&request.target.process.executable_path), &mut pack)?;
    let input = WindowsInput::with_auth(request.target.auth_service.clone());
    Ok(Active {
        request,
        pack,
        installed,
        scene: None,
        input,
        zoom: None,
        restoring: false,
        expired: false,
        retry_at: Instant::now(),
        attempts: 0,
        distance: None,
        failure: None,
        discovery_error: None,
    })

}

fn tick(active: &mut Active, inner: &Inner) -> Result<bool, String> {

    let target = &active.request.target;
    let target_error = target.check().err();
    if active.failure.is_none() && current(inner, active.request.revision).is_ok() {
        active.failure = target_error.clone();
    }
    let cancelled = current(inner, active.request.revision).is_err() || target_error.is_some();
    if cancelled && !active.restoring {

        active.restoring = true;
        if let Some(mut zoom) = active.zoom.take() {
            zoom.stop(&mut active.input)?;
        }
        publish(inner, active, "restoring", active.failure.clone());

    }
    if active.restoring {

        if target.process.has_exited().map_err(|error| error.to_string())? {

            active.installed.cleanup()?;
            return Ok(true);

        }
        if active.scene.as_ref().is_some_and(|scene| target.character().ok() != Some(scene.character)) {

            active.expired = true;
            return Ok(true);

        }
        if let Some(scene) = active.scene.as_mut() {

            if scene.pending() {

                scene.restore(&target.process)?;
                active.zoom = Some(Zoom::new(active.distance.unwrap_or(8.0)));

            }
            if let Some(zoom) = active.zoom.as_mut() {

                match zoom.advance(target, scene, &mut active.input, || Ok(())) {

                    Ok(false) => return Ok(false),
                    Ok(true) => {},
                    Err(error) => {

                        let error = match zoom.stop(&mut active.input) {

                            Ok(()) => error,
                            Err(input_error) => format!("{error}; zoom release: {input_error}"),

                        };
                        active.failure.get_or_insert(error);
                        active.expired = true;
                        active.zoom = None;
                        return Ok(true);

                    }

                }
                active.zoom = None;

            }
            if !scene.refreshed(&target.process)? {
                return Ok(false);
            }

        }
        if active.expired {
            return Ok(true);
        }
        active.installed.cleanup()?;
        return Ok(true);

    }
    if active.scene.as_ref().is_some_and(|scene| target.character().ok() != Some(scene.character)) {

        active.scene = None;
        if let Some(mut zoom) = active.zoom.take() {
            zoom.stop(&mut active.input)?;
        }
        active.expired = true;
        active.attempts = 0;
        active.discovery_error = None;
        active.retry_at = Instant::now();
        publish(inner, active, "respawning", None);

    }
    if active.scene.is_none() {

        if active.attempts >= 40 {
            return Err(active
                .discovery_error
                .take()
                .unwrap_or_else(|| "Avatar native slots did not become available within the discovery bound".into()));
        }
        if Instant::now() < active.retry_at {
            return Ok(false);
        }
        active.attempts += 1;
        active.retry_at = Instant::now() + Duration::from_millis(250);
        active.installed.check()?;
        let scene = Scene::capture(
            &target.process,
            target.addresses.local_player,
            target.addresses.data_model,
            target.addresses.workspace,
            &active.pack,
        );
        let mut scene = match scene {

            Ok(scene) => scene,
            Err(error) => {

                active.discovery_error = Some(error.clone());
                publish(inner, active, "waiting_for_character", Some(error));
                return Ok(false);

            }

        };
        let distance = target.distance()?;
        active.distance = Some(distance);
        let zoom = Zoom::new(distance);
        let applied = scene.apply(&target.process, || {

            current(inner, active.request.revision)?;
            target.check()

        });
        active.scene = Some(scene);
        applied?;
        active.zoom = Some(zoom);
        publish(inner, active, "refreshing", None);

    }
    if let (Some(scene), Some(zoom)) = (&active.scene, active.zoom.as_mut()) {
        if zoom.advance(target, scene, &mut active.input, || current(inner, active.request.revision))? {

            active.zoom = None;
            publish(inner, active, "applied", None);

        }
    }
    Ok(false)

}

fn run(inner: Arc<Inner>) {

    let mut active: Option<Active> = None;
    let mut retained = Vec::new();
    loop {

        if active.is_none() {

            let request = inner.mailbox.lock().ok().and_then(|mut mailbox| mailbox.pending.take());
            if let Some(request) = request {

                let revision = request.revision;
                let next = if retained.len() >= 4 {
                    Err("Avatar retained assets require the original client to exit before another apply".into())
                } else {
                    prepare(request, &inner)
                };
                match next {

                    Ok(next) => active = Some(next),
                    Err(error) => {
                        if let Ok(mut mailbox) = inner.mailbox.lock() {
                            if inner.revision.load(Ordering::Acquire) == revision {

                                mailbox.state.status = "error".into();
                                mailbox.state.error = Some(error);

                            }
                        }
                    }

                }

            }

        }
        if let Some(next) = active.as_mut() {
            match tick(next, &inner) {

                Ok(true) => {

                    let failure = next.failure.clone();
                    if let Some(finished) = active.take() {
                        if finished.expired && !finished.installed.paths().is_empty() {
                            retained.push(Retained {
                                process: finished.request.target.process,
                                installed: finished.installed,
                                error: None,
                            });
                        }
                    }
                    if let Ok(mut mailbox) = inner.mailbox.lock() {

                        if mailbox.pending.is_some() {
                            continue;
                        }

                        mailbox.state.status = if failure.is_some() { "error" } else { "idle" }.into();
                        mailbox.state.error = failure;
                        mailbox.state.assets.clear();
                        mailbox.state.character = None;
                        mailbox.state.renderer_refreshed = false;

                    }

                }
                Err(error) => {

                    if !next.restoring {
                        next.failure = Some(error.clone());
                    }

                    publish(&inner, next, if next.restoring { "retained" } else { "error" }, Some(error));
                    if !next.restoring {
                        let _ = inner.revision.compare_exchange(
                            next.request.revision,
                            next.request.revision.wrapping_add(1),
                            Ordering::AcqRel,
                            Ordering::Acquire,
                        );
                    }

                }
                Ok(false) => {}

            }
        }
        if active.is_none() {
            acknowledge_idle(&inner);
        }
        reap_retained(&mut retained, &inner);
        if inner.closing.load(Ordering::Acquire) {
            break;
        }
        let interval = if active.as_ref().is_some_and(|active| active.zoom.is_some()) {
            crate::runtime::display_frame_interval()
        } else {
            Duration::from_millis(250)
        };
        let Ok(mailbox) = inner.mailbox.lock() else { break };
        let _ = inner.wake.wait_timeout(mailbox, interval);

    }

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/avatar/worker.rs"]
mod tests;
