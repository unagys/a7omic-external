use std::sync::Arc;

use crate::shared::shared_math::Vec3;

use super::GeneratorProgress;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[allow(dead_code)]
pub(crate) enum WorldEntityKind {
    Generator,
    Pallet,
    Window,
    ExitGate,
    Hook,
    Hatch,
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub(crate) struct WorldEntityKey {
    pub address: usize,
    pub generation: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WorldEntityObservation {
    pub address: usize,
    pub kind: WorldEntityKind,
    pub name: String,
    pub position: Vec3,
    pub generator_progress: Option<GeneratorProgress>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WorldEntitySnapshot {
    pub key: WorldEntityKey,
    pub kind: WorldEntityKind,
    pub name: String,
    pub position: Vec3,
    pub distance: f32,
    pub generator_progress: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WorldSnapshot {
    pub sequence: u64,
    pub updated_at_ms: u64,
    pub entities: Arc<[WorldEntitySnapshot]>,
}
