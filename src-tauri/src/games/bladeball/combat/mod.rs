use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

mod __action_ledger;
mod __cursor_clash;
mod __kill_pre_parry;
mod __preparry;
mod __rally;
mod __slashes_fury;
mod source_parity;
use __action_ledger::ActionLedger;
use __cursor_clash::CursorClash;
use __kill_pre_parry::KillPreParry;
use __preparry::Preparry;
use __rally::{RallySnapshot, RallyTracker};
use __slashes_fury::{
    __SLASHES_FURY_RPS, __SLASHES_FURY_START_BURST, SlashesFurySpam, slashes_fury_input_valid,
};

use crate::auth_services::{AuthControl, AuthService};
#[cfg(test)]
use crate::games::bladeball::auto_parry::input_types::TimedClickReceipt;
use crate::games::bladeball::auto_parry::source_logic;
use crate::games::bladeball::auto_parry::{
    AutoParryEngine, BallTelemetryDto, FeatureActivity, InputDispatchReceipt, InputMode,
    InputPress, InputReceipt, InputRequest, InputSink, SpamReceipt,
};
use crate::games::bladeball::ball::BallConnection;
use crate::games::bladeball::ball::service::BallService;
use crate::process::ProcessIo;
use crate::services::players::PlayerRosterSnapshot;
use crate::settings::{
    AntiPhantomMode, AppSettings, AutoSpamTuningSettings, CombatLogicMode, ParryType,
};

use source_parity::{SourceSpamDecision, SourceSpamState};

const __ANTI_PHANTOM_ABILITY_KEY: u16 = 0x51;

fn slashes_fury_enabled(settings: &AppSettings, activity: CombatActivity) -> bool {
    settings.auto_spam.slashes_fury && (activity.auto_spam || activity.auto_parry)
}

mod engine;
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
    AutoParryGuards, AutoSpamGuards, CombatActivity, CombatGuards, CombatOwner, CombatStateDto,
    CombatUpdate, TriggerbotGuards,
};

#[cfg(test)]
mod tests;
