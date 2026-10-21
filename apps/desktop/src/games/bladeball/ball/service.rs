#[cfg(test)]
use crate::auth_services::AuthControl;
use crate::auth_services::AuthService;
use crate::services::input::{InputDispatchReceipt, InputRequest, InputSink, InputSubmission, WindowsInput};
use crate::games::bladeball::auto_parry::{BallTelemetryDto};
use crate::games::bladeball::ball::{BallConnection, BallHeartbeat, MotionDetector, TargetDetector};
use crate::settings::ParryType;
use std::sync::Arc;

type FrameReader = Arc<dyn Fn() -> Option<(usize, u32)> + Send + Sync>;

pub(crate) struct BallService {
    pub(crate) connection: BallConnection,
    heartbeat: BallHeartbeat,
    target_detector: TargetDetector,
    motion_detector: MotionDetector,

    auth: AuthService,
    input: Box<dyn InputSink>,
    spam_frame: Option<FrameReader>,
}

impl BallService {
    pub(crate) fn new(auth: AuthService) -> Self {

        Self {
            connection: BallConnection::default(),
            heartbeat: BallHeartbeat::default(),
            target_detector: TargetDetector,
            motion_detector: MotionDetector,

            input: Box::new(crate::services::input::InputWorker::spawn(WindowsInput::with_auth(auth.clone()))),
            auth,
            spam_frame: None,
        }

    }

    #[cfg(test)]
    pub(crate) fn with_input(input: Box<dyn InputSink>) -> Self {

        Self {
            connection: BallConnection::default(),
            heartbeat: BallHeartbeat::default(),
            target_detector: TargetDetector,
            motion_detector: MotionDetector,

            auth: AuthService::new(AuthControl::default()),
            input,
            spam_frame: None,
        }

    }

    pub(crate) fn auth(&self) -> AuthService {

        self.auth.clone()

    }

    pub(crate) fn set_spam_frame(&mut self, reader: FrameReader) {

        self.input.set_spam_frame(reader.clone());
        self.spam_frame = Some(reader);

    }

    pub(crate) fn spam_frame(&self) -> Option<FrameReader> {

        self.spam_frame.clone()

    }

    pub(crate) fn connection(&self) -> BallConnection {

        self.connection.clone()

    }

    pub(crate) fn send_input(
        &mut self,
        request: InputRequest,
        guard: Option<std::sync::Arc<dyn Fn() -> bool + Send + Sync>>,
    ) -> Result<InputDispatchReceipt, String> {

        self.input.send_guarded(request, guard)

    }

    pub(crate) fn release(&mut self, parry_type: ParryType, key: u16) {

        self.input.release(parry_type, key);

    }

    pub(crate) fn submit_spam(
        &mut self,
        request: InputRequest,
        guard: Option<std::sync::Arc<dyn Fn() -> bool + Send + Sync>>,
    ) -> Result<Option<InputDispatchReceipt>, String> {

        self.input.submit_spam(request, guard)

    }

    pub(crate) fn poll_spam(&mut self) -> Option<(std::time::Instant, Result<InputDispatchReceipt, String>)> {

        self.input.poll_spam()

    }

    pub(crate) fn submit_guarded(
        &mut self,
        request: InputRequest,
        guard: Option<std::sync::Arc<dyn Fn() -> bool + Send + Sync>>,
    ) -> Result<InputSubmission, String> {

        self.input.submit_guarded(request, guard)

    }

    pub(crate) fn cancel_spam(&mut self) {

        self.input.cancel_spam();

    }

    pub(crate) fn spam_ready(&self) -> bool {

        self.input.spam_ready()

    }

    pub(crate) fn take_error(&mut self) -> Option<String> {

        self.input.take_error()

    }

    pub(crate) fn diagnostics(&mut self) -> crate::services::input::InputDiagnostics {

        self.input.diagnostics()

    }

    pub(crate) fn observe(&self, telemetry: &BallTelemetryDto) {

        let update = self.heartbeat.update(telemetry);

        self.target_detector.detect(&update, &self.connection);
        self.motion_detector.detect(&update, &self.connection);

    }
}
