use crate::state::{ProfileStatus, SharedState};

#[derive(Default)]
pub(super) struct InputPause {
    error: Option<String>,
    message: Option<String>,
    published: Option<String>,
    previous: Option<(ProfileStatus, Option<String>)>,
}

impl InputPause {
    pub(super) fn update(
        &mut self,
        available: bool,
        pause: impl FnOnce() -> Result<(), String>,
    ) -> bool {
        if available && self.error.is_none() {
            return true;
        }
        let error = pause().err();
        if self.error != error {
            self.error = error;
            self.message = self
                .error
                .as_ref()
                .map(|error| format!("Input pause: {error}"));
        }
        // a successful recovery still cannot dispatch in this pass.
        false
    }

    pub(super) fn publish(&mut self, state: &SharedState) -> bool {
        if let Some(message) = self.message.as_ref() {
            let changed = state.read(|current| {
                current.profile_error.as_ref() != Some(message)
                    || current.profile_status != ProfileStatus::Error
            });
            if !changed {
                return false;
            }
            return state.update(|current| {
                if current.profile_error.as_ref() == Some(message)
                    && current.profile_status == ProfileStatus::Error
                {
                    return false;
                }
                if self.published.is_none()
                    || current.profile_error.as_ref() != self.published.as_ref()
                    || current.profile_status != ProfileStatus::Error
                {
                    self.previous = Some((
                        current.profile_status.clone(),
                        current.profile_error.clone(),
                    ));
                }
                current.profile_error = Some(message.clone());
                current.profile_status = ProfileStatus::Error;
                self.published = Some(message.clone());
                true
            });
        }
        let Some(published) = self.published.take() else {
            return false;
        };
        let Some((status, error)) = self.previous.take() else {
            return false;
        };
        let owned = state.read(|current| {
            current.profile_error.as_ref() == Some(&published)
                && current.profile_status == ProfileStatus::Error
        });
        if !owned {
            return false;
        }
        state.update(|current| {
            if current.profile_error.as_ref() != Some(&published)
                || current.profile_status != ProfileStatus::Error
            {
                return false;
            }
            // recovering input says nothing about a displaced feature error.
            current.profile_error = error;
            current.profile_status = status;
            true
        })
    }
}

#[cfg(test)]
#[path = "__input_pause_tests.rs"]
mod tests;
