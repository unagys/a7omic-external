use super::*;
use sha2::{Digest, Sha256};

impl AutoParryTrace {
    pub(crate) fn record_gameplay(&mut self, now: Instant, elapsed: [Duration; 6], budget: Duration) {

        if !self.enabled() || elapsed.iter().sum::<Duration>() < budget {
            return;
        }

        let elapsed = elapsed.map(|duration| duration.as_micros().min(u64::MAX as u128) as u64);
        self.submit(
            now,
            TracePayload::Gameplay {
                motion_us: elapsed[0],
                keys_us: elapsed[1],
                combat_us: elapsed[2],
                input_us: elapsed[3],
                universal_us: elapsed[4],
                events_us: elapsed[5],
            },
        );

    }

    pub(crate) fn record_stage(&mut self, stage: &'static str, started: Instant) {

        if self.enabled() {
            self.submit(
                started,
                TracePayload::RuntimeStage {
                    stage,
                    elapsed_us: started.elapsed().as_micros().min(u64::MAX as u128) as u64,
                },
            );
        }

    }

    pub(super) fn record_provenance(&mut self) {

        // only called while opening the writer, outside the control loop.
        let binary_sha256 = std::env::current_exe()
            .ok()
            .and_then(|path| fs::read(path).ok())
            .map(|bytes| format!("{:x}", Sha256::digest(bytes)));

        self.binary_sha256 = binary_sha256.clone();
        self.submit(
            Instant::now(),
            TracePayload::Provenance {
                run_id: uuid::Uuid::new_v4().to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                binary_sha256,
                debug: cfg!(debug_assertions),
                source_mode: "external_process_observation",
            },
        );

    }

    pub(crate) fn record_settings(&mut self, revision: u64, settings: &crate::settings::AppSettings) {

        if !self.enabled() || self.last_settings_revision == Some(revision) {
            return;
        }

        // whitelist gameplay settings; auth and account fields never enter this record.
        let effective = serde_json::json!({
            "combat_logic_mode": settings.combat_logic_mode,
            "auto_parry": settings.auto_parry,
            "triggerbot": settings.triggerbot,
            "ability_triggerbot": settings.ability_triggerbot,
            "auto_spam": settings.auto_spam,
            "manual_spam": settings.manual_spam,
        });

        if let Ok(bytes) = serde_json::to_vec(&effective) {

            let sha256 = format!("{:x}", Sha256::digest(bytes));
            self.settings_sha256 = Some(sha256.clone());

            self.submit(Instant::now(), TracePayload::Configuration { revision, sha256, effective });
            self.last_settings_revision = Some(revision);

        }

    }

    pub(crate) fn release_input(&mut self, session: &mut Option<super::super::EngineSession>, reason: &str) {

        if let Some(active) = session.as_mut() {

            active.clear_combat_input();
            self.record_input(active.combat_input_diagnostics(), reason);

        }

    }

    pub(crate) fn record_input(&mut self, diagnostics: crate::services::input::InputDiagnostics, reason: &str) {

        self.submit(Instant::now(), TracePayload::Input { reason: reason.to_string(), diagnostics });

    }
}
