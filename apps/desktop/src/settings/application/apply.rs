use super::*;

impl ApplicationSettings {
    pub(crate) fn apply(&mut self, patch: ApplicationPatch) -> Result<(), String> {

        let mut next = self.clone();

        if let Some(value) = patch.preferences {
            next.preferences.apply_patch(value);
        }

        if let Some(value) = patch.security {

            set(&mut next.security.stream_proof, value.stream_proof);
            set(&mut next.security.stealth_mode, value.stealth_mode);
            set(&mut next.security.streamer_mode, value.streamer_mode);

            set(&mut next.security.hide_account_details, value.hide_account_details);
            set(&mut next.security.hide_player_identity, value.hide_player_identity);
            set(&mut next.security.hide_server_details, value.hide_server_details);

            set(&mut next.security.clipboard_protection, value.clipboard_protection);
            set(&mut next.security.redact_diagnostics, value.redact_diagnostics);
            set(&mut next.security.sensitive_notification_previews, value.sensitive_notification_previews);

        }

        if let Some(value) = patch.client {

            set(&mut next.client.auto_detect, value.auto_detect);
            set(&mut next.client.watch_process, value.watch_process);
            set(&mut next.client.client_log_policy, value.client_log_policy);

        }

        if let Some(value) = patch.launch {

            set(&mut next.launch.mode, value.mode);
            set(&mut next.launch.apply_active_config, value.apply_active_config);
            set(&mut next.launch.minimize_after_launch, value.minimize_after_launch);
            set(&mut next.launch.restore_last_server, value.restore_last_server);
            set(&mut next.launch.default_join_link_handler, value.default_join_link_handler);
            set(&mut next.launch.auto_attach, value.auto_attach);

        }

        if let Some(value) = patch.notifications {

            set(&mut next.notifications.enabled, value.enabled);
            set(&mut next.notifications.client_connection, value.client_connection);
            set(&mut next.notifications.config_applied, value.config_applied);
            set(&mut next.notifications.fflags_applied, value.fflags_applied);
            set(&mut next.notifications.feature_status, value.feature_status);

            set(&mut next.notifications.performance_warning, value.performance_warning);
            set(&mut next.notifications.performance_critical, value.performance_critical);
            set(&mut next.notifications.performance_recovery, value.performance_recovery);

            set(&mut next.notifications.update_available, value.update_available);
            set(&mut next.notifications.sounds, value.sounds);
            set(&mut next.notifications.volume, value.volume);

        }

        if let Some(value) = patch.performance {

            set(&mut next.performance.sample_interval_ms, value.sample_interval_ms);
            set(&mut next.performance.sustained_samples, value.sustained_samples);
            set(&mut next.performance.cooldown_seconds, value.cooldown_seconds);
            set(&mut next.performance.recovery_notifications, value.recovery_notifications);

            set(&mut next.performance.cpu_warning, value.cpu_warning);
            set(&mut next.performance.cpu_critical, value.cpu_critical);

            set(&mut next.performance.ram_warning, value.ram_warning);
            set(&mut next.performance.ram_critical, value.ram_critical);

            set(&mut next.performance.ping_warning_ms, value.ping_warning_ms);
            set(&mut next.performance.ping_critical_ms, value.ping_critical_ms);

            set(&mut next.performance.fps_warning_ratio, value.fps_warning_ratio);
            set(&mut next.performance.fps_critical_ratio, value.fps_critical_ratio);

            set(&mut next.performance.present_warning_ratio, value.present_warning_ratio);
            set(&mut next.performance.present_critical_ratio, value.present_critical_ratio);

        }

        next.validate()?;

        *self = next;
        Ok(())

    }
}
