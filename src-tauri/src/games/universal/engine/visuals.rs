use super::combat::{
    CameraAccess, CombatFrame, CombatTargetChannel, combat_fov_radius_pixels, resolve_fov_anchor,
};
use super::*;
use crate::services::players::PlayerRosterStatus;

mod visual_labels;
mod visual_render;
mod visual_shapes;

use visual_labels::*;
use visual_shapes::*;

#[allow(clippy::too_many_arguments)]
pub(crate) fn update_runtime(
    engine: &mut UniversalEngine,
    process: &TargetProcess,
    workspace: usize,
    render_engine: usize,
    local_root_address: usize,
    players: &[PlayerData],
    local_preview: Option<&PlayerData>,
    world_generation: u64,
    world_updated_at_ms: u64,
    local_position: Vec3,
    settings: &UniversalSettings,
    settings_revision: u64,
    activity: UniversalActivity,
    input_allowed: bool,
    authenticated: bool,
    focused: bool,
    menu_open: bool,
    ping_ms: Option<f32>,
    ping_sampled_at: Option<Instant>,
    bounds: WindowBounds,
    visibility_interval: Duration,
    intent_max_age: Duration,
    render_interval: Duration,
    control_interval: Duration,
    now: Instant,
) -> Result<UniversalStateDto, String> {
    let viewport = engine
        .viewport
        .sample(process, render_engine, bounds, now)?;
    let matrix = viewport.matrix;
    let crosshair = viewport.anchor;
    if viewport.mode_changed {
        engine.clear_aim_lock();
        engine.trigger_target = None;
        engine.trigger_started = None;
        engine.trigger_fired = None;
        engine.mouse_remainder = Vec2::default();
        engine.last_aim_update = None;
    }
    engine.last_viewport = Some(viewport);
    let camera = process
        .read::<usize>(workspace + offsets::workspace::CURRENT_CAMERA)
        .ok()
        .filter(|address| *address != 0)
        .map(|address| CameraAccess { process, address });
    let camera_position = camera.and_then(|camera| {
        process
            .read::<Vec3>(camera.address + offsets::camera::POSITION)
            .ok()
    });
    let locked = engine.locked_player_key();
    let (players, visibility) = if visibility_required(settings, activity) {
        engine.visibility.update(
            process,
            workspace,
            local_root_address,
            players,
            camera_position,
            locked,
            visibility_interval,
            now,
        )
    } else {
        engine.visibility.idle(players, now)
    };
    engine
        .exact_scene
        .prepare(process, &players, local_preview, &settings.esp);
    let players = std::sync::Arc::<[PlayerData]>::from(players);
    engine.update(
        &players,
        world_generation,
        world_updated_at_ms,
        local_position,
        matrix,
        bounds,
        crosshair,
        process,
        camera,
        settings,
        settings_revision,
        activity,
        input_allowed,
        authenticated,
        focused,
        menu_open,
        ping_ms,
        ping_sampled_at,
        visibility,
        intent_max_age,
        render_interval,
        control_interval,
        now,
    );
    apply_exact_stats(&mut engine.state, engine.exact_scene.stats());
    let state = engine.state.clone();
    engine.render_players = Some(players);
    Ok(state)
}

pub(crate) fn build_runtime_frame(
    engine: &mut UniversalEngine,
    process: &TargetProcess,
    render_engine: usize,
    players: &[PlayerData],
    roster_status: PlayerRosterStatus,
    local_preview: Option<&PlayerData>,
    settings: &UniversalSettings,
    ability_esp: &crate::settings::BladeBallEspSettings,
    bounds: WindowBounds,
) -> Result<RenderFrame, String> {
    let (matrix, cursor) = if let Some(viewport) = engine
        .last_viewport
        .filter(|viewport| viewport.bounds == bounds)
    {
        (viewport.matrix, Some(viewport.anchor))
    } else {
        let matrix: Mat4 = process
            .read(render_engine + offsets::visual_engine::VIEW_MATRIX)
            .map_err(string_error)?;
        (matrix, cursor_position(process.hwnd))
    };
    let players = engine.render_players.as_deref().unwrap_or(players);
    let (geometry, geometry_generation) = engine.visibility.exact_geometry();
    let exact = engine.exact_scene.build(
        players,
        local_preview,
        matrix,
        geometry,
        geometry_generation,
        &settings.esp,
    );
    apply_exact_build(&mut engine.state, &exact);
    let mut frame = build_frame_with_exact(
        players,
        matrix,
        bounds,
        settings,
        &engine.state,
        cursor,
        &exact.players,
    );
    if let Some(combat_frame) = engine.combat_frame_v2.as_ref() {
        draw_combat_v2_overlay(&mut frame, combat_frame, settings, &engine.state);
    }
    crate::games::bladeball::ability_esp::draw_frame(
        &mut frame,
        players,
        roster_status,
        matrix,
        bounds,
        ability_esp,
    );
    frame.exact_scene = exact.scene;
    Ok(frame)
}

fn apply_exact_build(state: &mut UniversalStateDto, exact: &ExactSceneBuild) {
    state.exact_scene_ready = exact.scene.is_some();
    state.exact_players = exact.players.len();
    state.exact_parts = exact.parts;
    state.exact_mesh_parts = exact.mesh_parts;
    state.exact_block_parts = exact.block_parts;
    apply_exact_stats(
        state,
        ExactSceneStats {
            pending: exact.pending,
            assets: exact.assets,
            failed: exact.failed,
            mapped: exact.mapped,
            scan_status: exact.scan_status,
            asset_error: exact.asset_error.clone(),
        },
    );
}

fn apply_exact_stats(state: &mut UniversalStateDto, stats: ExactSceneStats) {
    state.exact_assets_pending = stats.pending;
    state.exact_assets_loaded = stats.assets;
    state.exact_assets_failed = stats.failed;
    state.exact_parts_mapped = stats.mapped;
    state.exact_scan_status = stats.scan_status.to_string();
    state.exact_asset_error = stats.asset_error;
}

#[cfg(test)]
pub(super) use visual_render::build_frame;
use visual_render::build_frame_with_exact;
pub(super) use visual_render::draw_combat_v2_overlay;
