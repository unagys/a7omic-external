use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path};
use std::sync::Arc;

use flate2::read::MultiGzDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::shared::asset_proxy::{AssetKind, AssetReplacement};

pub(crate) mod model;
pub(crate) mod assets;

const max_manifest_bytes: usize = 64 * 1024;
const max_payload_bytes: usize = 4 * 1024 * 1024;
const max_pack_bytes: usize = 12 * 1024 * 1024;
const max_assets: usize = 64;
const max_asset_id: u64 = 9_007_199_254_740_991;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Mesh,
    Texture,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Encoding {
    Identity,
    Gzip,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    source_id: u64,
    replacement_id: u64,
    kind: Kind,
    filename: String,
    encoding: Encoding,
    bytes: usize,
    sha256: String,
    payload_bytes: usize,
    payload_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u32,
    source_sword: String,
    sword: String,
    assets: Vec<Asset>,
}

struct Payload {
    source_id: u64,
    kind: Kind,
    bytes: Arc<[u8]>,
    sha256: String,
}

/// resource replacement only; a pack does not construct or mount a complete sword model.
pub(crate) struct SkinPack {
    pub(crate) source_sword: String,
    pub(crate) sword: String,
    assets: Vec<Payload>,
}

impl SkinPack {
    /// caller runs loading on a worker, never on the control or presentation path.
    pub(crate) fn load(root: &Path, manifest: &[u8], source_sword: &str, sword: &str) -> Result<Self, String> {

        if manifest.is_empty() || manifest.len() > max_manifest_bytes {
            return Err("Sword manifest exceeds its bound".into());
        }
        let manifest: Manifest = serde_json::from_slice(manifest).map_err(|_| "Sword manifest is invalid")?;
        if manifest.schema != 1
            || manifest.source_sword != source_sword
            || manifest.sword != sword
            || source_sword.trim().is_empty()
            || sword.trim().is_empty()
            || source_sword == sword
        {
            return Err("Sword manifest does not match the selected pair".into());
        }
        if manifest.assets.is_empty() || manifest.assets.len() > max_assets {
            return Err("Sword asset coverage exceeds its bound".into());
        }
        check_path(root)?;
        if !root.is_dir() {
            return Err("Sword asset root is not a directory".into());
        }
        let mut sources = BTreeSet::new();
        let mut total = 0usize;
        let mut assets = Vec::with_capacity(manifest.assets.len());
        for asset in manifest.assets {

            if !(1..=max_asset_id).contains(&asset.source_id)
                || !(1..=max_asset_id).contains(&asset.replacement_id)
                || asset.source_id == asset.replacement_id
                || !sources.insert(asset.source_id)
            {
                return Err("Sword asset IDs are invalid or duplicated".into());
            }
            if !hash_string(&asset.sha256)
                || !hash_string(&asset.payload_sha256)
                || !(1..=max_payload_bytes).contains(&asset.bytes)
                || !(1..=max_payload_bytes).contains(&asset.payload_bytes)
            {
                return Err("Sword asset hashes or byte counts are invalid".into());
            }
            total = total
                .checked_add(asset.bytes)
                .and_then(|size| size.checked_add(asset.payload_bytes))
                .ok_or("Sword pack size overflow")?;
            if total > max_pack_bytes {
                return Err("Sword pack exceeds its byte bound".into());
            }
            let mut components = Path::new(&asset.filename).components();
            if asset.filename.contains(['/', '\\', ':'])
                || !matches!(components.next(), Some(Component::Normal(_)))
                || components.next().is_some()
            {
                return Err("Sword asset filename must be local to its root".into());
            }
            let path = root.join(&asset.filename);
            check_path(&path)?;
            let file = File::open(&path).map_err(|_| "Sword asset could not be opened")?;
            let info = file.metadata().map_err(|_| "Sword asset metadata is unavailable")?;
            if !info.is_file() || info.len() != asset.bytes as u64 {
                return Err("Sword asset stored byte count changed".into());
            }
            let mut stored = Vec::with_capacity(asset.bytes);
            file.take(asset.bytes as u64 + 1)
                .read_to_end(&mut stored)
                .map_err(|_| "Sword asset could not be read")?;
            if stored.len() != asset.bytes || hash(&stored) != asset.sha256 {
                return Err("Sword asset stored hash or size changed".into());
            }
            let bytes = decode(&stored, asset.encoding, asset.payload_bytes)?;
            if hash(&bytes) != asset.payload_sha256 {
                return Err("Sword asset payload hash changed".into());
            }
            match asset.kind {

                Kind::Mesh if !bytes.starts_with(b"version ") => return Err("Sword mesh version is missing".into()),
                Kind::Texture if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") => return Err("Sword texture is not PNG".into()),
                _ => {}

            }
            assets.push(Payload {
                source_id: asset.source_id,
                kind: asset.kind,
                bytes: Arc::from(bytes),
                sha256: asset.payload_sha256,
            });

        }
        let pack = Self {
            source_sword: manifest.source_sword,
            sword: manifest.sword,
            assets,
        };
        // use the transport's validation too; no listener or native mutation starts here.
        pack.replacements()?;
        Ok(pack)

    }

    pub(crate) fn replacements(&self) -> Result<Vec<AssetReplacement>, String> {

        self.assets
            .iter()
            .map(|payload| {

                let kind = match payload.kind { Kind::Mesh => AssetKind::Mesh, Kind::Texture => AssetKind::Image };
                AssetReplacement::new(payload.source_id, kind, payload.bytes.clone(), &payload.sha256)

            })
            .collect()

    }
}

fn hash_string(value: &str) -> bool {

    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))

}

fn hash(bytes: &[u8]) -> String {

    format!("{:x}", Sha256::digest(bytes))

}

fn decode(stored: &[u8], encoding: Encoding, expected_bytes: usize) -> Result<Vec<u8>, String> {

    let mut bytes = Vec::with_capacity(expected_bytes);
    match encoding {

        Encoding::Identity => bytes.extend_from_slice(stored),
        Encoding::Gzip => {

            if !stored.starts_with(b"\x1f\x8b") {
                return Err("Sword gzip header is missing".into());
            }
            MultiGzDecoder::new(stored)
                .take(expected_bytes as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| "Sword gzip payload is invalid")?;

        }

    }
    if bytes.len() != expected_bytes {
        return Err("Sword payload decoded byte count changed".into());
    }
    Ok(bytes)

}

fn check_path(path: &Path) -> Result<(), String> {

    if !path.is_absolute() {
        return Err("Sword asset root must be absolute".into());
    }
    for ancestor in path.ancestors() {

        let info = fs::symlink_metadata(ancestor).map_err(|_| "Sword asset path is unavailable")?;
        if info.file_type().is_symlink() {
            return Err("Sword asset path crosses a symbolic link".into());
        }
        #[cfg(windows)]
        {

            use std::os::windows::fs::MetadataExt;
            if info.file_attributes() & 0x400 != 0 {
                return Err("Sword asset path crosses a reparse point".into());
            }

        }

    }
    Ok(())

}

#[cfg(test)]
#[path = "../../../tests/unit/games/bladeball/skin_changer.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/games/bladeball/skin_changer/capture.rs"]
mod capture;
