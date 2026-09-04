use super::*;
use crate::shared::frame::ExactMeshStyle;

impl Runtime {
    pub(super) fn render_frame(
        &mut self,
        host: &mut dyn GameFrameHost,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        self.target_view = None;
        let Some(source) = host.frame_source(GameProfile::ViolenceDistrict, bounds)? else {
            return Ok(RenderFrame {
                width: bounds.width,
                height: bounds.height,
                ..Default::default()
            });
        };
        if source.profile != GameProfile::ViolenceDistrict
            || source.roster_sequence == 0
            || source.roster.sequence != source.roster_sequence
            || source.bounds != bounds
        {
            return Ok(RenderFrame {
                width: bounds.width,
                height: bounds.height,
                ..Default::default()
            });
        }

        let now_ms = crate::shared::time::unix_ms();
        let sampled_at = Instant::now();
        let mut frame = player_esp::build_frame(
            &source.roster,
            source.view_projection,
            source.bounds,
            &settings.violence_district.visuals,
            now_ms,
        );
        draw_crosshair(
            &mut frame,
            bounds,
            &settings.universal.utilities.crosshair,
        );
        let combat = settings.violence_district.combat;
        __attack_range::draw(&mut frame.commands, &source, combat, now_ms);
        if combat.target_indicator
            && let Some(local) = source.local_player.as_deref()
        {
            let target = if combat.auto_attack
                && player_role::detect_player_role(local)
                    == player_role::ViolenceDistrictRole::Killer
            {
                __attack::select(local, &source.roster, &source, combat, now_ms)
            } else {
                __targeting::select(
                    local,
                    &source.roster,
                    source.view_projection,
                    source.bounds,
                    combat,
                    now_ms,
                )
            };
            if let Some(target) = target {
                __targeting::draw(&mut frame.commands, &target);
            }
        }
        let avatar_settings = exact_scene_settings(&settings.violence_district.visuals);
        if avatar_settings.enabled {
            let players = exact_scene_players(
                &source.roster,
                source.local_player.as_deref(),
                &settings.violence_district.visuals,
            );
            let alpha = (settings
                .violence_district
                .visuals
                .esp_opacity
                .clamp(0.0, 100.0)
                * 2.55)
                .round() as u8;
            let colors = players
                .iter()
                .map(|player| {
                    let role = player_role::detect_player_role(player);
                    let color = match role {
                        self::player_role::ViolenceDistrictRole::Survivor
                            if settings.violence_district.visuals.downed_indicator
                                && player.life_state == PlayerLifeState::Downed =>
                        {
                            &settings.violence_district.visuals.downed_survivor_color
                        }
                        self::player_role::ViolenceDistrictRole::Survivor => {
                            &settings.violence_district.visuals.survivor_color
                        }
                        self::player_role::ViolenceDistrictRole::Killer => {
                            &settings.violence_district.visuals.killer_color
                        }
                        self::player_role::ViolenceDistrictRole::Unknown => unreachable!(),
                    };

                    let fade = __visibility::distance_opacity(
                        player.distance,
                        __visibility::player_limit(&settings.violence_district.visuals),
                        settings.violence_district.visuals.fade_by_distance,
                    );
                    (
                        player.key,
                        with_alpha(parse_color(color), (f32::from(alpha) * fade).round() as u8),
                        ExactMeshStyle::Silhouette,
                    )
                })
                .collect::<Vec<_>>();

            frame.exact_scene = self.avatar_scene.build_outlines(
                &players,
                source.view_projection,
                &avatar_settings,
                &colors,
            );
            if let Some(scene) = frame.exact_scene.as_mut() {
                scene.depth_meshes = Arc::clone(&self.world_depth);
            }
        }
        if let Some(world) = self.latest_world.as_ref() {
            frame.world_scene = world_overlay::build_scene(
                &mut self.world_scene,
                world,
                source.view_projection,
                Arc::clone(&self.world_depth),
                &settings.violence_district.visuals,
                now_ms,
            );
            frame.commands.extend(world_overlay::build_commands(
                world,
                source.view_projection,
                source.bounds,
                &settings.violence_district.visuals,
                now_ms,
            ));
        }
        if combat.auto_attack || combat.auto_parry || combat.lunge_assist || combat.target_indicator
        {
            self.target_view = Some((source, sampled_at));
        }
        Ok(frame)
    }
}
