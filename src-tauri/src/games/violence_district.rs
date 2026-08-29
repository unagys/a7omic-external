#[allow(dead_code)]
#[path = "violence_district/player_role.rs"]
pub(crate) mod player_role;
#[allow(dead_code)]
#[path = "violence_district/player_state.rs"]
pub(crate) mod player_state;
#[allow(dead_code)]
#[path = "violence_district/status_reader.rs"]
pub(crate) mod status_reader;
#[allow(dead_code)]
#[path = "violence_district/visual_plan.rs"]
pub(crate) mod visual_plan;
#[allow(dead_code)]
#[path = "violence_district/visuals.rs"]
pub(crate) mod visuals;
#[allow(dead_code)]
#[path = "violence_district/world_observer.rs"]
mod world_observer;

use std::time::{Duration, Instant};

use crate::games::game_runtime::{GameCapabilities, GameModifierHost, GameRuntime};
use crate::services::world::WorldEntityObservation;
use crate::settings::{AppSettings, FastFlagSettings};
use crate::state::GameProfile;

use self::visual_plan::{ViolenceDistrictVisualSettings, settings_from_app};
use self::visuals::ViolenceDistrictVisuals;
use self::world_observer::WorldObserver;

const __VISUAL_REFRESH_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(crate) struct Runtime {
    visuals: ViolenceDistrictVisuals,
    world_observer: Option<WorldObserver>,
    requested_visuals: Option<ViolenceDistrictVisualSettings>,
    last_visual_attempt: Option<Instant>,
}

impl GameRuntime for Runtime {
    fn profile(&self) -> GameProfile {
        GameProfile::ViolenceDistrict
    }

    fn capabilities(&self) -> GameCapabilities {
        GameCapabilities {
            dynamic_world: true,
            ..Default::default()
        }
    }

    fn fastflags(&self, _settings: &AppSettings) -> FastFlagSettings {
        FastFlagSettings::default()
    }

    fn update_modifiers(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &AppSettings,
        now: Instant,
    ) -> Result<(), String> {
        let requested = settings_from_app(settings);
        let changed = self.requested_visuals != Some(requested);
        let refresh_due = self
            .last_visual_attempt
            .is_none_or(|last| now.saturating_duration_since(last) >= __VISUAL_REFRESH_INTERVAL);
        if !changed && !refresh_due {
            return Ok(());
        }

        self.requested_visuals = Some(requested);
        self.last_visual_attempt = Some(now);
        if requested == ViolenceDistrictVisualSettings::default() {
            self.visuals.restore(host.process())?;
            return Ok(());
        }

        self.visuals
            .update(host.process(), host.data_model(), requested)?;
        Ok(())
    }

    fn restore_modifiers(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
        self.visuals.restore(host.process())?;
        self.requested_visuals = None;
        self.last_visual_attempt = None;
        Ok(())
    }

    fn observe_world(
        &mut self,
        host: &mut dyn GameModifierHost,
        now: Instant,
    ) -> Result<Option<Vec<WorldEntityObservation>>, String> {
        if self.world_observer.is_none() {
            self.world_observer = Some(WorldObserver::spawn(host.clone_reader()?)?);
        }
        match self
            .world_observer
            .as_mut()
            .and_then(|observer| observer.refresh(host, now))
        {
            Some(result) => result.map(Some),
            None => Ok(None),
        }
    }
}

#[cfg(test)]
#[path = "violence_district/violence_district_tests.rs"]
mod violence_district_tests;
