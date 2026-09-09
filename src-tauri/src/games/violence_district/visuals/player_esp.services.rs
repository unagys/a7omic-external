mod __esp_labels {
    use super::__esp_presets::{Marker, Subject, View};
    use super::{__visibility, player_role, world_overlay};
    use crate::services::world::{PalletState, WorldEntityKind};
    use crate::settings::ViolenceDistrictVisualSettings;
    use crate::shared::frame::DrawCommand;
    use crate::shared::render::{icons, parse_color, push_text_with_outline, with_alpha};
    use crate::shared::shared_math::Vec2;

    pub(super) fn draw(
        markers: &[Marker<'_>],
        view: View,
        settings: &ViolenceDistrictVisualSettings,
        width: u32,
        height: u32,
        now_ms: u64,
    ) -> Vec<DrawCommand> {
        let mut commands = Vec::new();
        let mut occupied = Vec::<[f32; 4]>::new();
        let size = settings.text_size.clamp(10.0, 16.0);
        for marker in markers {
            if occupied.len() >= 10 {
                break;
            }
            let detail = view.detail(marker.target, marker.distance, marker.urgent);
            let (text, color, value, limit) = label(marker, detail, settings, now_ms);
            let fade =
                __visibility::distance_opacity(marker.distance, limit, settings.fade_by_distance);
            let alpha = (settings.esp_opacity.clamp(0.0, 100.0) * 2.55 * fade).round() as u8;
            if alpha == 0 {
                continue;
            }
            let color = with_alpha(color, alpha);
            let length = if text.is_empty() {
                14.0
            } else {
                text.chars().count() as f32 * size * 0.60 + 24.0
            };
            let x = marker.anchor.x.clamp(
                length * 0.5 + 4.0,
                (width as f32 - length * 0.5 - 4.0).max(length * 0.5 + 4.0),
            );
            let y = marker
                .anchor
                .y
                .clamp(4.0, (height as f32 - size - 12.0).max(4.0));
            let rect = [
                x - length * 0.5 - 4.0,
                y - 3.0,
                x + length * 0.5 + 4.0,
                y + size + 10.0,
            ];
            if occupied.iter().any(|other| {
                rect[0] < other[2] && rect[2] > other[0] && rect[1] < other[3] && rect[3] > other[1]
            }) {
                continue;
            }
            occupied.push(rect);
            let icon_center = Vec2 {
                x: x - length * 0.5 + 6.0,
                y: y + size * 0.5,
            };
            let avatar = match marker.source {
                Subject::Player(player) if detail => {
                    let enabled = if player_role::detect_player_role(player)
                        == player_role::ViolenceDistrictRole::Killer
                    {
                        settings.killer_avatar
                    } else {
                        settings.survivor_avatar
                    };
                    enabled
                        .then(|| crate::shared::avatar_cache::cached_image(player.user_id))
                        .flatten()
                }
                _ => None,
            };
            let mesh = match marker.source {
                Subject::Player(player)
                    if player_role::detect_player_role(player)
                        == player_role::ViolenceDistrictRole::Killer =>
                {
                    icons::user(icon_center, 11.0)
                }
                Subject::Player(player)
                    if settings.downed_indicator
                        && super::player_esp::current_life_state(player, now_ms)
                            == Some(crate::services::players::PlayerLifeState::Downed) =>
                {
                    icons::broken_heart(icon_center, 11.0)
                }
                Subject::Player(_) => icons::heart(icon_center, 11.0),
                Subject::World(entity) if entity.kind == WorldEntityKind::Hook => {
                    icons::hook(icon_center, 12.0)
                }
                Subject::World(entity) if entity.kind == WorldEntityKind::Generator => {
                    icons::bolt(icon_center, 12.0)
                }
                Subject::World(entity) if entity.kind == WorldEntityKind::Pallet => {
                    icons::pallet(icon_center, 12.0)
                }
                Subject::World(entity) if entity.kind == WorldEntityKind::ExitGate => {
                    icons::door(icon_center, 12.0)
                }
                Subject::World(entity) if entity.kind == WorldEntityKind::Window => {
                    icons::window(icon_center, 12.0)
                }
                Subject::World(_) => icons::compass_pointer(icon_center, 11.0),
            };
            if let Some(image) = avatar {
                commands.push(DrawCommand::AvatarCircle {
                    center: icon_center,
                    radius: 8.0,
                    image: Some(image),
                    alpha,
                    fallback_color: [0; 4],
                });
            } else {
                commands.push(DrawCommand::FilledMesh {
                    points: mesh.points,
                    indices: mesh.indices,
                    color,
                });
            }
            if !text.is_empty() {
                push_text_with_outline(
                    &mut commands,
                    Vec2 {
                        x: icon_center.x + 13.0,
                        y: y + size,
                    },
                    text,
                    color,
                    false,
                    size,
                    settings.text_outline,
                );
            }
            if let Some(value) =
                value.filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
            {
                let start = Vec2 {
                    x: x - length * 0.5,
                    y: y + size + 5.0,
                };
                commands.push(DrawCommand::Line {
                    start,
                    end: Vec2 {
                        x: start.x + length,
                        y: start.y,
                    },
                    color: [20, 23, 28, alpha],
                    thickness: 2.0,
                });
                let rail_color = match marker.source {
                    Subject::Player(player) => {
                        with_alpha(super::player_esp::health_color(player, now_ms), alpha)
                    }
                    Subject::World(_) => color,
                };
                commands.push(DrawCommand::Line {
                    start,
                    end: Vec2 {
                        x: start.x + length * value,
                        y: start.y,
                    },
                    color: rail_color,
                    thickness: 2.0,
                });
            }
        }
        commands
    }

    fn label(
        marker: &Marker<'_>,
        detail: bool,
        settings: &ViolenceDistrictVisualSettings,
        now_ms: u64,
    ) -> (String, [u8; 4], Option<f32>, f32) {
        let (mut text, color, value, distance, limit) = match marker.source {
            Subject::Player(player) => {
                let killer = player_role::detect_player_role(player)
                    == player_role::ViolenceDistrictRole::Killer;
                let downed = settings.downed_indicator
                    && super::player_esp::current_life_state(player, now_ms)
                        == Some(crate::services::players::PlayerLifeState::Downed);
                let show_name = settings.name
                    && if killer {
                        settings.killer_display_name
                    } else {
                        settings.survivor_display_name
                    };
                let name = if killer { "Killer" } else { "Survivor" };
                let mut text = if detail && show_name {
                    let display = player.display_name.trim();
                    (if display.is_empty() {
                        player.name.trim()
                    } else {
                        display
                    })
                    .chars()
                    .take(18)
                    .collect()
                } else if detail && settings.role {
                    name.to_string()
                } else {
                    String::new()
                };
                if detail && settings.role && show_name {
                    if !text.is_empty() {
                        text.push_str(" · ");
                    }
                    text.push_str(name);
                }
                if detail && settings.equipped_item {
                    if !text.is_empty() {
                        text.push_str(" · ");
                    }
                    text.push_str(&super::player_esp::item_label(player, now_ms));
                }
                if detail && settings.item_readiness {
                    if !text.is_empty() {
                        text.push_str(" · ");
                    }
                    text.push_str(&super::__item_readiness::label(player, now_ms));
                }
                if detail && settings.downed_indicator {
                    if let Some(status) = super::player_esp::status_label(player, now_ms) {
                        if !text.is_empty() {
                            text.push_str(" · ");
                        }
                        text.push_str(&status);
                    }
                }
                let color = if downed {
                    &settings.downed_survivor_color
                } else if killer {
                    &settings.killer_color
                } else {
                    &settings.survivor_color
                };
                let value = (detail
                    && settings.health_bar
                    && !killer
                    && player.health.is_finite()
                    && player.health >= 0.0
                    && player.max_health > 0.0)
                    .then_some(player.health / player.max_health);
                (
                    text,
                    parse_color(color),
                    value,
                    settings.player_distance,
                    __visibility::player_limit(settings),
                )
            }
            Subject::World(entity) => {
                let (name, color) =
                    world_overlay::style(entity, settings).unwrap_or(("", "#FFFFFF"));
                let mut text = if detail {
                    name.to_string()
                } else {
                    String::new()
                };
                if detail && entity.kind == WorldEntityKind::Generator {
                    text = world_overlay::generator_name(entity);
                }
                if detail
                    && entity.kind == WorldEntityKind::Pallet
                    && entity.pallet_state == Some(PalletState::Dropped)
                {
                    text = "Dropped".to_string();
                }
                let value = (detail
                    && settings.generator_progress
                    && entity.kind == WorldEntityKind::Generator)
                    .then_some(entity.generator_progress)
                    .flatten();
                let value = value.filter(|value| value.is_finite() && (0.0..=1.0).contains(value));
                if let Some(value) = value {
                    text.push_str(&format!(" {:.0}%", value * 100.0));
                }
                if detail
                    && settings.generator_progress
                    && entity.kind == WorldEntityKind::Generator
                    && let Some(activity) = world_overlay::generator_activity_text(entity)
                {
                    if !text.is_empty() {
                        text.push_str(" · ");
                    }
                    text.push_str(&activity);
                }
                (
                    text,
                    parse_color(color),
                    value,
                    settings.world_distance,
                    settings.distance_culling,
                )
            }
        };
        if detail && distance {
            if !text.is_empty() {
                text.push_str(" · ");
            }
            text.push_str(&format!("{:.0}m", marker.distance * 0.28));
        }
        (text, color, value, limit)
    }
}

mod __esp_presets {
    use super::{__visibility, player_esp, player_role, world_overlay};
    use crate::games::esp::projected_avatar_bounds;
    use crate::games::game_runtime::GameFrameSource;
    use crate::services::players::{PlayerKey, PlayerLifeState, PlayerSnapshot};
    use crate::services::world::{WorldEntityKey, WorldEntitySnapshot, WorldSnapshot};
    use crate::settings::{ViolenceDistrictEspPreset, ViolenceDistrictVisualSettings};
    use crate::shared::shared_math::{Vec2, world_to_screen};

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(super) enum Target {
        Player(PlayerKey),
        World(WorldEntityKey),
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub(super) struct View {
        pub preset: ViolenceDistrictEspPreset,
        pub focus: Option<Target>,
    }

    pub(super) struct Marker<'a> {
        pub target: Target,
        pub anchor: Vec2,
        pub center: Vec2,
        pub distance: f32,
        pub urgent: bool,
        pub source: Subject<'a>,
    }

    pub(super) enum Subject<'a> {
        Player(&'a PlayerSnapshot),
        World(&'a WorldEntitySnapshot),
    }

    impl View {
        pub fn detail(self, target: Target, distance: f32, urgent: bool) -> bool {
            urgent
                || match self.preset {
                    ViolenceDistrictEspPreset::Minimal | ViolenceDistrictEspPreset::Detailed => {
                        true
                    }
                    ViolenceDistrictEspPreset::Contextual => distance * 0.28 <= 30.0,
                    ViolenceDistrictEspPreset::Focus => self.focus == Some(target),
                }
        }

        pub fn opacity(self, target: Target, distance: f32, urgent: bool) -> f32 {
            if urgent || self.preset == ViolenceDistrictEspPreset::Detailed {
                1.0
            } else if self.detail(target, distance, false) {
                0.55
            } else {
                0.15
            }
        }

        pub fn player_opacity(
            self,
            player: &PlayerSnapshot,
            settings: &ViolenceDistrictVisualSettings,
            now_ms: u64,
        ) -> f32 {
            self.opacity(
                Target::Player(player.key),
                player.distance,
                urgent(player, settings, now_ms),
            )
        }

        pub fn world_opacity(self, entity: &WorldEntitySnapshot) -> f32 {
            self.opacity(Target::World(entity.key), entity.distance, false)
        }
    }

    pub(super) fn urgent(
        player: &PlayerSnapshot,
        settings: &ViolenceDistrictVisualSettings,
        now_ms: u64,
    ) -> bool {
        player_role::detect_player_role(player) == player_role::ViolenceDistrictRole::Killer
            || (settings.downed_indicator
                && player_esp::current_life_state(player, now_ms) == Some(PlayerLifeState::Downed))
    }

    pub(super) fn collect<'a>(
        source: &'a GameFrameSource,
        world: Option<&'a WorldSnapshot>,
        settings: &ViolenceDistrictVisualSettings,
        now_ms: u64,
    ) -> (View, Vec<Marker<'a>>) {
        let mut view = View {
            preset: settings.esp_preset,
            focus: None,
        };
        let mut markers = Vec::new();
        if settings.esp_preset == ViolenceDistrictEspPreset::Detailed {
            return (view, markers);
        }
        let bounds = source.bounds;
        if settings.esp && player_esp::roster_is_fresh(&source.roster, now_ms) {
            for player in source.roster.players.iter() {
                if source
                    .local_player
                    .as_deref()
                    .is_some_and(|local| local.key == player.key)
                    || player.key.player_address == 0
                    || player.key.generation == 0
                    || player.character_address == 0
                    || player.sequence != source.roster.sequence
                    || player.updated_at_ms != source.roster.updated_at_ms
                    || __visibility::distance_opacity(
                        player.distance,
                        __visibility::player_limit(settings),
                        settings.fade_by_distance,
                    ) <= 0.0
                {
                    continue;
                }
                let enabled = match player_role::detect_player_role(player) {
                    player_role::ViolenceDistrictRole::Killer => settings.killer_esp,
                    player_role::ViolenceDistrictRole::Survivor => settings.survivor_esp,
                    player_role::ViolenceDistrictRole::Unknown => false,
                };
                if !enabled {
                    continue;
                }
                let Some((min, max)) =
                    projected_avatar_bounds(player, source.view_projection, bounds)
                else {
                    continue;
                };
                let center = Vec2 {
                    x: (min.x + max.x) * 0.5,
                    y: (min.y + max.y) * 0.5,
                };
                if !on_screen(center, bounds.width, bounds.height) {
                    continue;
                }
                markers.push(Marker {
                    target: Target::Player(player.key),
                    anchor: Vec2 {
                        x: center.x,
                        y: min.y - 20.0,
                    },
                    center,
                    distance: player.distance,
                    urgent: urgent(player, settings, now_ms),
                    source: Subject::Player(player),
                });
            }
        }
        if let Some(world) = world.filter(|world| world.fresh(now_ms)) {
            for entity in world.entities.iter() {
                if !world_overlay::entity_is_valid(entity)
                    || world_overlay::style(entity, settings).is_none()
                    || __visibility::distance_opacity(
                        entity.distance,
                        settings.distance_culling,
                        settings.fade_by_distance,
                    ) <= 0.0
                {
                    continue;
                }
                let Some(center) = world_to_screen(
                    entity.position,
                    source.view_projection,
                    bounds.width as f32,
                    bounds.height as f32,
                ) else {
                    continue;
                };
                if !on_screen(center, bounds.width, bounds.height) {
                    continue;
                }
                let anchor = world_overlay::compact_anchor(entity, source.view_projection, bounds)
                    .unwrap_or(center);
                markers.push(Marker {
                    target: Target::World(entity.key),
                    anchor,
                    center,
                    distance: entity.distance,
                    urgent: false,
                    source: Subject::World(entity),
                });
            }
        }
        if settings.esp_preset == ViolenceDistrictEspPreset::Focus {
            let center = Vec2 {
                x: bounds.width as f32 * 0.5,
                y: bounds.height as f32 * 0.5,
            };
            let radius = bounds.width.min(bounds.height) as f32 * 0.12;
            view.focus = markers
                .iter()
                .filter_map(|marker| {
                    let distance =
                        (marker.center.x - center.x).powi(2) + (marker.center.y - center.y).powi(2);
                    (distance <= radius * radius).then_some((
                        distance,
                        key(marker.target),
                        marker.target,
                    ))
                })
                .min_by(|left, right| {
                    left.0
                        .total_cmp(&right.0)
                        .then_with(|| left.1.cmp(&right.1))
                })
                .map(|candidate| candidate.2);
        }
        markers.sort_by(|left, right| {
            right
                .urgent
                .cmp(&left.urgent)
                .then_with(|| {
                    (view.focus == Some(right.target)).cmp(&(view.focus == Some(left.target)))
                })
                .then_with(|| is_gate(&right.source).cmp(&is_gate(&left.source)))
                .then_with(|| left.distance.total_cmp(&right.distance))
                .then_with(|| key(left.target).cmp(&key(right.target)))
        });
        (view, markers)
    }

    fn is_gate(subject: &Subject<'_>) -> bool {
        matches!(subject, Subject::World(entity) if entity.kind == crate::services::world::WorldEntityKind::ExitGate)
    }

    fn key(target: Target) -> (u8, usize, u64) {
        match target {
            Target::Player(key) => (0, key.player_address, key.generation),
            Target::World(key) => (1, key.address, key.generation),
        }
    }

    fn on_screen(point: Vec2, width: u32, height: u32) -> bool {
        point.x.is_finite()
            && point.y.is_finite()
            && point.x >= 0.0
            && point.y >= 0.0
            && point.x <= width as f32
            && point.y <= height as f32
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::process::WindowBounds;
        use crate::services::players::{PlayerRosterSnapshot, PlayerRosterStatus};
        use crate::services::world::WorldEntityKind;
        use crate::shared::frame::DrawCommand;
        use crate::shared::shared_math::{Mat4, Vec3};
        use std::sync::Arc;

        fn player(address: usize, x: f32, distance: f32, team: &str) -> PlayerSnapshot {
            let position = Vec3 { x, y: 0.0, z: 0.0 };
            PlayerSnapshot {
                key: PlayerKey {
                    player_address: address,
                    generation: 1,
                },
                character_address: address + 100,
                position: Some(position),
                team_name: Some(team.into()),
                display_name: "Fixture".into(),
                parts: [
                    ("Head".into(), Vec3 { y: 0.5, ..position }),
                    ("HumanoidRootPart".into(), position),
                ]
                .into(),
                part_sizes: [
                    (
                        "Head".into(),
                        Vec3 {
                            x: 1.0,
                            y: 1.0,
                            z: 1.0,
                        },
                    ),
                    (
                        "HumanoidRootPart".into(),
                        Vec3 {
                            x: 2.0,
                            y: 2.0,
                            z: 1.0,
                        },
                    ),
                ]
                .into(),
                health: 60.0,
                max_health: 100.0,
                distance,
                sequence: 7,
                updated_at_ms: 1_000,
                ..Default::default()
            }
        }

        fn source(players: Vec<PlayerSnapshot>) -> GameFrameSource {
            let mut matrix = Mat4::default();
            matrix.data[0] = 0.2;
            matrix.data[5] = 0.1;
            matrix.data[10] = 1.0;
            matrix.data[15] = 1.0;
            GameFrameSource {
                profile: crate::state::GameProfile::ViolenceDistrict,
                roster_sequence: 7,
                roster: PlayerRosterSnapshot {
                    sequence: 7,
                    updated_at_ms: 1_000,
                    status: PlayerRosterStatus::Ready,
                    players: Arc::from(players),
                    ..Default::default()
                },
                local_player: None,
                place_id: None,
                camera_forward: None,
                view_projection: matrix,
                bounds: WindowBounds {
                    width: 800,
                    height: 500,
                    ..Default::default()
                },
            }
        }

        fn settings(preset: ViolenceDistrictEspPreset) -> ViolenceDistrictVisualSettings {
            ViolenceDistrictVisualSettings {
                esp: true,
                survivor_esp: true,
                killer_esp: true,
                generators: true,
                exit_gates: true,
                esp_preset: preset,
                downed_indicator: true,
                health_bar: true,
                player_distance: true,
                ..Default::default()
            }
        }

        fn world() -> WorldSnapshot {
            WorldSnapshot {
                sequence: 1,
                updated_at_ms: 1_000,
                entities: Arc::from([WorldEntitySnapshot {
                    key: WorldEntityKey {
                        address: 9,
                        generation: 1,
                    },
                    kind: WorldEntityKind::ExitGate,
                    name: "Gate".into(),
                    position: Vec3::default(),
                    distance: 20.0,
                    geometry: Arc::from([]),
                    occlusion_parts: Arc::from([]),
                    generator_activity: Default::default(),
                    generator_progress: None,
                    pallet_state: None,
                }]),
            }
        }

        #[test]
        fn one_focus_is_shared_by_players_and_world_and_tracks_the_camera() {
            let mut source = source(vec![player(1, 1.0, 40.0, "Survivors")]);
            let world = world();
            let settings = settings(ViolenceDistrictEspPreset::Focus);
            let (view, _) = collect(&source, Some(&world), &settings, 1_000);
            assert_eq!(view.focus, Some(Target::World(world.entities[0].key)));
            source.view_projection.data[3] = -0.2;
            let (view, _) = collect(&source, Some(&world), &settings, 1_000);
            assert_eq!(
                view.focus,
                Some(Target::Player(source.roster.players[0].key))
            );
            source.view_projection.data[3] = 4.0;
            assert_eq!(
                collect(&source, Some(&world), &settings, 1_000).0.focus,
                None
            );
        }

        #[test]
        fn preset_labels_use_the_same_observed_readiness_and_state_expiry() {
            let mut killer = player(1, 0.0, 20.0, "Killer");
            killer.state_updated_at_ms = 1_000;
            killer.control.spear_count = Some(2);
            killer.control.spear_passive = Some(false);
            let source = source(vec![killer]);
            let mut settings = settings(ViolenceDistrictEspPreset::Contextual);
            settings.item_readiness = true;
            let (view, markers) = collect(&source, None, &settings, 1_000);
            let text = |commands: Vec<DrawCommand>| {
                commands
                    .into_iter()
                    .filter_map(|command| match command {
                        DrawCommand::TextLine { segments, .. } => Some(
                            segments
                                .into_iter()
                                .map(|segment| segment.text)
                                .collect::<String>(),
                        ),
                        _ => None,
                    })
                    .collect::<String>()
            };
            let fresh = text(super::super::__esp_labels::draw(
                &markers, view, &settings, 800, 500, 1_100,
            ));
            assert!(fresh.contains("Spears 2 · Passive inactive"));
            let stale = text(super::super::__esp_labels::draw(
                &markers, view, &settings, 800, 500, 1_501,
            ));
            assert!(!stale.contains("Spears 2"));
            assert!(stale.contains("Readiness unknown"));
        }

        #[test]
        fn preset_item_label_expires_without_a_new_state_sample() {
            let mut survivor = player(1, 0.0, 20.0, "Survivors");
            survivor.equipped_tool = Some("Flashlight".into());
            survivor.state_updated_at_ms = 1_000;
            survivor.updated_at_ms = 1_500;
            let mut source = source(vec![survivor]);
            source.roster.updated_at_ms = 1_500;
            let mut settings = settings(ViolenceDistrictEspPreset::Contextual);
            settings.equipped_item = true;
            let (view, markers) = collect(&source, None, &settings, 1_500);
            assert_eq!(markers.len(), 1);
            let text = |now_ms| {
                super::super::__esp_labels::draw(&markers, view, &settings, 800, 500, now_ms)
                    .into_iter()
                    .filter_map(|command| match command {
                        DrawCommand::TextLine { segments, .. } => Some(
                            segments
                                .into_iter()
                                .map(|segment| segment.text)
                                .collect::<String>(),
                        ),
                        _ => None,
                    })
                    .collect::<String>()
            };
            assert!(text(1_500).contains("Flashlight"));
            let expired = text(1_501);
            assert!(!expired.contains("Flashlight"));
            assert!(expired.contains("Item unknown"));
        }

        #[test]
        fn contextual_keeps_far_threats_detailed_and_other_far_players_as_icons() {
            let source = source(vec![
                player(1, -2.0, 220.0, "Survivors"),
                player(2, 2.0, 220.0, "Killer"),
            ]);
            let settings = settings(ViolenceDistrictEspPreset::Contextual);
            let (view, markers) = collect(&source, None, &settings, 1_000);
            assert_eq!(markers.len(), 2);
            assert!(markers[0].urgent);
            assert!(view.detail(markers[0].target, markers[0].distance, markers[0].urgent));
            assert!(!view.detail(markers[1].target, markers[1].distance, markers[1].urgent));
            let commands =
                super::super::__esp_labels::draw(&markers, view, &settings, 800, 500, 1_000);
            assert_eq!(
                commands
                    .iter()
                    .filter(|command| matches!(command, DrawCommand::TextLine { .. }))
                    .count(),
                1
            );
            assert_eq!(
                commands
                    .iter()
                    .filter(|command| matches!(command, DrawCommand::FilledMesh { .. }))
                    .count(),
                2
            );
        }

        #[test]
        fn stale_disabled_and_local_targets_cannot_win_focus() {
            let mut source = source(vec![player(1, 0.0, 20.0, "Survivors")]);
            source.local_player = Some(Arc::new(source.roster.players[0].clone()));
            let mut settings = settings(ViolenceDistrictEspPreset::Focus);
            assert!(collect(&source, None, &settings, 1_000).1.is_empty());
            source.local_player = None;
            assert!(
                collect(&source, Some(&world()), &settings, 2_001)
                    .1
                    .is_empty()
            );
            settings.survivor_esp = false;
            settings.exit_gates = false;
            assert!(
                collect(&source, Some(&world()), &settings, 1_000)
                    .1
                    .is_empty()
            );
            settings.survivor_esp = true;
            Arc::make_mut(&mut source.roster.players)[0].sequence = 6;
            assert!(collect(&source, None, &settings, 1_000).1.is_empty());
        }

        #[test]
        fn compact_downed_indicator_is_readable_with_identity_switches_off() {
            let mut player = player(1, 0.0, 200.0, "Survivors");
            player.life_state = PlayerLifeState::Downed;
            player.state_updated_at_ms = 1_000;
            let source = source(vec![player]);
            let mut settings = settings(ViolenceDistrictEspPreset::Focus);
            settings.survivor_display_name = false;
            settings.player_distance = false;
            let (view, markers) = collect(&source, None, &settings, 1_000);
            let commands =
                super::super::__esp_labels::draw(&markers, view, &settings, 800, 500, 1_000);
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::TextLine { segments, .. } if segments.iter().any(|segment| segment.text == "Downed"))));
        }

        #[test]
        fn preset_generator_detail_keeps_known_partial_and_zero_activity() {
            let source = source(Vec::new());
            let mut world = world();
            let entity = &mut Arc::make_mut(&mut world.entities)[0];
            entity.kind = WorldEntityKind::Generator;
            entity.generator_activity.number = Some(4);
            entity.generator_activity.repairing = Some(0);
            entity.generator_activity.kicks = None;
            entity.generator_activity.trend = Some(crate::services::world::GeneratorTrend::Rising);
            entity.generator_progress = Some(0.0);
            let mut settings = settings(ViolenceDistrictEspPreset::Contextual);
            settings.generator_progress = true;
            let (view, markers) = collect(&source, Some(&world), &settings, 1_000);
            let commands =
                super::super::__esp_labels::draw(&markers, view, &settings, 800, 500, 1_000);
            let text = commands
                .into_iter()
                .filter_map(|command| match command {
                    DrawCommand::TextLine { segments, .. } => Some(
                        segments
                            .into_iter()
                            .map(|segment| segment.text)
                            .collect::<String>(),
                    ),
                    _ => None,
                })
                .collect::<String>();
            assert!(text.contains("Generator 4"));
            assert!(text.contains("0%"));
            assert!(text.contains("0 repairing · ? kicks · rising"));
        }

        #[test]
        fn preset_generator_activity_obeys_toggle_kind_and_progress_bounds() {
            let source = source(Vec::new());
            let mut world = world();
            let entity = &mut Arc::make_mut(&mut world.entities)[0];
            entity.kind = WorldEntityKind::Generator;
            entity.generator_activity.repairing = Some(2);
            entity.generator_activity.kicks = Some(1);
            entity.generator_progress = Some(1.5);
            let mut settings = settings(ViolenceDistrictEspPreset::Contextual);
            settings.generator_progress = true;
            let collect_text =
                |world: &WorldSnapshot, settings: &ViolenceDistrictVisualSettings| {
                    let (view, markers) = collect(&source, Some(world), settings, 1_000);
                    super::super::__esp_labels::draw(&markers, view, settings, 800, 500, 1_000)
                        .into_iter()
                        .filter_map(|command| match command {
                            DrawCommand::TextLine { segments, .. } => Some(
                                segments
                                    .into_iter()
                                    .map(|segment| segment.text)
                                    .collect::<String>(),
                            ),
                            _ => None,
                        })
                        .collect::<String>()
                };
            let invalid = collect_text(&world, &settings);
            assert!(invalid.contains("2 repairing · 1 kicks"));
            assert!(!invalid.contains("150%"));
            settings.generator_progress = false;
            let disabled = collect_text(&world, &settings);
            assert!(!disabled.contains("repairing"));
            assert!(!disabled.contains("kicks"));
            Arc::make_mut(&mut world.entities)[0].kind = WorldEntityKind::ExitGate;
            settings.generator_progress = true;
            let gate = collect_text(&world, &settings);
            assert!(!gate.contains("repairing"));
            assert!(!gate.contains("kicks"));
        }

        #[test]
        fn generator_pause_remains_optional_and_independent_from_activity() {
            let mut world = world();
            let entity = &mut Arc::make_mut(&mut world.entities)[0];
            entity.kind = WorldEntityKind::Generator;
            entity.generator_activity = Default::default();
            assert_eq!(
                super::super::world_overlay::generator_activity_text(entity),
                None
            );
            entity.generator_activity.paused = Some(false);
            assert_eq!(
                super::super::world_overlay::generator_activity_text(entity),
                None
            );
            entity.generator_activity.paused = Some(true);
            assert_eq!(
                super::super::world_overlay::generator_activity_text(entity).as_deref(),
                Some("? repairing · ? kicks · paused")
            );
            entity.generator_activity.trend = Some(crate::services::world::GeneratorTrend::Falling);
            assert_eq!(
                super::super::world_overlay::generator_activity_text(entity).as_deref(),
                Some("? repairing · ? kicks · falling · paused")
            );
        }

        #[test]
        fn expired_downed_state_cannot_drive_preset_urgency_color_or_icon() {
            let mut player = player(1, 0.0, 200.0, "Survivors");
            player.life_state = PlayerLifeState::Downed;
            player.state_updated_at_ms = 499;
            let source = source(vec![player]);
            let settings = settings(ViolenceDistrictEspPreset::Contextual);
            let (view, markers) = collect(&source, None, &settings, 1_000);
            assert_eq!(markers.len(), 1);
            assert!(!markers[0].urgent);
            let commands =
                super::super::__esp_labels::draw(&markers, view, &settings, 800, 500, 1_000);
            assert!(!commands.iter().any(|command| matches!(command,
                DrawCommand::TextLine { segments, .. }
                    if segments.iter().any(|segment| segment.text.contains("Downed"))
            )));
            let heart = crate::shared::render::icons::heart(Vec2::default(), 11.0);
            assert!(commands.iter().any(|command| matches!(command,
                DrawCommand::FilledMesh { indices, .. } if *indices == heart.indices
            )));
            let survivor = crate::shared::render::parse_color(&settings.survivor_color);
            assert!(commands.iter().any(|command| matches!(command,
                DrawCommand::FilledMesh { color, .. } if color[..3] == survivor[..3]
            )));
        }
    }
}

mod player_esp {
    use crate::games::esp::{Frustum, projected_avatar_bounds};
    use crate::process::WindowBounds;
    use crate::services::players::{
        PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
    };
    use crate::settings::{ViolenceDistrictBoxMode, ViolenceDistrictVisualSettings};
    use crate::shared::frame::{DrawCommand, RenderFrame};
    use crate::shared::render::{
        PlayerPillLabels, draw_corner_box, draw_health_bar, draw_player_pills,
        draw_skeleton_with_thickness, parse_color, push_text_with_outline,
    };
    use crate::shared::shared_math::{Mat4, Vec2};

    use super::__visibility::{distance_opacity, fade_commands, player_limit};
    use super::player_role::{ViolenceDistrictRole, detect_player_role};

    mod __facing_direction {
        use crate::process::WindowBounds;
        use crate::services::players::PlayerSnapshot;
        use crate::shared::frame::{DrawCommand, RenderFrame};
        use crate::shared::shared_math::{Mat4, Vec3, world_to_screen};

        const __facing_length: f32 = 8.0;
        const __facing_half_width: f32 = 3.5;
        const __facing_dash: f32 = 0.65;
        const __facing_gap: f32 = 0.45;
        const __facing_thickness: f32 = 1.0;

        #[cfg(test)]
        mod __facing_direction_tests {
            use super::*;
            use crate::shared::shared_math::{Mat3, Vec2};

            fn player() -> PlayerSnapshot {
                let mut player = PlayerSnapshot::default();
                player.parts.insert(
                    "HumanoidRootPart".into(),
                    Vec3 {
                        x: 0.0,
                        y: 3.0,
                        z: 0.0,
                    },
                );
                player.part_rotations.insert(
                    "HumanoidRootPart".into(),
                    Mat3 {
                        data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                    },
                );
                player.parts.insert(
                    "LeftFoot".into(),
                    Vec3 {
                        x: -0.5,
                        y: 0.5,
                        z: 0.0,
                    },
                );
                player.part_sizes.insert(
                    "LeftFoot".into(),
                    Vec3 {
                        x: 1.0,
                        y: 1.0,
                        z: 2.0,
                    },
                );
                player
            }

            fn lines(player: &PlayerSnapshot) -> Vec<(Vec2, Vec2)> {
                let mut matrix = Mat4::default();
                matrix.data[0] = 0.05;
                matrix.data[6] = 0.05;
                matrix.data[15] = 1.0;
                let mut frame = RenderFrame::default();
                draw(
                    &mut frame,
                    player,
                    matrix,
                    WindowBounds {
                        width: 800,
                        height: 500,
                        ..Default::default()
                    },
                );
                frame
                    .commands
                    .into_iter()
                    .map(|command| match command {
                        DrawCommand::Line {
                            start,
                            end,
                            color: [225, 230, 233, 155],
                            thickness: 1.0,
                        } => (start, end),
                        _ => panic!("facing must contain only thin, muted dashed lines"),
                    })
                    .collect()
            }

            #[test]
            fn facing_uses_feet_instead_of_root_bottom_and_respects_rotated_feet() {
                let mut player = player();
                assert_eq!(feet_y(&player), Some(0.0));
                player.part_rotations.insert(
                    "LeftFoot".into(),
                    Mat3 {
                        data: [1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0],
                    },
                );
                assert_eq!(feet_y(&player), Some(-0.5));
                player.part_sizes.get_mut("LeftFoot").unwrap().y = f32::NAN;
                assert_eq!(feet_y(&player), None);
            }

            #[test]
            fn facing_triangle_follows_root_motion_and_forward_rotation_without_hud_geometry() {
                let mut player = player();
                let initial = lines(&player);
                assert!(initial.len() > 12 && initial.len() < 40);
                assert_eq!(initial[0].0, Vec2 { x: 400.0, y: 250.0 });
                assert!(
                    initial
                        .iter()
                        .flat_map(|(a, b)| [a, b])
                        .all(|point| point.x >= 329.9
                            && point.x <= 470.1
                            && point.y >= 249.9
                            && point.y <= 350.1)
                );
                player.parts.get_mut("HumanoidRootPart").unwrap().x = 2.0;
                let moved = lines(&player);
                assert_eq!(initial.len(), moved.len());
                for ((a, b), (c, d)) in initial.iter().zip(&moved) {
                    assert!((c.x - a.x - 40.0).abs() < 0.001 && (d.x - b.x - 40.0).abs() < 0.001);
                    assert_eq!((a.y, b.y), (c.y, d.y));
                }
                player.parts.get_mut("HumanoidRootPart").unwrap().x = 0.0;
                player
                    .part_rotations
                    .get_mut("HumanoidRootPart")
                    .unwrap()
                    .data = [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0];
                let turned = lines(&player);
                assert_eq!(turned[0].0, initial[0].0);
                assert!(
                    turned
                        .iter()
                        .flat_map(|(a, b)| [a, b])
                        .all(|point| point.x >= 239.9
                            && point.x <= 400.1
                            && point.y >= 206.1
                            && point.y <= 293.9)
                );
                player
                    .part_rotations
                    .get_mut("HumanoidRootPart")
                    .unwrap()
                    .data[2] = f32::NAN;
                assert!(lines(&player).is_empty());
            }
        }

        pub(super) fn draw(
            frame: &mut RenderFrame,
            player: &PlayerSnapshot,
            matrix: Mat4,
            bounds: WindowBounds,
        ) {
            if bounds.width == 0
                || bounds.height == 0
                || !matrix.data.into_iter().all(f32::is_finite)
            {
                return;
            }
            let root_names = ["HumanoidRootPart", "LowerTorso", "Torso", "UpperTorso"];
            let Some((root_name, root)) = root_names
                .iter()
                .find_map(|name| {
                    player
                        .parts
                        .get(*name)
                        .copied()
                        .map(|position| (*name, position))
                })
                .or_else(|| {
                    player
                        .position
                        .map(|position| ("HumanoidRootPart", position))
                })
            else {
                return;
            };
            let Some(rotation) = player.part_rotations.get(root_name) else {
                return;
            };
            if ![root.x, root.y, root.z]
                .into_iter()
                .chain(rotation.data)
                .all(f32::is_finite)
            {
                return;
            }
            let forward_length =
                (rotation.data[2] * rotation.data[2] + rotation.data[8] * rotation.data[8]).sqrt();
            if !forward_length.is_finite() || forward_length <= 0.00001 {
                return;
            }
            let forward_x = -rotation.data[2] / forward_length;
            let forward_z = -rotation.data[8] / forward_length;
            let right_x = -forward_z;
            let right_z = forward_x;
            let root_half_height = player
                .part_sizes
                .get(root_name)
                .filter(|size| size.y.is_finite())
                .map(|size| (size.y.abs() * 0.5).clamp(0.0, 4.0))
                .unwrap_or(1.0);
            let ground_y = feet_y(player).unwrap_or(root.y - root_half_height) + 0.06;
            let apex = Vec3 {
                x: root.x,
                y: ground_y,
                z: root.z,
            };
            let base_center = Vec3 {
                x: root.x + forward_x * __facing_length,
                y: ground_y,
                z: root.z + forward_z * __facing_length,
            };
            let left = Vec3 {
                x: base_center.x - right_x * __facing_half_width,
                y: ground_y,
                z: base_center.z - right_z * __facing_half_width,
            };
            let right = Vec3 {
                x: base_center.x + right_x * __facing_half_width,
                y: ground_y,
                z: base_center.z + right_z * __facing_half_width,
            };
            for (start, end) in [(apex, left), (apex, right), (left, right)] {
                draw_dashed_world_line(
                    &mut frame.commands,
                    start,
                    end,
                    matrix,
                    bounds,
                    [225, 230, 233, 155],
                );
            }
        }

        fn feet_y(player: &PlayerSnapshot) -> Option<f32> {
            [
                "LeftFoot",
                "RightFoot",
                "Left Leg",
                "Right Leg",
                "LeftLowerLeg",
                "RightLowerLeg",
            ]
            .into_iter()
            .filter_map(|name| {
                let position = player.parts.get(name)?;
                let size = player.part_sizes.get(name)?;
                if ![position.y, size.x, size.y, size.z]
                    .into_iter()
                    .all(f32::is_finite)
                    || size.x <= 0.0
                    || size.y <= 0.0
                    || size.z <= 0.0
                {
                    return None;
                }
                let half_height = if let Some(rotation) = player.part_rotations.get(name) {
                    (rotation.data[3].abs() * size.x
                        + rotation.data[4].abs() * size.y
                        + rotation.data[5].abs() * size.z)
                        * 0.5
                } else {
                    size.y * 0.5
                };
                let bottom = position.y - half_height;
                bottom.is_finite().then_some(bottom)
            })
            .reduce(f32::min)
        }

        fn draw_dashed_world_line(
            commands: &mut Vec<DrawCommand>,
            start: Vec3,
            end: Vec3,
            matrix: Mat4,
            bounds: WindowBounds,
            color: [u8; 4],
        ) {
            let delta = Vec3 {
                x: end.x - start.x,
                y: end.y - start.y,
                z: end.z - start.z,
            };
            let length = (delta.x * delta.x + delta.y * delta.y + delta.z * delta.z).sqrt();
            if !length.is_finite() || length <= 0.00001 {
                return;
            }
            let mut offset = 0.0;

            while offset < length {
                let dash_end = (offset + __facing_dash).min(length);
                let from = Vec3 {
                    x: start.x + delta.x * (offset / length),
                    y: start.y + delta.y * (offset / length),
                    z: start.z + delta.z * (offset / length),
                };
                let to = Vec3 {
                    x: start.x + delta.x * (dash_end / length),
                    y: start.y + delta.y * (dash_end / length),
                    z: start.z + delta.z * (dash_end / length),
                };

                if let (Some(from), Some(to)) = (
                    world_to_screen(from, matrix, bounds.width as f32, bounds.height as f32),
                    world_to_screen(to, matrix, bounds.width as f32, bounds.height as f32),
                ) {
                    commands.push(DrawCommand::Line {
                        start: from,
                        end: to,
                        color,
                        thickness: __facing_thickness,
                    });
                }
                offset += __facing_dash + __facing_gap;
            }
        }
    }
    mod __player_identity {
        use crate::services::players::PlayerSnapshot;
        use crate::settings::ViolenceDistrictVisualSettings;
        use crate::shared::avatar_cache;
        use crate::shared::frame::{DrawCommand, RenderFrame};
        use crate::shared::render::push_text_with_outline;
        use crate::shared::shared_math::Vec2;

        use super::super::player_role::ViolenceDistrictRole;

        pub(super) fn draw(
            frame: &mut RenderFrame,
            player: &PlayerSnapshot,
            role: ViolenceDistrictRole,
            min: Vec2,
            max: Vec2,
            settings: &ViolenceDistrictVisualSettings,
            now_ms: u64,
        ) {
            let killer = role == ViolenceDistrictRole::Killer;
            let (show_avatar, show_name) = match role {
                ViolenceDistrictRole::Survivor => {
                    (settings.survivor_avatar, settings.survivor_display_name)
                }
                ViolenceDistrictRole::Killer => {
                    (settings.killer_avatar, settings.killer_display_name)
                }
                ViolenceDistrictRole::Unknown => return,
            };
            let avatar = show_avatar
                .then(|| avatar_cache::cached_image(player.user_id))
                .flatten();
            let downed = settings.downed_indicator
                && super::current_life_state(player, now_ms)
                    == Some(crate::services::players::PlayerLifeState::Downed);
            let name = if downed {
                "Downed"
            } else if settings.name && show_name {
                let display = player.display_name.trim();
                if display.is_empty() {
                    player.name.trim()
                } else {
                    display
                }
            } else {
                ""
            };
            let distance = (killer && settings.player_distance)
                .then(|| format!("{:.0}m", player.distance * super::__stud_meters));
            if avatar.is_none() && name.is_empty() && distance.is_none() {
                return;
            }
            if ![min.x, min.y, max.x, max.y, settings.text_size]
                .into_iter()
                .all(f32::is_finite)
            {
                return;
            }
            let font_size = settings.text_size.clamp(10.0, 24.0);
            let icon_size = font_size + 6.0;
            let height = icon_size + 6.0;
            let gap = if avatar.is_some() && !name.is_empty() {
                6.0
            } else {
                0.0
            };
            let icon_width = if avatar.is_some() { icon_size } else { 0.0 };
            let max_width = (if killer { 260.0_f32 } else { 220.0 }).min(frame.width as f32 - 8.0);
            let distance_width = distance
                .as_ref()
                .map_or(0.0, |text| text.len() as f32 * font_size * 0.64);
            let distance_gap = if distance.is_some() && (avatar.is_some() || !name.is_empty()) {
                16.0
            } else {
                0.0
            };
            let mut label = String::new();
            let mut text_width = 0.0;
            let available =
                (max_width - icon_width - gap - distance_width - distance_gap - 16.0).max(0.0);
            if (!name.is_empty() && available < font_size)
                || max_width < icon_width + distance_width + 16.0
            {
                return;
            }
            for character in name.chars() {
                let width = match character {
                    'm' | 'w' | 'M' | 'W' | '@' => 1.0,
                    character if character.is_ascii_uppercase() => 0.78,
                    character if character.is_ascii() => 0.64,
                    _ => 1.0,
                } * font_size;
                if text_width + width + font_size > available {
                    label.push('…');
                    text_width += font_size;
                    break;
                }
                label.push(character);
                text_width += width;
            }
            let identity_width = icon_width + gap + text_width;
            let width = identity_width + distance_gap + distance_width + 16.0;
            if frame.width as f32 <= width + 8.0 || frame.height as f32 <= height + 8.0 {
                return;
            }
            let beside = killer
                && (max.x + 12.0 + width <= frame.width as f32 - 4.0
                    || min.x - 12.0 - width >= 4.0);
            let left = (if beside {
                if max.x + 12.0 + width <= frame.width as f32 - 4.0 {
                    max.x + 12.0
                } else {
                    min.x - width - 12.0
                }
            } else {
                (min.x + max.x - width) * 0.5
            })
            .clamp(4.0, frame.width as f32 - width - 4.0);
            let top = (if beside {
                min.y + (max.y - min.y) * 0.12 - height * 0.5
            } else {
                min.y - height - 9.0
            })
            .clamp(4.0, frame.height as f32 - height - 4.0);
            frame.commands.push(DrawCommand::FilledRoundedRect {
                min: Vec2 { x: left, y: top },
                max: Vec2 {
                    x: left + width,
                    y: top + height,
                },
                radius: height * 0.5,
                color: [8, 13, 16, 172],
            });
            if let Some(image) = avatar {
                frame.commands.push(DrawCommand::AvatarCircle {
                    center: Vec2 {
                        x: left + 8.0 + icon_size * 0.5,
                        y: top + height * 0.5,
                    },
                    radius: icon_size * 0.5,
                    image: Some(image),
                    alpha: 255,
                    fallback_color: [0; 4],
                });
            }
            if !label.is_empty() {
                push_text_with_outline(
                    &mut frame.commands,
                    Vec2 {
                        x: left + 8.0 + icon_width + gap + text_width * 0.5,
                        y: top + (height + font_size) * 0.5,
                    },
                    label,
                    [229, 236, 238, 255],
                    true,
                    font_size,
                    settings.text_outline,
                );
            }
            if let Some(distance) = distance {
                if distance_gap > 0.0 {
                    let divider_x = left + 8.0 + identity_width + distance_gap * 0.5;
                    frame.commands.push(DrawCommand::Line {
                        start: Vec2 {
                            x: divider_x,
                            y: top + 7.0,
                        },
                        end: Vec2 {
                            x: divider_x,
                            y: top + height - 7.0,
                        },
                        color: [92, 103, 109, 130],
                        thickness: 1.0,
                    });
                }
                push_text_with_outline(
                    &mut frame.commands,
                    Vec2 {
                        x: left + 8.0 + identity_width + distance_gap + distance_width * 0.5,
                        y: top + (height + font_size) * 0.5,
                    },
                    distance,
                    [229, 236, 238, 255],
                    true,
                    font_size,
                    settings.text_outline,
                );
            }
        }
    }

    #[cfg(test)]
    mod __player_esp_tests {
        use super::*;
        use crate::services::players::PlayerKey;
        use crate::shared::frame::TextFont;
        use crate::shared::shared_math::{Mat3, Vec3};
        use std::sync::Arc;

        #[test]
        fn hook_labels_follow_current_survivor_state_and_do_not_guess_occupancy() {
            let mut player = roster("Survivors").players[0].clone();
            player.state_updated_at_ms = 1_000;
            player.life_state = PlayerLifeState::Hooked;
            player.control.hook_count = Some(2);
            assert_eq!(
                status_label(&player, 1_000).as_deref(),
                Some("Hooked · Hooks 2")
            );
            player.life_state = PlayerLifeState::Injured;
            assert_eq!(status_label(&player, 1_000).as_deref(), Some("Hooks 2"));
            player.control.hook_count = None;
            assert_eq!(status_label(&player, 1_000), None);
            player.life_state = PlayerLifeState::Carried;
            assert_eq!(status_label(&player, 1_000).as_deref(), Some("Carried"));
            player.control.hook_count = Some(0);
            assert_eq!(
                status_label(&player, 1_000).as_deref(),
                Some("Carried · Hooks 0")
            );
            assert_eq!(status_label(&player, 999), None);
            assert_eq!(status_label(&player, 1_501), None);
            player.character_address = 0;
            assert_eq!(status_label(&player, 1_000), None);
            player.character_address = 11;
            player.key.generation = 0;
            assert_eq!(status_label(&player, 1_000), None);
            player.key.generation = 1;
            player.team_name = Some("Killers".into());
            assert_eq!(status_label(&player, 1_000), None);
        }

        #[test]
        fn survivor_status_obeys_the_existing_indicator_control() {
            let mut player = roster("Survivors").players[0].clone();
            player.state_updated_at_ms = 1_000;
            player.life_state = PlayerLifeState::Hooked;
            player.control.hook_count = Some(1);
            let mut settings = settings();
            settings.role = false;
            settings.equipped_item = false;
            settings.item_readiness = false;
            settings.downed_indicator = false;
            assert_eq!(
                player_detail(&player, ViolenceDistrictRole::Survivor, &settings, 1_000),
                None
            );
            settings.downed_indicator = true;
            assert_eq!(
                player_detail(&player, ViolenceDistrictRole::Survivor, &settings, 1_000).as_deref(),
                Some("Hooked · Hooks 1")
            );
        }

        fn build_frame(
            roster: &PlayerRosterSnapshot,
            matrix: Mat4,
            bounds: WindowBounds,
            settings: &ViolenceDistrictVisualSettings,
            now_ms: u64,
        ) -> RenderFrame {
            super::build_frame(roster, matrix, bounds, settings, now_ms, None)
        }

        fn roster(team: &str) -> PlayerRosterSnapshot {
            let mut player = PlayerSnapshot {
                key: PlayerKey {
                    player_address: 1,
                    generation: 1,
                },
                character_address: 11,
                name: "Fixture".to_string(),
                team_name: Some(team.to_string()),
                health: 60.0,
                max_health: 100.0,
                distance: 24.0,
                sequence: 7,
                updated_at_ms: 1_000,
                ..Default::default()
            };
            for part in __r6_skeleton.iter().copied().chain(["HumanoidRootPart"]) {
                player.parts.insert(part.to_string(), Vec3::default());
            }
            player.parts.get_mut("Head").unwrap().y = 0.5;
            player.part_sizes.insert(
                "Head".to_string(),
                Vec3 {
                    x: 1.0,
                    y: 1.0,
                    z: 1.0,
                },
            );
            player.part_sizes.insert(
                "HumanoidRootPart".to_string(),
                Vec3 {
                    x: 2.0,
                    y: 2.0,
                    z: 1.0,
                },
            );
            PlayerRosterSnapshot {
                sequence: 7,
                updated_at_ms: 1_000,
                status: PlayerRosterStatus::Ready,
                players: Arc::from([player]),
                ..Default::default()
            }
        }

        fn settings() -> ViolenceDistrictVisualSettings {
            ViolenceDistrictVisualSettings {
                esp: true,
                name: false,
                health_bar: false,
                player_distance: false,
                survivor_avatar: false,
                survivor_display_name: false,
                killer_avatar: false,
                killer_display_name: false,
                facing_direction: false,
                ..Default::default()
            }
        }

        fn frame(
            roster: &PlayerRosterSnapshot,
            settings: &ViolenceDistrictVisualSettings,
        ) -> RenderFrame {
            let mut matrix = Mat4::default();
            matrix.data[0] = 0.2;
            matrix.data[5] = 0.1;
            matrix.data[10] = 1.0;
            matrix.data[15] = 1.0;
            build_frame(
                roster,
                matrix,
                WindowBounds {
                    width: 800,
                    height: 500,
                    ..Default::default()
                },
                settings,
                1_000,
            )
        }

        fn labels(frame: &RenderFrame, text: &str) -> usize {
            frame.commands.iter().filter(|command| matches!(command,
        DrawCommand::TextLine { segments, .. } if segments.iter().any(|segment| segment.text == text)
    )).count()
        }

        #[test]
        fn known_roles_honor_each_generic_toggle_independently() {
            for (team, role) in [("Survivors", "Survivor"), ("Killer", "Killer")] {
                let roster = roster(team);
                let base = settings();
                assert!(frame(&roster, &base).commands.is_empty());

                let full = frame(
                    &roster,
                    &ViolenceDistrictVisualSettings {
                        box_enabled: true,
                        ..base.clone()
                    },
                );
                assert_eq!(full.commands.len(), 1);
                assert!(matches!(full.commands[0], DrawCommand::Rect { .. }));
                let corner = frame(
                    &roster,
                    &ViolenceDistrictVisualSettings {
                        box_enabled: true,
                        box_mode: ViolenceDistrictBoxMode::Corner,
                        ..base.clone()
                    },
                );
                assert_eq!(corner.commands.len(), 8);
                assert!(
                    corner
                        .commands
                        .iter()
                        .all(|command| matches!(command, DrawCommand::Line { .. }))
                );

                let skeleton = frame(
                    &roster,
                    &ViolenceDistrictVisualSettings {
                        skeleton: true,
                        skeleton_thickness: 2.5,
                        ..base.clone()
                    },
                );
                assert_eq!(skeleton.commands.len(), 5);
                assert!(
                    skeleton
                        .commands
                        .iter()
                        .all(|command| matches!(command, DrawCommand::Line { thickness: 2.5, .. }))
                );
                let tracer = frame(
                    &roster,
                    &ViolenceDistrictVisualSettings {
                        tracer: true,
                        tracer_thickness: 2.0,
                        ..base.clone()
                    },
                );
                assert_eq!(tracer.commands.len(), 1);
                assert!(matches!(
                    tracer.commands[0],
                    DrawCommand::Line {
                        start: Vec2 { x: 400.0, y: 500.0 },
                        thickness: 2.0,
                        ..
                    }
                ));

                assert_eq!(
                    labels(
                        &frame(
                            &roster,
                            &ViolenceDistrictVisualSettings {
                                name: true,
                                survivor_display_name: true,
                                killer_display_name: true,
                                ..base.clone()
                            }
                        ),
                        "Fixture"
                    ),
                    1
                );
                assert_eq!(
                    labels(
                        &frame(
                            &roster,
                            &ViolenceDistrictVisualSettings {
                                role: true,
                                ..base.clone()
                            }
                        ),
                        role
                    ),
                    1
                );
                assert_eq!(
                    labels(
                        &frame(
                            &roster,
                            &ViolenceDistrictVisualSettings {
                                player_distance: true,
                                ..base.clone()
                            }
                        ),
                        "7m"
                    ),
                    1
                );
                assert_eq!(
                    frame(
                        &roster,
                        &ViolenceDistrictVisualSettings {
                            health_bar: true,
                            ..base
                        }
                    )
                    .commands
                    .is_empty(),
                    team == "Killer"
                );
            }
        }

        #[test]
        fn equipped_item_follows_the_current_snapshot_and_clears_after_drop() {
            let mut roster = roster("Survivors");
            let mut settings = settings();
            settings.equipped_item = true;
            let player = &mut Arc::make_mut(&mut roster.players)[0];
            player.equipped_tool = Some("Twist of Fate".into());
            player.state_updated_at_ms = 1_000;
            assert_eq!(labels(&frame(&roster, &settings), "Twist of Fate"), 1);
            Arc::make_mut(&mut roster.players)[0].equipped_tool = Some("Flashlight".into());
            let changed = frame(&roster, &settings);
            assert_eq!(labels(&changed, "Twist of Fate"), 0);
            assert_eq!(labels(&changed, "Flashlight"), 1);
            Arc::make_mut(&mut roster.players)[0].equipped_tool = None;
            let dropped = frame(&roster, &settings);
            assert_eq!(labels(&dropped, "Flashlight"), 0);
            assert_eq!(labels(&dropped, "Item unknown"), 1);
            settings.equipped_item = false;
            assert!(frame(&roster, &settings).commands.is_empty());
        }

        #[test]
        fn equipped_item_uses_state_age_instead_of_newer_motion() {
            let mut player = roster("Survivors").players[0].clone();
            player.equipped_tool = Some("Flashlight".into());
            player.state_updated_at_ms = 1_000;
            player.updated_at_ms = 1_501;
            let mut settings = settings();
            settings.equipped_item = true;
            assert_eq!(
                player_detail(&player, ViolenceDistrictRole::Survivor, &settings, 1_500).as_deref(),
                Some("Flashlight")
            );
            assert_eq!(
                player_detail(&player, ViolenceDistrictRole::Survivor, &settings, 1_501).as_deref(),
                Some("Item unknown")
            );
            for timestamp in [0, 1_502] {
                player.state_updated_at_ms = timestamp;
                assert_eq!(
                    player_detail(&player, ViolenceDistrictRole::Survivor, &settings, 1_501)
                        .as_deref(),
                    Some("Item unknown")
                );
            }
            player.state_updated_at_ms = 1_501;
            player.character_address = 0;
            assert_eq!(
                player_detail(&player, ViolenceDistrictRole::Survivor, &settings, 1_501).as_deref(),
                Some("Item unknown")
            );
        }

        #[test]
        fn disabled_roles_and_master_toggle_still_suppress_all_commands() {
            for team in ["Survivors", "Killer"] {
                let roster = roster(team);
                let base = ViolenceDistrictVisualSettings {
                    name: true,
                    box_enabled: true,
                    skeleton: true,
                    tracer: true,
                    role: true,
                    health_bar: true,
                    player_distance: true,
                    facing_direction: true,
                    ..settings()
                };
                assert!(
                    frame(
                        &roster,
                        &ViolenceDistrictVisualSettings {
                            esp: false,
                            ..base.clone()
                        }
                    )
                    .commands
                    .is_empty()
                );
                let role_off = ViolenceDistrictVisualSettings {
                    survivor_esp: team != "Survivors",
                    killer_esp: team != "Killer",
                    ..base
                };
                assert!(frame(&roster, &role_off).commands.is_empty());
            }
        }

        #[test]
        fn readiness_labels_follow_resources_and_expire_without_new_state() {
            let mut roster = roster("Killer");
            let mut settings = settings();
            settings.item_readiness = true;
            let player = &mut Arc::make_mut(&mut roster.players)[0];
            player.state_updated_at_ms = 1_000;
            player.control.spear_count = Some(3);
            player.control.spear_passive = Some(true);
            assert_eq!(
                labels(&frame(&roster, &settings), "Spears 3 · Passive ready"),
                1
            );
            Arc::make_mut(&mut roster.players)[0].control.spear_count = Some(0);
            let depleted = frame(&roster, &settings);
            assert_eq!(labels(&depleted, "Spears 3 · Passive ready"), 0);
            assert_eq!(labels(&depleted, "Spears 0 · Passive ready"), 1);
            Arc::make_mut(&mut roster.players)[0].state_updated_at_ms = 499;
            let stale = frame(&roster, &settings);
            assert_eq!(labels(&stale, "Spears 0 · Passive ready"), 0);
            assert_eq!(labels(&stale, "Readiness unknown"), 1);
            settings.item_readiness = false;
            assert!(frame(&roster, &settings).commands.is_empty());
        }

        #[test]
        fn survivor_side_stats_are_not_duplicated_in_the_pills() {
            let frame = frame(
                &roster("Survivors"),
                &ViolenceDistrictVisualSettings {
                    name: true,
                    survivor_display_name: true,
                    role: true,
                    health_bar: true,
                    player_distance: true,
                    ..settings()
                },
            );
            assert_eq!(labels(&frame, "Fixture"), 1);
            assert_eq!(labels(&frame, "Survivor"), 1);
            assert_eq!(labels(&frame, "7m"), 1);
            assert_eq!(labels(&frame, "60"), 0);
            assert_eq!(
                frame
                    .commands
                    .iter()
                    .filter(|command| matches!(
                        command,
                        DrawCommand::Line {
                            color: [242, 196, 94, 255],
                            ..
                        }
                    ))
                    .count(),
                17
            );
        }

        #[test]
        fn half_health_keeps_the_lower_half_of_the_survivor_arc() {
            let roster = roster("Survivors");
            let player = &roster.players[0];
            let mut frame = RenderFrame::default();
            draw_survivor_reference(
                &mut frame,
                player,
                Vec2 { x: 100.0, y: 100.0 },
                Vec2 { x: 200.0, y: 300.0 },
                Some(50.0),
                [242, 196, 94, 255],
                &ViolenceDistrictVisualSettings {
                    health_bar: true,
                    ..settings()
                },
            );
            let colored: Vec<_> = frame
                .commands
                .iter()
                .filter_map(|command| match command {
                    DrawCommand::Line {
                        start,
                        end,
                        color: [242, 196, 94, 255],
                        ..
                    } => Some((start, end)),
                    _ => None,
                })
                .collect();
            assert!(!colored.is_empty());
            assert!(
                colored
                    .iter()
                    .all(|(start, end)| start.y >= 200.0 && end.y >= 200.0)
            );
            assert!((colored.first().unwrap().0.y - 200.0).abs() < 0.001);
            assert!(
                (colored.last().unwrap().1.y - (200.0 + __survivor_arc_end.sin() * 26.0)).abs()
                    < 0.001
            );
        }

        #[test]
        fn name_switch_hides_role_display_names_without_hiding_role_tags() {
            for team in ["Survivors", "Killer"] {
                let roster = roster(team);
                let mut settings = ViolenceDistrictVisualSettings {
                    name: false,
                    survivor_display_name: true,
                    killer_display_name: true,
                    ..settings()
                };
                assert_eq!(labels(&frame(&roster, &settings), "Fixture"), 0);
                settings.name = true;
                assert_eq!(labels(&frame(&roster, &settings), "Fixture"), 1);
            }
        }

        #[test]
        fn player_pills_honor_text_style_and_whole_card_opacity() {
            for team in ["Survivors", "Killer"] {
                let mut roster = roster(team);
                Arc::make_mut(&mut roster.players)[0].user_id = Some(77191);
                crate::shared::avatar_cache::insert_test(crate::shared::frame::AvatarImage {
                    key: 77191,
                    width: 1,
                    height: 1,
                    pixels: Arc::from([20, 80, 90, 255]),
                });
                let mut settings = ViolenceDistrictVisualSettings {
                    name: true,
                    survivor_avatar: true,
                    survivor_display_name: true,
                    killer_avatar: true,
                    killer_display_name: true,
                    text_size: 22.0,
                    text_outline: false,
                    esp_opacity: 50.0,
                    ..settings()
                };
                let rendered = frame(&roster, &settings);
                assert!(rendered.commands.iter().any(|command| matches!(command,
            DrawCommand::TextLine { segments, font: TextFont::InterMedium, size: 22.0, outline: false, .. }
                if segments[0].text == "Fixture" && segments[0].color[3] == 128
        )));
                let background = [8, 13, 16, 86];
                assert!(rendered.commands.iter().any(|command| matches!(command,
                    DrawCommand::FilledRoundedRect { color, .. } if *color == background
                )));
                assert!(rendered.commands.iter().any(|command| matches!(
                    command,
                    DrawCommand::AvatarCircle { alpha: 128, .. }
                )));
                settings.text_outline = true;
                assert!(
                    frame(&roster, &settings)
                        .commands
                        .iter()
                        .any(|command| matches!(
                            command,
                            DrawCommand::TextLine { outline: true, .. }
                        ))
                );
                settings.esp_opacity = 0.0;
                assert!(frame(&roster, &settings).commands.is_empty());
                settings.esp_opacity = f32::NAN;
                assert!(frame(&roster, &settings).commands.is_empty());
            }
        }

        #[test]
        fn survivor_identity_options_are_independent_and_use_the_actual_avatar() {
            let mut roster = roster("Survivors");
            let player = &mut Arc::make_mut(&mut roster.players)[0];
            player.user_id = Some(77190);
            player.display_name = "Alex Reid".into();
            crate::shared::avatar_cache::insert_test(crate::shared::frame::AvatarImage {
                key: 77190,
                width: 1,
                height: 1,
                pixels: Arc::from([20, 80, 90, 255]),
            });
            for avatar in [false, true] {
                for display_name in [false, true] {
                    let settings = ViolenceDistrictVisualSettings {
                        survivor_avatar: avatar,
                        survivor_display_name: display_name,
                        name: true,
                        esp_opacity: 50.0,
                        ..settings()
                    };
                    let rendered = frame(&roster, &settings);
                    assert_eq!(labels(&rendered, "Alex Reid"), usize::from(display_name));
                    assert_eq!(labels(&rendered, "Fixture"), 0);
                    assert_eq!(rendered.commands.iter().filter(|command| matches!(command,
                DrawCommand::AvatarCircle { image: Some(image), alpha: 128, .. } if image.key == 77190
            )).count(), usize::from(avatar));
                    assert_eq!(
                        rendered
                            .commands
                            .iter()
                            .filter(|command| matches!(
                                command,
                                DrawCommand::FilledRoundedRect {
                                    color: [8, 13, 16, 86],
                                    ..
                                }
                            ))
                            .count(),
                        usize::from(avatar || display_name)
                    );
                }
            }
        }

        #[test]
        fn survivor_arc_stays_small_without_glow_or_fake_health() {
            for height in [30.0, 200.0, 1_000.0] {
                let mut output = RenderFrame::default();
                let roster = roster("Survivors");
                let player = &roster.players[0];
                let settings = ViolenceDistrictVisualSettings {
                    health_bar: true,
                    player_distance: true,
                    ..settings()
                };
                let min = Vec2 { x: 100.0, y: 20.0 };
                let max = Vec2 {
                    x: 140.0,
                    y: 20.0 + height,
                };
                draw_survivor_reference(
                    &mut output,
                    player,
                    min,
                    max,
                    Some(0.0),
                    [85, 230, 234, 255],
                    &settings,
                );
                assert_eq!(
                    output
                        .commands
                        .iter()
                        .filter(|command| matches!(command, DrawCommand::Line { .. }))
                        .count(),
                    28
                );
                assert!(output.commands.iter().all(|command| match command {
                    DrawCommand::Line {
                        color,
                        thickness,
                        start,
                        end,
                    } => {
                        *color == [7, 13, 16, 190]
                            && *thickness < 4.0
                            && start.x >= max.x + 7.9
                            && end.x <= max.x + 32.0
                            && (end.y - (min.y + max.y) * 0.5).abs() <= 37.0
                    }
                    DrawCommand::TextLine { size, .. } => *size <= 14.0,
                    _ => false,
                }));
                assert_eq!(labels(&output, "7m"), 1);
            }
        }

        #[test]
        fn survivor_identity_truncates_and_stays_inside_the_viewport() {
            let mut roster = roster("Survivors");
            Arc::make_mut(&mut roster.players)[0].display_name = "界".repeat(100);
            let settings = ViolenceDistrictVisualSettings {
                name: true,
                survivor_display_name: true,
                ..settings()
            };
            let mut output = RenderFrame {
                width: 320,
                height: 240,
                ..Default::default()
            };
            __player_identity::draw(
                &mut output,
                &roster.players[0],
                ViolenceDistrictRole::Survivor,
                Vec2 { x: 310.0, y: 0.0 },
                Vec2 { x: 319.0, y: 150.0 },
                &settings,
                1_000,
            );
            assert!(output.commands.iter().any(|command| matches!(command,
        DrawCommand::FilledRoundedRect { min, max, .. } if min.x >= 4.0 && min.y >= 4.0 && max.x <= 316.0
    )));
            assert!(output.commands.iter().any(|command| matches!(command,
        DrawCommand::TextLine { segments, .. } if segments[0].text.ends_with('…') && segments[0].text.chars().count() < 16
    )));
        }

        #[test]
        fn killer_identity_is_one_compact_card_with_independent_avatar_name_and_distance() {
            let mut roster = roster("Killer");
            let player = &mut Arc::make_mut(&mut roster.players)[0];
            player.user_id = Some(77192);
            player.display_name = "Ghost".into();
            crate::shared::avatar_cache::insert_test(crate::shared::frame::AvatarImage {
                key: 77192,
                width: 1,
                height: 1,
                pixels: Arc::from([90, 30, 20, 255]),
            });
            for avatar in [false, true] {
                for display_name in [false, true] {
                    let settings = ViolenceDistrictVisualSettings {
                        killer_avatar: avatar,
                        killer_display_name: display_name,
                        health_bar: true,
                        name: true,
                        player_distance: true,
                        ..settings()
                    };
                    let rendered = frame(&roster, &settings);
                    assert_eq!(labels(&rendered, "Ghost"), usize::from(display_name));
                    assert_eq!(labels(&rendered, "Fixture"), 0);
                    assert_eq!(labels(&rendered, "60"), 0);
                    assert_eq!(labels(&rendered, "7m"), 1);
                    assert_eq!(
                rendered
                    .commands
                    .iter()
                    .filter(|command| matches!(command,
                        DrawCommand::AvatarCircle { image: Some(image), .. } if image.key == 77192
                    ))
                    .count(),
                usize::from(avatar)
            );
                    assert_eq!(
                        rendered
                            .commands
                            .iter()
                            .filter(|command| matches!(
                                command,
                                DrawCommand::FilledRoundedRect { .. }
                            ))
                            .count(),
                        1
                    );
                    assert!(rendered.commands.iter().all(|command| match command {
                        DrawCommand::FilledRoundedRect {
                            min, max, color, ..
                        } => min.x > 480.0 && max.y - min.y == 26.0 && *color == [8, 13, 16, 172],
                        DrawCommand::Line {
                            thickness, color, ..
                        } => *thickness == 1.0 && *color == [92, 103, 109, 130],
                        DrawCommand::AvatarCircle { .. } | DrawCommand::TextLine { .. } => true,
                        _ => false,
                    }));
                }
            }
            let hidden = ViolenceDistrictVisualSettings {
                health_bar: true,
                name: true,
                ..settings()
            };
            assert!(frame(&roster, &hidden).commands.is_empty());
        }

        #[test]
        fn killer_card_handles_missing_avatar_and_edge_placement_without_covering_the_body() {
            let roster = roster("Killer");
            let player = &roster.players[0];
            let mut settings = ViolenceDistrictVisualSettings {
                killer_avatar: true,
                player_distance: true,
                ..settings()
            };
            let pending = frame(&roster, &settings);
            assert_eq!(labels(&pending, "7m"), 1);
            assert!(
                !pending
                    .commands
                    .iter()
                    .any(|command| matches!(command, DrawCommand::AvatarCircle { .. }))
            );

            settings.killer_display_name = true;
            settings.name = true;
            for (min, max, expect_right) in [
                (
                    Vec2 { x: 100.0, y: 10.0 },
                    Vec2 { x: 200.0, y: 200.0 },
                    true,
                ),
                (
                    Vec2 { x: 700.0, y: 10.0 },
                    Vec2 { x: 799.0, y: 200.0 },
                    false,
                ),
            ] {
                let mut rendered = RenderFrame {
                    width: 800,
                    height: 500,
                    ..Default::default()
                };
                __player_identity::draw(
                    &mut rendered,
                    player,
                    ViolenceDistrictRole::Killer,
                    min,
                    max,
                    &settings,
                    1_000,
                );
                assert!(rendered.commands.iter().any(|command| matches!(command,
            DrawCommand::FilledRoundedRect { min: card_min, max: card_max, .. }
                if card_min.y >= 4.0 && card_max.x <= 796.0
                    && if expect_right { card_min.x >= max.x + 12.0 } else { card_max.x <= min.x - 12.0 }
        )));
            }
            let mut long_roster = roster.clone();
            Arc::make_mut(&mut long_roster.players)[0].display_name = "界".repeat(100);
            let rendered = frame(&long_roster, &settings);
            assert_eq!(labels(&rendered, "7m"), 1);
            assert!(rendered.commands.iter().any(|command| matches!(command,
                DrawCommand::TextLine { segments, .. } if segments[0].text.ends_with('…')
            )));
        }

        fn declutter_matrix() -> Mat4 {
            let mut matrix = Mat4::default();
            matrix.data[0] = 0.2;
            matrix.data[5] = 0.1;
            matrix.data[10] = 1.0;
            matrix.data[15] = 1.0;
            matrix
        }

        fn declutter_bounds() -> WindowBounds {
            WindowBounds {
                width: 800,
                height: 500,
                ..Default::default()
            }
        }

        fn declutter_player(
            team: &str,
            address: usize,
            distance: f32,
            x_offset: f32,
            life_state: PlayerLifeState,
        ) -> PlayerSnapshot {
            let mut player = roster("Survivors").players[0].clone();
            player.key = PlayerKey {
                player_address: address,
                generation: 1,
            };
            player.address = address;
            player.character_address = 1_000 + address;
            player.name = format!("Player {address}");
            player.display_name = player.name.clone();
            player.team_name = Some(team.to_string());
            player.distance = distance;
            player.life_state = life_state;
            player.state_updated_at_ms = 1_000;
            player.updated_at_ms = 1_000;
            player.sequence = 7;
            for position in player.parts.values_mut() {
                position.x += x_offset;
            }
            player
        }

        fn declutter_roster(players: Vec<PlayerSnapshot>) -> PlayerRosterSnapshot {
            PlayerRosterSnapshot {
                sequence: 7,
                updated_at_ms: 1_000,
                status: PlayerRosterStatus::Ready,
                players: Arc::from(players),
                ..Default::default()
            }
        }

        fn rect_markers(frame: &RenderFrame) -> Vec<(Vec2, [u8; 4])> {
            frame
                .commands
                .iter()
                .filter_map(|command| match command {
                    DrawCommand::Rect { min, color, .. } => Some((*min, *color)),
                    _ => None,
                })
                .collect()
        }

        fn projected_min_x(player: &PlayerSnapshot, matrix: Mat4, bounds: WindowBounds) -> f32 {
            crate::games::esp::projected_avatar_bounds(player, matrix, bounds)
                .expect("declutter fixture must project")
                .0
                .x
        }

        fn facing_lines(frame: &RenderFrame) -> usize {
            frame
                .commands
                .iter()
                .filter(|command| {
                    matches!(
                        command,
                        DrawCommand::Line {
                            color: [225, 230, 233, 155],
                            thickness: 1.0,
                            ..
                        }
                    )
                })
                .count()
        }

        #[test]
        fn player_markers_sort_by_role_then_distance_then_key() {
            let killer_tie_high =
                declutter_player("Killer", 13, 10.0, -0.6, PlayerLifeState::Alive);
            let killer_tie_low = declutter_player("Killer", 12, 10.0, -0.8, PlayerLifeState::Alive);
            let killer_far = declutter_player("Killer", 14, 20.0, -0.4, PlayerLifeState::Alive);
            let downed = declutter_player("Survivors", 15, 1.0, 0.0, PlayerLifeState::Downed);
            let survivor = declutter_player("Survivors", 16, 0.5, 0.2, PlayerLifeState::Alive);
            let unknown = declutter_player("Spectators", 17, 0.1, 0.4, PlayerLifeState::Alive);
            let expected = [
                &killer_tie_low,
                &killer_tie_high,
                &killer_far,
                &downed,
                &survivor,
                &unknown,
            ];
            let rendered = build_frame(
                &declutter_roster(vec![
                    unknown.clone(),
                    survivor.clone(),
                    downed.clone(),
                    killer_far.clone(),
                    killer_tie_high.clone(),
                    killer_tie_low.clone(),
                ]),
                declutter_matrix(),
                declutter_bounds(),
                &ViolenceDistrictVisualSettings {
                    box_enabled: true,
                    downed_indicator: true,
                    ..settings()
                },
                1_000,
            );
            let markers = rect_markers(&rendered);
            assert_eq!(markers.len(), expected.len());
            assert_eq!(
                markers.iter().map(|(_, color)| *color).collect::<Vec<_>>(),
                vec![
                    [230, 107, 97, 255],
                    [230, 107, 97, 255],
                    [230, 107, 97, 255],
                    [229, 172, 85, 255],
                    [85, 230, 234, 255],
                    [53, 215, 179, 255],
                ]
            );
            for ((min, _), player) in markers.iter().zip(expected) {
                assert_eq!(
                    min.x,
                    projected_min_x(player, declutter_matrix(), declutter_bounds())
                );
            }
        }

        #[test]
        fn player_marker_cap_keeps_the_nearest_sorted_eight() {
            let players = (0..12)
                .rev()
                .map(|index| {
                    declutter_player(
                        "Survivors",
                        100 + index,
                        index as f32 + 1.0,
                        index as f32 * 0.1,
                        PlayerLifeState::Alive,
                    )
                })
                .collect::<Vec<_>>();
            let rendered = build_frame(
                &declutter_roster(players),
                declutter_matrix(),
                declutter_bounds(),
                &ViolenceDistrictVisualSettings {
                    box_enabled: true,
                    ..settings()
                },
                1_000,
            );
            let markers = rect_markers(&rendered);
            assert_eq!(markers.len(), 8);
            for (index, (min, color)) in markers.iter().enumerate() {
                let expected = declutter_player(
                    "Survivors",
                    100 + index,
                    index as f32 + 1.0,
                    index as f32 * 0.1,
                    PlayerLifeState::Alive,
                );
                assert_eq!(*color, [85, 230, 234, 255]);
                assert_eq!(
                    min.x,
                    projected_min_x(&expected, declutter_matrix(), declutter_bounds())
                );
            }
        }

        #[test]
        fn player_labels_stop_after_the_five_highest_priority_markers() {
            let players = (0..7)
                .rev()
                .map(|index| {
                    let mut player = declutter_player(
                        "Survivors",
                        200 + index,
                        index as f32 + 1.0,
                        index as f32 * 0.1,
                        PlayerLifeState::Alive,
                    );
                    player.display_name = format!("S{index}");
                    player
                })
                .collect::<Vec<_>>();
            let rendered = build_frame(
                &declutter_roster(players),
                declutter_matrix(),
                declutter_bounds(),
                &ViolenceDistrictVisualSettings {
                    name: true,
                    survivor_display_name: true,
                    ..settings()
                },
                1_000,
            );
            for index in 0..5 {
                assert_eq!(labels(&rendered, &format!("S{index}")), 1);
            }
            for index in 5..7 {
                assert_eq!(labels(&rendered, &format!("S{index}")), 0);
            }
        }

        #[test]
        fn player_tracer_is_emitted_only_for_the_highest_priority_marker() {
            let players = (0..10)
                .rev()
                .map(|index| {
                    declutter_player(
                        "Survivors",
                        300 + index,
                        index as f32 + 1.0,
                        index as f32 * 0.1,
                        PlayerLifeState::Alive,
                    )
                })
                .collect::<Vec<_>>();
            let rendered = build_frame(
                &declutter_roster(players),
                declutter_matrix(),
                declutter_bounds(),
                &ViolenceDistrictVisualSettings {
                    tracer: true,
                    ..settings()
                },
                1_000,
            );
            let tracers = rendered
                .commands
                .iter()
                .filter(|command| {
                    matches!(
                        command,
                        DrawCommand::Line {
                            start: Vec2 { x: 400.0, y: 500.0 },
                            ..
                        }
                    )
                })
                .count();
            assert_eq!(tracers, 1);
        }

        #[test]
        fn rejected_players_do_not_consume_marker_label_or_tracer_slots() {
            for rejected in 0..4 {
                let mut players = (0..10)
                    .map(|index| {
                        let mut player = declutter_player(
                            "Killer",
                            500 + index,
                            1.0,
                            0.0,
                            PlayerLifeState::Alive,
                        );
                        match rejected {
                            1 => player
                                .parts
                                .values_mut()
                                .for_each(|position| position.x = 100.0),
                            2 => player.sequence = 6,
                            3 => player.distance = 50_000.0,
                            _ => {}
                        }
                        player
                    })
                    .collect::<Vec<_>>();
                let mut survivor =
                    declutter_player("Survivors", 600, 20.0, 0.0, PlayerLifeState::Alive);
                survivor.display_name = "Visible survivor".into();
                players.push(survivor);
                let rendered = build_frame(
                    &declutter_roster(players),
                    declutter_matrix(),
                    declutter_bounds(),
                    &ViolenceDistrictVisualSettings {
                        killer_esp: rejected != 0,
                        name: true,
                        box_enabled: true,
                        box_mode: ViolenceDistrictBoxMode::Full,
                        survivor_display_name: true,
                        tracer: true,
                        ..settings()
                    },
                    1_000,
                );
                assert_eq!(rect_markers(&rendered).len(), 1, "case {rejected}");
                assert_eq!(labels(&rendered, "Visible survivor"), 1, "case {rejected}");
                let tracers = rendered
                    .commands
                    .iter()
                    .filter(|command| {
                        matches!(
                            command,
                            DrawCommand::Line {
                                start: Vec2 { x: 400.0, y: 500.0 },
                                ..
                            }
                        )
                    })
                    .count();
                assert_eq!(tracers, 1, "case {rejected}");
            }
        }

        #[test]
        fn injured_health_is_yellow_and_downed_indicator_does_not_need_name_or_role() {
            let mut roster = roster("Survivors");
            assert_eq!(health_color(&roster.players[0], 1_000), [242, 196, 94, 255]);
            Arc::make_mut(&mut roster.players)[0].health = 100.0;
            assert_eq!(health_color(&roster.players[0], 1_000), [53, 215, 179, 255]);
            let player = &mut Arc::make_mut(&mut roster.players)[0];
            player.life_state = PlayerLifeState::Downed;
            player.state_updated_at_ms = 1_000;
            assert_eq!(health_color(&roster.players[0], 1_000), [230, 107, 97, 255]);
            let mut settings = settings();
            settings.downed_indicator = true;
            assert!(labels(&frame(&roster, &settings), "Downed") > 0);
            Arc::make_mut(&mut roster.players)[0].state_updated_at_ms = 499;
            assert_eq!(labels(&frame(&roster, &settings), "Downed"), 0);
            Arc::make_mut(&mut roster.players)[0].state_updated_at_ms = 1_001;
            assert_eq!(labels(&frame(&roster, &settings), "Downed"), 0);
            Arc::make_mut(&mut roster.players)[0].state_updated_at_ms = 1_000;
            settings.downed_indicator = false;
            assert_eq!(labels(&frame(&roster, &settings), "Downed"), 0);
        }

        #[test]
        fn facing_indicator_is_emitted_for_only_one_sorted_killer() {
            let mut near = declutter_player("Killer", 400, 10.0, 0.0, PlayerLifeState::Alive);
            let mut far = declutter_player("Killer", 401, 20.0, 0.4, PlayerLifeState::Alive);
            let mut rotation = Mat3::default();
            rotation.data[2] = -1.0;
            near.part_rotations
                .insert("HumanoidRootPart".to_string(), rotation);
            far.part_rotations
                .insert("HumanoidRootPart".to_string(), rotation);
            let settings = ViolenceDistrictVisualSettings {
                facing_direction: true,
                ..settings()
            };
            let one = build_frame(
                &declutter_roster(vec![near.clone()]),
                declutter_matrix(),
                declutter_bounds(),
                &settings,
                1_000,
            );
            let two = build_frame(
                &declutter_roster(vec![far, near]),
                declutter_matrix(),
                declutter_bounds(),
                &settings,
                1_000,
            );
            let one_lines = facing_lines(&one);
            assert!(one_lines > 0);
            assert_eq!(facing_lines(&two), one_lines);
        }
    }

    const __player_max_age_ms: u64 = 1_000;
    const __player_state_max_age_ms: u64 = 500;
    const __max_player_markers: usize = 8;
    const __max_player_labels: usize = 5;
    const __health_color: [u8; 4] = [53, 215, 179, 255];
    const __survivor_arc_start: f32 = -1.134_464;
    const __survivor_arc_end: f32 = 1.134_464;
    const __survivor_arc_segments: usize = 28;
    const __stud_meters: f32 = 0.28;
    const __r6_skeleton: &[&str] = &[
        "Head",
        "Torso",
        "Left Arm",
        "Right Arm",
        "Left Leg",
        "Right Leg",
    ];
    const __r15_skeleton: &[&str] = &[
        "Head",
        "UpperTorso",
        "LowerTorso",
        "LeftUpperArm",
        "LeftLowerArm",
        "LeftHand",
        "RightUpperArm",
        "RightLowerArm",
        "RightHand",
        "LeftUpperLeg",
        "LeftLowerLeg",
        "LeftFoot",
        "RightUpperLeg",
        "RightLowerLeg",
        "RightFoot",
    ];

    pub(super) fn build_frame(
        roster: &PlayerRosterSnapshot,
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &ViolenceDistrictVisualSettings,
        now_ms: u64,
        tracer_color: Option<[u8; 4]>,
    ) -> RenderFrame {
        let mut frame = RenderFrame {
            width: bounds.width,
            height: bounds.height,
            ..Default::default()
        };
        let alpha = (settings.esp_opacity / 100.0).clamp(0.0, 1.0);
        if !settings.esp || !alpha.is_finite() || alpha <= 0.0 || !roster_is_fresh(roster, now_ms) {
            return frame;
        }

        let frustum = Frustum::new(matrix);
        let mut players = roster
            .players
            .iter()
            .filter(|player| frustum.intersects_player(player))
            .collect::<Vec<_>>();

        players.sort_by(|left, right| {
            player_priority(left, now_ms)
                .cmp(&player_priority(right, now_ms))
                .then_with(|| left.distance.total_cmp(&right.distance))
                .then_with(|| {
                    (left.key.player_address, left.key.generation)
                        .cmp(&(right.key.player_address, right.key.generation))
                })
        });
        let mut facing_drawn = false;
        let mut rendered = 0;

        for player in players {
            if rendered == __max_player_markers {
                break;
            }
            let fade = distance_opacity(
                player.distance,
                player_limit(settings),
                settings.fade_by_distance,
            );
            if fade <= 0.0 {
                continue;
            }
            let start = frame.commands.len();
            let draw_facing = settings.facing_direction
                && !facing_drawn
                && detect_player_role(player) == ViolenceDistrictRole::Killer;

            let drawn = draw_player(
                &mut frame,
                player,
                roster,
                matrix,
                bounds,
                settings,
                settings.tracer && rendered == 0,
                draw_facing,
                rendered < __max_player_labels,
                tracer_color,
                now_ms,
            );
            rendered += usize::from(drawn);
            facing_drawn |= draw_facing;
            fade_commands(&mut frame.commands[start..], fade * alpha);
        }
        frame
    }

    fn draw_player(
        frame: &mut RenderFrame,
        player: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &ViolenceDistrictVisualSettings,
        draw_tracer: bool,
        draw_facing: bool,
        draw_label: bool,
        tracer_color: Option<[u8; 4]>,
        now_ms: u64,
    ) -> bool {
        if player.key.player_address == 0
            || player.character_address == 0
            || player.sequence != roster.sequence
            || player.updated_at_ms != roster.updated_at_ms
            || !player.distance.is_finite()
            || player.distance < 0.0
            || player.distance > settings.player_max_distance
        {
            return false;
        }

        let detected_role = detect_player_role(player);
        let (color, enabled) = match detected_role {
            ViolenceDistrictRole::Survivor => {
                let color = if settings.downed_indicator
                    && current_life_state(player, now_ms) == Some(PlayerLifeState::Downed)
                {
                    parse_color(&settings.downed_survivor_color)
                } else {
                    parse_color(&settings.survivor_color)
                };
                (color, settings.survivor_esp)
            }
            ViolenceDistrictRole::Killer => {
                (parse_color(&settings.killer_color), settings.killer_esp)
            }
            ViolenceDistrictRole::Unknown => {
                (__health_color, settings.survivor_esp || settings.killer_esp)
            }
        };
        if !enabled {
            return false;
        }
        if detected_role == ViolenceDistrictRole::Killer && draw_facing {
            __facing_direction::draw(frame, player, matrix, bounds);
        }

        let Some((min, max)) = projected_avatar_bounds(player, matrix, bounds) else {
            return false;
        };
        if max.x < 0.0 || max.y < 0.0 || min.x > bounds.width as f32 || min.y > bounds.height as f32
        {
            return false;
        }
        let health = (settings.health_bar
            && player.health.is_finite()
            && player.max_health.is_finite()
            && player.health >= 0.0
            && player.max_health > 0.0
            && player.health <= player.max_health)
            .then_some(player.health);
        let health_color = health_color(player, now_ms);
        let detailed = settings.esp_preset == crate::settings::ViolenceDistrictEspPreset::Detailed;
        if detailed && detected_role == ViolenceDistrictRole::Survivor {
            draw_survivor_reference(frame, player, min, max, health, health_color, settings);
        } else if detailed && detected_role == ViolenceDistrictRole::Unknown && health.is_some() {
            draw_health_bar(
                &mut frame.commands,
                min,
                max,
                player.health,
                player.max_health,
                health_color,
            );
        }
        if settings.skeleton && has_complete_skeleton(player) {
            draw_skeleton_with_thickness(
                &mut frame.commands,
                player,
                matrix,
                bounds,
                color,
                settings.skeleton_thickness,
            );
        }
        if draw_tracer {
            frame.commands.push(DrawCommand::Line {
                start: Vec2 {
                    x: bounds.width as f32 * 0.5,
                    y: bounds.height as f32,
                },
                end: Vec2 {
                    x: (min.x + max.x) * 0.5,
                    y: max.y,
                },
                color: tracer_color.unwrap_or(color),
                thickness: settings.tracer_thickness,
            });
        }
        if settings.box_enabled {
            match settings.box_mode {
                ViolenceDistrictBoxMode::Full => frame.commands.push(DrawCommand::Rect {
                    min,
                    max,
                    color,
                    thickness: settings.box_thickness,
                }),
                ViolenceDistrictBoxMode::Corner => {
                    draw_corner_box(&mut frame.commands, min, max, color, settings.box_thickness)
                }
            }
        }
        if detailed && draw_label {
            draw_labels(
                frame,
                player,
                detected_role,
                min,
                max,
                health,
                health_color,
                settings,
                now_ms,
            );
        }
        true
    }

    fn player_priority(player: &PlayerSnapshot, now_ms: u64) -> u8 {
        match detect_player_role(player) {
            ViolenceDistrictRole::Killer => 0,
            ViolenceDistrictRole::Survivor
                if current_life_state(player, now_ms) == Some(PlayerLifeState::Downed) =>
            {
                1
            }
            ViolenceDistrictRole::Survivor => 2,
            ViolenceDistrictRole::Unknown => 3,
        }
    }

    fn draw_survivor_reference(
        frame: &mut RenderFrame,
        player: &PlayerSnapshot,
        min: Vec2,
        max: Vec2,
        health: Option<f32>,
        color: [u8; 4],
        settings: &ViolenceDistrictVisualSettings,
    ) {
        let avatar_height = (max.y - min.y).max(1.0);
        let radius = (avatar_height * 0.13).clamp(18.0, 40.0);
        let center = Vec2 {
            x: max.x + 8.0 - __survivor_arc_start.cos() * radius,
            y: (min.y + max.y) * 0.5,
        };
        let ratio = health
            .map(|health| (health / player.max_health).clamp(0.0, 1.0))
            .unwrap_or(0.0);

        if settings.health_bar && health.is_some() {
            let thickness = 2.25;

            draw_survivor_arc(
                &mut frame.commands,
                center,
                radius,
                __survivor_arc_start,
                __survivor_arc_end,
                [7, 13, 16, 190],
                thickness + 1.5,
            );
            if ratio > 0.0 {
                let start =
                    __survivor_arc_end - (__survivor_arc_end - __survivor_arc_start) * ratio;
                draw_survivor_arc(
                    &mut frame.commands,
                    center,
                    radius,
                    start,
                    __survivor_arc_end,
                    color,
                    thickness,
                );
            }
        }
        if settings.player_distance {
            let text_size = (avatar_height * 0.045).clamp(11.0, 14.0) * (settings.text_size / 14.0);
            let arc_bottom = center.y + __survivor_arc_end.sin() * radius;
            let text_color = [225, 234, 236, 255];

            push_text_with_outline(
                &mut frame.commands,
                Vec2 {
                    x: center.x + radius * 0.7,
                    y: if health.is_some() {
                        arc_bottom + 5.0 + text_size
                    } else {
                        center.y + text_size * 0.5
                    },
                },
                format!("{:.0}m", player.distance * __stud_meters),
                text_color,
                true,
                text_size,
                settings.text_outline,
            );
        }
    }

    fn draw_survivor_arc(
        commands: &mut Vec<DrawCommand>,
        center: Vec2,
        radius: f32,
        start: f32,
        end: f32,
        color: [u8; 4],
        thickness: f32,
    ) {
        let segments = ((__survivor_arc_segments as f32 * (end - start)
            / (__survivor_arc_end - __survivor_arc_start))
            .ceil() as usize)
            .max(1);

        for index in 0..segments {
            let from = start + (end - start) * index as f32 / segments as f32;
            let to = start + (end - start) * (index + 1) as f32 / segments as f32;

            commands.push(DrawCommand::Line {
                start: Vec2 {
                    x: center.x + from.cos() * radius,
                    y: center.y + from.sin() * radius,
                },
                end: Vec2 {
                    x: center.x + to.cos() * radius,
                    y: center.y + to.sin() * radius,
                },
                color,
                thickness,
            });
        }
    }

    fn draw_labels(
        frame: &mut RenderFrame,
        player: &PlayerSnapshot,
        role: ViolenceDistrictRole,
        min: Vec2,
        max: Vec2,
        health: Option<f32>,
        health_color: [u8; 4],
        settings: &ViolenceDistrictVisualSettings,
        now_ms: u64,
    ) {
        let known_role = role != ViolenceDistrictRole::Unknown;
        if known_role {
            __player_identity::draw(frame, player, role, min, max, settings, now_ms);
            if !settings.role
                && !settings.equipped_item
                && !settings.item_readiness
                && !settings.downed_indicator
            {
                return;
            }
        }
        let text_color = [245, 245, 245, 255];
        draw_player_pills(
            frame,
            min,
            max,
            PlayerPillLabels {
                health: if known_role { None } else { health },
                health_color,
                identity: (settings.name && !known_role)
                    .then(|| player.name.trim())
                    .filter(|name| !name.is_empty())
                    .map(str::to_string),
                user_id: player.user_id,
                distance_studs: (settings.player_distance && !known_role)
                    .then_some(player.distance),
                detail: player_detail(player, role, settings, now_ms),
                text_color,
                text_size: Some(settings.text_size),
                text_outline: settings.text_outline,
            },
        );
    }

    pub(super) fn item_label(player: &PlayerSnapshot, now_ms: u64) -> String {
        if player.key.player_address == 0
            || player.key.generation == 0
            || player.character_address == 0
            || player.state_updated_at_ms == 0
            || player.state_updated_at_ms > now_ms
            || now_ms - player.state_updated_at_ms > __player_state_max_age_ms
        {
            return "Item unknown".into();
        }
        player
            .equipped_tool
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty() && !name.chars().any(char::is_control))
            .map(|name| {
                let mut label: String = name.chars().take(32).collect();
                if name.chars().count() > 32 {
                    label.push('…');
                }
                label
            })
            .unwrap_or_else(|| "Item unknown".into())
    }

    fn player_detail(
        player: &PlayerSnapshot,
        role: ViolenceDistrictRole,
        settings: &ViolenceDistrictVisualSettings,
        now_ms: u64,
    ) -> Option<String> {
        let role = settings.role.then_some(match role {
            ViolenceDistrictRole::Survivor => "Survivor",
            ViolenceDistrictRole::Killer => "Killer",
            ViolenceDistrictRole::Unknown => "Player",
        });
        let item = settings.equipped_item.then(|| item_label(player, now_ms));
        let mut detail = match (role, item) {
            (Some(role), Some(item)) => Some(format!("{role} · {item}")),
            (Some(role), None) => Some(role.into()),
            (None, item) => item,
        };
        if settings.item_readiness {
            let readiness = super::__item_readiness::label(player, now_ms);
            if let Some(detail) = detail.as_mut() {
                detail.push_str(" · ");
                detail.push_str(&readiness);
            } else {
                detail = Some(readiness);
            }
        }
        if settings.downed_indicator {
            if let Some(status) = status_label(player, now_ms) {
                if let Some(detail) = detail.as_mut() {
                    detail.push_str(" · ");
                    detail.push_str(&status);
                } else {
                    detail = Some(status);
                }
            }
        }
        detail
    }

    pub(super) fn hook_count(player: &PlayerSnapshot, now_ms: u64) -> Option<u32> {
        (player.character_address != 0
            && detect_player_role(player) == ViolenceDistrictRole::Survivor
            && player.state_updated_at_ms != 0
            && player.state_updated_at_ms <= now_ms
            && now_ms - player.state_updated_at_ms <= 500)
            .then_some(player.control.hook_count)
            .flatten()
    }

    pub(super) fn status_label(player: &PlayerSnapshot, now_ms: u64) -> Option<String> {
        let state = match current_life_state(player, now_ms)? {
            PlayerLifeState::Hooked => Some("Hooked"),
            PlayerLifeState::Carried => Some("Carried"),
            PlayerLifeState::Downed => Some("Downed"),
            _ => None,
        };
        match (state, hook_count(player, now_ms)) {
            (Some(state), Some(count)) => Some(format!("{state} · Hooks {count}")),
            (Some(state), None) => Some(state.into()),
            (None, Some(count)) => Some(format!("Hooks {count}")),
            (None, None) => None,
        }
    }

    pub(super) fn current_life_state(
        player: &PlayerSnapshot,
        now_ms: u64,
    ) -> Option<PlayerLifeState> {
        if player.key.player_address == 0
            || player.key.generation == 0
            || player.character_address == 0
            || detect_player_role(player) != ViolenceDistrictRole::Survivor
            || player.state_updated_at_ms == 0
            || player.state_updated_at_ms > now_ms
            || now_ms - player.state_updated_at_ms > __player_state_max_age_ms
        {
            return None;
        }
        Some(player.life_state)
    }

    fn has_complete_skeleton(player: &PlayerSnapshot) -> bool {
        let r6_complete = __r6_skeleton
            .iter()
            .all(|part| player.parts.contains_key(*part));
        let r15_complete = __r15_skeleton
            .iter()
            .all(|part| player.parts.contains_key(*part));
        let r6_exclusive = __r15_skeleton
            .iter()
            .filter(|part| **part != "Head")
            .all(|part| !player.parts.contains_key(*part));
        let r15_exclusive = __r6_skeleton
            .iter()
            .filter(|part| **part != "Head")
            .all(|part| !player.parts.contains_key(*part));

        (r6_complete && r6_exclusive) || (r15_complete && r15_exclusive)
    }

    pub(super) fn roster_is_fresh(roster: &PlayerRosterSnapshot, now_ms: u64) -> bool {
        roster.status == PlayerRosterStatus::Ready
            && roster.sequence != 0
            && roster.updated_at_ms != 0
            && roster.updated_at_ms <= now_ms
            && now_ms - roster.updated_at_ms <= __player_max_age_ms
    }

    pub(super) fn health_color(player: &PlayerSnapshot, now_ms: u64) -> [u8; 4] {
        if current_life_state(player, now_ms) == Some(PlayerLifeState::Downed) {
            [230, 107, 97, 255]
        } else if player.health.is_finite()
            && player.max_health.is_finite()
            && player.health >= 0.0
            && player.health < player.max_health
        {
            [242, 196, 94, 255]
        } else {
            __health_color
        }
    }
}
