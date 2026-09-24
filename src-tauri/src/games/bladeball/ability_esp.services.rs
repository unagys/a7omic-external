#![allow(non_upper_case_globals)]

mod icon_cache {

    use std::collections::HashMap;

    use crate::shared::frame::AvatarImage;

    const __image_size: u32 = 96;

    #[cfg(not(test))]
    mod runtime {
        use std::collections::{HashMap, HashSet};
        use std::fs;
        use std::path::PathBuf;
        use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
        use std::sync::{Arc, LazyLock};
        use std::thread;
        use std::time::Duration;

        use super::{__image_size, ability_asset_url, ability_key, image_key};
        use crate::shared::frame::AvatarImage;
        use image::imageops::FilterType;
        use parking_lot::RwLock;

        pub(super) static __cache: LazyLock<ArtCache> = LazyLock::new(ArtCache::spawn);

        #[derive(Clone)]
        enum ArtKind {
            Ability(String),
        }

        #[derive(Clone)]
        struct ArtRequest {
            key: u64,
            kind: ArtKind,
        }

        #[derive(Default)]
        struct ArtState {
            images: RwLock<HashMap<u64, AvatarImage>>,
            misses: RwLock<HashSet<u64>>,
            pending: RwLock<HashSet<u64>>,
            ability_sources: RwLock<HashMap<String, String>>,
        }

        pub(super) struct ArtCache {
            state: Arc<ArtState>,
            sender: SyncSender<ArtRequest>,
        }

        impl ArtCache {
            fn spawn() -> Self {
                let state = Arc::new(ArtState::default());
                let (sender, receiver) = sync_channel(32);
                let worker_state = Arc::clone(&state);
                let _ = thread::Builder::new()
                    .name("a7omic-esp-art".to_string())
                    .spawn(move || run_worker(worker_state, receiver));
                Self { state, sender }
            }

            pub(super) fn ability(&self, name: &str) -> Option<AvatarImage> {
                let name = ability_key(name)?;
                let source = self.state.ability_sources.read().get(&name).cloned()?;
                let key = image_key("ability", &source);
                self.get_or_request(key, ArtKind::Ability(source))
            }

            fn get_or_request(&self, key: u64, kind: ArtKind) -> Option<AvatarImage> {
                if let Some(image) = self.state.images.read().get(&key).cloned() {
                    return Some(image);
                }
                if self.state.misses.read().contains(&key) {
                    return None;
                }
                if !self.state.pending.write().insert(key) {
                    return None;
                }
                if self.sender.try_send(ArtRequest { key, kind }).is_err() {
                    self.state.pending.write().remove(&key);
                }
                None
            }

            pub(super) fn replace_ability_sources(&self, sources: HashMap<String, String>) {
                let sources = sources
                    .into_iter()
                    .filter_map(|(name, source)| {
                        if ability_asset_url(&source).is_none() {
                            return None;
                        }
                        ability_key(&name).map(|name| (name, source))
                    })
                    .collect();
                *self.state.ability_sources.write() = sources;
            }

            pub(super) fn needs_ability_sources(&self) -> bool {
                self.state.ability_sources.read().is_empty()
            }
        }

        fn run_worker(state: Arc<ArtState>, receiver: Receiver<ArtRequest>) {
            let client = reqwest::blocking::Client::builder()
                .connect_timeout(Duration::from_secs(4))
                .timeout(Duration::from_secs(8))
                .user_agent("A7OMIC/1.0")
                .build()
                .ok();
            while let Ok(request) = receiver.recv() {
                let image = client
                    .as_ref()
                    .and_then(|client| load_image(client, request.key, &request.kind));
                if let Some(image) = image {
                    state.images.write().insert(request.key, image);
                } else {
                    state.misses.write().insert(request.key);
                }
                state.pending.write().remove(&request.key);
            }
        }

        fn load_image(
            client: &reqwest::blocking::Client,
            key: u64,
            kind: &ArtKind,
        ) -> Option<AvatarImage> {
            let path = cache_path(key, kind)?;
            if let Ok(bytes) = fs::read(&path)
                && let Some(image) = decode(key, kind, &bytes)
            {
                return Some(image);
            }
            let ArtKind::Ability(source) = kind;
            let bytes = download(client, &ability_asset_url(source)?)?;
            let image = decode(key, kind, &bytes)?;
            if let Some(parent) = path.parent()
                && fs::create_dir_all(parent).is_ok()
            {
                let _ = fs::write(path, bytes);
            }
            Some(image)
        }

        fn download(client: &reqwest::blocking::Client, url: &str) -> Option<Vec<u8>> {
            client
                .get(url)
                .send()
                .ok()?
                .error_for_status()
                .ok()?
                .bytes()
                .ok()
                .map(|bytes| bytes.to_vec())
        }

        fn decode(key: u64, kind: &ArtKind, bytes: &[u8]) -> Option<AvatarImage> {
            let source = image::load_from_memory(bytes).ok()?;
            let ArtKind::Ability(_) = kind;
            let resized = source.resize(__image_size, __image_size, FilterType::Lanczos3);
            let mut pixels = image::RgbaImage::new(__image_size, __image_size);
            image::imageops::overlay(
                &mut pixels,
                &resized.to_rgba8(),
                i64::from((__image_size - resized.width()) / 2),
                i64::from((__image_size - resized.height()) / 2),
            );
            Some(AvatarImage {
                key,
                width: __image_size,
                height: __image_size,
                pixels: Arc::from(pixels.into_raw()),
            })
        }

        fn cache_path(key: u64, kind: &ArtKind) -> Option<PathBuf> {
            let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("A7OMIC");
            let ArtKind::Ability(_) = kind;
            Some(
                root.join("ability_icon_cache")
                    .join(format!("{key:016x}.image")),
            )
        }
    }

    #[cfg(test)]
    use std::sync::{LazyLock, RwLock};

    #[cfg(test)]
    static __test_images: LazyLock<RwLock<HashMap<u64, AvatarImage>>> =
        LazyLock::new(|| RwLock::new(HashMap::new()));

    pub(super) fn ability_image(name: &str) -> Option<AvatarImage> {
        #[cfg(not(test))]
        {
            runtime::__cache.ability(name)
        }
        #[cfg(test)]
        {
            let key = image_key("ability", &ability_key(name)?);
            __test_images.read().ok()?.get(&key).cloned()
        }
    }

    pub(super) fn replace_ability_sources(sources: HashMap<String, String>) {
        #[cfg(not(test))]
        runtime::__cache.replace_ability_sources(sources);
        #[cfg(test)]
        let _ = sources;
    }

    pub(super) fn needs_ability_sources() -> bool {
        #[cfg(not(test))]
        {
            runtime::__cache.needs_ability_sources()
        }
        #[cfg(test)]
        {
            true
        }
    }

    fn ability_key(name: &str) -> Option<String> {
        let mut key = String::with_capacity(name.len());
        let mut separator = false;
        for character in name.trim().chars() {
            if character.is_ascii_alphanumeric() {
                if separator && !key.is_empty() {
                    key.push(' ');
                }
                key.push(character.to_ascii_lowercase());
                separator = false;
            } else {
                separator = true;
            }
        }
        (!key.is_empty()).then_some(key)
    }

    fn ability_asset_url(source: &str) -> Option<String> {
        let source = source.trim();
        let asset_id = source
            .strip_prefix("rbxassetid://")
            .or_else(|| {
                source
                    .chars()
                    .all(|value| value.is_ascii_digit())
                    .then_some(source)
            })
            .or_else(|| {
                source
                    .strip_prefix("rbxthumb://")?
                    .split('&')
                    .find_map(|part| part.strip_prefix("id="))
            });
        if let Some(asset_id) = asset_id
            && !asset_id.is_empty()
            && asset_id.chars().all(|value| value.is_ascii_digit())
        {
            return Some(format!(
                "https://assetdelivery.roblox.com/v1/asset/?id={asset_id}"
            ));
        }
        let source_lower = source.to_ascii_lowercase();
        (source_lower.starts_with("https://assetdelivery.roblox.com/")
            || source_lower.starts_with("https://thumbnails.roblox.com/")
            || source_lower.starts_with("https://tr.rbxcdn.com/")
            || source_lower
                .strip_prefix("https://")
                .and_then(|value| value.split('/').next())
                .is_some_and(|host| host.ends_with(".rbxcdn.com")))
        .then(|| source.to_string())
    }

    fn image_key(namespace: &str, value: &str) -> u64 {
        let mut hash = 0xcbf29ce484222325_u64;
        for byte in namespace.bytes().chain([b':']).chain(value.bytes()) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash | (1_u64 << 63)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn normalizes_catalogue_names() {
            assert_eq!(
                ability_key("Guardian Angel").as_deref(),
                Some("guardian angel")
            );
            assert_eq!(ability_key("Gale's Edge").as_deref(), Some("gale s edge"));
            assert_eq!(ability_key("  Qi-Charge  ").as_deref(), Some("qi charge"));
        }

        #[test]
        fn accepts_only_roblox_icon_sources() {
            assert_eq!(
                ability_asset_url("rbxassetid://123"),
                Some("https://assetdelivery.roblox.com/v1/asset/?id=123".to_string())
            );
            assert_eq!(
                ability_asset_url("rbxthumb://type=Asset&id=456&w=150&h=150"),
                Some("https://assetdelivery.roblox.com/v1/asset/?id=456".to_string())
            );
            assert_eq!(ability_asset_url("https://example.com/icon.png"), None);
        }

        #[test]
        fn image_keys_are_namespaced() {
            assert_ne!(image_key("ability", "123"), image_key("avatar", "123"));
        }
    }
}

use std::collections::HashMap;

use crate::games::bladeball::auto_parry::blade_ball_loaded;
use crate::sdk::Instance;
use crate::settings::{AppSettings, BladeBallEspSettings};
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont, TextSegment};
use crate::shared::render::parse_color;
use crate::shared::shared_math::Vec2;
use crate::{
    games::esp::{ProjectedPlayer, point_on_screen},
    platform::process_session::ResolvedAddresses,
    process::TargetProcess,
    process::WindowBounds,
};

use crate::services::players::PlayerSnapshot as PlayerData;

const __pill_background: [u8; 4] = [17, 17, 17, 246];
const __pill_white: [u8; 4] = [255, 255, 255, 255];
const __equipped_ability: &str = "EquippedAbility";
const __current_ability: &str = "CurrentlyEquippedAbility";

#[derive(Clone, Copy)]
struct PillStyle {
    height: f32,
    font_size: f32,
    padding: f32,
    ability_size: f32,
    icon_gap: f32,
}

pub(crate) fn read_target_ability(
    player: Instance<'_>,
    local_player_address: usize,
) -> Option<String> {
    if player.address == 0 || player.address == local_player_address {
        return None;
    }

    for name in [__current_ability, __equipped_ability] {
        let Some(value) = player.attribute_string(name).ok().flatten() else {
            continue;
        };
        let value = value.trim();
        if !value.is_empty() {
            return Some(value.to_string());
        }
    }

    None
}

pub(crate) fn refresh_ability_icons(data_model: Instance<'_>) {
    if !icon_cache::needs_ability_sources() {
        return;
    }

    icon_cache::replace_ability_sources(read_ability_icon_catalog(data_model));
}

pub(crate) fn enrich_players(
    process: &TargetProcess,
    addresses: &ResolvedAddresses,
    settings: &AppSettings,
    players: &mut [PlayerData],
) -> Result<(), String> {
    if !settings.blade_ball.esp.enabled || !settings.blade_ball.esp.ability_esp {
        return Ok(());
    }
    if !blade_ball_loaded(process, addresses.data_model) {
        clear_player_abilities(players);
        return Ok(());
    }
    refresh_ability_icons(Instance::new(process, addresses.data_model));
    for player in players {
        if player.bot {
            player.equipped_ability = None;
            continue;
        }
        player.equipped_ability = read_target_ability(
            Instance::new(process, player.key.player_address),
            addresses.local_player,
        );
    }
    Ok(())
}

fn clear_player_abilities(players: &mut [PlayerData]) {
    for player in players {
        player.equipped_ability = None;
    }
}

fn read_ability_icon_catalog(data_model: Instance<'_>) -> HashMap<String, String> {
    let Some(replicated_storage) = data_model.find_class("ReplicatedStorage").ok().flatten() else {
        return HashMap::new();
    };
    let Some(misc) = replicated_storage.find_child("Misc").ok().flatten() else {
        return HashMap::new();
    };
    let Some(data_abilities) = misc.find_child("DataAbilities").ok().flatten() else {
        return HashMap::new();
    };

    data_abilities
        .children()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|ability| {
            let name = ability
                .attribute_string("Name")
                .ok()
                .flatten()
                .or_else(|| ability.name().ok())?;
            let icon = ability.attribute_string("Icon").ok().flatten()?;
            let name = name.trim();
            let icon = icon.trim();
            (!name.is_empty() && !icon.is_empty()).then(|| (name.to_string(), icon.to_string()))
        })
        .collect()
}

pub(crate) fn draw_frame(
    frame: &mut RenderFrame,
    players: &[ProjectedPlayer<'_>],
    bounds: WindowBounds,
    settings: &BladeBallEspSettings,
) {
    if !settings.enabled || !settings.ability_esp {
        return;
    }
    for player in players {
        if point_on_screen(player.projection.center, bounds) {
            draw_label(
                frame,
                player.player,
                player.projection.min,
                player.projection.max,
                settings,
            );
        }
    }
}

fn draw_label(
    frame: &mut RenderFrame,
    player: &PlayerData,
    min: Vec2,
    max: Vec2,
    settings: &BladeBallEspSettings,
) {
    let Some(ability) = player
        .equipped_ability
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return;
    };

    let avatar_height = max.y - min.y;
    let style = pill_style(avatar_height);
    let width = ability_width(ability, style);
    let viewport_padding = 4.0;
    let maximum_left = (frame.width as f32 - width - viewport_padding).max(viewport_padding);
    let left = ((min.x + max.x - width) * 0.5).clamp(viewport_padding, maximum_left);
    let avatar_gap = (avatar_height * 0.12).clamp(8.0, 80.0);
    let top = (min.y - avatar_gap - style.height).max(viewport_padding);
    draw_ability_pill(frame, ability, settings, style, left, top, width);
}

fn pill_style(avatar_height: f32) -> PillStyle {
    let height = (avatar_height * 0.13).clamp(24.0, 96.0);
    PillStyle {
        height,
        font_size: (height * 0.38).clamp(10.0, 36.0),
        padding: height * 0.22,
        ability_size: height * 0.62,
        icon_gap: height * 0.13,
    }
}

fn ability_width(text: &str, style: PillStyle) -> f32 {
    let content = style.ability_size
        + style.icon_gap
        + estimated_text_width(text, style.font_size)
        + style.padding * 2.0;
    content.max(style.height * 2.63)
}

fn draw_ability_pill(
    frame: &mut RenderFrame,
    ability: &str,
    settings: &BladeBallEspSettings,
    style: PillStyle,
    left: f32,
    top: f32,
    width: f32,
) {
    draw_pill_background(&mut frame.commands, left, top, width, style.height);
    let text_width = estimated_text_width(ability, style.font_size);
    let content_width = style.ability_size + style.icon_gap + text_width;
    let content_left = left + (width - content_width) * 0.5;
    let icon_center = Vec2 {
        x: content_left + style.ability_size * 0.5,
        y: top + style.height * 0.5,
    };
    if let Some(image) = icon_cache::ability_image(ability) {
        frame.commands.push(DrawCommand::TextureRect {
            alpha: 255,
            radius: 0.0,
            min: Vec2 {
                x: icon_center.x - style.ability_size * 0.5,
                y: icon_center.y - style.ability_size * 0.5,
            },
            max: Vec2 {
                x: icon_center.x + style.ability_size * 0.5,
                y: icon_center.y + style.ability_size * 0.5,
            },
            image,
        });
    } else {
        draw_sword_icon(
            &mut frame.commands,
            icon_center,
            style.ability_size,
            __pill_white,
        );
    }
    push_pill_text(
        &mut frame.commands,
        Vec2 {
            x: content_left + style.ability_size + style.icon_gap,
            y: top + (style.height + style.font_size) * 0.5,
        },
        ability,
        parse_color(&settings.ability_esp_color),
        style.font_size,
    );
}

fn draw_pill_background(
    commands: &mut Vec<DrawCommand>,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
) {
    commands.push(DrawCommand::FilledRoundedRect {
        min: Vec2 { x: left, y: top },
        max: Vec2 {
            x: left + width,
            y: top + height,
        },
        radius: height * 0.5,
        color: __pill_background,
    });
}

fn push_pill_text(
    commands: &mut Vec<DrawCommand>,
    position: Vec2,
    text: &str,
    color: [u8; 4],
    size: f32,
) {
    commands.push(DrawCommand::TextLine {
        position,
        segments: vec![TextSegment {
            text: text.to_string(),
            color,
        }],
        size,
        font: TextFont::InterMedium,
        centered: false,
        outline: true,
    });
}

fn draw_sword_icon(commands: &mut Vec<DrawCommand>, center: Vec2, size: f32, color: [u8; 4]) {
    let offset = size * 0.34;
    let thickness = (size * 0.1).max(1.5);
    commands.push(DrawCommand::Line {
        start: Vec2 {
            x: center.x - offset,
            y: center.y + offset,
        },
        end: Vec2 {
            x: center.x + offset,
            y: center.y - offset,
        },
        color,
        thickness,
    });
    commands.push(DrawCommand::Line {
        start: Vec2 {
            x: center.x - size * 0.2,
            y: center.y + size * 0.08,
        },
        end: Vec2 {
            x: center.x + size * 0.08,
            y: center.y + size * 0.36,
        },
        color,
        thickness,
    });
}

fn estimated_text_width(text: &str, font_size: f32) -> f32 {
    text.chars()
        .map(|character| match character {
            'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '!' | '|' => 0.28,
            'f' | 'r' | 't' => 0.4,
            'm' | 'w' | 'M' | 'W' | '@' => 0.86,
            ' ' => 0.32,
            character if character.is_ascii_uppercase() => 0.66,
            _ => 0.56,
        })
        .sum::<f32>()
        * font_size
}

#[cfg(test)]
mod reader_tests {
    use super::*;
    use crate::process::{ProcessError, ProcessIo};

    struct FakeProcess {
        game_id_address: usize,
        game_id: u64,
    }

    impl ProcessIo for FakeProcess {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            if address != self.game_id_address || buffer.len() != std::mem::size_of::<u64>() {
                return Err(ProcessError::NotFound);
            }
            buffer.copy_from_slice(&self.game_id.to_ne_bytes());
            Ok(())
        }
    }

    #[test]
    fn enrichment_accepts_only_the_blade_ball_universe() {
        let data_model = 0x1000;
        let game_id_address = data_model + crate::offsets::data_model::__game_id;

        assert!(blade_ball_loaded(
            &FakeProcess {
                game_id_address,
                game_id: 4_777_817_887,
            },
            data_model,
        ));
        assert!(!blade_ball_loaded(
            &FakeProcess {
                game_id_address,
                game_id: 123,
            },
            data_model,
        ));
        assert!(!blade_ball_loaded(
            &FakeProcess {
                game_id_address,
                game_id: 4_777_817_887,
            },
            0,
        ));
        assert!(!blade_ball_loaded(
            &FakeProcess {
                game_id_address,
                game_id: 4_777_817_887,
            },
            usize::MAX,
        ));
    }

    #[test]
    fn rejected_universe_clears_stale_abilities() {
        let mut players = vec![
            PlayerData {
                equipped_ability: Some("Rapture".to_string()),
                ..Default::default()
            },
            PlayerData {
                bot: true,
                equipped_ability: Some("Infinity".to_string()),
                ..Default::default()
            },
        ];

        clear_player_abilities(&mut players);

        assert!(
            players
                .iter()
                .all(|player| player.equipped_ability.is_none())
        );
    }

    #[test]
    fn ability_esp_draws_only_the_ability_pill() {
        let player = PlayerData {
            equipped_ability: Some("Rapture".to_string()),
            ..Default::default()
        };
        let settings = BladeBallEspSettings {
            enabled: true,
            ability_esp: true,
            ability_esp_color: "#FF6B6B".to_string(),
        };
        let mut frame = RenderFrame {
            width: 800,
            height: 600,
            ..Default::default()
        };

        draw_label(
            &mut frame,
            &player,
            Vec2 { x: 300.0, y: 200.0 },
            Vec2 { x: 400.0, y: 500.0 },
            &settings,
        );

        assert!(
            frame
                .commands
                .iter()
                .any(|command| matches!(command, DrawCommand::FilledRoundedRect { .. }))
        );
        assert!(frame.commands.iter().any(|command| {
            matches!(
                command,
                DrawCommand::TextLine { segments, .. }
                    if segments.iter().any(|segment| segment.text == "Rapture"
                        && segment.color == [255, 107, 107, 255])
            )
        }));
        assert!(
            !frame
                .commands
                .iter()
                .any(|command| { matches!(command, DrawCommand::AvatarCircle { .. }) })
        );
    }

    #[test]
    fn disabled_ability_esp_does_not_draw() {
        let player = PlayerData {
            equipped_ability: Some("Rapture".to_string()),
            ..Default::default()
        };
        let mut frame = RenderFrame {
            width: 800,
            height: 600,
            ..Default::default()
        };

        draw_frame(
            &mut frame,
            &[ProjectedPlayer {
                player: &player,
                projection: crate::games::esp::CoreProjection {
                    top: Vec2::default(),
                    bottom: Vec2::default(),
                    center: Vec2::default(),
                    min: Vec2::default(),
                    max: Vec2::default(),
                },
            }],
            WindowBounds {
                width: 800,
                height: 600,
                ..Default::default()
            },
            &BladeBallEspSettings::default(),
        );

        assert!(frame.commands.is_empty());
    }
}
