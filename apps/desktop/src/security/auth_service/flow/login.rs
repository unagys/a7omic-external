use super::*;

impl AuthFlow {
    pub(super) fn login_inner(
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
            .map_err(|_| FlowError::Retry("AUTH_UNAVAILABLE".to_string(), None))?;
        let init_response =
            open_response(&init_wire.wire, license, license.as_bytes(), &init_sealed.frame, &release.pins)?;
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
            .post(Operation::Start, Some(init.session_id), &start_sealed.wire, None)
            .map_err(|_| FlowError::Retry("AUTH_UNAVAILABLE".to_string(), None))?;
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
                verify_signed_lease(&release.pins, &start.lease_claims, &start.lease_kid, &start.lease_sig)?;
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
                verify_signed_lease_v2(&release.pins, &start.lease_claims, &start.lease_kid, &start.lease_sig)?;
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
        let active_epoch = self.auth.activate_initial_with_profile(
            verified,
            attempt_epoch,
            start_deadline_anchor_ms,
            start.profile,
        )?;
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
