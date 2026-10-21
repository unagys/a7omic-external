use super::*;
use std::io::{Cursor, Write};
use std::path::PathBuf;

use flate2::{Compression, write::GzEncoder};
use serde_json::{Value, json};

struct Fixture {
    root: PathBuf,
    manifest: Value,
}

impl Fixture {
    fn new(gzip: bool) -> Self {

        let root = std::env::temp_dir().join(format!("a7mc_sword_pack_{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let mut mesh = b"version 2.00\n".to_vec();
        mesh.extend_from_slice(&[12, 0, 40, 12]);
        mesh.extend_from_slice(&1u32.to_le_bytes());
        mesh.extend_from_slice(&1u32.to_le_bytes());
        mesh.extend_from_slice(&[0; 52]);
        let mut texture = Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(2, 2).write_to(&mut texture, image::ImageFormat::Png).unwrap();
        let mut assets = Vec::new();
        for (index, (kind, payload)) in [("mesh", mesh), ("texture", texture.into_inner())].into_iter().enumerate() {

            let stored = if gzip {

                let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
                encoder.write_all(&payload).unwrap();
                encoder.finish().unwrap()

            } else {
                payload.clone()
            };
            let filename = format!("asset_{index}.bin");
            fs::write(root.join(&filename), &stored).unwrap();
            assets.push(json!({
                "source_id": 10 + index, "replacement_id": 20 + index, "kind": kind, "filename": filename,
                "encoding": if gzip { "gzip" } else { "identity" }, "bytes": stored.len(), "sha256": hash(&stored),
                "payload_bytes": payload.len(), "payload_sha256": hash(&payload),
            }));

        }
        let manifest = json!({ "schema": 1, "source_sword": "Base Sword", "sword": "Prince Blade", "assets": assets });
        Self { root, manifest }

    }

    fn load(&self) -> Result<SkinPack, String> {

        SkinPack::load(&self.root, &serde_json::to_vec(&self.manifest).unwrap(), "Base Sword", "Prince Blade")

    }
}

impl Drop for Fixture {
    fn drop(&mut self) {

        assert_eq!(self.root.parent(), Some(std::env::temp_dir().as_path()));
        fs::remove_dir_all(&self.root).unwrap();

    }
}

#[test]
fn plain_and_gzip_packs_produce_the_same_served_bytes() {

    let plain = Fixture::new(false).load().unwrap();
    let gzip = Fixture::new(true).load().unwrap();
    assert_eq!(plain.source_sword, "Base Sword");
    assert_eq!(plain.sword, "Prince Blade");
    assert_eq!(plain.assets.len(), 2);
    assert_eq!(gzip.replacements().unwrap().len(), 2);
    for (left, right) in plain.assets.iter().zip(&gzip.assets) {

        assert_eq!(left.source_id, right.source_id);
        assert_eq!(left.bytes, right.bytes);
        assert_eq!(left.sha256, right.sha256);
        assert!(!right.bytes.starts_with(b"\x1f\x8b"));

    }

}

#[test]
fn changed_selection_and_unknown_manifest_fields_are_rejected() {

    let mut fixture = Fixture::new(false);
    let bytes = serde_json::to_vec(&fixture.manifest).unwrap();
    assert!(SkinPack::load(&fixture.root, &bytes, "Other Sword", "Prince Blade").is_err());
    assert!(SkinPack::load(&fixture.root, &bytes, "Base Sword", "Other Sword").is_err());
    fixture.manifest["full_model_verified"] = true.into();
    assert!(fixture.load().is_err());

}

#[test]
fn invalid_ids_duplicate_sources_and_empty_coverage_are_rejected() {

    for value in [0u64, max_asset_id + 1] {

        let mut fixture = Fixture::new(false);
        fixture.manifest["assets"][0]["source_id"] = value.into();
        assert!(fixture.load().is_err());

    }
    let mut fixture = Fixture::new(false);
    fixture.manifest["assets"][1]["source_id"] = 10.into();
    assert!(fixture.load().is_err());
    fixture.manifest["assets"] = json!([]);
    assert!(fixture.load().is_err());

}

#[test]
fn self_mapping_and_schema_mismatch_are_rejected() {

    let mut fixture = Fixture::new(false);
    fixture.manifest["assets"][0]["replacement_id"] = 10.into();
    assert!(fixture.load().is_err());
    fixture.manifest["assets"][0]["replacement_id"] = 20.into();
    fixture.manifest["schema"] = 2.into();
    assert!(fixture.load().is_err());

}

#[test]
fn filenames_cannot_escape_the_asset_root() {

    for name in ["../asset_0.bin", "nested/asset_0.bin", "", ".", "C:\\outside.bin"] {

        let mut fixture = Fixture::new(false);
        fixture.manifest["assets"][0]["filename"] = name.into();
        assert!(fixture.load().is_err(), "accepted filename {name:?}");

    }
    let fixture = Fixture::new(false);
    assert!(SkinPack::load(Path::new("relative"), &serde_json::to_vec(&fixture.manifest).unwrap(),
                          "Base Sword", "Prince Blade").is_err());

}

#[test]
fn stored_and_decoded_hashes_are_checked_separately() {

    for key in ["sha256", "payload_sha256"] {

        let mut fixture = Fixture::new(true);
        fixture.manifest["assets"][0][key] = "0".repeat(64).into();
        assert!(fixture.load().is_err());
        fixture.manifest["assets"][0][key] = "NOT_A_HASH".into();
        assert!(fixture.load().is_err());

    }

}

#[test]
fn changed_file_and_missing_file_are_rejected() {

    let fixture = Fixture::new(true);
    let path = fixture.root.join("asset_0.bin");
    let mut bytes = fs::read(&path).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(&path, &bytes).unwrap();
    assert!(fixture.load().is_err());
    fs::remove_file(path).unwrap();
    assert!(fixture.load().is_err());

}

#[test]
fn gzip_expansion_stops_at_the_declared_bound() {

    let fixture = Fixture::new(true);
    let stored = fs::read(fixture.root.join("asset_0.bin")).unwrap();
    assert!(decode(&stored, Encoding::Gzip, 1).is_err());
    assert!(decode(&stored, Encoding::Gzip, max_payload_bytes).is_err());
    let mut truncated = stored.clone();
    truncated.truncate(truncated.len() - 4);
    assert!(decode(&truncated, Encoding::Gzip, 77).is_err());
    assert!(decode(b"not gzip", Encoding::Gzip, 1).is_err());

}

#[test]
fn byte_counts_and_resource_kinds_are_validated() {

    for key in ["bytes", "payload_bytes"] {

        let mut fixture = Fixture::new(true);
        fixture.manifest["assets"][0][key] = 0.into();
        assert!(fixture.load().is_err());
        fixture.manifest["assets"][0][key] = (max_payload_bytes + 1).into();
        assert!(fixture.load().is_err());

    }
    let mut fixture = Fixture::new(false);
    fixture.manifest["assets"][0]["kind"] = "texture".into();
    assert!(fixture.load().is_err());

}

#[test]
fn loaded_payload_is_immutable_when_disk_files_change() {

    let fixture = Fixture::new(true);
    let pack = fixture.load().unwrap();
    let original = pack.assets[0].bytes.clone();
    fs::write(fixture.root.join("asset_0.bin"), b"changed").unwrap();
    assert_eq!(pack.assets[0].bytes, original);
    assert_eq!(pack.replacements().unwrap().len(), 2);
    assert!(fixture.load().is_err());

}

#[test]
#[ignore = "requires retained, independently exported Prince Blade assets"]
fn captured_prince_payloads_match_the_rust_transport() {

    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let root = repository.join("work/bladeball_cache_substitution/roblox_sword_complete_20260924_internal/asset_blobs");
    let manifest = fs::read(repository.join("docs/assets/bladeball/prince_asset_pilot.json")).unwrap();
    let pack = SkinPack::load(&root, &manifest, "Base Sword", "Prince Blade").unwrap();
    assert_eq!(pack.assets[0].bytes.len(), 100_101);
    assert!(pack.assets[0].bytes.starts_with(b"version 4.01\n"));
    assert_eq!(pack.assets[1].bytes.len(), 85_644);
    assert!(pack.assets[1].bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(pack.replacements().unwrap().len(), 2);

}
