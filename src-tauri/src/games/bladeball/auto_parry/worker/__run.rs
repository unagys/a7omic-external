use super::*;

pub(super) fn run_worker(
    process: TargetProcess,
    ability: AbilitySignalWorker,
    mailbox: Arc<WorkerMailbox>,
    armed: Arc<AtomicBool>,
    input_state: Arc<InputState>,
    revision: Arc<AtomicU64>,
) {
    let mut reader = BallReader::default();
    let mut ball_stats = BallStatsTracker::with_owner(input_state.receipt().owner);
    let mut core = AutoParryCore::default();
    let mut curve = CurveRuntime::default();
    let mut aerodynamic = AerodynamicRuntime::default();
    let mut input = WindowsInput::with_auth(process.auth());
    let mut bindings = BindingSet::default();
    let mut combat = CombatRuntime::default();
    let mut scope = None;
    let mut sequence = 0_u64;
    loop {
        match mailbox.command.wait_blocking() {
            WorkerCommand::Suspend {
                capture,
                input_sequence,
            } => {
                ability.suspend();
                aerodynamic.reset();
                reader.reset();
                core.reset();
                curve.reset();
                bindings.reset();
                combat.suspend();
                sequence = sequence.wrapping_add(1).max(1);
                let error = input.quiesce_owned().err();
                input_state.complete(input_sequence, error.clone().map_or(Ok(()), Err));
                let Some(lifecycle) = input_state.receipt_for(input_sequence) else {
                    continue;
                };
                let receipt = AutoParryDecisionReceipt {
                    sequence,
                    target_pid: Some(process.pid),
                    status: if error.is_some() {
                        AutoParryDecisionStatus::InputRejected
                    } else {
                        AutoParryDecisionStatus::Suspended
                    },
                    error,
                    input_lifecycle: lifecycle,
                    ball_stats: ball_stats
                        .unavailable(sequence, BallStatsUnavailableCode::Suspended),
                    ..Default::default()
                };
                let receipt = publish_decision(receipt);
                if let Some(capture) = capture.as_ref() {
                    capture.publish(None, &receipt);
                }
            }
            WorkerCommand::Scan {
                reader: request,
                settings,
                input_sequence,
                revision: expected,
                capture,
            } => {
                let gate = DispatchGate {
                    armed: &armed,
                    revision: &revision,
                    expected,
                };
                let next_scope = (request.data_model, request.workspace);
                if scope != Some(next_scope) {
                    core.reset();
                    curve.reset();
                    combat = CombatRuntime::default();
                    bindings.reset();
                    scope = Some(next_scope);
                }
                sequence = sequence.wrapping_add(1).max(1);
                reader.begin_scan();
                let mut receipt = scan_and_dispatch(
                    &process,
                    &ability,
                    &mut aerodynamic,
                    &mut reader,
                    &mut core,
                    &mut curve,
                    &mut input,
                    &mut bindings,
                    request,
                    &settings.auto_parry,
                    settings.auto_spam.binding.enabled || capture.is_some(),
                    &gate,
                    sequence,
                );
                combat.update(
                    &process,
                    &mut input,
                    reader.completed_generation(),
                    request,
                    &settings,
                    &gate,
                    &mut receipt,
                );
                if !gate.active() {
                    input_state.complete(input_sequence, input.quiesce_owned());
                }
                let Some(lifecycle) = input_state.receipt_for(input_sequence) else {
                    continue;
                };
                receipt.input_lifecycle = lifecycle;
                receipt.target_pid = Some(process.pid);
                receipt.ball_stats = if capture.is_some() {
                    ball_stats.unavailable(sequence, BallStatsUnavailableCode::ObserverActive)
                } else {
                    ball_stats.observe(
                        request,
                        reader.completed_generation(),
                        &receipt,
                        &settings.ball_stats,
                    )
                };
                let receipt = publish_decision(receipt);
                if let Some(capture) = capture.as_ref() {
                    capture.publish(reader.completed_generation(), &receipt);
                }
            }
            WorkerCommand::Stop { input_sequence } => {
                curve.reset();
                input_state.complete(input_sequence, input.quiesce_owned());
                let lifecycle = input_state.receipt();
                publish_decision(AutoParryDecisionReceipt {
                    sequence: sequence.wrapping_add(1).max(1),
                    target_pid: Some(process.pid),
                    status: if lifecycle.error.is_some() {
                        AutoParryDecisionStatus::InputRejected
                    } else {
                        AutoParryDecisionStatus::Suspended
                    },
                    error: lifecycle.error.clone(),
                    input_lifecycle: lifecycle,
                    ..Default::default()
                });
                break;
            }
        }
    }
    input.release_keyboard();
    input.release_mouse();
}
