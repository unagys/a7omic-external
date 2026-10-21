use super::PropertySpec;

pub(super) fn add(class_name: &str, specs: &mut Vec<PropertySpec>) {

    match class_name {

        "MeshPart" => specs.extend([
            property!("Appearance", "MeshId", "MeshPart", "MeshId", Direct, String),
            property!(
                "Appearance",
                "TextureID",
                "MeshPart",
                "Texture",
                Direct,
                String
            ),
        ]),
        "UnionOperation" => specs.push(property!(
            "Appearance",
            "AssetId",
            "UnionOperation",
            "AssetId",
            Direct,
            String
        )),
        "SpawnLocation" => specs.extend([
            property!(
                "Team",
                "AllowTeamChangeOnTouch",
                "SpawnLocation",
                "AllowTeamChangeOnTouch",
                Direct,
                Bool
            ),
            property!("Team", "Enabled", "SpawnLocation", "Enabled", Direct, Bool),
            property!("Team", "Neutral", "SpawnLocation", "Neutral", Direct, Bool),
            property!(
                "Team",
                "ForceFieldDuration",
                "SpawnLocation",
                "ForcefieldDuration",
                Direct,
                F32
            ),
            property!(
                "Team",
                "TeamColor",
                "SpawnLocation",
                "TeamColor",
                Direct,
                U32
            ),
        ]),
        "Seat" => specs.push(property!(
            "Seat", "Occupant", "Seat", "Occupant", Direct, Pointer
        )),
        "VehicleSeat" => specs.extend([
            property!("Seat", "Occupant", "Seat", "Occupant", Direct, Pointer),
            property!(
                "Vehicle",
                "MaxSpeed",
                "VehicleSeat",
                "MaxSpeed",
                Direct,
                F32
            ),
            property!(
                "Vehicle",
                "SteerFloat",
                "VehicleSeat",
                "SteerFloat",
                Direct,
                F32
            ),
            property!(
                "Vehicle",
                "ThrottleFloat",
                "VehicleSeat",
                "ThrottleFloat",
                Direct,
                F32
            ),
            property!("Vehicle", "Torque", "VehicleSeat", "Torque", Direct, F32),
            property!(
                "Vehicle",
                "TurnSpeed",
                "VehicleSeat",
                "TurnSpeed",
                Direct,
                F32
            ),
        ]),
        "Model" | "WorldModel" => specs.extend([
            property!(
                "Data",
                "PrimaryPart",
                "Model",
                "PrimaryPart",
                Direct,
                Pointer
            ),
            property!("Transform", "Scale", "Model", "Scale", Direct, F32),
        ]),
        "Attachment" => specs.push(property!(
            "Transform",
            "Position",
            "Attachment",
            "Position",
            Direct,
            Vec3
        )),
        "SpecialMesh" => specs.extend([
            property!("Transform", "Scale", "SpecialMesh", "Scale", Direct, Vec3),
            property!(
                "Appearance",
                "MeshId",
                "SpecialMesh",
                "MeshId",
                Direct,
                String
            ),
        ]),
        "Weld" | "Motor6D" => specs.extend([
            property!("Parts", "Part0", "Weld", "Part0", Direct, Pointer),
            property!("Parts", "Part1", "Weld", "Part1", Direct, Pointer),
        ]),
        "WeldConstraint" => specs.extend([
            property!("Parts", "Part0", "WeldConstraint", "Part0", Direct, Pointer),
            property!("Parts", "Part1", "WeldConstraint", "Part1", Direct, Pointer),
        ]),
        "Sound" => specs.extend([
            property!("Sound", "SoundId", "Sound", "SoundId", Direct, String),
            property!("Sound", "Volume", "Sound", "Volume", Direct, F32),
            property!(
                "Sound",
                "PlaybackSpeed",
                "Sound",
                "PlaybackSpeed",
                Direct,
                F32
            ),
            property!("Sound", "Looped", "Sound", "Looped", Direct, Bool),
            property!("Sound", "IsPlaying", "Sound", "IsPlaying", Direct, Bool),
            property!(
                "Sound",
                "RollOffMinDistance",
                "Sound",
                "RollOffMinDistance",
                Direct,
                F32
            ),
            property!(
                "Sound",
                "RollOffMaxDistance",
                "Sound",
                "RollOffMaxDistance",
                Direct,
                F32
            ),
            property!(
                "Sound",
                "SoundGroup",
                "Sound",
                "SoundGroup",
                Direct,
                Pointer
            ),
        ]),
        "Shirt" | "Pants" | "ShirtGraphic" => specs.extend([
            property!(
                "Appearance",
                "Template",
                "Clothing",
                "Template",
                Direct,
                String
            ),
            property!("Appearance", "Color3", "Clothing", "Color3", Direct, Color3),
        ]),
        "CharacterMesh" => specs.extend([
            property!(
                "Appearance",
                "BaseTextureId",
                "CharacterMesh",
                "BaseTextureId",
                Direct,
                String
            ),
            property!(
                "Appearance",
                "OverlayTextureId",
                "CharacterMesh",
                "OverlayTextureId",
                Direct,
                String
            ),
            property!(
                "Appearance",
                "MeshId",
                "CharacterMesh",
                "MeshId",
                Direct,
                String
            ),
            property!(
                "Appearance",
                "BodyPart",
                "CharacterMesh",
                "BodyPart",
                Direct,
                I32
            ),
        ]),
        "Decal" | "Texture" => specs.push(property!(
            "Appearance",
            "Texture",
            "Textures",
            "Decal_Texture",
            Direct,
            String
        )),
        "ScreenGui" => specs.push(property!(
            "Behavior",
            "Enabled",
            "GuiObject",
            "ScreenGui_Enabled",
            Direct,
            Bool
        )),
        "TextLabel" | "TextButton" | "TextBox" => specs.extend([
            property!("Text", "Text", "GuiObject", "Text", Direct, String),
            property!("Text", "RichText", "GuiObject", "RichText", Direct, Bool),
            property!(
                "Text",
                "TextColor3",
                "GuiObject",
                "TextColor3",
                Direct,
                Color3
            ),
        ]),
        "ImageLabel" | "ImageButton" => specs.push(property!(
            "Image",
            "Image",
            "GuiObject",
            "Image",
            Direct,
            String
        )),
        "ProximityPrompt" => specs.extend([
            property!(
                "Prompt",
                "ActionText",
                "ProximityPrompt",
                "ActionText",
                Direct,
                String
            ),
            property!(
                "Prompt",
                "ObjectText",
                "ProximityPrompt",
                "ObjectText",
                Direct,
                String
            ),
            property!(
                "Prompt",
                "HoldDuration",
                "ProximityPrompt",
                "HoldDuration",
                Direct,
                F32
            ),
            property!(
                "Prompt",
                "MaxActivationDistance",
                "ProximityPrompt",
                "MaxActivationDistance",
                Direct,
                F32
            ),
            property!(
                "Input",
                "KeyboardKeyCode",
                "ProximityPrompt",
                "KeyCode",
                Direct,
                I32
            ),
            property!(
                "Input",
                "GamepadKeyCode",
                "ProximityPrompt",
                "GamepadKeyCode",
                Direct,
                I32
            ),
            property!(
                "Behavior",
                "Enabled",
                "ProximityPrompt",
                "Enabled",
                Direct,
                Bool
            ),
            property!(
                "Behavior",
                "RequiresLineOfSight",
                "ProximityPrompt",
                "RequiresLineOfSight",
                Direct,
                Bool
            ),
        ]),
        "ClickDetector" => specs.extend([
            property!(
                "Input",
                "MaxActivationDistance",
                "ClickDetector",
                "MaxActivationDistance",
                Direct,
                F32
            ),
            property!(
                "Input",
                "CursorIcon",
                "ClickDetector",
                "MouseIcon",
                Direct,
                String
            ),
        ]),
        _ => {}

    }

}
