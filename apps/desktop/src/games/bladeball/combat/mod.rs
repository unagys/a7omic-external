#![allow(non_upper_case_globals)]

use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub(super) mod action_ledger;
mod cursor_clash;
mod kill_pre_parry;
mod preparry;
pub(super) mod rally;
mod slashes_fury;
mod source_parity;
use action_ledger::ActionLedger;
use cursor_clash::CursorClash;
use kill_pre_parry::KillPreParry;
use preparry::{PendingPreparry, Preparry};
use rally::{RallySnapshot, RallyTracker};
use slashes_fury::{
    slashes_fury_rps, slashes_fury_start_burst, SlashesFurySpam, slashes_fury_input_valid, slashes_fury_rate,
};

use crate::auth_services::{AuthControl, AuthService};
#[cfg(test)]
use crate::services::input::TimedClickReceipt;
use crate::games::bladeball::auto_parry::source_logic;
use crate::services::input::{
    InputCompletion, InputDispatchReceipt, InputMode, InputPress, InputReceipt, InputRequest, InputSink,
    InputSubmission, InputTicket, SpamReceipt,
};
use crate::games::bladeball::auto_parry::{AutoParryEngine, BallTelemetryDto, CameraStep, FeatureActivity, ParryDispatch};
use crate::games::bladeball::ball::BallConnection;
use crate::games::bladeball::ball::service::BallService;
use crate::process::ProcessIo;
use crate::services::players::PlayerRosterSnapshot;
use crate::settings::{AntiPhantomMode, AppSettings, AutoSpamTuningSettings, CombatLogicMode, ParryType};

use source_parity::{SourceSpamDecision, SourceSpamState};

const anti_phantom_ability_key: u16 = 0x51;

fn slashes_fury_enabled(settings: &AppSettings, activity: CombatActivity) -> bool {

    settings.auto_spam.slashes_fury && (activity.auto_spam || activity.auto_parry)

}

mod engine;
use engine::{CameraContext, PendingCamera};
use engine::pending::PendingSingle;
use engine::pending_parry::PendingParry;
mod input;
mod rules;
mod trigger;
mod types;

pub use engine::CombatEngine;
use input::*;
use rules::*;
use trigger::*;
use types::*;
pub use types::{
    AutoParryGuards, AutoSpamGuards, CombatActivity, CombatGuards, CombatOwner, CombatStateDto, CombatUpdate,
    TriggerbotGuards,
};

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/combat/tests.rs"]
mod tests;
