use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::sync::{Arc, OnceLock, Weak};

use crate::process::WindowBounds;
use crate::shared::frame::{AvatarImage, DrawCommand, RenderFrame, TextFont, TextSegment};
use crate::shared::math::Vec2;

use super::*;

const __drawing_object_limit: usize = 256;
const __drawing_text_limit: usize = 2_048;
const __drawing_image_limit: usize = 1 * 1_024 * 1_024;
const __drawing_image_dimension_limit: u32 = 4_096;
const __drawing_image_memory_limit: u64 = 64 * 1_024 * 1_024;
const __drawing_coordinate_limit: f32 = 100_000.0;
const __drawing_thickness_limit: f32 = 64.0;

#[path = "drawing/render.rs"]
mod render;
#[path = "drawing/state.rs"]
mod state;
#[path = "drawing/userdata.rs"]
mod userdata;

pub(crate) use render::append_external_drawings;
pub(super) use render::publish_external_drawings;
pub(super) use state::{
    DrawingKind, DrawingObjectState, DrawingState, active_drawing_states, begin_drawing_state, has_drawings,
    next_image_key, set_hotkeys,
};
pub(super) use userdata::{LuaDrawingObject, install_drawing};

pub(super) fn clear_drawings(state: &Mutex<DrawingState>) {

    let mut state = state.lock();
    state.objects.clear();
    state.hotkeys.clear();

}
