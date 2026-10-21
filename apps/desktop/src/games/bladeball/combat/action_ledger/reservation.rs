use super::*;

impl ActionLedger {
    pub(in crate::games::bladeball) fn finish_assist_parry(
        &mut self,
        reservation: PrimaryReservation,
        result: &Result<Option<crate::services::input::output::KeyPulseReceipt>, String>,
    ) {

        let (state, sequence, reason) = match result {

            Ok(Some(receipt)) if receipt.complete => (PrimaryState::Submitted, Some(receipt.sequence), "singularity_submitted"),
            Ok(Some(receipt)) => (PrimaryState::SubmissionUnknown, Some(receipt.sequence), "singularity_partial"),
            Ok(None) => (PrimaryState::CancelledBeforeSend, None, "singularity_context_changed"),
            _ => (PrimaryState::SubmissionUnknown, None, "singularity_submission_unknown"),

        };
        self.finish(reservation, state, sequence, reason);

    }

    pub(in crate::games::bladeball) fn reserve_assist(
        &mut self,
        rally: &RallySnapshot,
    ) -> Result<PrimaryReservation, PermitDenied> {

        let token = rally.primary_token().ok_or(PermitDenied::ThreatUnavailable)?;
        self.reserve_token(token, CombatOwner::AssistAbility, false, true, false)

    }

    pub(in crate::games::bladeball) fn finish_assist(
        &mut self,
        reservation: PrimaryReservation,
        result: &Result<Option<crate::services::input::output::KeyPulseReceipt>, String>,
    ) {

        let (state, sequence, reason) = match result {

            Ok(Some(receipt)) if receipt.complete => (PrimaryState::Submitted, Some(receipt.sequence), "ability_submitted"),
            Ok(None) => (PrimaryState::CancelledBeforeSend, None, "assist_context_changed"),
            Err(error) if error == "SendInput transferred 0/2 key pulse events" => (PrimaryState::NotInserted, None, "ability_not_inserted"),
            _ => (PrimaryState::SubmissionUnknown, None, "ability_submission_unknown"),

        };
        self.finish(reservation, state, sequence, reason);

    }

    pub(in crate::games::bladeball) fn reserve_primary(
        &mut self,
        rally: &RallySnapshot,
        owner: CombatOwner,
    ) -> Result<PrimaryReservation, PermitDenied> {

        let Some(token) = rally.primary_token() else {

            self.publish(None, None, "available", PermitDenied::ThreatUnavailable.as_str());
            return Err(PermitDenied::ThreatUnavailable);

        };
        self.reserve_token(token, owner, false, false, false)

    }

    pub(in crate::games::bladeball::combat) fn reserve_rescue(
        &mut self,
        rally: &RallySnapshot,
    ) -> Result<PrimaryReservation, PermitDenied> {

        let token = rally.primary_token().or_else(|| {
            self.records
                .iter()
                .rev()
                .find(|record| {
                    !record.speculative
                        && !record.rescue
                        && record.token.session_epoch == rally.session_epoch
                        && record.token.ball_lifecycle == rally.ball_lifecycle
                        && record.token.character_epoch == rally.character_epoch
                        && matches!(
                            record.state,
                            PrimaryState::Submitted | PrimaryState::SubmissionUnknown
                        )
                })
                .map(|record| record.token.clone())
        });
        let Some(token) = token else {
            return Err(PermitDenied::ThreatUnavailable);
        };
        self.reserve_token(token, CombatOwner::AutoParry, false, true, false)

    }

    pub(in crate::games::bladeball::combat) fn reserve_preparry(
        &mut self,
        rally: &RallySnapshot,
        encounter: u64,
    ) -> Result<PrimaryReservation, PermitDenied> {

        self.reserve_token(
            PrimaryThreatToken {
                session_epoch: rally.session_epoch,
                ball_lifecycle: rally.ball_lifecycle,
                character_epoch: rally.character_epoch,
                threat_id: encounter,
            },
            CombatOwner::AutoParry,
            true,
            false,
            false,
        )

    }

    pub(in crate::games::bladeball::combat) fn reserve_deadline(
        &mut self,
        rally: &RallySnapshot,
        ball: &BallTelemetryDto,
    ) -> Result<PrimaryReservation, PermitDenied> {

        let receipt = ball
            .input_receipt
            .filter(|receipt| receipt.sent > 0 && receipt.sent == receipt.requested && !receipt.partial);
        if !ball.deadline_forced
            || !ball.deadline_retry
            || !ball.local_target
            || !ball.local_alive
            || !ball.real_ball
            || !ball.snapshot_consistent
            || ball.input_retry_count != 0
            || !matches!(rally.observation_quality,
                super::super::rally::SampleQuality::Verified | super::super::rally::SampleQuality::Inferred)
        {
            return Err(PermitDenied::ThreatUnavailable);
        }
        // a committed pass can lose its live token; the matching receipt owns this attempt.
        let token = self
            .records
            .iter()
            .rev()
            .find(|record| {
                record.token.session_epoch == rally.session_epoch
                    && record.token.character_epoch == rally.character_epoch
                    && !record.speculative
                    && !record.rescue
                    && !record.deadline_retry
                    && record.owner == CombatOwner::AutoParry
                    && record.state == PrimaryState::Submitted
                    && receipt.is_some_and(|receipt| record.sequence == Some(receipt.sequence))
            })
            .map(|record| record.token.clone())
            .ok_or(PermitDenied::ThreatUnavailable)?;
        self.reserve_token(token, CombatOwner::AutoParry, false, false, true)

    }

    fn reserve_token(
        &mut self,
        token: PrimaryThreatToken,
        owner: CombatOwner,
        speculative: bool,
        rescue: bool,
        deadline_retry: bool,
    ) -> Result<PrimaryReservation, PermitDenied> {

        if let Some(record) = self.records.iter().rev().find(|record| {
            record.token == token
                && record.speculative == speculative
                && record.rescue == rescue
                && record.deadline_retry == deadline_retry
        }) {

            let denied = match record.state {

                PrimaryState::Reserved => Some(PermitDenied::AlreadyReserved),
                PrimaryState::Submitted => Some(PermitDenied::AlreadySubmitted),
                PrimaryState::SubmissionUnknown => Some(PermitDenied::SubmissionUnknown),
                PrimaryState::NotInserted if record.not_inserted_retries > max_not_inserted_retries => {
                    Some(PermitDenied::RetryExhausted)
                }
                PrimaryState::CancelledBeforeSend | PrimaryState::NotInserted => None,

            };
            if let Some(denied) = denied {

                self.publish(Some(record.action_id), Some(record.owner), record.state.as_str(), denied.as_str());
                return Err(denied);

            }

        }

        self.next_action_id = self.next_action_id.wrapping_add(1).max(1);
        let retries = self
            .records
            .iter()
            .rev()
            .find(|record| {
                record.token == token
                    && record.speculative == speculative
                    && record.rescue == rescue
                    && record.deadline_retry == deadline_retry
            })
            .map_or(0, |record| record.not_inserted_retries);
        let reservation = PrimaryReservation {
            action_id: self.next_action_id,
            token: token.clone(),
            speculative,
            rescue,
            deadline_retry,
        };
        // a deferred tick is still the same unsent attempt.
        if self.records.back().is_some_and(|record| {
            record.token == token
                && record.speculative == speculative
                && record.rescue == rescue
                && record.deadline_retry == deadline_retry
                && record.state == PrimaryState::CancelledBeforeSend
        }) {
            self.records.pop_back();
        }
        self.records.push_back(PrimaryRecord {
            action_id: reservation.action_id,
            token,
            speculative,
            rescue,
            deadline_retry,
            owner,
            state: PrimaryState::Reserved,
            sequence: None,
            not_inserted_retries: retries,
            reason: "reserved",
        });
        self.trim(reservation.token.ball_lifecycle);
        self.publish(Some(reservation.action_id), Some(owner), "reserved", "reserved");
        Ok(reservation)

    }
}
