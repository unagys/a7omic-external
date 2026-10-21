use std::sync::{Arc, Mutex, MutexGuard};
use std::future::{Future, poll_fn};
use std::task::Poll;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::watch;
use sha2::Digest;

use super::appearance::{check_id, check_source};
use super::draft::{Draft, equip};
use super::http::AvatarApi;
use super::pack::Pack;
use super::proxy::{AssetBinding, replacements};
use crate::shared::asset_proxy::{AssetProxy, AssetProxyState};
use super::types::{AvatarEdit, AvatarError, AvatarSource, AvatarState};
use super::worker::{AvatarNativeState, AvatarTarget, NativeControl};
use super::session::{AvatarSessionInput, AvatarSessionState, SessionControl};
use super::types::{AvatarPhase, AvatarRig};

#[derive(Default)]
pub(crate) struct AvatarControl {
    draft: Arc<Mutex<Draft>>,
    api: AvatarApi,
    native: NativeControl,
    proxy: Mutex<Option<AssetProxy>>,
    proxy_ticket: AtomicU64,
    session: SessionControl,
}

struct Request<'a> {
    control: &'a AvatarControl,
    ticket: u64,
}

impl Drop for Request<'_> {
    fn drop(&mut self) {

        if let Ok(mut draft) = self.control.draft.lock() {
            draft.abandon(self.ticket);
        }

    }
}

impl AvatarControl {
    pub(crate) fn start_session(
        &self,
        input: AvatarSessionInput,
        auth: Arc<dyn Fn() -> Result<(), String> + Send + Sync>,
    ) -> Result<AvatarSessionState, String> {

        let draft = self.draft().map_err(|error| error.to_string())?;
        draft.check_revision(&input.expected_revision).map_err(|error| error.to_string())?;
        let state = draft.state();
        let Some(AvatarSource::User(user_id)) = state.source else {
            return Err("Load a user avatar before starting its resource session".into());
        };
        let description = state.draft.ok_or("Avatar description is unavailable")?;
        if state.phase != AvatarPhase::Ready || description.player_avatar_type != AvatarRig::R15 {
            return Err("Avatar cold-launch resources require a ready R15 user description".into());
        }
        let profile_sha256 = format!("{:x}", sha2::Sha256::digest(
            serde_json::to_vec(&description).map_err(|_| "Avatar description encoding failed")?));
        let model = if input.appearance {
            Some(super::model::ModelProbe::new(&description)?)
        } else {
            None
        };
        let expected = input.expected_revision.clone();
        let owner = self.draft.clone();
        drop(draft);
        self.session.start(
            input,
            user_id,
            profile_sha256,
            model,
            Arc::new(move || {

                auth()?;
                owner
                    .lock()
                    .map_err(|_| "Avatar draft owner is unavailable")?
                    .check_revision(&expected)
                    .map_err(|error| error.to_string())

            }),
        )

    }

    pub(crate) fn session_state(&self) -> Result<Option<AvatarSessionState>, String> {

        self.session.state()

    }

    pub(crate) fn stop_session(&self, expected: &str) -> Result<AvatarSessionState, String> {

        self.session.stop(expected)

    }

    pub(crate) fn set_session_appearance(&self, expected: &str, target: bool) -> Result<AvatarSessionState, String> {

        self.session.set_appearance(expected, target)

    }

    pub(crate) async fn start_asset_proxy(
        &self,
        target: AvatarTarget,
        directory: std::path::PathBuf,
        user_id: u64,
        bindings: Vec<AssetBinding>,
    ) -> Result<AssetProxyState, String> {

        let ticket = self.proxy_ticket.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        target.check()?;
        let replacements =
            tokio::task::spawn_blocking(move || replacements(Pack::load(&directory, user_id)?, bindings))
                .await
                .map_err(|_| "Avatar proxy pack loading failed")??;
        let proxy = AssetProxy::start(user_id, replacements).await?;
        proxy.bind(std::sync::Arc::new(move || target.check()))?;
        let state = proxy.state()?;
        let previous = {

            let mut owner = self.proxy.lock().map_err(|_| "Avatar proxy owner is unavailable")?;
            if self.proxy_ticket.load(Ordering::Acquire) != ticket {
                return Err("A newer avatar proxy request was preserved".into());
            }
            owner.replace(proxy)

        };
        if let Some(previous) = previous {
            previous.stop().await?;
        }
        Ok(state)

    }

    pub(crate) fn asset_proxy_state(&self) -> Result<Option<AssetProxyState>, String> {

        self.proxy
            .lock()
            .map_err(|_| "Avatar proxy owner is unavailable")?
            .as_ref()
            .map(AssetProxy::state)
            .transpose()

    }

    pub(crate) async fn stop_asset_proxy(&self, expected: &str) -> Result<(), String> {

        let proxy = {

            let mut owner = self.proxy.lock().map_err(|_| "Avatar proxy owner is unavailable")?;
            if owner.as_ref().ok_or("Avatar proxy is not active")?.state()?.revision != expected {
                return Err("Avatar proxy revision changed".into());
            }
            self.proxy_ticket.fetch_add(1, Ordering::AcqRel);
            owner.take().ok_or("Avatar proxy is not active")?

        };
        proxy.stop().await

    }

    pub(crate) fn native_state(&self) -> Result<AvatarNativeState, String> {

        self.native.state()

    }

    pub(crate) fn apply_cache(
        &self,
        target: AvatarTarget,
        directory: std::path::PathBuf,
        user_id: u64,
    ) -> Result<AvatarNativeState, String> {

        self.native.apply(target, directory, user_id)

    }

    pub(crate) fn restore(&self, expected: &str) -> Result<AvatarNativeState, String> {

        self.native.cancel(expected)

    }

    fn draft(&self) -> Result<MutexGuard<'_, Draft>, AvatarError> {

        self.draft.lock().map_err(|_| AvatarError::Unavailable)

    }

    pub(crate) fn state(&self) -> Result<AvatarState, String> {

        Ok(self.draft().map_err(|error| error.to_string())?.state())

    }

    pub(crate) async fn load(&self, source: AvatarSource) -> Result<AvatarState, String> {

        self.load_source(source).await.map_err(|error| error.to_string())

    }

    async fn load_source(&self, source: AvatarSource) -> Result<AvatarState, AvatarError> {

        check_source(&source)?;
        let (ticket, cancel) = self.draft()?.begin(Some(source.clone()))?;
        let _request = Request { control: self, ticket };
        let result = run_request(cancel, self.api.load(&source)).await;
        self.draft()?.finish(ticket, result)

    }

    pub(crate) async fn edit(&self, expected: String, edit: AvatarEdit) -> Result<AvatarState, String> {

        self.edit_draft(&expected, edit).await.map_err(|error| error.to_string())

    }

    async fn edit_draft(&self, expected: &str, edit: AvatarEdit) -> Result<AvatarState, AvatarError> {

        let (id, bundle) = match edit {

            AvatarEdit::EquipAsset { asset_id } => (asset_id, false),
            AvatarEdit::EquipBundle { bundle_id } => (bundle_id, true),
            edit => return self.draft()?.edit(expected, edit),

        };
        check_id(id)?;
        let (description, ticket, cancel) = {

            let mut draft = self.draft()?;
            draft.check_revision(expected)?;
            let description = draft.current()?.clone();
            let (ticket, cancel) = draft.begin(None)?;
            (description, ticket, cancel)

        };
        let _request = Request { control: self, ticket };
        let result = run_request(cancel, async {

            let assets = if bundle {
                self.api.bundle(id).await?
            } else {
                vec![self.api.asset(id).await?]
            };
            equip(description, assets)

        })
        .await;
        self.draft()?.finish(ticket, result)

    }

    pub(crate) fn cancel(&self, expected: &str) -> Result<AvatarState, String> {

        self.draft().and_then(|mut draft| draft.cancel(expected)).map_err(|error| error.to_string())

    }
}

async fn run_request<T>(
    mut cancel: watch::Receiver<bool>,
    future: impl Future<Output = Result<T, AvatarError>>,
) -> Result<T, AvatarError> {

    let mut cancelled = std::pin::pin!(cancel.changed());
    let mut future = std::pin::pin!(future);
    poll_fn(|context| {

        if cancelled.as_mut().poll(context).is_ready() {
            return Poll::Ready(Err(AvatarError::Cancelled));
        }
        future.as_mut().poll(context)

    })
    .await

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/avatar/control.rs"]
mod tests;
