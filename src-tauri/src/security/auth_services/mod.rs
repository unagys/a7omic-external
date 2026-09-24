use tauri::AppHandle;

pub(crate) use crate::auth::{AuthControl, AuthStateDto};
use crate::auth_service::AuthFlow;
pub(crate) use crate::core_runtime::{CoreCapability, CorePermit};

#[derive(Clone)]
pub(crate) struct AuthService {
    flow: AuthFlow,
}

impl AuthService {
    pub(crate) fn new(auth: AuthControl) -> Self {
        Self {
            flow: AuthFlow::new(auth),
        }
    }

    pub(crate) fn login(&self, app: &AppHandle, license: String) -> Result<AuthStateDto, String> {
        self.flow.login(app, license)
    }

    pub(crate) fn restore(&self, app: &AppHandle) -> Result<AuthStateDto, String> {
        self.flow.restore(app)
    }

    pub(crate) fn sign_out(&self, app: &AppHandle) -> Result<AuthStateDto, String> {
        self.flow.sign_out(app)
    }

    pub(crate) fn profile_license(&self) -> Option<String> {

        self.flow.profile_license()

    }

    pub(crate) fn authorize(&self, capability: CoreCapability) -> Result<CorePermit, String> {
        self.flow.authorize(capability)
    }
}
