use std::time::Instant;

use crate::process::TargetProcess;

use super::ability::AerodynamicRuntime;
use super::core::{AutoParryCore, CoreDecisionStatus, CoreSettings};
use super::reader::validate_candidate;
use super::reader_types::{BallGeneration, BallSnapshot, ReaderRequest};
use super::worker::{observation, record_aerodynamic, record_decision};
use super::{AutoParryDecisionReceipt, AutoParryDecisionStatus};

type RecheckError = (AutoParryDecisionStatus, Option<String>);

#[allow(clippy::too_many_arguments)]
pub(super) fn recheck_candidate(
    process: &TargetProcess,
    request: ReaderRequest,
    snapshot: &BallSnapshot,
    generation: &BallGeneration,
    tornado: Option<usize>,
    aerodynamic: &mut AerodynamicRuntime,
    core: &mut AutoParryCore,
    settings: CoreSettings,
    receipt: &mut AutoParryDecisionReceipt,
    stage: &str,
) -> Result<BallSnapshot, RecheckError> {
    let snapshot = validate_candidate(
        process,
        request.workspace,
        snapshot.ball,
        snapshot.source,
        &generation.local_player,
    )
    .ok_or_else(|| {
        (
            AutoParryDecisionStatus::InvalidObservation,
            Some(format!("selected ball changed {stage}")),
        )
    })?;
    let now = Instant::now();
    let aerodynamic_decision = aerodynamic.evaluate(process, snapshot.ball, tornado, now);
    record_aerodynamic(receipt, aerodynamic_decision);
    if aerodynamic_decision.active.is_none() {
        return Err((
            AutoParryDecisionStatus::SignalUnavailable,
            Some(format!("aerodynamic signal changed {stage}")),
        ));
    }
    if aerodynamic_decision.protected {
        return Err((AutoParryDecisionStatus::AerodynamicBlocked, None));
    }
    let decision = core.evaluate(observation(&snapshot, generation), settings, now);
    record_decision(
        receipt,
        &snapshot,
        generation,
        decision,
        aerodynamic_decision,
    );
    if decision.status != CoreDecisionStatus::Ready {
        return Err((
            receipt.status,
            Some(format!("selected ball motion changed {stage}")),
        ));
    }
    Ok(snapshot)
}
