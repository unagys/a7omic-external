use super::{
    BallSnapshot, DirectionChangedEvent, TargetChangedEvent, TargetLostEvent, TargetTriggerEvent,
    TrajectoryChangedEvent, VelocityChangedEvent,
};

use crate::services::signal::{Connection, Signal};

pub(crate) type SignalConnection<T> = Connection<T>;

#[derive(Clone, Default)]
pub(crate) struct BallConnection {
    pub on_target_changed: Signal<TargetChangedEvent>,
    pub on_target_trigger: Signal<TargetTriggerEvent>,
    pub on_target_lost: Signal<TargetLostEvent>,

    pub on_ball_update: Signal<BallSnapshot>,

    pub on_velocity_changed: Signal<VelocityChangedEvent>,
    pub on_direction_changed: Signal<DirectionChangedEvent>,
    pub on_trajectory_changed: Signal<TrajectoryChangedEvent>,
}

impl BallConnection {
    pub(super) fn emit_target_changed(&self, event: &TargetChangedEvent) {

        self.on_target_changed.emit(event);

    }

    pub(super) fn emit_target_trigger(&self, event: &TargetTriggerEvent) {

        self.on_target_trigger.emit(event);

    }

    pub(super) fn emit_target_lost(&self, event: &TargetLostEvent) {

        self.on_target_lost.emit(event);

    }

    pub(super) fn emit_ball_update(&self, event: &BallSnapshot) {

        self.on_ball_update.emit(event);

    }

    pub(super) fn emit_velocity_changed(&self, event: &VelocityChangedEvent) {

        self.on_velocity_changed.emit(event);

    }

    pub(super) fn emit_direction_changed(&self, event: &DirectionChangedEvent) {

        self.on_direction_changed.emit(event);

    }

    pub(super) fn emit_trajectory_changed(&self, event: &TrajectoryChangedEvent) {

        self.on_trajectory_changed.emit(event);

    }
}
