use super::*;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct RecorderPlayerDto {
    pub name: String,
    pub equipped_ability: Option<String>,
    pub distance: f32,
    pub position: Option<Vec3>,
    pub velocity: Option<Vec3>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct RecorderWorldDto {
    pub local_position: Vec3,
    pub ping_ms: Option<f32>,
    pub players: Vec<RecorderPlayerDto>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RecorderStatus {
    Idle,
    Recording,
    Finalizing,
    Ready,
    Error,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RecorderStateDto {
    pub status: RecorderStatus,
    pub session_id: Option<String>,
    pub directory: Option<String>,
    pub started_at_ms: Option<u64>,
    pub elapsed_ms: u64,
    pub sample_count: u64,
    pub event_count: u64,
    pub death_count: u64,
    pub bytes_written: u64,
    pub video_running: bool,
    pub error: Option<String>,
}

impl Default for RecorderStateDto {
    fn default() -> Self {
        Self {
            status: RecorderStatus::Idle,
            session_id: None,
            directory: None,
            started_at_ms: None,
            elapsed_ms: 0,
            sample_count: 0,
            event_count: 0,
            death_count: 0,
            bytes_written: 0,
            video_running: false,
            error: None,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct RecorderSample {
    pub(super) at_ms: u64,
    pub(super) focused: bool,
    pub(super) ball: BallTelemetryDto,
    pub(super) world: RecorderWorldDto,
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct InputEvent {
    pub(super) at_ms: u64,
    pub(super) action: String,
    pub(super) down: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct DeathReport {
    pub(super) death_id: u64,
    pub(super) at_ms: u64,
    pub(super) confirmed_at_ms: u64,
    pub(super) classification: String,
    pub(super) explanation: String,
    pub(super) last_alive_at_ms: Option<u64>,
    pub(super) last_parry_ms_ago: Option<u64>,
    pub(super) context_start_ms: u64,
    pub(super) trigger: RecorderSample,
    pub(super) samples: Vec<RecorderSample>,
    pub(super) inputs: Vec<InputEvent>,
}

#[derive(Default)]
pub(super) struct DeathTracker {
    pub(super) last_alive: Option<bool>,
    pub(super) alive_since_ms: Option<u64>,
    pub(super) candidate_at_ms: Option<u64>,
}

impl DeathTracker {
    pub(super) fn update(&mut self, alive: bool, at_ms: u64) -> Option<u64> {
        if alive {
            if self.last_alive != Some(true) {
                self.alive_since_ms = Some(at_ms);
            }
            self.last_alive = Some(true);
            self.candidate_at_ms = None;
            return None;
        }
        if self.last_alive == Some(true)
            && self
                .alive_since_ms
                .is_some_and(|started| at_ms.saturating_sub(started) >= __ALIVE_PROOF_MS)
        {
            self.candidate_at_ms = Some(at_ms);
        }
        self.last_alive = Some(false);
        let confirmed = self
            .candidate_at_ms
            .filter(|candidate| at_ms.saturating_sub(*candidate) >= __DEATH_CONFIRM_MS);
        if confirmed.is_some() {
            self.candidate_at_ms = None;
            self.alive_since_ms = None;
        }
        confirmed
    }
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum RecorderRow<'a> {
    Sample { data: &'a RecorderSample },
    Input { data: &'a InputEvent },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct LearnedProfileDto {
    pub session_id: String,
    pub generated_at_ms: u64,
    pub sample_count: usize,
    pub parry_count: usize,
    pub targeted_parries: usize,
    pub preparries: usize,
    pub panic_repeats: usize,
    pub estimated_successes: usize,
    pub median_distance: Option<f32>,
    pub distance_low: Option<f32>,
    pub distance_high: Option<f32>,
    pub median_time_to_impact_ms: Option<f32>,
    pub speed_bands: Vec<SpeedBandDto>,
    pub ability_contexts: Vec<AbilityContextDto>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SpeedBandDto {
    pub label: String,
    pub samples: usize,
    pub median_distance: Option<f32>,
    pub median_time_to_impact_ms: Option<f32>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AbilityContextDto {
    pub ability: String,
    pub parries: usize,
    pub targeted_parries: usize,
    pub preparries: usize,
    pub median_enemy_distance: Option<f32>,
}

#[derive(Serialize)]
pub(super) struct RecorderManifest<'a> {
    pub(super) session_id: &'a str,
    pub(super) started_at_ms: u64,
    pub(super) stopped_at_ms: u64,
    pub(super) target_pid: u32,
    pub(super) target_path: &'a str,
    pub(super) target_version: &'a str,
    pub(super) offsets_version: &'static str,
    pub(super) sample_count: u64,
    pub(super) event_count: u64,
    pub(super) death_count: u64,
    pub(super) recording_mode: &'static str,
    pub(super) video_file: Option<&'static str>,
    pub(super) telemetry_file: &'static str,
    pub(super) deaths_file: &'static str,
    pub(super) learned_profile_file: &'static str,
    pub(super) workspace_start_file: &'static str,
    pub(super) workspace_end_file: &'static str,
    pub(super) errors: Vec<String>,
}

pub(super) struct ActiveRecording {
    pub(super) id: String,
    pub(super) directory: PathBuf,
    pub(super) started_at_ms: u64,
    pub(super) started: Instant,
    pub(super) target_pid: u32,
    pub(super) target_path: String,
    pub(super) target_version: String,
    pub(super) writer: BufWriter<File>,
    pub(super) death_writer: BufWriter<File>,
    pub(super) samples: VecDeque<RecorderSample>,
    pub(super) parry_events: Vec<InputEvent>,
    pub(super) recent_events: VecDeque<InputEvent>,
    pub(super) input_state: HashMap<u16, bool>,
    pub(super) last_action_sequence: Option<u64>,
    pub(super) last_auto_action_ms: Option<u64>,
    pub(super) death: DeathTracker,
    pub(super) last_flush_at_ms: u64,
    pub(super) last_sync_at_ms: u64,
    pub(super) sample_count: u64,
    pub(super) event_count: u64,
    pub(super) death_count: u64,
    pub(super) bytes_written: u64,
}

#[derive(Default)]
pub struct GameplayRecorder {
    pub(super) active: Option<ActiveRecording>,
    pub(super) state: RecorderStateDto,
}
