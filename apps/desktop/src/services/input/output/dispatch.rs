use super::*;

impl WindowsInput {
    pub(crate) fn camera_busy(&self) -> bool {

        self.keyboard_release.current().is_some()
            || self.button_release.current().is_some()
            || self.held_input.action_pending()
            || self.primary_release.busy()
            || !self.replay_keys.is_empty()
            || self.replay_buttons != 0

    }

    pub(crate) fn auth(&self) -> AuthService {

        self.auth.clone()

    }

    pub(crate) fn quiesce_owned(&mut self) -> Result<(), String> {

        self.release_replay();
        self.release_keyboard();
        self.release_mouse();
        let pending = self.keyboard_release.current().is_some()
            || self.button_release.current().is_some()
            || self.held_input.token().is_some()
            || self.primary_release.local_current().is_some()
            || !self.replay_keys.is_empty()
            || self.replay_buttons != 0;
        if let Some(error) = self.take_error() {
            return Err(error);
        }
        if pending {
            return Err("input release is still pending".to_string());
        }
        Ok(())

    }

    pub(crate) fn quiesce(&mut self) -> Result<(), String> {

        self.quiesce_owned()

    }

    pub(super) fn permit(&self) -> Result<CorePermit, String> {

        self.auth.authorize(CoreCapability::Input)

    }

    pub(super) fn dispatch_mouse_move(&self, x: i32, y: i32) -> Result<(), String> {

        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: x,
                    dy: y,
                    dwFlags: MOUSEEVENTF_MOVE,
                    dwExtraInfo: synthetic_mouse_marker,
                    ..Default::default()
                },
            },
        };
        let permit = self.permit()?;
        let sent = send_count_authorized(&[input], &permit)?;
        (sent == 1).then_some(()).ok_or_else(|| "SendInput transferred 0/1 mouse events".to_string())

    }

    pub(super) fn dispatch_mouse_button(
        &mut self,
        owner: PrimaryInputOwner,
        pressed: bool,
    ) -> Result<MouseButtonReceipt, String> {

        if !pressed {

            let release = self.release_primary(owner)?;
            return Ok(MouseButtonReceipt {
                owner,
                pressed,
                applied: release == PrimaryReleaseOutcome::Released,
                acquisition: None,
                release: Some(release),
            });

        }
        self.sequence = self.sequence.wrapping_add(1).max(1);
        let acquisition = self.claim_primary(owner);
        let PrimaryAcquireOutcome::Acquired(token) = acquisition else {
            return Ok(MouseButtonReceipt {
                owner,
                pressed,
                applied: false,
                acquisition: Some(acquisition),
                release: None,
            });
        };
        let claim = PrimaryClaim { owner: token.owner, generation: token.generation };
        let permit = match self.permit() {

            Ok(permit) => permit,
            Err(error) => {

                self.primary_release.abandon(claim);
                return Err(error);

            }

        };
        let sent = match send_count_authorized(&[mouse_button_input(false)], &permit) {

            Ok(sent) => sent,
            Err(error) => {

                self.primary_release.abandon(claim);
                return Err(error);

            }

        };
        if sent != 1 {

            self.primary_release.abandon(claim);
            return Err(format!(
                "SendInput transferred {sent}/1 mouse button events"
            ));

        }
        Ok(MouseButtonReceipt {
            owner,
            pressed,
            applied: true,
            acquisition: Some(acquisition),
            release: None,
        })

    }

    pub(super) fn dispatch_timed_click(
        &mut self,
        owner: PrimaryInputOwner,
        release_ms: u16,
        target_hwnd: Option<usize>,
    ) -> Result<TimedClickReceipt, String> {

        self.require_keyboard_release_worker()?;
        self.sequence = self.sequence.wrapping_add(1).max(1);
        let acquisition = self.claim_primary(owner);
        let PrimaryAcquireOutcome::Acquired(token) = acquisition else {
            return Ok(TimedClickReceipt {
                sequence: self.sequence,
                down_sent: false,
                release_ms,
                acquisition,
            });
        };
        let claim = PrimaryClaim { owner: token.owner, generation: token.generation };
        let permit = match self.permit() {

            Ok(permit) => permit,
            Err(error) => {

                self.primary_release.abandon(claim);
                return Err(error);

            }

        };
        if target_hwnd.is_some_and(|target| !mouse::check_mouse(MouseButton::Left, target)) {

            self.primary_release.abandon(claim);
            return Ok(TimedClickReceipt {
                sequence: self.sequence,
                down_sent: false,
                release_ms,
                acquisition,
            });

        }
        let sent = match send_count_authorized(&[mouse_button_input(false)], &permit) {

            Ok(sent) => sent,
            Err(error) => {

                self.primary_release.abandon(claim);
                return Err(error);

            }

        };
        if sent != 1 {

            self.primary_release.abandon(claim);
            return Err("SendInput transferred 0/1 timed mouse down events".to_string());

        }
        if self
            .release_sender
            .send(ReleaseCommand::Mouse {
                deadline: Instant::now() + Duration::from_millis(u64::from(release_ms)),
                claim,
            })
            .is_err()
        {

            let _ = self.release_primary_claim(claim);
            return Err("input release worker is unavailable".to_string());

        }
        Ok(TimedClickReceipt {
            sequence: self.sequence,
            down_sent: true,
            release_ms,
            acquisition,
        })

    }

    pub(super) fn release_primary_claim(&self, claim: PrimaryClaim) -> Result<PrimaryReleaseOutcome, String> {

        match self.release_primary_claim_once_with(claim, |input| send_count(&[input]) == 1) {

            Ok(outcome) => Ok(outcome),
            Err(error) => {

                if self.primary_release.local_current() == Some(claim)
                    && self
                        .release_sender
                        .send(ReleaseCommand::Mouse { claim, deadline: Instant::now() + release_retry })
                        .is_err()
                {
                    return Err(format!("{error}; primary release could not be scheduled"));
                }
                Err(error)

            }

        }

    }

    pub(super) fn release_primary_claim_once_with(
        &self,
        claim: PrimaryClaim,
        mut release: impl FnMut(INPUT) -> bool,
    ) -> Result<PrimaryReleaseOutcome, String> {

        if let Err(outcome) = self.primary_release.begin_release(claim) {
            return Ok(outcome);
        }
        let released = release(mouse_button_input(true)) || release(mouse_button_input(true));
        self.primary_release.finish_release(claim, released);
        if released {

            clear_primary_error(&self.primary_error, claim);
            return Ok(PrimaryReleaseOutcome::Released);

        }
        let error = "SendInput transferred 0/1 primary release events";
        record_primary_error(&self.primary_error, claim, error);
        Err(error.to_string())

    }

    pub(crate) fn release_primary(&self, owner: PrimaryInputOwner) -> Result<PrimaryReleaseOutcome, String> {

        let claim = match self.primary_release.local_current() {

            Some(claim) if claim.owner == owner => claim,
            Some(claim) => return Ok(PrimaryReleaseOutcome::Foreign(claim.into())),
            None => {
                return Ok(match self.primary_release.state() {

                    PrimaryState::Vacant => PrimaryReleaseOutcome::Vacant,
                    PrimaryState::Claimed(claim) | PrimaryState::Releasing(claim) => {
                        PrimaryReleaseOutcome::Foreign(claim.into())
                    }
                    PrimaryState::Held(_) => PrimaryReleaseOutcome::Unowned,
                    PrimaryState::Unowned => PrimaryReleaseOutcome::Unowned,

                });
            }

        };
        self.release_primary_claim(claim)

    }

    pub(crate) fn primary_owner(&self) -> Option<PrimaryInputOwner> {

        self.primary_release.owner()

    }

    pub(crate) fn owns_primary_claim(&self, claim: PrimaryClaimToken) -> bool {

        self.primary_release.owns_exact(claim)

    }

    pub(crate) fn primary_release_error(&self, owner: PrimaryInputOwner) -> Option<String> {

        let claim = self.primary_release.local_current().filter(|claim| claim.owner == owner)?;
        primary_error(&self.primary_error, claim)

    }

    pub(super) fn claim_primary(&self, owner: PrimaryInputOwner) -> PrimaryAcquireOutcome {

        claim_primary(
            &self.primary_release,
            owner,
            self.held_input.owns_button(MouseButton::Left),
            self.replay_buttons & 1 != 0,
        )

    }

    pub(super) fn require_keyboard_release_worker(&self) -> Result<(), String> {

        if self.release_worker.is_some() {
            return Ok(());
        }
        let error = "input release worker is unavailable";
        record_error(&self.release_error, error);
        Err(error.to_string())

    }

    pub(super) fn schedule_keyboard_release(&self, claim: KeyboardClaim, hold: Duration) -> Result<(), String> {

        if self
            .release_sender
            .send(ReleaseCommand::Keyboard { claim, deadline: Instant::now() + hold })
            .is_ok()
        {
            return Ok(());
        }
        let error = "keyboard release could not be scheduled";
        record_error(&self.release_error, error);
        Err(error.to_string())

    }

    pub(super) fn release_keyboard_now(&self) -> bool {

        let Some(claim) = self.keyboard_release.current() else {
            return true;
        };
        if !self.keyboard_release.begin_release(claim) {
            return false;
        }
        let released = release_keyboard_input(keyboard::keyboard_input(claim.key, true), &self.release_error);
        self.keyboard_release.finish_release(claim, released);
        released

    }

    pub(super) fn retry_keyboard_release(&self) -> Result<(), String> {

        let Some(claim) = self.keyboard_release.current() else {
            return Ok(());
        };
        self.schedule_keyboard_release(claim, release_retry)

    }
}
