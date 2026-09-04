use std::time::{Duration, Instant};

use super::*;

#[derive(Clone, serde::Serialize)]
pub(crate) struct FreecamTeleportDto {
    pub ticket: String,
    pub position: Vec3,
    pub applied: bool,
}

pub(super) struct FreecamTeleport {
    receipt: FreecamTeleportDto,
    root: usize,
    revision: u64,
    expires: Instant,
}

impl EngineSession {
    pub(crate) fn stop_freecam(&mut self) -> Result<(), String> {
        self.freecam
            .stop(&self.process_session.process, self.addresses.workspace)
    }

    pub(crate) fn update_freecam(
        &mut self,
        settings: &crate::settings::UniversalFreecamSettings,
        enabled: bool,
        allowed: bool,
        keys: MovementKeys,
        boost: bool,
        now: Instant,
    ) {
        if !enabled || !allowed || self.macro_busy() {
            let result = self.stop_freecam();
            if !enabled && result.is_ok() {
                self.freecam.state.error = None;
            }
            return;
        }
        if self.freecam.state.error.is_some() {
            let _ = self.stop_freecam();
            return;
        }
        let result = (|| {
            if !self.freecam.owns_camera() {
                self.clear_universal_input(true)?;
                self.restore_spectate()?;
            }
            self.freecam.update(
                &self.process_session.process,
                self.addresses.workspace,
                self.local_root_address,
                settings,
                keys,
                boost,
                now,
            )
        })();
        if let Err(error) = result {
            let cleanup = self.stop_freecam();
            self.freecam.state.position = None;
            self.freecam_teleport = None;
            self.freecam.state.error = Some(match cleanup {
                Ok(()) => error,
                Err(cleanup) => format!("{error}; {cleanup}"),
            });
        }
    }

    pub(crate) fn freecam_teleport(
        &mut self,
        ticket: Option<String>,
    ) -> Result<FreecamTeleportDto, String> {
        self.stop_freecam()?;
        if let Some(error) = &self.freecam.state.error {
            self.freecam_teleport = None;
            return Err(format!("Freecam destination is unavailable: {error}"));
        }
        let position = self
            .freecam
            .state
            .position
            .ok_or_else(|| "move Freecam before teleporting".to_string())?;
        let root = super::home::root_primitive(&self.process, self.addresses.local_player)?;
        let recorded_root = Instance::new(&self.process, self.freecam.root)
            .primitive()
            .map_err(string_error)?;
        if recorded_root != Some(root) || self.local_root_address != self.freecam.root {
            return Err("the character changed; move Freecam again before teleporting".to_string());
        }
        if let Some(ticket) = ticket {
            let plan = self
                .freecam_teleport
                .as_ref()
                .filter(|plan| {
                    plan.receipt.ticket == ticket
                        && plan.root == root
                        && plan.revision == self.freecam.state.revision
                        && Instant::now() < plan.expires
                })
                .ok_or_else(|| {
                    "teleport confirmation expired or the destination changed".to_string()
                })?;
            let mut receipt = plan.receipt.clone();
            self.freecam_teleport = None;
            self.teleport_to_position(receipt.position)?;
            receipt.applied = true;
            return Ok(receipt);
        }
        let receipt = FreecamTeleportDto {
            ticket: uuid::Uuid::new_v4().to_string(),
            position,
            applied: false,
        };
        self.freecam_teleport = Some(FreecamTeleport {
            receipt: receipt.clone(),
            root,
            revision: self.freecam.state.revision,
            expires: Instant::now() + Duration::from_secs(30),
        });
        Ok(receipt)
    }
}
