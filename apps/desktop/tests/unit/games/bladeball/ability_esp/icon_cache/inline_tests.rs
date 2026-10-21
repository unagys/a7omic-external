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
