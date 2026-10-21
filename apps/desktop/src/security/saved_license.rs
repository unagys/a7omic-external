use a7mc_client::credential::{CredentialError, CredentialStore, DpapiCredentialStore};
use zeroize::Zeroizing;

pub(crate) fn load() -> Result<Option<Zeroizing<String>>, String> {

    let store = DpapiCredentialStore::for_current_user().map_err(load_error)?;
    store.load().map_err(load_error)

}

pub(crate) fn save(license: &str) -> Result<(), String> {

    let store = DpapiCredentialStore::for_current_user().map_err(save_error)?;
    store.save(license).map_err(save_error)

}

pub(crate) fn clear() -> Result<(), String> {

    let store = DpapiCredentialStore::for_current_user().map_err(clear_error)?;
    store.clear().map_err(clear_error)

}

fn load_error(error: CredentialError) -> String {

    match error {

        CredentialError::Path => "Saved login path is unavailable.".to_string(),
        CredentialError::Read => "Saved login could not be read.".to_string(),
        CredentialError::Unprotect => "Saved login could not be decrypted.".to_string(),
        _ => "Saved login is invalid.".to_string(),

    }

}

fn save_error(error: CredentialError) -> String {

    match error {

        CredentialError::Format => "License key format is invalid.".to_string(),
        CredentialError::Path => "Saved login path is unavailable.".to_string(),
        CredentialError::Protect => "Saved login encryption failed.".to_string(),
        _ => "Saved login could not be written.".to_string(),

    }

}

fn clear_error(error: CredentialError) -> String {

    match error {

        CredentialError::Path => "Saved login path is unavailable.".to_string(),
        _ => "Saved login could not be removed.".to_string(),

    }

}

#[cfg(test)]
#[path = "../../tests/unit/security/saved_license/inline_tests.rs"]
mod tests;
