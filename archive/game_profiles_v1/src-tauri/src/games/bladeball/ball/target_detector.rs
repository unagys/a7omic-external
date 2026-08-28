use super::{BallConnection, BallUpdate, TargetChangedEvent, TargetLostEvent, TargetTriggerEvent};

pub(crate) struct TargetDetector;

impl TargetDetector {
    pub(crate) fn detect(&self, update: &BallUpdate, connection: &BallConnection) {
        let target_lost = update.previous.as_ref().and_then(|previous| {
            let lost = update.current.as_ref().is_none_or(|current| {
                current.ball_id != previous.ball_id
                    || (previous.local_target && !current.local_target)
                    || (previous.target.is_some() && current.target.is_none())
            });
            lost.then(|| TargetLostEvent {
                ball_id: previous.ball_id.clone(),
                previous: previous.target.clone(),
                updated_at_ms: update.observed_at_ms,
            })
        });
        let Some(current) = update.current.as_ref() else {
            if let Some(event) = target_lost {
                connection.emit_target_lost(&event);
            }
            return;
        };
        let previous = update
            .previous
            .as_ref()
            .filter(|previous| previous.ball_id == current.ball_id);
        let target_changed = current.target.as_ref().and_then(|target| {
            let old_target = previous.and_then(|previous| previous.target.clone());
            (old_target.as_deref() != Some(target.as_str())).then(|| TargetChangedEvent {
                ball_id: current.ball_id.clone(),
                previous: old_target,
                current: target.clone(),
                updated_at_ms: current.updated_at_ms,
            })
        });
        let target_trigger = (current.local_target
            && previous.is_none_or(|previous| !previous.local_target))
        .then(|| TargetTriggerEvent {
            ball_id: current.ball_id.clone(),
            target: current.target.clone(),
            updated_at_ms: current.updated_at_ms,
        });

        if let Some(event) = target_lost {
            connection.emit_target_lost(&event);
        }
        if let Some(event) = target_changed {
            connection.emit_target_changed(&event);
        }
        if let Some(event) = target_trigger {
            connection.emit_target_trigger(&event);
        }
    }
}
