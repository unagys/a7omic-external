use tauri::AppHandle;

pub(crate) use crate::auth::{AuthControl, AuthStateDto};
use crate::auth_service::AuthFlow;
pub(crate) use crate::core_runtime::{CoreCapability, CorePermit};

#[derive(Clone)]
pub(crate) struct AuthService {
    flow: AuthFlow,
    #[cfg(debug_assertions)]
    auth: AuthControl,
    #[cfg(debug_assertions)]
    development: bool,
}

impl AuthService {
    pub(crate) fn new(auth: AuthControl) -> Self {

        Self {
            flow: AuthFlow::new(auth.clone()),
            #[cfg(debug_assertions)]
            auth,
            #[cfg(debug_assertions)]
            development: false,
        }

    }

    #[cfg(debug_assertions)]
    pub(crate) fn development(auth: AuthControl) -> Self {

        auth.activate_development();
        Self {
            flow: AuthFlow::new(auth.clone()),
            auth,
            development: true,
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

    pub(crate) fn authorize(&self, capability: CoreCapability) -> Result<CorePermit, String> {

        #[cfg(debug_assertions)]
        if self.development {
            let permit = self
                .auth
                .permit()
                .ok_or_else(|| "development authorization is unavailable".to_string())?;
            return Ok(CorePermit::development(permit, capability));
        }

        self.flow.authorize(capability)

    }
}
