use super::*;

impl UniversalEngine {
    pub(crate) fn restore_silent(
        &mut self,
        players: &[PlayerData],
        process: &TargetProcess,
        now: Instant,
    ) {
        if self.silent_restore_blocked {
            return;
        }
        let Some(mut transaction) = self.silent_transaction.take() else {
            return;
        };
        if now < transaction.restore_at {
            self.silent_transaction = Some(transaction);
            return;
        }
        let identity_valid = process.pid == transaction.pid
            && process.identity_token() == transaction.process_token
            && silent_identity_matches(
                players,
                transaction.key,
                transaction.character_address,
                transaction.part_address,
            );
        if !identity_valid {
            self.silent_transaction = Some(transaction);
            self.silent_restore_blocked = true;
            self.state.silent_aim_status = "restore_stale_generation".to_string();
            self.state.silent_aim_restore_error =
                Some("restore skipped because the character generation changed".to_string());
            self.input.release_mouse();
            return;
        }
        let restored = restore_position(process, &transaction);
        if restored {
            self.silent_restore_blocked = false;
            self.state.silent_aim_restore_error = None;
            self.state.silent_aim_restored = true;
            self.state.silent_aim_transaction_phase = "restored".to_string();
            self.state.silent_aim_status = "armed".to_string();
            return;
        }
        transaction.retries += 1;
        if restore_retry_allowed(transaction.retries, now, transaction.retry_until) {
            transaction.restore_at = now;
            self.silent_transaction = Some(transaction);
            self.state.silent_aim_transaction_phase = "restore_retry".to_string();
            return;
        }
        self.silent_restore_blocked = true;
        self.state.silent_aim_status = "restore_error".to_string();
        self.state.silent_aim_restore_error =
            Some("part restore failed after three attempts".to_string());
        self.silent_transaction = Some(transaction);
        self.input.release_mouse();
    }
}
