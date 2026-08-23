use super::*;

#[derive(Clone, Copy)]
pub(crate) struct CameraAccess<'a> {
    pub(crate) process: &'a TargetProcess,
    pub(crate) address: usize,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct UniversalActivity {
    pub aimbot: bool,
    pub aimbot_prediction: bool,
    pub aimbot_shake: bool,
    pub triggerbot: bool,
    pub triggerbot_prediction: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct UniversalStateDto {
    pub active: bool,
    pub input_allowed: bool,
    pub wallcheck_supported: bool,
    pub aimbot_active: bool,
    pub aimbot_status: String,
    pub aimbot_target: Option<String>,
    pub aimbot_screen_distance: Option<f32>,
    pub aimbot_prediction_point: Option<Vec2>,
    pub aimbot_input_result: Option<String>,
    pub triggerbot_active: bool,
    pub triggerbot_status: String,
    pub triggerbot_target: Option<String>,
    pub triggerbot_prediction_point: Option<Vec2>,
    pub triggerbot_pending_ms: Option<u64>,
    pub triggerbot_roll: Option<u8>,
    pub triggerbot_input_result: Option<String>,
    pub esp_status: String,
    pub esp_players: usize,
    pub updated_at_ms: u64,
}

pub struct UniversalEngine {
    pub(crate) input: WindowsInput,
    pub(crate) sticky_target: Option<usize>,
    pub(crate) reacquire_blocked: bool,
    pub(crate) trigger_target: Option<usize>,
    pub(crate) trigger_started: Option<Instant>,
    pub(crate) trigger_fired: Option<usize>,
    pub(crate) last_click: Option<Instant>,
    pub(crate) aimbot_backoff_until: Option<Instant>,
    pub(crate) trigger_backoff_until: Option<Instant>,
    pub(crate) click_sequence: u64,
    pub(crate) part_sequence: u64,
    pub(crate) mouse_remainder: Vec2,
    pub(crate) shake_offset: Vec2,
    pub(crate) started: Instant,
    pub(crate) state: UniversalStateDto,
}

impl Default for UniversalEngine {
    fn default() -> Self {
        Self {
            input: WindowsInput::default(),
            sticky_target: None,
            reacquire_blocked: false,
            trigger_target: None,
            trigger_started: None,
            trigger_fired: None,
            last_click: None,
            aimbot_backoff_until: None,
            trigger_backoff_until: None,
            click_sequence: 0,
            part_sequence: 0,
            mouse_remainder: Vec2::default(),
            shake_offset: Vec2::default(),
            started: Instant::now(),
            state: UniversalStateDto::default(),
        }
    }
}
