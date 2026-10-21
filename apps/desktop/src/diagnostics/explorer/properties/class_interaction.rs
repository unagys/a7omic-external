use super::PropertySpec;

pub(super) fn add(class_name: &str, specs: &mut Vec<PropertySpec>) {

    match class_name {

        "DragDetector" => specs.extend([
            property!(
                "Input",
                "ReferenceInstance",
                "DragDetector",
                "ReferenceInstance",
                Direct,
                Pointer
            ),
            property!(
                "Input",
                "MaxActivationDistance",
                "DragDetector",
                "MaxActivationDistance",
                Direct,
                F32
            ),
            property!(
                "Input",
                "ActivatedCursorIcon",
                "DragDetector",
                "ActivatedCursorIcon",
                Direct,
                String
            ),
            property!(
                "Input",
                "CursorIcon",
                "DragDetector",
                "CursorIcon",
                Direct,
                String
            ),

            property!(
                "Limits",
                "MaxDragAngle",
                "DragDetector",
                "MaxDragAngle",
                Direct,
                F32
            ),
            property!(
                "Limits",
                "MinDragAngle",
                "DragDetector",
                "MinDragAngle",
                Direct,
                F32
            ),
            property!(
                "Limits",
                "MaxDragTranslation",
                "DragDetector",
                "MaxDragTranslation",
                Direct,
                Vec3
            ),
            property!(
                "Limits",
                "MinDragTranslation",
                "DragDetector",
                "MinDragTranslation",
                Direct,
                Vec3
            ),

            property!(
                "Motion",
                "MaxForce",
                "DragDetector",
                "MaxForce",
                Direct,
                F32
            ),
            property!(
                "Motion",
                "MaxTorque",
                "DragDetector",
                "MaxTorque",
                Direct,
                F32
            ),
            property!(
                "Motion",
                "Responsiveness",
                "DragDetector",
                "Responsiveness",
                Direct,
                F32
            ),
        ]),
        "Tool" => specs.extend([
            property!("Tool", "ToolTip", "Tool", "Tooltip", Direct, String),
            property!("Tool", "TextureId", "Tool", "TextureId", Direct, String),
            property!("Tool", "Grip", "Tool", "Grip", Direct, CFrame),
            property!("Tool", "Enabled", "Tool", "Enabled", Direct, Bool),
            property!("Tool", "CanBeDropped", "Tool", "CanBeDropped", Direct, Bool),
            property!(
                "Tool",
                "ManualActivationOnly",
                "Tool",
                "ManualActivationOnly",
                Direct,
                Bool
            ),
            property!(
                "Tool",
                "RequiresHandle",
                "Tool",
                "RequiresHandle",
                Direct,
                Bool
            ),
        ]),
        "Team" => specs.push(property!(
            "Team",
            "TeamColor",
            "Team",
            "BrickColor",
            Direct,
            U32
        )),
        "Players" => specs.push(property!(
            "Players",
            "LocalPlayer",
            "Player",
            "LocalPlayer",
            Direct,
            Pointer
        )),
        _ => {}

    }

}
