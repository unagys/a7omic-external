use super::*;

fn input(bytes: &[u8]) -> Vec<u8> {

    let compressed = zstd::bulk::compress(bytes, 1).unwrap();
    serde_json::to_vec(&serde_json::json!({"m":null,"t":"buffer",
        "zbase64":base64::engine::general_purpose::STANDARD.encode(compressed)}))
    .unwrap()

}

#[test]
fn serialized_input_uses_the_existing_packed_decoder() {

    let decoded = decode_input(&input(&[2, 0, 0])).unwrap();
    assert_eq!(decoded.value, Value::Bool(true));
    assert_eq!(decoded.used_bytes, 1);
    assert_eq!(decode_input(&input(&[2, 0, 1])).err().unwrap().issue, Issue::TrailingData);

}

#[test]
fn serialized_input_rejects_other_envelopes_and_broken_frames() {

    for bytes in [
        br#"{"m":null,"t":"script","zbase64":"AQ=="}"#.as_slice(),
        br#"{"m":{},"t":"buffer","zbase64":"AQ=="}"#,
        br#"{"m":null,"t":"buffer","zbase64":"!"}"#,
        br#"{"m":null,"t":"buffer","zbase64":"AQ==","extra":true}"#,
    ] {
        assert_eq!(decode_input(bytes).err().unwrap().issue, Issue::InvalidEnvelope);
    }
    let mut envelope: serde_json::Value = serde_json::from_slice(&input(&[2])).unwrap();
    let mut compressed =
        base64::engine::general_purpose::STANDARD.decode(envelope["zbase64"].as_str().unwrap()).unwrap();
    compressed.pop();
    envelope["zbase64"] = base64::engine::general_purpose::STANDARD.encode(compressed).into();
    assert_eq!(decode_input(&serde_json::to_vec(&envelope).unwrap()).err().unwrap().issue, Issue::InvalidCompression);
    assert_eq!(decode_input(br#"{"m":null,"t":"buffer","zbase64":"AQ=="}"#).err().unwrap().issue,
        Issue::InvalidCompression);

}

#[test]
fn serialized_input_rejects_extra_frames_and_excess_output() {

    let mut compressed = zstd::bulk::compress(&[2], 1).unwrap();
    compressed.extend(zstd::bulk::compress(&[0], 1).unwrap());
    let envelope = serde_json::to_vec(&serde_json::json!({"m":null,"t":"buffer",
        "zbase64":base64::engine::general_purpose::STANDARD.encode(compressed)}))
    .unwrap();
    assert_eq!(decode_input(&envelope).err().unwrap().issue, Issue::TrailingData);
    assert_eq!(decode_input(&vec![b' '; max_bytes + 1]).err().unwrap().issue, Issue::Bound);
    assert_eq!(decode_input(&input(&vec![0; max_bytes + 1])).err().unwrap().issue, Issue::Bound);

}

#[test]
#[ignore = "requires the pinned external Prince StringValue and independently retained packed fixture"]
fn captured_external_input_matches_the_original_prince_model() {

    use sha2::{Digest, Sha256};
    use std::fs;
    use std::path::Path;

    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let receipt = fs::read(
        repository.join("work/bladeball_sword_effects_20261012/state_107052_g/cache_class_input_20261013_a.json"),
    )
    .unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&receipt)),
        "10ee46e9dc0321fb399af0765f333ce3f4022c69b30132f1876427d01230c0fc");
    let receipt: serde_json::Value = serde_json::from_slice(&receipt).unwrap();
    for field in ["process_writes", "engine_calls", "script_execution"] {
        assert_eq!(receipt[field], 0, "{field}");
    }
    let instances = receipt["summaries"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|summary| summary["cache_paths"].as_array().unwrap())
        .flat_map(|path| path["links"].as_array().unwrap())
        .filter_map(|link| link.get("native_instance"))
        .filter(|instance| instance["name"] == "Prince Blade")
        .collect::<Vec<_>>();
    assert_eq!(instances.len(), 1);
    let instance = instances[0];
    assert_eq!(instance["class"], "StringValue");
    assert_eq!(instance["native_class_verified"], true);
    assert_eq!(instance["mount_verified"], false);

    let native =
        fs::read(repository.join(
            "work/bladeball_sword_effects_20261012/state_107052_g/cache_class_input_20261013_a.prince_blade.json",
        ))
        .unwrap();
    assert_eq!(native.len(), 2_936);
    assert_eq!(instance["value_bytes"], native.len());
    assert_eq!(instance["value_sha256"], format!("{:x}", Sha256::digest(&native)));
    assert_eq!(format!("{:x}", Sha256::digest(&native)),
        "2475246c94135c0b0db0edc63a48c930db2b0c54079451e4cd40d543fa71a6c2");
    let original = fs::read(repository.join("work/bladeball_cache_substitution/roblox_sword_complete_20260924_internal/prince_blade_cd15d755951f/9cec079a4ac89dd6/model.bin")).unwrap();
    let actual = decode_input(&native).unwrap();
    let expected = decode(&original).unwrap();
    assert_eq!(actual.value, expected.value);
    assert_eq!(actual.used_bytes, 7_269);
    let mut actual_nodes = Vec::new();
    nodes(&actual.value, &mut actual_nodes);
    assert_eq!(actual_nodes.len(), 27);

}

fn string(bytes: &mut Vec<u8>, value: &str) {

    bytes.extend_from_slice(&(value.len() as u32).to_le_bytes());
    bytes.extend_from_slice(value.as_bytes());

}

#[test]
fn native_boolean_tags_preserve_effect_and_carry_flags() {

    assert_eq!(decode(&[1]).unwrap().value, Value::Bool(false));
    assert_eq!(decode(&[2]).unwrap().value, Value::Bool(true));
    let mut bytes = vec![23];
    bytes.extend_from_slice(&3u32.to_le_bytes());
    for (key, tag) in [("FaceCamera", 2), ("LockedToPart", 2), ("CanCollide", 1)] {

        string(&mut bytes, key);
        bytes.push(tag);

    }
    let Value::Dictionary(values) = decode(&bytes).unwrap().value else {
        panic!("expected properties")
    };
    assert_eq!(values["FaceCamera"], Value::Bool(true));
    assert_eq!(values["LockedToPart"], Value::Bool(true));
    assert_eq!(values["CanCollide"], Value::Bool(false));
    assert!(!values.contains_key("Enabled"));

}

#[test]
fn fixed_collections_and_mixed_tables_use_their_distinct_layouts() {

    assert_eq!(decode(&[22, 3, 0, 0, 0, 2]).unwrap().value,
               Value::Array(vec![Value::Bool(true), Value::Bool(true), Value::Bool(true)]));
    let mut bytes = vec![24, 2, 0, 0, 0, 5];
    string(&mut bytes, "a");
    bytes.push(7);
    string(&mut bytes, "b");
    bytes.push(9);
    let Value::Dictionary(values) = decode(&bytes).unwrap().value else {
        panic!("expected dictionary")
    };
    assert_eq!(values["a"], Value::Number(7.));
    assert_eq!(values["b"], Value::Number(9.));
    assert_eq!(decode(&[25, 1, 0, 0, 0, 5, 9, 2]).unwrap().value,
               Value::Table(vec![(Value::Number(9.), Value::Bool(true))]));

}

#[test]
fn transforms_and_curves_preserve_the_serialized_float_order() {

    let mut bytes = vec![137];
    let transform = [0f32, -0.8776183, 0., 0., -0.000000023849761, 0.];
    for value in transform {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    assert_eq!(decode(&bytes).unwrap().value, Value::CFrame(transform));
    let mut bytes = vec![118, 2, 0, 0, 0];
    let curve = [[0f32, 1., 0.2], [1., 0., 0.]];
    for point in curve {
        for value in point {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    assert_eq!(decode(&bytes).unwrap().value, Value::NumberSequence(curve.to_vec()));

}

#[test]
fn content_none_does_not_consume_a_string() {

    assert_eq!(decode(&[107, 0]).unwrap().value, Value::Content(None));
    let mut bytes = vec![107, 1];
    string(&mut bytes, "rbxassetid://4537255327");
    assert_eq!(decode(&bytes).unwrap().value, Value::Content(Some("rbxassetid://4537255327".into())));

}

#[test]
fn padding_is_accepted_but_nonzero_trailing_data_is_rejected() {

    let decoded = decode(&[2, 0, 0, 0]).unwrap();
    assert_eq!(decoded.used_bytes, 1);
    assert_eq!(decoded.value, Value::Bool(true));
    assert_eq!(decode(&[2, 0, 1]).err().unwrap().issue, Issue::TrailingData);

}

#[test]
fn malformed_data_and_resource_exhaustion_fail_closed() {

    assert_eq!(decode(&[]).err().unwrap().issue, Issue::Truncated);
    assert_eq!(decode(&[255]).err().unwrap().issue, Issue::Unsupported(255));
    assert_eq!(decode(&[23, 255, 255, 255, 127]).err().unwrap().issue, Issue::Bound);
    assert_eq!(decode(&[3, 1, 0, 0, 0, 255]).err().unwrap().issue, Issue::InvalidString);
    assert_eq!(decode(&[10, 0, 0, 128, 127]).err().unwrap().issue, Issue::InvalidNumber);
    let mut nesting = Vec::new();
    for _ in 0..max_depth + 2 {
        nesting.extend_from_slice(&[21, 1, 0, 0, 0]);
    }
    nesting.push(2);
    assert_eq!(decode(&nesting).err().unwrap().issue, Issue::Bound);
    let mut duplicate = vec![23, 2, 0, 0, 0];
    for _ in 0..2 {

        string(&mut duplicate, "same");
        duplicate.push(2);

    }
    assert_eq!(decode(&duplicate).err().unwrap().issue, Issue::DuplicateKey);
    let mut vector = vec![136];
    vector.extend_from_slice(&[0; 12]);
    for end in 1..vector.len() {
        assert!(decode(&vector[..end]).is_err());
    }

}

fn field<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {

    match value {

        Value::Dictionary(values) => values.get(name),
        _ => None

    }

}

fn nodes<'a>(value: &'a Value, output: &mut Vec<&'a Value>) {

    output.push(value);
    if let Some(Value::Array(children)) = field(value, "Children") {
        for child in children {
            nodes(child, output);
        }
    }

}

#[test]
#[ignore = "requires retained Prince bytes and the independently captured native decoder oracle"]
fn captured_prince_flags_match_the_native_decoder() {

    use sha2::{Digest, Sha256};
    use std::fs;
    use std::path::Path;

    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let model = repository.join("work/bladeball_cache_substitution/roblox_sword_complete_20260924_internal/prince_blade_cd15d755951f/9cec079a4ac89dd6/model.bin");
    let bytes = fs::read(model).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&bytes)),
               "9cec079a4ac89dd68878812d13abbb34ecac0ce9958006de9d7677a49e8ab453");
    let decoded = decode(&bytes).unwrap();
    assert_eq!(decoded.used_bytes, 7_269);
    let oracle = repository.join("work/bladeball_sword_effects_20261012/evidence/prince_codec_oracle.json");
    let oracle: serde_json::Value = serde_json::from_slice(&fs::read(oracle).unwrap()).unwrap();
    let mut actual = Vec::new();
    nodes(&decoded.value, &mut actual);
    let expected = oracle["nodes"].as_array().unwrap();
    assert_eq!(actual.len(), 27);
    assert_eq!(actual.len(), expected.len());
    for (node, expected) in actual.iter().zip(expected) {

        if let Some(bools) = expected["bools"].as_object() {

            let properties = field(node, "Properties").unwrap();
            for (key, value) in bools {
                assert_eq!(field(properties, key), Some(&Value::Bool(value.as_bool().unwrap())), "{key}");
            }

        }
        if expected["is_raw"] == true {

            assert_eq!(field(node, "IsRaw"), Some(&Value::Bool(true)));
            assert!(field(node, "ClassName").is_none());

        }
        if let Some(position) = expected["Position"].as_array() {

            let properties = field(node, "Properties").unwrap();
            let Value::Vector3(vector) = field(properties, "Position").unwrap() else {
                panic!("expected vector")
            };
            for (value, expected) in vector.iter().zip(position) {
                assert!((*value as f64 - expected.as_f64().unwrap()).abs() < 1e-6);
            }

        }

    }

}

fn native_floats(actual: &[f32], expected: &serde_json::Value) {

    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        assert!((*actual as f64 - expected.as_f64().unwrap()).abs() < 2e-6, "{actual} != {expected}");
    }

}

fn native_value(actual: &Value, expected: &serde_json::Value) {

    match actual {

        Value::Bool(value) => assert_eq!(Some(*value), expected.as_bool()),
        Value::String(value) => assert_eq!(Some(value.as_str()), expected.as_str()),
        Value::Number(value) => assert!((*value - expected.as_f64().unwrap()).abs() < 1e-6),
        Value::Vector2(values) => {

            assert_eq!(expected["type"], "Vector2");
            native_floats(values, &expected["value"]);

        }
        Value::NumberRange(values) => {

            assert_eq!(expected["type"], "NumberRange");
            native_floats(values, &expected["value"]);

        }
        Value::Vector3(values) => {

            assert_eq!(expected["type"], "Vector3");
            native_floats(values, &expected["value"]);

        }
        Value::Color3(values) => {

            assert_eq!(expected["type"], "Color3");
            native_floats(values, &expected["value"]);

        }
        Value::EnumItem { name, value } => {

            assert_eq!(expected["type"], "EnumItem");
            assert_eq!(expected["name"], name.as_str());
            assert_eq!(expected["value"].as_u64(), Some(u64::from(*value)));

        }
        Value::NumberSequence(points) => {

            assert_eq!(expected["type"], "NumberSequence");
            let expected = expected["value"].as_array().unwrap();
            assert_eq!(points.len(), expected.len());
            for (point, expected) in points.iter().zip(expected) {
                native_floats(point, expected);
            }

        }
        Value::ColorSequence(points) => {

            assert_eq!(expected["type"], "ColorSequence");
            let expected = expected["value"].as_array().unwrap();
            assert_eq!(points.len(), expected.len());
            for (point, expected) in points.iter().zip(expected) {
                native_floats(point, expected);
            }

        }
        Value::CFrame(values) => {

            assert_eq!(expected["type"], "CFrame");
            let (sx, cx) = values[3].sin_cos();
            let (sy, cy) = values[4].sin_cos();
            let (sz, cz) = values[5].sin_cos();
            let matrix = [
                values[0],
                values[1],
                values[2],
                cy * cz,
                -cy * sz,
                sy,
                cx * sz + sx * sy * cz,
                cx * cz - sx * sy * sz,
                -sx * cy,
                sx * sz - cx * sy * cz,
                sx * cz + cx * sy * sz,
                cx * cy,
            ];
            native_floats(&matrix, &expected["value"]);

        }
        // uri identity is checked against the separate typed Content oracle below.
        Value::Content(_) => assert_eq!(expected["type"], "Content"),
        other => panic!("uncovered native oracle value: {other:?}"),

    }

}

#[test]
#[ignore = "requires the captured PrinceSlash definition and independent native value oracles"]
fn captured_prince_slash_matches_native_graph() {

    use sha2::{Digest, Sha256};
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::Path;

    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let directory = repository.join("work/bladeball_sword_effects_20261012/evidence/prince_slash_88712_20261013_a");
    let bytes = fs::read(directory.join("model.bin")).unwrap();
    assert_eq!(bytes.len(), 10_241);
    assert_eq!(format!("{:x}", Sha256::digest(&bytes)),
               "41c0f57558faf1b7a4b13378361d76e507a36284c3156b9ff131c05916df8e5e");
    let oracle = fs::read(directory.join("oracle.json")).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&oracle)),
               "13c12bcef34ef424e99772d33d72ebc1b04ca5ff747e6aaa4e4c728482aacd65");
    let oracle: serde_json::Value = serde_json::from_slice(&oracle).unwrap();
    let shape = fs::read(directory.join("shape_oracle.json")).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&shape)),
               "52b4428e8ed6acfd03ca9174e292136918ae223519ca85877a1fe6206a78fb80");
    let shape: serde_json::Value = serde_json::from_slice(&shape).unwrap();
    let shape = shape.as_array().unwrap();
    let decoded = decode(&bytes).unwrap();
    let mut actual = Vec::new();
    nodes(&decoded.value, &mut actual);
    assert_eq!(actual.len(), 10);
    let expected = oracle["nodes"].as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    assert_eq!(actual.len(), shape.len());
    let (mut emitters, mut sounds, mut attachments, mut bursts) = (0, 0, 0, 0);
    let mut resources = BTreeSet::new();
    for (index, (node, expected)) in actual.iter().zip(expected).enumerate() {

        assert_eq!(field(node, "ClassName"), Some(&Value::String(expected["class"].as_str().unwrap().into())));
        for (key, presence) in [
            ("Properties", "has_properties"),
            ("Attributes", "has_attributes"),
            ("Children", "has_children"),
            ("Tags", "has_tags"),
            ("Id", "has_id"),
        ] {
            assert_eq!(field(node, key).is_some(), shape[index][presence].as_bool().unwrap(), "{key}");
        }
        if let Some(id) = expected["id"].as_str() {
            assert_eq!(field(node, "Id"), Some(&Value::String(id.to_string())));
        }
        for section in ["Properties", "Attributes"] {

            let native = &expected[section.to_lowercase()];
            if let Some(native) = native.as_object() {

                let Value::Dictionary(values) = field(node, section).unwrap() else {
                    panic!("expected {section} dictionary")
                };
                assert_eq!(values.len(), native.len());
                for (key, expected) in native {
                    native_value(values.get(key).unwrap(), expected);
                }

            } else {
                assert!(field(node, section).is_none());
            }

        }
        match expected["class"].as_str().unwrap() {

            "ParticleEmitter" => {

                emitters += 1;
                assert_eq!(field(field(node, "Properties").unwrap(), "Enabled"), Some(&Value::Bool(false)));
                let Value::Number(count) = field(field(node, "Attributes").unwrap(), "EmitCount").unwrap() else {
                    panic!("missing burst count")
                };
                bursts += *count as u32;

            }
            "Sound" => sounds += 1,
            "Attachment" => attachments += 1,
            "Part" => {},
            other => panic!("unexpected slash class {other}"),

        }
        let Value::Dictionary(properties) = field(node, "Properties").unwrap() else {
            panic!("expected properties")
        };
        for value in properties.values() {
            if let Value::Content(Some(uri)) = value {
                resources.insert(uri.strip_prefix("rbxassetid://").unwrap().to_string());
            }
        }

    }
    assert_eq!((emitters, sounds, attachments, bursts), (5, 2, 2, 17));
    let expected = oracle["assets"].as_array().unwrap().iter().map(|id| id.as_str().unwrap().to_string()).collect();
    assert_eq!(resources, expected);
    let content = fs::read(directory.join("content_oracle.json")).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&content)),
               "971cd54b740a5a923c47a24838fbf99109159f0f3ff85a4c1a489ba1c6e1160d");
    let content: serde_json::Value = serde_json::from_slice(&content).unwrap();
    let content = content["content"].as_array().unwrap();
    assert_eq!(content.len(), 7);
    for record in content {

        let node = actual[record["node"].as_u64().unwrap() as usize - 1];
        let properties = field(node, "Properties").unwrap();
        assert_eq!(record["source_type"], 1);
        assert_eq!(field(properties, record["property"].as_str().unwrap()),
                   Some(&Value::Content(Some(record["uri"].as_str().unwrap().to_string()))));

    }
    println!("PrinceSlash parsed bytes: {}", decoded.used_bytes);

}
