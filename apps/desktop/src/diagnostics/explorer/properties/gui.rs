#![allow(non_upper_case_globals)]

use super::PropertySpec;

pub(super) const gui_properties: &[PropertySpec] = &[
    property!(
        "Transform",
        "Position",
        "GuiObject",
        "Position",
        Direct,
        UDim2
    ),
    property!("Transform", "Size", "GuiObject", "Size", Direct, UDim2),
    property!(
        "Transform",
        "AbsolutePosition",
        "GuiBase2D",
        "AbsolutePosition",
        Direct,
        Vec2
    ),
    property!(
        "Transform",
        "AbsoluteSize",
        "GuiBase2D",
        "AbsoluteSize",
        Direct,
        Vec2
    ),
    property!(
        "Transform",
        "Rotation",
        "GuiObject",
        "Rotation",
        Direct,
        F32
    ),
    property!("Behavior", "Visible", "GuiObject", "Visible", Direct, Bool),
    property!(
        "Behavior",
        "LayoutOrder",
        "GuiObject",
        "LayoutOrder",
        Direct,
        I32
    ),
    property!("Behavior", "ZIndex", "GuiObject", "ZIndex", Direct, I32),
    property!(
        "Appearance",
        "BackgroundColor3",
        "GuiObject",
        "BackgroundColor3",
        Direct,
        Color3
    ),
    property!(
        "Appearance",
        "BackgroundTransparency",
        "GuiObject",
        "BackgroundTransparency",
        Direct,
        F32
    ),
    property!(
        "Appearance",
        "BorderColor3",
        "GuiObject",
        "BorderColor3",
        Direct,
        Color3
    ),
];
