use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::watch;

use crate::shared::asset_proxy::{AppearanceControl, AssetProxy, AssetRedirect, AvatarQueryState};
use crate::shared::client_trust::{ClientCache, ClientCacheState, ClientTrust, ClientTrustState};
use super::source::{SourceDiscovery, SourceProof};
use super::model::{ModelProbe, ModelState};

static session_busy: AtomicBool = AtomicBool::new(false);
type Guard = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AvatarSessionInput {
    pub(super) expected_revision: String,
    player: PathBuf,
    player_sha256: String,
    recovery: PathBuf,
    place_id: Option<u64>,
    #[serde(default)]
    redirects: Vec<AssetRedirect>,
    #[serde(default)]
    pub(super) appearance: bool,
}

impl AvatarSessionInput {
    fn check(&self) -> Result<(), String> {

        if !self.player.is_absolute()
            || !self.recovery.is_absolute()
            || self.player_sha256.len() != 64
            || !self.player_sha256.bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
            || self.appearance != self.redirects.is_empty()
            || self.redirects.len() > 128
            || (self.appearance && self.player_sha256 != super::scene::executable_sha256)
            || self.place_id.is_some_and(|id| !(1..=9_007_199_254_740_991).contains(&id))
        {
            return Err("Avatar cold-launch identity or resource plan is invalid".into());
        }
        Ok(())

    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AvatarSessionState {
    revision: String,
    status: String,
    user_id: u64,
    profile_sha256: String,
    pid: Option<u32>,
    proxy_revision: Option<String>,
    recovery: PathBuf,
    trust: Option<ClientTrustState>,
    cache: Option<ClientCacheState>,
    error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_user_id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    appearance: Option<AvatarQueryState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<ModelState>,
    full_avatar_verified: bool,
}

struct Run {
    state: Arc<Mutex<AvatarSessionState>>,
    cancel: watch::Sender<bool>,
    thread: JoinHandle<()>,
    appearance: Arc<Mutex<Option<AppearanceControl>>>,
}

#[derive(Default)]
pub(super) struct SessionControl {
    run: Mutex<Option<Run>>,
}

impl SessionControl {
    pub(super) fn start(
        &self,
        input: AvatarSessionInput,
        user_id: u64,
        profile_sha256: String,
        model: Option<ModelProbe>,
        guard: Guard,
    ) -> Result<AvatarSessionState, String> {

        input.check()?;
        if input.appearance != model.is_some() {
            return Err("Avatar model observation must use its backend-owned appearance plan".into());
        }
        guard()?;
        let mut slot = self.run.lock().map_err(|_| "Avatar session owner is unavailable")?;
        if let Some(previous) = slot.as_ref() {

            let state = previous.state.lock().map_err(|_| "Avatar session state is unavailable")?;
            if !previous.thread.is_finished() || state.status != "stopped" {
                return Err("Stop or recover the current avatar session before starting another".into());
            }

        }
        let state = AvatarSessionState {
            revision: uuid::Uuid::new_v4().to_string(),
            status: "starting".into(),
            user_id,
            profile_sha256,
            pid: None,
            proxy_revision: None,
            recovery: input.recovery.clone(),
            trust: None,
            cache: None,
            error: None,
            source_user_id: None,
            appearance: None,
            model: model.as_ref().map(ModelProbe::state),
            full_avatar_verified: false,
        };
        let shared = Arc::new(Mutex::new(state.clone()));
        let (cancel, receiver) = watch::channel(false);
        let worker_state = shared.clone();
        let appearance = Arc::new(Mutex::new(None));
        let worker_appearance = appearance.clone();
        let worker = thread::Builder::new()
            .name("a7mc-avatar-session".into())
            .spawn(move || {

                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run(input, user_id, worker_state.clone(), receiver, guard, worker_appearance, model);
                }));
                if outcome.is_err() {
                    if let Ok(mut state) = worker_state.lock() {

                        state.status = "recovery_required".into();
                        state.error =
                            Some("Avatar session worker failed; inspect its retained recovery records".into());

                    }
                }

            })
            .map_err(|_| "Avatar session worker could not start")?;
        *slot = Some(Run { state: shared, cancel, thread: worker, appearance });
        Ok(state)

    }

    pub(super) fn state(&self) -> Result<Option<AvatarSessionState>, String> {

        let (mut state, appearance) = {

            let slot = self.run.lock().map_err(|_| "Avatar session owner is unavailable")?;
            let Some(run) = slot.as_ref() else { return Ok(None) };
            let state = run.state.lock().map_err(|_| "Avatar session state is unavailable")?.clone();
            let appearance = run.appearance.lock().map_err(|_| "Avatar appearance control is unavailable")?.clone();
            (state, appearance)

        };
        if let Some(appearance) = appearance {
            if let Ok(current) = appearance.state() {
                state.appearance = Some(current);
            }
        }
        state.model = state.model.as_ref().map(ModelState::current);
        Ok(Some(state))

    }

    pub(super) fn set_appearance(&self, expected: &str, target: bool) -> Result<AvatarSessionState, String> {

        let (shared, appearance) = {

            let slot = self.run.lock().map_err(|_| "Avatar session owner is unavailable")?;
            let run = slot.as_ref().ok_or("Avatar session is not active")?;
            let state = run.state.lock().map_err(|_| "Avatar session state is unavailable")?;
            if state.revision != expected || state.status != "running" || run.thread.is_finished() {
                return Err("Avatar appearance session is stale or not ready".into());
            }
            let appearance = run
                .appearance
                .lock()
                .map_err(|_| "Avatar appearance control is unavailable")?
                .clone()
                .ok_or("Avatar session does not use appearance queries")?;
            (run.state.clone(), appearance)

        };
        let phase = appearance.set_target(target)?;
        let mut state = shared.lock().map_err(|_| "Avatar session state is unavailable")?;
        if state.revision != expected || state.status != "running" {
            return Err("Avatar appearance session changed during its request".into());
        }
        state.appearance = Some(phase);
        Ok(state.clone())

    }

    pub(super) fn stop(&self, expected: &str) -> Result<AvatarSessionState, String> {

        let slot = self.run.lock().map_err(|_| "Avatar session owner is unavailable")?;
        let run = slot.as_ref().ok_or("Avatar session is not active")?;
        let mut state = run.state.lock().map_err(|_| "Avatar session state is unavailable")?;
        if state.revision != expected {
            return Err("Avatar session revision changed".into());
        }
        if matches!(state.status.as_str(), "starting" | "waiting_source" | "waiting_avatar_request" | "running" | "restoring") && !run.thread.is_finished()
        {

            state.status = "restoring".into();
            run.cancel.send_replace(true);

        }
        Ok(state.clone())

    }
}

impl Drop for SessionControl {
    fn drop(&mut self) {

        let slot = self.run.get_mut().unwrap_or_else(|poison| poison.into_inner());
        if let Some(run) = slot.take() {

            run.cancel.send_replace(true);
            let _ = run.thread.join();

        }

    }
}

struct Lease {
    release: bool,
}

impl Drop for Lease {
    fn drop(&mut self) {

        if self.release {
            session_busy.store(false, Ordering::Release);
        }

    }
}

#[derive(Default)]
struct Resources {
    child: Option<Arc<Mutex<Child>>>,
    proxy: Option<AssetProxy>,
    trust: Option<ClientTrust>,
    cache: Option<ClientCache>,
}

impl Resources {
    fn close_child(&mut self) -> Result<(), String> {

        if let Some(owner) = self.child.as_ref() {

            let mut child = owner.lock().unwrap_or_else(|poison| poison.into_inner());
            if child.try_wait().map_err(|_| "Owned avatar Player exit status is unavailable")?.is_none() {
                child.kill().map_err(|_| "Owned avatar Player could not close")?;
            }
            child.wait().map_err(|_| "Owned avatar Player could not be reaped")?;

        }
        self.child = None;
        Ok(())

    }

    fn restore(&mut self) -> Vec<String> {

        let mut errors = Vec::new();
        if let Some(trust) = self.trust.as_mut() {
            if let Err(error) = trust.restore() {
                errors.push(error);
            }
        }
        // both leases must be attempted even when the first restoration fails.
        if let Some(cache) = self.cache.as_mut() {
            if let Err(error) = cache.restore() {
                errors.push(error);
            }
        }
        errors

    }
}

impl Drop for Resources {
    fn drop(&mut self) {

        let _ = self.close_child();
        self.proxy.take();
        let _ = self.restore();

    }
}

fn save<T: Serialize>(directory: &Path, name: &str, value: &T) -> Result<(), String> {

    for ancestor in directory.ancestors() {

        let metadata = std::fs::symlink_metadata(ancestor).map_err(|_| "Avatar recovery directory is unavailable")?;
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 || !metadata.is_dir() {
            return Err("Linked or non-directory avatar recovery paths are unsupported".into());
        }

    }
    let bytes = serde_json::to_vec_pretty(value).map_err(|_| "Avatar recovery record encoding failed")?;
    if bytes.len() > 256 * 1024 {
        return Err("Avatar recovery record exceeds its size bound".into());
    }
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(directory.join(name))
        .map_err(|_| "Avatar recovery record is occupied or unavailable")?;
    file.write_all(&bytes).map_err(|_| "Avatar recovery record write failed")?;
    file.sync_all().map_err(|_| "Avatar recovery record flush failed".to_string())

}

fn cancelled(cancel: &watch::Receiver<bool>) -> bool {

    let requested = *cancel.borrow();
    requested || cancel.has_changed().is_err()

}

fn run(
    input: AvatarSessionInput,
    user_id: u64,
    shared: Arc<Mutex<AvatarSessionState>>,
    mut cancel: watch::Receiver<bool>,
    guard: Guard,
    appearance_owner: Arc<Mutex<Option<AppearanceControl>>>,
    mut model: Option<ModelProbe>,
) {

    let runtime = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() {

        Ok(runtime) => runtime,
        Err(_) => {

            if let Ok(mut state) = shared.lock() {

                state.status = "stopped".into();
                state.error = Some("Avatar session runtime is unavailable".into());

            }
            return;

        }

    };
    if session_busy.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {

        if let Ok(mut state) = shared.lock() {

            state.status = "stopped".into();
            state.error = Some("Another avatar cold-launch lease is active or requires recovery".into());

        }
        return;

    }
    let mut lease = Lease { release: true };
    let mut resources = Resources::default();
    let check = |cancel: &watch::Receiver<bool>| -> Result<(), String> {

        if cancelled(cancel) {
            return Err("Avatar session was cancelled".into());
        }
        guard()

    };
    let result: Result<(), String> = runtime.block_on(async {

        check(&cancel)?;
        resources.proxy = Some(if input.appearance {
            AssetProxy::start_appearance(user_id, guard.clone()).await?
        } else {
            AssetProxy::start_redirects(user_id, input.redirects, Vec::new()).await?
        });
        let proxy = resources.proxy.as_ref().ok_or("Avatar proxy is unavailable")?;
        *appearance_owner.lock().map_err(|_| "Avatar appearance control is unavailable")? = proxy.appearance_control();
        resources.trust = Some(proxy.prepare_client(&input.player, &input.player_sha256)?);
        let trust = resources.trust.as_mut().ok_or("Avatar trust lease is unavailable")?;
        trust.snapshot(&input.recovery)?;
        check(&cancel)?;
        resources.cache = Some(ClientCache::prepare()?);
        save(&input.recovery, "cache_lease.json", &resources.cache.as_ref().unwrap().state())?;
        lease.release = false;
        resources.cache.as_mut().unwrap().isolate()?;
        check(&cancel)?;
        trust.apply()?;
        check(&cancel)?;
        let child = Arc::new(Mutex::new(proxy.launch_client(trust, input.place_id)?));
        resources.child = Some(child.clone());
        let owner = child.clone();
        let live_guard = guard.clone();
        let request_cancel = cancel.clone();
        let source = Arc::new(Mutex::new(None::<Arc<SourceProof>>));
        let source_guard = source.clone();
        let request_guard: Guard = Arc::new(move || {

            if cancelled(&request_cancel) {
                return Err("Avatar session was cancelled".into());
            }
            live_guard()?;
            let mut child = owner.lock().map_err(|_| "Owned avatar Player is unavailable")?;
            if child.try_wait().map_err(|_| "Owned avatar Player exit status is unavailable")?.is_some() {
                return Err("Owned avatar Player exited".into());
            }
            if let Some(proof) = source_guard.lock().map_err(|_| "Avatar source guard is unavailable")?.as_ref() {
                proof.check_child(&child)?;
            }
            Ok(())

        });
        proxy.bind(request_guard.clone())?;
        let pid = child.lock().map_err(|_| "Owned avatar Player is unavailable")?.id();
        let proxy_state = proxy.state()?;
        let launched = {

            let mut state = shared.lock().map_err(|_| "Avatar session state is unavailable")?;
            state.pid = Some(pid);
            state.proxy_revision = Some(proxy_state.revision);
            state.trust = Some(trust.state());
            state.cache = Some(resources.cache.as_ref().unwrap().state());
            state.appearance = proxy_state.appearance;
            if state.status != "restoring" {
                state.status = if input.appearance { "waiting_source" } else { "running" }.into();
            }
            state.clone()

        };
        save(&input.recovery, "launched.json", &launched)?;
        let discovery_started = Instant::now();
        let mut discovery = None::<SourceDiscovery>;
        let mut next_discovery = Instant::now();
        let mut attempts = 0u32;
        let mut source_user = None;
        let mut model_source = None::<Arc<SourceProof>>;
        let mut armed = false;
        loop {

            if cancelled(&cancel) {
                return Ok(());
            }
            guard()?;
            if child
                .lock()
                .map_err(|_| "Owned avatar Player is unavailable")?
                .try_wait()
                .map_err(|_| "Owned avatar Player exit status is unavailable")?
                .is_some()
            {
                return Ok(());
            }
            if input.appearance && !armed && discovery_started.elapsed() >= Duration::from_secs(120) {
                return Err("Owned avatar source, initial character or source request did not become available".into());
            }
            if input.appearance && source_user.is_none() && Instant::now() >= next_discovery {

                let sampled = {

                    let mut child = child.lock().map_err(|_| "Owned avatar source child is unavailable")?;
                    if discovery.is_none() {
                        discovery = Some(SourceDiscovery::new(&mut child, &input.player_sha256, input.place_id)?);
                    }
                    discovery.as_mut().unwrap().poll(&child)?

                };
                check(&cancel)?;
                if let Some(proof) = sampled {

                    source_user = Some(proof.user_id);
                    save(
                        &input.recovery,
                        "source.json",
                        &serde_json::json!({
                        "sourceUserId":proof.user_id, "rootChildLists":discovery.as_ref().unwrap().child_lists(),
                        "processWrites":0, "engineCalls":0, "fullAvatarVerified":false
                    }),
                    )?;
                    let proof = Arc::new(proof);
                    model_source = Some(proof.clone());
                    *source.lock().map_err(|_| "Avatar source guard is unavailable")? = Some(proof);
                    let mut state = shared.lock().map_err(|_| "Avatar session state is unavailable")?;
                    state.source_user_id = source_user;
                    if state.status != "restoring" {
                        state.status = "waiting_avatar_request".into();
                    }

                }
                attempts = attempts.saturating_add(1);
                next_discovery = Instant::now() + Duration::from_millis(250u64 << attempts.min(5));

            }
            request_guard()?;
            let initial_ready = if let Some(model) = model.as_mut()
                && let Some(proof) = model_source.as_ref()
            {

                let child = child.lock().map_err(|_| "Owned avatar model child is unavailable")?;
                model.poll(&child, proof)?;
                let ready = armed || model.capture_initial();
                shared.lock().map_err(|_| "Avatar session state is unavailable")?.model = Some(model.state());
                ready

            } else {
                false
            };
            if input.appearance
                && !armed
                && let Some(source_user) = source_user
            {

                let control = proxy.appearance_control().ok_or("Avatar appearance control is unavailable")?;
                if control.source_seen(source_user)? && initial_ready {

                    let phase = proxy.arm_appearance(source_user, request_guard.clone())?;
                    let mut state = shared.lock().map_err(|_| "Avatar session state is unavailable")?;
                    state.appearance = Some(phase);
                    if state.status != "restoring" {
                        state.status = "running".into();
                    }
                    armed = true;

                }

            }
            let state = proxy.state()?;
            if !state.active {
                return Err(state.error.unwrap_or_else(|| "Avatar proxy stopped".into()));
            }
            let trust_state = trust.state();
            let mut bytes = Vec::new();
            File::open(&trust_state.path)
                .map_err(|_| "Avatar trust health read failed")?
                .take(2 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| "Avatar trust health read failed")?;
            if bytes.len() > 2 * 1024 * 1024 || format!("{:x}", Sha256::digest(&bytes)) != trust_state.patched_sha256 {
                return Err("Avatar trust changed during its session".into());
            }
            tokio::select! {
                _ = cancel.changed() => {},
                _ = tokio::time::sleep(Duration::from_millis(500)) => {},
            }

        }

    });
    if let Ok(mut state) = shared.lock() {
        state.status = "restoring".into();
    }
    let mut errors = Vec::new();
    if let Some(proxy) = resources.proxy.as_ref() {
        if let Ok(current) = proxy.state() {
            if let Ok(mut state) = shared.lock() {
                state.appearance = current.appearance;
            }
        }
    }
    if let Err(error) = resources.close_child() {
        errors.push(error);
    }
    if let Some(proxy) = resources.proxy.take() {
        if let Err(error) = runtime.block_on(proxy.stop()) {
            errors.push(error);
        }
    }
    errors.extend(resources.restore());
    lease.release = errors.is_empty();
    let finished = if let Ok(mut state) = shared.lock() {

        state.trust = resources.trust.as_ref().map(ClientTrust::state);
        state.cache = resources.cache.as_ref().map(ClientCache::state);
        state.status = if lease.release { "stopped" } else { "recovery_required" }.into();
        if let Err(error) = result {
            errors.insert(0, error);
        }
        state.error = (!errors.is_empty()).then(|| errors.join("; "));
        Some(state.clone())

    } else {
        None
    };
    if lease.release {

        resources.trust = None;
        resources.cache = None;

    }
    if let Some(finished) = finished {
        if let Err(error) = save(&input.recovery, "result.json", &finished) {
            if let Ok(mut state) = shared.lock() {
                state.error = Some(match state.error.take() {

                    Some(previous) => format!("{previous}; {error}"),
                    None => error,

                });
            }
        }
    }

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/avatar/session.rs"]
mod tests;
