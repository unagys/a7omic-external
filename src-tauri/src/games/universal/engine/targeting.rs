use super::combat::CameraAccess;
use super::*;

mod camera;
mod hitbox;
mod prediction;
mod target_lock;
mod target_resolver;
mod target_selection;
mod target_visibility;
mod viewport;

pub(in crate::games::universal::engine) use camera::*;
pub(in crate::games::universal::engine) use hitbox::*;
pub(in crate::games::universal::engine) use prediction::*;
pub(in crate::games::universal::engine) use target_lock::*;
pub(in crate::games::universal::engine) use target_resolver::*;
pub(in crate::games::universal::engine) use target_selection::*;
pub(in crate::games::universal::engine) use target_visibility::*;
pub use viewport::ViewportAnchorMode;
pub(in crate::games::universal::engine) use viewport::{ViewportSample, ViewportTracker};
