use super::*;

#[derive(Default)]
pub(crate) struct RuntimeBallEvents {
    subscriptions: Option<BallTargetSubscriptions>,
}

pub(crate) struct BallTargetSubscriptions {
    _changed: SignalConnection<TargetChangedEvent>,
    _trigger: SignalConnection<TargetTriggerEvent>,
    _lost: SignalConnection<TargetLostEvent>,
}

impl RuntimeBallEvents {
    pub(crate) fn connect(&mut self, connection: &BallConnection, app: &AppHandle) {
        let changed_app = app.clone();
        let changed = connection.on_target_changed.connect(move |event| {
            let _ = changed_app.emit("app://ball-target-changed", event.clone());
        });
        let trigger_app = app.clone();
        let trigger = connection.on_target_trigger.connect(move |event| {
            let _ = trigger_app.emit("app://ball-target-trigger", event.clone());
        });
        let lost_app = app.clone();
        let lost = connection.on_target_lost.connect(move |event| {
            let _ = lost_app.emit("app://ball-target-lost", event.clone());
        });
        self.subscriptions = Some(BallTargetSubscriptions {
            _changed: changed,
            _trigger: trigger,
            _lost: lost,
        });
    }

    pub(crate) fn disconnect(&mut self) {
        self.subscriptions = None;
    }
}
