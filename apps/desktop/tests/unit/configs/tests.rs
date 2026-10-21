use super::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::UniversalSettings;

    #[test]
    fn validates_config_names() {

        assert!(validate_name("Default Auto Load").is_ok());
        assert!(validate_name("ranked_1").is_ok());
        assert!(validate_name("../escape").is_err());
        assert!(validate_name("bad/name").is_err());
        assert!(validate_name("").is_err());

    }

    #[test]
    fn config_path_stays_inside_the_profile_directory() {

        let path = config_path("Default", GameProfile::Universal).unwrap();
        let directory = profile_directory(GameProfile::Universal).unwrap();
        assert_eq!(path.parent(), Some(directory.as_path()));
        assert_eq!(
            path.file_name().and_then(|value| value.to_str()),
            Some("Default.json")
        );

    }

    #[test]
    fn profile_directories_do_not_overlap() {

        assert_ne!(
            profile_directory(GameProfile::Universal).unwrap(),
            profile_directory(GameProfile::BladeBall).unwrap(),
        );

    }

    #[test]
    fn current_time_is_after_the_unix_epoch() {

        assert!(
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .is_ok()
        );

    }

    #[test]
    fn universal_config_only_replaces_universal_settings() {

        let mut current = AppSettings::default();
        current.auto_parry.enabled = true;
        current.application.preferences.behavior.display_fps = true;
        let original_auto_parry = current.auto_parry.clone();
        let original_application = current.application.clone();
        let mut universal = UniversalSettings::default();
        universal.aimbot.enabled = true;

        LoadedConfig {
            profile: GameProfile::Universal,
            payload: ConfigPayload::Universal(Box::new(universal.clone())),
        }
        .apply_to(&mut current);

        assert_eq!(current.universal, universal);
        assert_eq!(current.auto_parry, original_auto_parry);
        assert_eq!(current.application, original_application);

    }

    #[test]
    fn blade_ball_config_preserves_universal_and_global_settings() {

        let mut source = AppSettings::default();
        source.auto_parry.accuracy = 1.37;
        source.fastflags.low_quality_value = 61;
        source.player_bindings.fly.keybind = 86;
        source.player_bindings.fly.mode = crate::settings::FeatureMode::Hold;
        let blade_ball = BladeBallConfig::from_settings(&source);
        let mut current = AppSettings::default();
        current.universal.aimbot.enabled = true;
        current.application.preferences.behavior.display_ping = true;
        let original_universal = current.universal.clone();
        let original_application = current.application.clone();

        LoadedConfig {
            profile: GameProfile::BladeBall,
            payload: ConfigPayload::BladeBall(Box::new(blade_ball)),
        }
        .apply_to(&mut current);

        assert_eq!(current.auto_parry.accuracy, 1.37);
        assert_eq!(current.fastflags.low_quality_value, 61);
        assert_eq!(current.player_bindings.fly.keybind, 86);
        assert_eq!(
            current.player_bindings.fly.mode,
            crate::settings::FeatureMode::Hold
        );
        assert_eq!(current.universal, original_universal);
        assert_eq!(current.application, original_application);

    }

    #[test]
    fn violence_district_config_only_replaces_its_profile_settings() {

        let mut current = AppSettings::default();
        current.universal.aimbot.enabled = true;
        let original_universal = current.universal.clone();
        let mut violence_district = current.violence_district.clone();
        violence_district.combat.auto_parry = true;

        LoadedConfig {
            profile: GameProfile::ViolenceDistrict,
            payload: ConfigPayload::ViolenceDistrict(Box::new(violence_district.clone())),
        }
        .apply_to(&mut current);

        assert_eq!(current.violence_district, violence_district);
        assert_eq!(current.universal, original_universal);

    }

    #[test]
    fn scoped_config_round_trip_keeps_the_profile_and_payload_kind() {

        let file = ScopedConfigFile {
            version: config_version,
            profile: GameProfile::Universal,
            payload: ConfigPayload::Universal(Box::default()),
        };

        let encoded = serde_json::to_vec(&file).unwrap();
        let decoded: ScopedConfigFile = serde_json::from_slice(&encoded).unwrap();

        assert_eq!(decoded.profile, GameProfile::Universal);
        assert_eq!(decoded.version, config_version);
        assert!(matches!(decoded.payload, ConfigPayload::Universal(_)));

    }

    #[test]
    fn legacy_universal_config_migrates_combat_values_before_apply() {

        let raw_value = serde_json::json!({
            "aiming_method": "memory",
            "smoothness": 0.35,
            "smoothness_multiplier": 1.6
        });
        let mut universal = UniversalSettings::default();
        universal.aimbot.smoothness = 0.35;
        let mut loaded = LoadedConfig {
            profile: GameProfile::Universal,
            payload: ConfigPayload::Universal(Box::new(universal)),
        };

        loaded.migrate_universal(Some(&raw_value));

        let ConfigPayload::Universal(universal) = loaded.payload else {
            panic!("Universal config payload changed type");
        };
        assert_eq!(universal.aimbot.smoothness_y, 0.35);
        assert_eq!(universal.aimbot.sensitivity, 1.6);
        assert_eq!(
            universal.aimbot.output_mode,
            crate::settings::UniversalOutputMode::CameraSmooth
        );

    }
}
