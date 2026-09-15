use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

mod source_parity;

use crate::auth_services::{AuthControl, AuthService};
#[cfg(test)]
use crate::games::bladeball::auto_parry::input_types::TimedClickReceipt;
use crate::games::bladeball::auto_parry::source_logic;
use crate::games::bladeball::auto_parry::{
    AutoParryEngine, BallTelemetryDto, FeatureActivity, InputDispatchReceipt, InputMode,
    InputReceipt, InputRequest, InputSink, SpamReceipt,
};
use crate::games::bladeball::ball::BallConnection;
use crate::games::bladeball::ball::service::BallService;
use crate::process::ProcessIo;
use crate::settings::{
    AntiPhantomMode, AppSettings, AutoSpamTuningSettings, CombatLogicMode, ParryType,
};

use source_parity::{SourceSpamDecision, SourceSpamState};

const __ANTI_PHANTOM_ABILITY_KEY: u16 = 0x51;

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
