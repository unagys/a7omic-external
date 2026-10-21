use super::PropertySpec;

pub(super) fn add(class_name: &str, specs: &mut Vec<PropertySpec>) {

    match class_name {

        "BoolValue" => specs.push(property!("Value", "Value", "Misc", "Value", Direct, Bool)),
        "IntValue" => specs.push(property!("Value", "Value", "Misc", "Value", Direct, I64)),
        "NumberValue" => specs.push(property!("Value", "Value", "Misc", "Value", Direct, F64)),
        "StringValue" => specs.push(property!("Value", "Value", "Misc", "Value", Direct, String)),
        "ObjectValue" => specs.push(property!(
            "Value", "Value", "Misc", "Value", Direct, Pointer
        )),
        "Vector3Value" => specs.push(property!("Value", "Value", "Misc", "Value", Direct, Vec3)),
        "CFrameValue" => specs.push(property!("Value", "Value", "Misc", "Value", Direct, CFrame)),
        "Color3Value" => specs.push(property!("Value", "Value", "Misc", "Value", Direct, Color3)),
        "BrickColorValue" => specs.push(property!("Value", "Value", "Misc", "Value", Direct, U32)),
        "IntConstrainedValue" => {
            specs.push(property!("Value", "Value", "Misc", "Value", Direct, I64))
        }
        "DoubleConstrainedValue" => {
            specs.push(property!("Value", "Value", "Misc", "Value", Direct, F64))
        }

        "StatsItem" | "IntValueInstance" | "DoubleValueInstance" => specs.push(property!(
            "Value",
            "Value",
            "StatsItem",
            "Value",
            Direct,
            F64
        )),

        "AnimationTrack" => specs.extend([
            property!(
                "Animation",
                "Animation",
                "AnimationTrack",
                "Animation",
                Direct,
                Pointer
            ),
            property!("Animation", "Speed", "AnimationTrack", "Speed", Direct, F32),
            property!(
                "Animation",
                "TimePosition",
                "AnimationTrack",
                "TimePosition",
                Direct,
                F32
            ),
            property!(
                "Animation",
                "IsPlaying",
                "AnimationTrack",
                "IsPlaying",
                Direct,
                Bool
            ),
            property!(
                "Animation",
                "Looped",
                "AnimationTrack",
                "Looped",
                Direct,
                Bool
            ),
        ]),

        "Animation" => specs.push(property!(
            "Animation",
            "AnimationId",
            "Misc",
            "AnimationId",
            Direct,
            String
        )),
        _ => {}

    }

}
