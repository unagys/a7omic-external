mod esp_labels {
    use super::esp_presets::{Marker, Subject, View};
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
            let fade = visibility::distance_opacity(marker.distance, limit, settings.fade_by_distance);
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
            let x = marker
                .anchor
                .x
                .clamp(length * 0.5 + 4.0, (width as f32 - length * 0.5 - 4.0).max(length * 0.5 + 4.0));
            let y = marker.anchor.y.clamp(4.0, (height as f32 - size - 12.0).max(4.0));
            let rect = [x - length * 0.5 - 4.0, y - 3.0, x + length * 0.5 + 4.0, y + size + 10.0];
            if occupied
                .iter()
                .any(|other| {
                    rect[0] < other[2] && rect[2] > other[0] && rect[1] < other[3] && rect[3] > other[1]
                })
            {
                continue;
            }
            occupied.push(rect);
            let icon_center = Vec2 { x: x - length * 0.5 + 6.0, y: y + size * 0.5 };
            let avatar = match marker.source {

                Subject::Player(player) if detail => {

                    let enabled =
                        if player_role::detect_player_role(player) == player_role::ViolenceDistrictRole::Killer {
                            settings.killer_avatar
                        } else {
                            settings.survivor_avatar
                        };
                    enabled.then(|| crate::shared::avatar_cache::cached_image(player.user_id)).flatten()

                }
                _ => None,

            };
            let mesh = match marker.source {

                Subject::Player(player)
                    if player_role::detect_player_role(player) == player_role::ViolenceDistrictRole::Killer =>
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
                commands.push(DrawCommand::FilledMesh { points: mesh.points, indices: mesh.indices, color });
            }
            if !text.is_empty() {
                push_text_with_outline(
                    &mut commands,
                    Vec2 { x: icon_center.x + 13.0, y: y + size },
                    text,
                    color,
                    false,
                    size,
                    settings.text_outline,
                );
            }
            if let Some(value) = value.filter(|value| value.is_finite() && (0.0..=1.0).contains(value)) {

                let start = Vec2 { x: x - length * 0.5, y: y + size + 5.0 };
                commands.push(DrawCommand::Line {
                    start,
                    end: Vec2 { x: start.x + length, y: start.y },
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
                    end: Vec2 { x: start.x + length * value, y: start.y },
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

                let killer = player_role::detect_player_role(player) == player_role::ViolenceDistrictRole::Killer;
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
                    text.push_str(&super::item_readiness::label(player, now_ms));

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
                (text, parse_color(color), value, settings.player_distance, visibility::player_limit(settings))

            }
            Subject::World(entity) => {

                let (name, color) = world_overlay::style(entity, settings).unwrap_or(("", "#FFFFFF"));
                let mut text = if detail { name.to_string() } else { String::new() };
                if detail && entity.kind == WorldEntityKind::Generator {
                    text = world_overlay::generator_name(entity);
                }
                if detail && entity.kind == WorldEntityKind::Pallet && entity.pallet_state == Some(PalletState::Dropped)
                {
                    text = "Dropped".to_string();
                }
                let value = (detail && settings.generator_progress && entity.kind == WorldEntityKind::Generator)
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
                (text, parse_color(color), value, settings.world_distance, settings.distance_culling)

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

mod esp_presets {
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

            self.opacity(Target::Player(player.key), player.distance, urgent(player, settings, now_ms))

        }

        pub fn world_opacity(self, entity: &WorldEntitySnapshot) -> f32 {

            self.opacity(Target::World(entity.key), entity.distance, false)

        }
    }

    pub(super) fn urgent(player: &PlayerSnapshot, settings: &ViolenceDistrictVisualSettings, now_ms: u64) -> bool {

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

        let mut view = View { preset: settings.esp_preset, focus: None };
        let mut markers = Vec::new();
        if settings.esp_preset == ViolenceDistrictEspPreset::Detailed {
            return (view, markers);
        }
        let bounds = source.bounds;
        if settings.esp && player_esp::roster_is_fresh(&source.roster, now_ms) {
            for player in source.roster.players.iter() {

                if source.local_player.as_deref().is_some_and(|local| local.key == player.key)
                    || player.key.player_address == 0
                    || player.key.generation == 0
                    || player.character_address == 0
                    || player.sequence != source.roster.sequence
                    || player.updated_at_ms != source.roster.updated_at_ms
                    || visibility::distance_opacity(
                        player.distance,
                        visibility::player_limit(settings),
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
                let Some((min, max)) = projected_avatar_bounds(player, source.view_projection, bounds) else {
                    continue;
                };
                let center = Vec2 { x: (min.x + max.x) * 0.5, y: (min.y + max.y) * 0.5 };
                if !on_screen(center, bounds.width, bounds.height) {
                    continue;
                }
                markers.push(Marker {
                    target: Target::Player(player.key),
                    anchor: Vec2 { x: center.x, y: min.y - 20.0 },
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
                    || visibility::distance_opacity(
                        entity.distance,
                        settings.distance_culling,
                        settings.fade_by_distance,
                    ) <= 0.0
                {
                    continue;
                }
                let Some(center) =
                    world_to_screen(entity.position, source.view_projection, bounds.width as f32, bounds.height as f32)
                else {
                    continue;
                };
                if !on_screen(center, bounds.width, bounds.height) {
                    continue;
                }
                let anchor = world_overlay::compact_anchor(entity, source.view_projection, bounds).unwrap_or(center);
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

            let center = Vec2 { x: bounds.width as f32 * 0.5, y: bounds.height as f32 * 0.5 };
            let radius = bounds.width.min(bounds.height) as f32 * 0.12;
            view.focus = markers
                .iter()
                .filter_map(|marker| {

                    let distance = (marker.center.x - center.x).powi(2) + (marker.center.y - center.y).powi(2);
                    (distance <= radius * radius).then_some((distance, key(marker.target), marker.target))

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
    #[path = "../../../../../tests/unit/games/violence_district/visuals/player_esp.services/esp_presets/inline_tests.rs"]
    mod tests;
}

mod player_esp {
    use crate::games::esp::{Frustum, projected_avatar_bounds};
    use crate::process::WindowBounds;
    use crate::services::players::{PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot};
    use crate::settings::{ViolenceDistrictBoxMode, ViolenceDistrictVisualSettings};
    use crate::shared::frame::{DrawCommand, RenderFrame};
    use crate::shared::render::{
        PlayerPillLabels, draw_corner_box, draw_health_bar, draw_player_pills, draw_skeleton_with_thickness,
        parse_color, push_text_with_outline,
    };
    use crate::shared::shared_math::{Mat4, Vec2};

    use super::visibility::{distance_opacity, fade_commands, player_limit};
    use super::player_role::{ViolenceDistrictRole, detect_player_role};

    mod facing_direction {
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
        #[path = "../../../../../../tests/unit/games/violence_district/visuals/player_esp.services/player_esp/facing_direction/inline___facing_direction_tests.rs"]
        mod facing_direction_tests;

        pub(super) fn draw(frame: &mut RenderFrame, player: &PlayerSnapshot, matrix: Mat4, bounds: WindowBounds) {

            if bounds.width == 0 || bounds.height == 0 || !matrix.data.into_iter().all(f32::is_finite) {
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
            if ![root.x, root.y, root.z].into_iter().chain(rotation.data).all(f32::is_finite) {
                return;
            }
            let forward_length = (rotation.data[2] * rotation.data[2] + rotation.data[8] * rotation.data[8]).sqrt();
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
            let apex = Vec3 { x: root.x, y: ground_y, z: root.z };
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
                draw_dashed_world_line(&mut frame.commands, start, end, matrix, bounds, [225, 230, 233, 155]);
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
                if ![position.y, size.x, size.y, size.z].into_iter().all(f32::is_finite)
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

            let delta = Vec3 { x: end.x - start.x, y: end.y - start.y, z: end.z - start.z };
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
                    commands.push(DrawCommand::Line { start: from, end: to, color, thickness: __facing_thickness });
                }
                offset += __facing_dash + __facing_gap;

            }

        }
    }
    mod player_identity {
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
            let avatar = show_avatar.then(|| avatar_cache::cached_image(player.user_id)).flatten();
            let downed = settings.downed_indicator
                && super::current_life_state(player, now_ms) == Some(crate::services::players::PlayerLifeState::Downed);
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
            let distance =
                (killer && settings.player_distance).then(|| format!("{:.0}m", player.distance * super::__stud_meters));
            if avatar.is_none() && name.is_empty() && distance.is_none() {
                return;
            }
            if ![min.x, min.y, max.x, max.y, settings.text_size].into_iter().all(f32::is_finite) {
                return;
            }
            let font_size = settings.text_size.clamp(10.0, 24.0);
            let icon_size = font_size + 6.0;
            let height = icon_size + 6.0;
            let gap = if avatar.is_some() && !name.is_empty() { 6.0 } else { 0.0 };
            let icon_width = if avatar.is_some() { icon_size } else { 0.0 };
            let max_width = (if killer { 260.0_f32 } else { 220.0 }).min(frame.width as f32 - 8.0);
            let distance_width = distance.as_ref().map_or(0.0, |text| text.len() as f32 * font_size * 0.64);
            let distance_gap = if distance.is_some() && (avatar.is_some() || !name.is_empty()) {
                16.0
            } else {
                0.0
            };
            let mut label = String::new();
            let mut text_width = 0.0;
            let available = (max_width - icon_width - gap - distance_width - distance_gap - 16.0).max(0.0);
            if (!name.is_empty() && available < font_size) || max_width < icon_width + distance_width + 16.0 {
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
            let beside = killer && (max.x + 12.0 + width <= frame.width as f32 - 4.0 || min.x - 12.0 - width >= 4.0);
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
                max: Vec2 { x: left + width, y: top + height },
                radius: height * 0.5,
                color: [8, 13, 16, 172],
            });
            if let Some(image) = avatar {
                frame.commands.push(DrawCommand::AvatarCircle {
                    center: Vec2 { x: left + 8.0 + icon_size * 0.5, y: top + height * 0.5 },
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
                        start: Vec2 { x: divider_x, y: top + 7.0 },
                        end: Vec2 { x: divider_x, y: top + height - 7.0 },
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
    #[path = "../../../../../tests/unit/games/violence_district/visuals/player_esp.services/player_esp/inline___player_esp_tests.rs"]
    mod player_esp_tests;

    const __player_max_age_ms: u64 = 1_000;
    const __player_state_max_age_ms: u64 = 500;
    const __max_player_markers: usize = 8;
    const __max_player_labels: usize = 5;
    const __health_color: [u8; 4] = [53, 215, 179, 255];
    const __survivor_arc_start: f32 = -1.134_464;
    const __survivor_arc_end: f32 = 1.134_464;
    const __survivor_arc_segments: usize = 28;
    const __stud_meters: f32 = 0.28;
    const __r6_skeleton: &[&str] = &["Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg"];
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
        let mut players = roster.players.iter().filter(|player| frustum.intersects_player(player)).collect::<Vec<_>>();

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
            let fade = distance_opacity(player.distance, player_limit(settings), settings.fade_by_distance);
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
            facing_direction::draw(frame, player, matrix, bounds);
        }

        let Some((min, max)) = projected_avatar_bounds(player, matrix, bounds) else {
            return false;
        };
        if max.x < 0.0 || max.y < 0.0 || min.x > bounds.width as f32 || min.y > bounds.height as f32 {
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
            draw_health_bar(&mut frame.commands, min, max, player.health, player.max_health, health_color);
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
                start: Vec2 { x: bounds.width as f32 * 0.5, y: bounds.height as f32 },
                end: Vec2 { x: (min.x + max.x) * 0.5, y: max.y },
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
            draw_labels(frame, player, detected_role, min, max, health, health_color, settings, now_ms);
        }
        true

    }

    fn player_priority(player: &PlayerSnapshot, now_ms: u64) -> u8 {

        match detect_player_role(player) {

            ViolenceDistrictRole::Killer => 0,
            ViolenceDistrictRole::Survivor if current_life_state(player, now_ms) == Some(PlayerLifeState::Downed) => {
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
        let ratio = health.map(|health| (health / player.max_health).clamp(0.0, 1.0)).unwrap_or(0.0);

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

                let start = __survivor_arc_end - (__survivor_arc_end - __survivor_arc_start) * ratio;
                draw_survivor_arc(&mut frame.commands, center, radius, start, __survivor_arc_end, color, thickness);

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

        let segments = ((__survivor_arc_segments as f32 * (end - start) / (__survivor_arc_end - __survivor_arc_start))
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

            player_identity::draw(frame, player, role, min, max, settings, now_ms);
            if !settings.role && !settings.equipped_item && !settings.item_readiness && !settings.downed_indicator {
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
                distance_studs: (settings.player_distance && !known_role).then_some(player.distance),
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

            let readiness = super::item_readiness::label(player, now_ms);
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

    pub(super) fn current_life_state(player: &PlayerSnapshot, now_ms: u64) -> Option<PlayerLifeState> {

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

        let r6_complete = __r6_skeleton.iter().all(|part| player.parts.contains_key(*part));
        let r15_complete = __r15_skeleton.iter().all(|part| player.parts.contains_key(*part));
        let r6_exclusive =
            __r15_skeleton.iter().filter(|part| **part != "Head").all(|part| !player.parts.contains_key(*part));
        let r15_exclusive =
            __r6_skeleton.iter().filter(|part| **part != "Head").all(|part| !player.parts.contains_key(*part));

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
