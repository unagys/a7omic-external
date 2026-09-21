#[cfg(test)]
use crate::auth_services::AuthControl;
use crate::auth_services::AuthService;
use crate::games::bladeball::auto_parry::{
    BallTelemetryDto, InputDispatchReceipt, InputRequest, InputSink, WindowsInput,
};
use crate::games::bladeball::ball::{
    BallConnection, BallHeartbeat, MotionDetector, TargetDetector,
};
use crate::settings::ParryType;

pub(crate) struct BallService {
    pub(crate) connection: BallConnection,
    heartbeat: BallHeartbeat,
    target_detector: TargetDetector,
    motion_detector: MotionDetector,
    auth: AuthService,
    input: Box<dyn InputSink>,
}

impl BallService {
    pub(crate) fn new(auth: AuthService) -> Self {
        Self {
            connection: BallConnection::default(),
            heartbeat: BallHeartbeat::default(),
            target_detector: TargetDetector,
            motion_detector: MotionDetector,
            input: Box::new(WindowsInput::with_auth(auth.clone())),
            auth,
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
        }
    }

    pub(crate) fn auth(&self) -> AuthService {
        self.auth.clone()
    }

    pub(crate) fn connection(&self) -> BallConnection {
        self.connection.clone()
    }

    pub(crate) fn send_input(
        &mut self,
        request: InputRequest,
    ) -> Result<InputDispatchReceipt, String> {
        self.input.send_input(request)
    }

    pub(crate) fn release(&mut self, parry_type: ParryType, key: u16) {
        self.input.release(parry_type, key);
    }

    pub(crate) fn take_error(&mut self) -> Option<String> {
        self.input.take_error()
    }

    pub(crate) fn diagnostics(&mut self) -> crate::games::bladeball::auto_parry::InputDiagnostics {
        self.input.diagnostics()
    }

    pub(crate) fn observe(&self, telemetry: &BallTelemetryDto) {
        let update = self.heartbeat.update(telemetry);
        self.target_detector.detect(&update, &self.connection);
        self.motion_detector.detect(&update, &self.connection);
    }
}
