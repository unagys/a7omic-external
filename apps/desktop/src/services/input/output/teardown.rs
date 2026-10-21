use super::*;

impl Drop for WindowsInput {
    fn drop(&mut self) {

        self.release_replay();
        while !self.replay_keys.is_empty() || self.replay_buttons != 0 {

            thread::sleep(release_retry);
            self.release_replay();

        }
        self.release_mouse();
        self.release_keyboard();
        let _ = self.release_sender.send(ReleaseCommand::Stop);
        if let Some(worker) = self.release_worker.take() {
            let _ = worker.join();
        }
        let release_error = Arc::clone(&self.release_error);
        self.drain_owned_after_worker_with(
            |input| release_input(input, &release_error),
            |input| send_count(&[input]) == 1,
        );

    }
}

impl WindowsInput {
    pub(super) fn drain_owned_after_worker_with(
        &mut self,
        mut release_held: impl FnMut(INPUT) -> bool,
        mut release_primary: impl FnMut(INPUT) -> bool,
    ) {

        loop {

            let mut pending = false;
            if let Some(token) = self.held_input.token() {

                self.held_input.resume_after_worker(token);
                pending |=
                    self.held_input.release_with(token, true, &self.primary_release, &mut release_held).is_some();

            }
            if let Some(claim) = self.primary_release.local_current() {

                self.primary_release.finish_release(claim, false);
                let _ = self.release_primary_claim_once_with(claim, &mut release_primary);
                pending |= self.primary_release.local_current().is_some();

            }
            if self.button_release.current().is_some() {
                pending |= !self.release_button_now();
            }
            if self.keyboard_release.current().is_some() {
                pending |= !self.release_keyboard_now();
            }
            if !pending {
                break;
            }
            if self.held_input.token().is_some()
                || self.primary_release.local_current().is_some()
                || self.button_release.current().is_some()
                || self.keyboard_release.current().is_some()
            {
                thread::sleep(release_retry);
            }

        }

    }
}
