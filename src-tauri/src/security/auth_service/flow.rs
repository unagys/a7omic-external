use super::*;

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
                    FlowError::Retry(code) => self.auth.temporary_failure(code.clone()),
                    FlowError::Terminal(code) => self.auth.deny(code.clone()),
                    FlowError::Config => self.auth.deny("CLIENT_NOT_CONFIGURED"),
                }
                emit_auth(app, &self.auth);
            }
            if let Some(error) = forget_error {
                return Err(error);
            }
            return Err(match error {
                FlowError::Retry(_) => "Authentication service is unavailable.".to_string(),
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
        let matches = self.license_hash.lock().as_ref().is_some_and(|expected| {
            matches_license(expected, &saved)
        });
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
        let permit = self
            .auth
            .permit()
            .ok_or_else(|| "authentication is required".to_string())?;
        #[cfg(debug_assertions)]
        if self.auth.dev_bypass_enabled() {
            return Ok(CorePermit::for_dev(permit, capability));
        }
        let session = self.session.lock();
        let active = session
            .as_ref()
            .ok_or_else(|| "authenticated core is unavailable".to_string())?;
        active.core.authorize(
            permit,
            capability,
            active.lease.generation(),
            active.lease.sequence(),
        )
    }

    fn login_inner(
        &self,
        app: &AppHandle,
        license: &str,
        attempt_epoch: u64,
        generation: u64,
    ) -> Result<(), FlowError> {
        validate_login_license(license)?;
        let release = load_release(app).map_err(|_| FlowError::Config)?;
        let device = DeviceKeys::load_or_create()?;
        let transport = AuthTransport::new()?;
        let init_body = match release.auth_body_version {
            AuthBodyVersion::V1 => {
                init_request(&release.identity(), device.sign_spki(), device.wrap_spki())?
            }
            AuthBodyVersion::V2 => init_request_v2(
                &release.identity(),
                device.hardware_id(),
                device.sign_spki(),
                device.wrap_spki(),
            )?,
            AuthBodyVersion::V3 => init_request_v3(
                &release.auth_identity(),
                device.hardware_id(),
                device.sign_spki(),
                device.wrap_spki(),
            )?,
        };
        let init_frame = Frame::init_request(self.clock.now_s()?, init_body, license.as_bytes())?;
        let init_sealed = seal_request(init_frame, license, license.as_bytes())?;
        let init_wire = transport
            .post(Operation::Init, None, &init_sealed.wire, Some(license))
            .map_err(|_| FlowError::Retry("AUTH_UNAVAILABLE".to_string()))?;
        let init_response = open_response(
            &init_wire.wire,
            license,
            license.as_bytes(),
            &init_sealed.frame,
            &release.pins,
        )?;
        if init_wire.status != 200 {
            return Err(response_error(init_wire.status, &init_response.body)?);
        }
        let init = parse_init_response(&init_response.body)?;
        match release.auth_body_version {
            AuthBodyVersion::V1 | AuthBodyVersion::V2 => validate_init_binding(
                &init,
                &release.identity(),
                device.sign_spki(),
                device.wrap_spki(),
            )?,
            AuthBodyVersion::V3 => validate_init_binding_v3(
                &init,
                &release.auth_identity(),
                device.sign_spki(),
                device.wrap_spki(),
            )?,
        }
        self.clock.accept_signed_time(init.server_time_s)?;
        self.require_generation(generation)?;

        let start_body = match release.auth_body_version {
            AuthBodyVersion::V1 => start_request(
                &init.challenge,
                device.sign_spki(),
                device.wrap_spki(),
                &release.identity(),
            )?,
            AuthBodyVersion::V2 => start_request_v2(
                &init.challenge,
                device.hardware_id(),
                device.sign_spki(),
                device.wrap_spki(),
                &release.identity(),
            )?,
            AuthBodyVersion::V3 => start_request_v3(
                &init.challenge,
                device.hardware_id(),
                device.sign_spki(),
                device.wrap_spki(),
                &release.auth_identity(),
            )?,
        };
        let start_frame = Frame::device_request(
            Operation::Start,
            self.clock.now_s()?,
            1,
            init.session_id,
            start_body,
            &init.pre_session_secret,
            |hash| device.sign_hash(hash),
        )?;
        let start_request_hash = start_frame.request_hash()?;
        let start_outer_key = Zeroizing::new(URL_SAFE_NO_PAD.encode(init.pre_session_secret));
        let start_sealed = seal_request(start_frame, &start_outer_key, &init.pre_session_secret)?;
        let start_deadline_anchor_ms = monotonic_ms();
        let start_wire = transport
            .post(
                Operation::Start,
                Some(init.session_id),
                &start_sealed.wire,
                None,
            )
            .map_err(|_| FlowError::Retry("AUTH_UNAVAILABLE".to_string()))?;
        let start_frame = open_response(
            &start_wire.wire,
            &start_outer_key,
            &init.pre_session_secret,
            &start_sealed.frame,
            &release.pins,
        )?;
        if start_wire.status != 200 {
            return Err(response_error(start_wire.status, &start_frame.body)?);
        }
        let start = match release.auth_body_version {
            AuthBodyVersion::V1 | AuthBodyVersion::V2 => {
                let start = parse_start_response(&start_frame.body)?;
                validate_start_binding(&start, &init, &release.identity())?;
                verify_signed_lease(
                    &release.pins,
                    &start.lease_claims,
                    &start.lease_kid,
                    &start.lease_sig,
                )?;
                RuntimeStart {
                    device_id: start.device_id,
                    generation: start.generation,
                    manifest: start.manifest,
                    server_sec1: start.server_sec1,
                    wrap_salt: start.wrap_salt,
                    wrap_iv: start.wrap_iv,
                    wrapped_ciphertext: start.wrapped_ciphertext,
                    wrap_tag: start.wrap_tag,
                    lease_raw: start.lease,
                    lease: SessionLease::Legacy(start.lease_claims),
                    lease_kid: start.lease_kid,
                    lease_sig: start.lease_sig,
                    server_time_s: start.server_time_s,
                    profile: None,
                }
            }
            AuthBodyVersion::V3 => {
                let start = parse_runtime_start_response_v3(&start_frame.body)?;
                validate_runtime_start_binding_v3(&start, &init, &release.auth_identity())?;
                verify_signed_lease_v2(
                    &release.pins,
                    &start.lease_claims,
                    &start.lease_kid,
                    &start.lease_sig,
                )?;
                RuntimeStart {
                    device_id: start.device_id,
                    generation: start.generation,
                    manifest: start.manifest,
                    server_sec1: start.server_sec1,
                    wrap_salt: start.wrap_salt,
                    wrap_iv: start.wrap_iv,
                    wrapped_ciphertext: start.wrapped_ciphertext,
                    wrap_tag: start.wrap_tag,
                    lease_raw: start.lease,
                    lease: SessionLease::V2(start.lease_claims),
                    lease_kid: start.lease_kid,
                    lease_sig: start.lease_sig,
                    server_time_s: start.server_time_s,
                    profile: Some(start.profile),
                }
            }
        };
        self.clock.accept_signed_time(start.server_time_s)?;
        self.require_generation(generation)?;

        let wrap_context = WrapContext {
            session_id: init.session_id,
            device_id: start.device_id,
            generation: start.generation,
            release_id: start.manifest.release_id,
            build_id: &start.manifest.build_id,
            cipher_hash: start.manifest.cipher_hash,
            plain_hash: start.manifest.plain_hash,
            request_hash: start_request_hash,
        };
        let wrapped = WrappedEnvelope {
            server_sec1: &start.server_sec1,
            salt: start.wrap_salt,
            iv: start.wrap_iv,
            ciphertext: &start.wrapped_ciphertext,
            tag: start.wrap_tag,
        };
        let keys = unwrap_device_keys(&device, &wrap_context, &wrapped)?;
        let core_bytes = decrypt_core(
            &keys.release_dek,
            &start.manifest.core_nonce,
            &start.manifest.core_tag,
            &release.ciphertext,
            &start.manifest.cipher_hash,
            &start.manifest.plain_hash,
        )?;
        let core_bind_key = derive_core_bind_key(
            &keys.session_secret,
            &CoreBindContext {
                session_id: start.lease.session_id(),
                device_id: start.lease.device_id(),
                release_id: start.manifest.release_id,
                build_id: &start.manifest.build_id,
                generation: start.lease.generation(),
                cipher_hash: start.manifest.cipher_hash,
                plain_hash: start.manifest.plain_hash,
            },
        )?;
        let core = CoreRuntime::load(&core_bytes, &core_bind_key)?;
        let prior_lease_hash = match &start.lease {
            SessionLease::Legacy(_) => {
                signed_lease_hash(&start.lease_raw, &start.lease_kid, &start.lease_sig)?
            }
            SessionLease::V2(_) => {
                signed_lease_v2_hash(&start.lease_raw, &start.lease_kid, &start.lease_sig)?
            }
        };
        let verified = match &start.lease {
            SessionLease::Legacy(lease) => verified_lease(lease, start.server_time_s),
            SessionLease::V2(lease) => verified_lease_v2(lease, start.server_time_s),
        };
        let mut session = self.session.lock();
        self.require_generation(generation)?;
        let active_epoch =
            self.auth
                .activate_initial_with_profile(verified, attempt_epoch, start_deadline_anchor_ms, start.profile)?;
        *session = Some(ActiveSession {
            release,
            session_secret: Zeroizing::new(keys.session_secret),
            lease: start.lease,
            prior_lease_hash,
            core,
        });
        emit_auth(app, &self.auth);
        self.spawn_refresh(app.clone(), generation, active_epoch);
        Ok(())
    }
}
