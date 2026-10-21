use super::*;

mod login;

impl AuthFlow {
    pub fn new(auth: AuthControl) -> Self {

        Self {
            auth,
            auth_lock: Arc::new(Mutex::new(())),
            clock: AuthClock::default(),
            session: Arc::new(Mutex::new(None)),
            license_hash: Arc::new(Mutex::new(None)),
            worker_generation: Arc::new(AtomicU64::new(0)),
        }

    }

    pub fn login(&self, app: &AppHandle, license: String) -> Result<AuthStateDto, String> {

        let _auth_guard = self.auth_lock.lock();
        let license = Zeroizing::new(license);
        #[cfg(debug_assertions)]
        if self.auth.dev_bypass_enabled() {

            emit_auth(app, &self.auth);
            return Ok(self.auth.snapshot());

        }

        self.authenticate(app, &license)?;
        let generation = self.worker_generation.load(Ordering::Acquire);
        self.save_login_if_current(&license, generation, saved_license::save, saved_license::clear)?;
        Ok(self.auth.snapshot())

    }

    pub fn restore(&self, app: &AppHandle) -> Result<AuthStateDto, String> {

        let _auth_guard = self.auth_lock.lock();
        if self.auth.is_active() {
            return Ok(self.auth.snapshot());
        }
        let license = match saved_license::load() {

            Ok(license) => license,
            Err(_) => {

                saved_license::clear()?;
                return Ok(self.auth.snapshot());

            }

        };
        let Some(license) = license else {
            return Ok(self.auth.snapshot());
        };
        let snapshot = self.authenticate(app, &license)?;
        self.remember_license(&license);
        Ok(snapshot)

    }

    fn authenticate(&self, app: &AppHandle, license: &str) -> Result<AuthStateDto, String> {

        let generation = self.next_generation();
        let attempt_epoch = self.auth.begin_auth();
        self.clear_session();
        emit_auth(app, &self.auth);
        let result = self.login_inner(app, license, attempt_epoch, generation);
        if let Err(error) = result {

            let forget_error = match &error {

                FlowError::Terminal(code) if should_forget_saved_login(code) => {
                    saved_license::clear().err()
                }
                _ => None,

            };
            if self.worker_generation.load(Ordering::Acquire) == generation {

                self.clear_session();
                match &error {

                    FlowError::Retry(code, _) => self.auth.temporary_failure(code.clone()),
                    FlowError::Terminal(code) => self.auth.deny(code.clone()),
                    FlowError::Config => self.auth.deny("CLIENT_NOT_CONFIGURED"),

                }
                emit_auth(app, &self.auth);

            }
            if let Some(error) = forget_error {
                return Err(error);
            }
            return Err(match error {

                FlowError::Retry(_, _) => "Authentication service is unavailable.".to_string(),
                FlowError::Terminal(code) if code == "CLIENT_OUTDATED" => {
                    "This client must be updated.".to_string()
                }
                FlowError::Terminal(_) => "Authentication failed.".to_string(),
                FlowError::Config => "This client release is not configured.".to_string(),

            });

        }
        Ok(self.auth.snapshot())

    }

    pub fn sign_out(&self, app: &AppHandle) -> Result<AuthStateDto, String> {

        self.next_generation();
        self.auth.sign_out();
        self.clear_session();
        let forgotten = saved_license::clear();
        emit_auth(app, &self.auth);
        forgotten?;
        Ok(self.auth.snapshot())

    }

    pub(crate) fn profile_license(&self) -> Option<String> {

        let permit = self.auth.permit()?;
        if self.auth.session_since_s().is_none() {
            return None;
        }
        let saved = saved_license::load().ok().flatten()?;
        let matches = self.license_hash.lock().as_ref().is_some_and(|expected| matches_license(expected, &saved));
        (matches && permit.is_valid()).then(|| saved.to_string())

    }

    fn remember_license(&self, license: &str) {

        if self.auth.permit().is_some() {
            *self.license_hash.lock() = Some(Zeroizing::new(Sha256::digest(license).into()));
        }

    }

    pub(super) fn save_login_if_current(
        &self,
        license: &str,
        generation: u64,
        save: impl FnOnce(&str) -> Result<(), String>,
        clear: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {

        save(license)?;
        if self.worker_generation.load(Ordering::Acquire) != generation || !self.auth.is_active() {

            clear()?;
            return Err("Authentication was cancelled.".to_string());

        }
        self.remember_license(license);
        Ok(())

    }

    pub(crate) fn authorize(&self, capability: CoreCapability) -> Result<CorePermit, String> {

        let permit = self.auth.permit().ok_or_else(|| "authentication is required".to_string())?;
        #[cfg(debug_assertions)]
        if self.auth.dev_bypass_enabled() {
            return Ok(CorePermit::for_dev(permit, capability));
        }
        let session = self.session.lock();
        let active = session.as_ref().ok_or_else(|| "authenticated core is unavailable".to_string())?;
        active.core.authorize(permit, capability, active.lease.generation(), active.lease.sequence())

    }
}
