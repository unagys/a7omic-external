#![allow(non_upper_case_globals)]

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{
    Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Pos2, RawInput, Rect, Stroke, StrokeKind,
    TextureHandle, TextureOptions,
};
use egui_wgpu::{Renderer, ScreenDescriptor};

use super::exact_overlay::ExactRenderer;
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont};

mod composition;
use composition::Composition;

mod render;
mod setup;
#[cfg(test)]
use setup::preferred_present_mode;

const inter_font: &str = "inter";

pub struct OverlayRenderer {
    surface: wgpu::Surface<'static>,
    composition: Option<Composition>,
    _window: Arc<tauri::Window>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    context: Context,
    renderer: Renderer,
    exact_renderer: ExactRenderer,
    avatars: HashMap<u64, TextureHandle>,
    paint_jobs: Vec<egui::ClippedPrimitive>,
    pixels_per_point: f32,
    prepared_generation: Option<u64>,
    prepared_frame: Option<Arc<RenderFrame>>,
    buffer_generation: Option<u64>,
    free_textures: Vec<egui::TextureId>,
    timings: [Duration; 5],
}

mod paint;
use paint::paint;
