use serde::Serialize;

use crate::settings::BladeBallAntiPhantomProtection;

use super::anti_phantom::{AntiPhantomReceipt, AntiPhantomStatus};
use super::capture_error::error_code;

#[derive(Serialize)]
pub(super) struct AntiPhantomRecord {
    sequence: u64,
    status: AntiPhantomStatus,
    enabled: bool,
    activation_active: bool,
    detector_active: Option<bool>,
    marker: Option<usize>,
    ball: Option<usize>,
    real_ball: Option<bool>,
    local_target: bool,
    protection_type: Option<BladeBallAntiPhantomProtection>,
    teleport_written: bool,
    teleport_read_back: bool,
    input_submitted: bool,
    error_present: bool,
    error_code: Option<&'static str>,
}

impl From<&AntiPhantomReceipt> for AntiPhantomRecord {
    fn from(receipt: &AntiPhantomReceipt) -> Self {

        Self {
            sequence: receipt.sequence,
            status: receipt.status,
            enabled: receipt.enabled,
            activation_active: receipt.activation_active,
            detector_active: receipt.detector_active,
            marker: receipt.marker,
            ball: receipt.ball,
            real_ball: receipt.real_ball,
            local_target: receipt.local_target,
            protection_type: receipt.protection_type,
            teleport_written: receipt.teleport_written,
            teleport_read_back: receipt.teleport_read_back,
            input_submitted: receipt.input_submitted,
            error_present: receipt.error.is_some(),
            error_code: error_code(receipt.error.as_deref()),
        }

    }
}
