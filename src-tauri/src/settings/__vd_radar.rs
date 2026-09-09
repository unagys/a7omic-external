use super::*;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictRadarStyle {
    #[default]
    Markers,
    Characters,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictRadarView {
    #[default]
    Chase,
    Explore,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictRadarOrientation {
    North,
    Player,
    #[default]
    Camera,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictRadarPlayerFilter {
    #[default]
    All,
    Killer,
    Survivor,
    Selected,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictRadarQuickLayer {
    Players,
    Generators,
    Pallets,
    Windows,
    Gates,
    Specials,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictRadarSettings {
    pub enabled: bool,
    pub locked: bool,
    pub protected: bool,
    pub range: f32,
    pub auto_floor: bool,
    pub floor_y: f32,
    pub style: ViolenceDistrictRadarStyle,
    pub names: bool,
    pub objectives: bool,
    pub view: ViolenceDistrictRadarView,
    pub orientation: ViolenceDistrictRadarOrientation,
    pub players: bool,
    pub player_filter: ViolenceDistrictRadarPlayerFilter,
    pub selected_players: Vec<String>,
    pub pinned_player: String,
    pub generators: bool,
    pub pallets: bool,
    pub windows: bool,
    pub gates: bool,
    pub hooks: bool,
    pub hatch: bool,
    pub specials: bool,
    pub incomplete_only: bool,
    pub standing_only: bool,
    pub terrain: bool,
    pub distances: bool,
    pub quick_layers: [ViolenceDistrictRadarQuickLayer; 3],
    pub x: i32,
    pub y: i32,
    pub width: u16,
    pub height: u16,
}

impl Default for ViolenceDistrictRadarSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            locked: true,
            protected: true,
            range: 160.0,
            auto_floor: true,
            floor_y: 0.0,
            style: ViolenceDistrictRadarStyle::Markers,
            names: false,
            objectives: true,
            view: ViolenceDistrictRadarView::Chase,
            orientation: ViolenceDistrictRadarOrientation::Camera,
            players: true,
            player_filter: ViolenceDistrictRadarPlayerFilter::All,
            selected_players: Vec::new(),
            pinned_player: String::new(),
            generators: true,
            pallets: true,
            windows: true,
            gates: true,
            hooks: true,
            hatch: true,
            specials: true,
            incomplete_only: false,
            standing_only: false,
            terrain: true,
            distances: true,
            quick_layers: [
                ViolenceDistrictRadarQuickLayer::Players,
                ViolenceDistrictRadarQuickLayer::Generators,
                ViolenceDistrictRadarQuickLayer::Pallets,
            ],
            x: 40,
            y: 140,
            width: 280,
            height: 280,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ViolenceDistrictRadarPatch {
    pub enabled: Option<bool>,
    pub locked: Option<bool>,
    pub protected: Option<bool>,
    pub range: Option<f32>,
    pub auto_floor: Option<bool>,
    pub floor_y: Option<f32>,
    pub style: Option<ViolenceDistrictRadarStyle>,
    pub names: Option<bool>,
    pub objectives: Option<bool>,
    pub view: Option<ViolenceDistrictRadarView>,
    pub orientation: Option<ViolenceDistrictRadarOrientation>,
    pub players: Option<bool>,
    pub player_filter: Option<ViolenceDistrictRadarPlayerFilter>,
    pub selected_players: Option<Vec<String>>,
    pub pinned_player: Option<String>,
    pub generators: Option<bool>,
    pub pallets: Option<bool>,
    pub windows: Option<bool>,
    pub gates: Option<bool>,
    pub hooks: Option<bool>,
    pub hatch: Option<bool>,
    pub specials: Option<bool>,
    pub incomplete_only: Option<bool>,
    pub standing_only: Option<bool>,
    pub terrain: Option<bool>,
    pub distances: Option<bool>,
    pub quick_layers: Option<[ViolenceDistrictRadarQuickLayer; 3]>,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub width: Option<u16>,
    pub height: Option<u16>,
}

impl ViolenceDistrictRadarSettings {
    pub(super) fn apply(&mut self, patch: ViolenceDistrictRadarPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.enabled, patch.enabled);
        set(&mut next.locked, patch.locked);
        set(&mut next.protected, patch.protected);
        set(&mut next.range, patch.range);
        set(&mut next.auto_floor, patch.auto_floor);
        set(&mut next.floor_y, patch.floor_y);
        set(&mut next.style, patch.style);
        set(&mut next.names, patch.names);
        set(&mut next.objectives, patch.objectives);
        set(&mut next.view, patch.view);
        set(&mut next.orientation, patch.orientation);
        set(&mut next.players, patch.players);
        set(&mut next.player_filter, patch.player_filter);
        set(&mut next.selected_players, patch.selected_players);
        set(&mut next.pinned_player, patch.pinned_player);
        set(&mut next.generators, patch.generators);
        set(&mut next.pallets, patch.pallets);
        set(&mut next.windows, patch.windows);
        set(&mut next.gates, patch.gates);
        set(&mut next.hooks, patch.hooks);
        set(&mut next.hatch, patch.hatch);
        set(&mut next.specials, patch.specials);
        set(&mut next.incomplete_only, patch.incomplete_only);
        set(&mut next.standing_only, patch.standing_only);
        set(&mut next.terrain, patch.terrain);
        set(&mut next.distances, patch.distances);
        set(&mut next.quick_layers, patch.quick_layers);
        set(&mut next.x, patch.x);
        set(&mut next.y, patch.y);
        set(&mut next.width, patch.width);
        set(&mut next.height, patch.height);
        validate_float("Radar range", next.range, 20.0, 1_000.0)?;
        validate_float("Radar floor height", next.floor_y, -100_000.0, 100_000.0)?;
        validate_players(&next.selected_players)?;
        validate_pinned_player(&next.pinned_player)?;
        validate_quick_layers(next.quick_layers)?;
        if !(-65_536..=65_536).contains(&next.x) || !(-65_536..=65_536).contains(&next.y) {
            return Err("Radar position is outside the supported desktop range".into());
        }
        if !(240..=1_200).contains(&next.width) || !(280..=1_200).contains(&next.height) {
            return Err("Radar size must be 240-1200 wide and 280-1200 high".into());
        }
        *self = next;
        Ok(())
    }
}

fn validate_players(players: &[String]) -> Result<(), String> {
    if players.len() > 256 {
        return Err("Radar selected players cannot contain more than 256 UserIds".into());
    }
    let mut seen = HashSet::with_capacity(players.len());
    for player in players {
        if !valid_user_id(player) {
            return Err(
                "Radar selected players must contain decimal UserIds up to 20 digits".into(),
            );
        }
        if !seen.insert(player.as_str()) {
            return Err("Radar selected players cannot contain duplicate UserIds".into());
        }
    }
    Ok(())
}

fn validate_pinned_player(player: &str) -> Result<(), String> {
    if player.is_empty() || valid_user_id(player) {
        return Ok(());
    }
    Err("Radar pinned player must be empty or a decimal UserId up to 20 digits".into())
}

fn valid_user_id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 20 && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn validate_quick_layers(layers: [ViolenceDistrictRadarQuickLayer; 3]) -> Result<(), String> {
    if layers.into_iter().collect::<HashSet<_>>().len() != layers.len() {
        return Err("Radar quick layers cannot contain duplicate slots".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_configs_receive_the_new_radar_defaults() {
        let old: UniversalSettings =
            serde_json::from_str(r#"{"radar":{"enabled":true,"range":240.0,"objectives":false}}"#)
                .unwrap();
        assert!(old.radar.enabled);
        assert_eq!(old.radar.range, 240.0);
        assert!(!old.radar.objectives);
        assert_eq!(old.radar.view, ViolenceDistrictRadarView::Chase);
        assert_eq!(
            old.radar.orientation,
            ViolenceDistrictRadarOrientation::Camera
        );
        assert!(old.radar.players);
        assert_eq!(
            old.radar.player_filter,
            ViolenceDistrictRadarPlayerFilter::All
        );
        assert!(old.radar.selected_players.is_empty());
        assert!(old.radar.pinned_player.is_empty());
        assert!(old.radar.generators && old.radar.pallets && old.radar.windows);
        assert!(old.radar.gates && old.radar.hooks && old.radar.hatch);
        assert!(old.radar.specials && old.radar.terrain && old.radar.distances);
        assert!(!old.radar.incomplete_only && !old.radar.standing_only);
        assert_eq!(
            old.radar.quick_layers,
            [
                ViolenceDistrictRadarQuickLayer::Players,
                ViolenceDistrictRadarQuickLayer::Generators,
                ViolenceDistrictRadarQuickLayer::Pallets,
            ]
        );
    }

    #[test]
    fn radar_patch_rejects_invalid_values_without_partial_changes() {
        let mut settings = UniversalSettings::default();
        let before = settings.clone();
        for patch in [
            ViolenceDistrictRadarPatch {
                enabled: Some(true),
                range: Some(f32::NAN),
                ..Default::default()
            },
            ViolenceDistrictRadarPatch {
                enabled: Some(true),
                width: Some(2),
                ..Default::default()
            },
            ViolenceDistrictRadarPatch {
                enabled: Some(true),
                floor_y: Some(f32::INFINITY),
                ..Default::default()
            },
            ViolenceDistrictRadarPatch {
                enabled: Some(true),
                selected_players: Some(vec![String::new()]),
                ..Default::default()
            },
            ViolenceDistrictRadarPatch {
                enabled: Some(true),
                pinned_player: Some("12x".into()),
                ..Default::default()
            },
        ] {
            assert!(
                settings
                    .apply(UniversalPatch {
                        radar: Some(patch),
                        ..Default::default()
                    })
                    .is_err()
            );
            assert_eq!(settings, before);
        }
    }

    #[test]
    fn radar_patch_rejects_duplicate_quick_layers_atomically() {
        let mut settings = UniversalSettings::default();
        let before = settings.clone();
        let result = settings.apply(UniversalPatch {
            radar: Some(ViolenceDistrictRadarPatch {
                enabled: Some(true),
                quick_layers: Some([
                    ViolenceDistrictRadarQuickLayer::Players,
                    ViolenceDistrictRadarQuickLayer::Players,
                    ViolenceDistrictRadarQuickLayer::Specials,
                ]),
                ..Default::default()
            }),
            ..Default::default()
        });
        assert!(result.is_err());
        assert_eq!(settings, before);
    }

    #[test]
    fn radar_player_ids_are_bounded_decimal_and_unique() {
        let valid = (1..=256).map(|value| value.to_string()).collect();
        let mut settings = UniversalSettings::default();
        settings
            .apply(UniversalPatch {
                radar: Some(ViolenceDistrictRadarPatch {
                    selected_players: Some(valid),
                    pinned_player: Some("18446744073709551615".into()),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(settings.radar.selected_players.len(), 256);
        assert_eq!(settings.radar.pinned_player, "18446744073709551615");

        for selected_players in [
            vec!["42".into(), "42".into()],
            vec!["not-a-user".into()],
            vec!["123456789012345678901".into()],
            (0..257).map(|value| value.to_string()).collect(),
        ] {
            let before = settings.clone();
            assert!(
                settings
                    .apply(UniversalPatch {
                        radar: Some(ViolenceDistrictRadarPatch {
                            selected_players: Some(selected_players),
                            ..Default::default()
                        }),
                        ..Default::default()
                    })
                    .is_err()
            );
            assert_eq!(settings, before);
        }
    }

    #[test]
    fn radar_patch_round_trips_new_and_existing_fields() {
        let before = UniversalSettings::default();
        let mut settings = before.clone();
        settings
            .apply(UniversalPatch {
                radar: Some(ViolenceDistrictRadarPatch {
                    enabled: Some(true),
                    objectives: Some(false),
                    view: Some(ViolenceDistrictRadarView::Explore),
                    orientation: Some(ViolenceDistrictRadarOrientation::Player),
                    player_filter: Some(ViolenceDistrictRadarPlayerFilter::Selected),
                    selected_players: Some(vec!["42".into()]),
                    pinned_player: Some("42".into()),
                    x: Some(-1200),
                    style: Some(ViolenceDistrictRadarStyle::Characters),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        let restored: UniversalSettings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(restored.radar, settings.radar);
        assert_eq!(restored.esp, before.esp);
    }
}
