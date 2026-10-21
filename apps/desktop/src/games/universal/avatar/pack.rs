use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};

const max_asset_bytes: usize = 4 * 1024 * 1024;
const max_pack_bytes: usize = 12 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub(super) enum Role {
    HeadMesh,
    HeadTexture,
    CapMesh,
    CapTexture,
    Shirt,
    Pants,
    AxeMesh,
    AxeTexture,
    TorsoMesh,
    LeftArmMesh,
    RightArmMesh,
    LeftLegMesh,
    RightLegMesh,
}

impl Role {
    pub(super) fn mesh(self) -> bool {

        !matches!(self, Self::HeadTexture | Self::CapTexture | Self::Shirt | Self::Pants | Self::AxeTexture)

    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u32,
    user_id: u64,
    rig: String,
    body: Body,
    profile_sha256: String,
    assets: Vec<Asset>,
    #[serde(default)]
    appearance: Option<Appearance>,
    #[serde(default)]
    body_texture: Option<Role>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Body {
    Stock,
    Source,
    Target,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Appearance {
    pub(super) colors: BTreeMap<String, [u8; 3]>,
    pub(super) cap_scale: [f32; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    role: Role,
    filename: String,
    sha256: String,
    bytes: usize,
}

pub(super) struct Payload {
    pub(super) filename: String,
    pub(super) sha256: String,
    pub(super) bytes: Vec<u8>,
}

pub(super) struct Pack {
    pub(super) user_id: u64,
    pub(super) profile_sha256: String,
    pub(super) body: Body,
    pub(super) assets: BTreeMap<Role, Payload>,
    pub(super) appearance: Option<Appearance>,
    pub(super) body_texture: Option<Role>,
}

impl Pack {
    pub(super) fn load(directory: &Path, user_id: u64) -> Result<Self, String> {

        if !(1..=9_007_199_254_740_991).contains(&user_id) {
            return Err("Avatar user ID is invalid".into());
        }
        checked_path(directory)?;
        let bytes = bounded_file(&directory.join("pack.json"), 64 * 1024)?;
        let manifest: Manifest = serde_json::from_slice(&bytes).map_err(|_| "Avatar cache manifest is invalid")?;
        if !matches!(
            (manifest.format, manifest.appearance.as_ref(), manifest.body),
            (1, None, Body::Stock) | (2, Some(_), Body::Stock | Body::Source) | (3, Some(_), Body::Target)
        ) || manifest.user_id != user_id
            || manifest.rig != "R6"
            || !hash_string(&manifest.profile_sha256)
            || manifest.assets.len() != if manifest.body == Body::Target { 13 } else { 8 }
        {
            return Err("Avatar cache identity, rig or asset coverage is unsupported".into());
        }
        if let Some(appearance) = &manifest.appearance {

            let names = ["Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg"];
            if appearance.colors.len() != names.len()
                || names.iter().any(|name| !appearance.colors.contains_key(*name))
                || appearance.cap_scale.iter().any(|value| !value.is_finite() || *value <= 0.0 || *value > 16.0)
            {
                return Err("Avatar cache colors or mesh scale are invalid".into());
            }

        }
        let mut assets = BTreeMap::new();
        let mut total = 0usize;
        for asset in manifest.assets {

            if asset.filename.is_empty()
                || asset.filename.len() > 14
                || asset.filename.starts_with('.')
                || !asset.filename.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.'))
                || !asset.filename.ends_with(if asset.role.mesh() { ".mesh" } else { ".png" })
                || !hash_string(&asset.sha256)
                || !(1..=max_asset_bytes).contains(&asset.bytes)
                || assets.contains_key(&asset.role)
            {
                return Err("Avatar cache asset identity is invalid or duplicated".into());
            }
            total = total.checked_add(asset.bytes).ok_or("Avatar cache size overflow")?;
            if total > max_pack_bytes {
                return Err("Avatar cache exceeds its size limit".into());
            }
            let bytes = bounded_file(&directory.join(&asset.filename), asset.bytes)?;
            if bytes.len() != asset.bytes || format!("{:x}", Sha256::digest(&bytes)) != asset.sha256 {
                return Err("Avatar cache payload no longer matches its manifest".into());
            }
            if asset.role.mesh() {
                check_mesh(&bytes)?;
            } else {
                check_png(&bytes)?;
            }
            assets.insert(asset.role, Payload { filename: asset.filename, sha256: asset.sha256, bytes });

        }
        let required = [
            Role::HeadMesh,
            Role::HeadTexture,
            Role::CapMesh,
            Role::CapTexture,
            Role::Shirt,
            Role::Pants,
            Role::AxeMesh,
            Role::AxeTexture,
        ];
        let body_roles = [
            Role::TorsoMesh,
            Role::LeftArmMesh,
            Role::RightArmMesh,
            Role::LeftLegMesh,
            Role::RightLegMesh,
        ];
        if required.iter().any(|role| !assets.contains_key(role))
            || (manifest.body == Body::Target && body_roles.iter().any(|role| !assets.contains_key(role)))
            || (manifest.body != Body::Target && body_roles.iter().any(|role| assets.contains_key(role)))
        {
            return Err("Avatar cache role coverage is incomplete or incompatible with its body".into());
        }
        match (manifest.body, manifest.body_texture) {

            (Body::Target, Some(role)) if !role.mesh() && assets.contains_key(&role) => {}
            (Body::Stock | Body::Source, None) => {}
            _ => return Err("Avatar target body requires an explicit validated texture atlas".into()),

        }
        Ok(Self {
            user_id,
            profile_sha256: manifest.profile_sha256,
            body: manifest.body,
            assets,
            appearance: manifest.appearance,
            body_texture: manifest.body_texture,
        })

    }
}

struct InstalledFile {
    path: PathBuf,
    digest: String,
    identity: (u64, u64),
    complete: bool,
    handle: Option<File>,
}

#[derive(Default)]
pub(super) struct Installed {
    files: Vec<InstalledFile>,
}

impl Installed {
    pub(super) fn prepare(executable: &Path, pack: &mut Pack) -> Result<Self, String> {

        let parent = executable.parent().ok_or("Avatar executable directory is unavailable")?;
        let content = checked_path(&parent.join("content"))?;
        let directory = content.join("avatar");
        if !directory.exists() {
            fs::create_dir(&directory).map_err(|_| "Avatar content directory could not be created")?;
        }
        let directory = checked_path(&directory)?;
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "Avatar asset clock is unavailable")?
            .as_nanos() as u32
            & 0xff_ffff;
        let mut installed = Self::default();
        let result = (|| {

            for (index, (role, payload)) in pack.assets.iter_mut().enumerate() {

                let filename = format!("a{index}{nonce:06x}.{}", if role.mesh() { "mesh" } else { "png" });
                let path = directory.join(&filename);
                let mut options = OpenOptions::new();
                options.read(true).write(true).create_new(true);
                #[cfg(windows)]
                {

                    use std::os::windows::fs::OpenOptionsExt;
                    options.access_mode(0x8000_0000 | 0x4000_0000 | 0x0001_0000).share_mode(1);

                }
                let writer = options.open(&path).map_err(|_| "Avatar asset path is already owned or unavailable")?;
                let identity = match file_identity(&writer) {

                    Ok(identity) => identity,
                    Err(error) => {

                        delete_file(&writer, &path)?;
                        return Err(error);

                    }

                };
                installed.files.push(InstalledFile {
                    path: path.clone(),
                    digest: payload.sha256.clone(),
                    identity,
                    complete: false,
                    handle: Some(writer),
                });
                let file = installed.files.last_mut().ok_or("Avatar asset ownership was lost")?;
                let writer = file.handle.as_mut().ok_or("Avatar asset writer is unavailable")?;
                writer.write_all(&payload.bytes).map_err(|_| "Avatar asset could not be written")?;
                writer.sync_all().map_err(|_| "Avatar asset could not be flushed")?;
                file.complete = true;
                file.handle.take();
                let mut options = OpenOptions::new();
                options.read(true);
                #[cfg(windows)]
                {

                    use std::os::windows::fs::OpenOptionsExt;
                    // native readers can open the payload while replacement and deletion stay denied.
                    options.share_mode(1);

                }
                let handle = options.open(&path).map_err(|_| "Avatar asset read lease could not be opened")?;
                if file_identity(&handle)? != identity {
                    return Err("An independent avatar asset replacement is preserved".into());
                }
                file.handle = Some(handle);
                file.check()?;
                if bounded_file(&path, max_asset_bytes)? != payload.bytes {
                    return Err("Avatar prepared asset changed before native loading".into());
                }
                payload.filename = filename;

            }
            Ok(())

        })();
        if let Err(error) = result {
            return match installed.cleanup() {

                Ok(()) => Err(error),
                Err(cleanup) => Err(format!("{error}; {cleanup}; retained assets: {:?}", installed.paths())),

            };
        }
        Ok(installed)

    }

    pub(super) fn check(&self) -> Result<(), String> {

        for file in &self.files {
            file.check()?;
        }
        Ok(())

    }

    pub(super) fn paths(&self) -> Vec<String> {

        self.files.iter().map(|file| file.path.to_string_lossy().into_owned()).collect()

    }

    pub(super) fn cleanup(&mut self) -> Result<(), String> {

        while let Some(file) = self.files.last_mut() {

            if file.complete {
                file.check()?;
            }
            if !file.complete && file.handle.is_some() {

                delete_file(file.handle.as_ref().unwrap(), &file.path)?;
                file.handle.take();

            } else {

                file.handle.take();
                let mut options = OpenOptions::new();
                options.read(true);
                #[cfg(windows)]
                {

                    use std::os::windows::fs::OpenOptionsExt;
                    options.access_mode(0x8000_0000 | 0x0001_0000).share_mode(1);

                }
                let handle = options.open(&file.path).map_err(|_| "Avatar asset cleanup handle is unavailable")?;
                file.check_handle(&handle)?;
                delete_file(&handle, &file.path)?;
                drop(handle);

            }
            self.files.pop();

        }
        Ok(())

    }
}

impl InstalledFile {
    fn check(&self) -> Result<(), String> {

        checked_path(&self.path)?;
        let handle = File::open(&self.path).map_err(|_| "Avatar installed asset is unavailable")?;
        self.check_handle(&handle)

    }

    fn check_handle(&self, handle: &File) -> Result<(), String> {

        if file_identity(handle)? != self.identity
            || (self.complete && format!("{:x}", Sha256::digest(read_file(handle, max_asset_bytes)?)) != self.digest)
        {
            return Err("An independent avatar asset replacement is preserved".into());
        }
        Ok(())

    }
}

fn file_identity(file: &File) -> Result<(u64, u64), String> {

    #[cfg(windows)]
    {

        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle};

        let mut information = BY_HANDLE_FILE_INFORMATION::default();
        // the file owns the handle and the output storage remains valid for this synchronous call.
        unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut information) }
            .map_err(|_| "Avatar file identity could not be read")?;
        if information.nNumberOfLinks != 1 || information.dwFileAttributes & 0x400 != 0 {
            return Err("Avatar asset must be a regular file with one link".into());
        }
        Ok((
            information.dwVolumeSerialNumber as u64,
            ((information.nFileIndexHigh as u64) << 32) | information.nFileIndexLow as u64,
        ))

    }
    #[cfg(not(windows))]
    {

        use std::os::unix::fs::MetadataExt;
        let metadata = file.metadata().map_err(|_| "Avatar file identity could not be read")?;
        if metadata.nlink() != 1 {
            return Err("Avatar asset must have one link".into());
        }
        Ok((metadata.dev(), metadata.ino()))

    }

}

fn delete_file(file: &File, _path: &Path) -> Result<(), String> {

    #[cfg(windows)]
    {

        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::Storage::FileSystem::{FILE_DISPOSITION_INFO, FileDispositionInfo, SetFileInformationByHandle};

        let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
        // delete access was requested on this owned file handle; no path is reopened by this call.
        unsafe {
            SetFileInformationByHandle(
                HANDLE(file.as_raw_handle()),
                FileDispositionInfo,
                (&disposition as *const FILE_DISPOSITION_INFO).cast(),
                std::mem::size_of_val(&disposition) as u32,
            )
        }
        .map_err(|_| "Avatar asset removal remains pending")?;

    }
    #[cfg(not(windows))]
    fs::remove_file(_path).map_err(|_| "Avatar asset removal remains pending")?;
    Ok(())

}

fn read_file(file: &File, limit: usize) -> Result<Vec<u8>, String> {

    let info = file.metadata().map_err(|_| "Avatar cache file is unavailable")?;
    if !info.is_file() || info.len() == 0 || info.len() > limit as u64 {
        return Err("Avatar cache file exceeds its bound".into());
    }
    let mut bytes = Vec::with_capacity(info.len() as usize);
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Avatar cache file could not be read")?;
    if bytes.len() > limit {
        return Err("Avatar cache file grew beyond its bound".into());
    }
    Ok(bytes)

}

pub(super) fn checked_path(path: &Path) -> Result<PathBuf, String> {

    if !path.is_absolute() {
        return Err("Avatar cache path must be absolute".into());
    }
    for ancestor in path.ancestors() {

        let info = fs::symlink_metadata(ancestor).map_err(|_| "Avatar cache path is unavailable")?;
        if info.file_type().is_symlink() {
            return Err("Avatar cache path crosses a symbolic link".into());
        }
        #[cfg(windows)]
        {

            use std::os::windows::fs::MetadataExt;
            if info.file_attributes() & 0x400 != 0 {
                return Err("Avatar cache path crosses a reparse point".into());
            }

        }

    }
    path.canonicalize().map_err(|_| "Avatar cache path could not be resolved".into())

}

fn bounded_file(path: &Path, limit: usize) -> Result<Vec<u8>, String> {

    let path = checked_path(path)?;
    let info = fs::metadata(&path).map_err(|_| "Avatar cache file is unavailable")?;
    if !info.is_file() || info.len() == 0 || info.len() > limit as u64 {
        return Err("Avatar cache file exceeds its bound".into());
    }
    let mut bytes = Vec::with_capacity(info.len() as usize);
    File::open(path)
        .map_err(|_| "Avatar cache file could not be opened")?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Avatar cache file could not be read")?;
    if bytes.len() > limit {
        return Err("Avatar cache file grew beyond its bound".into());
    }
    Ok(bytes)

}

fn hash_string(value: &str) -> bool {

    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))

}

fn check_png(bytes: &[u8]) -> Result<(), String> {

    if bytes.len() < 33 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || &bytes[12..16] != b"IHDR" {
        return Err("Avatar texture is not a bounded PNG input".into());
    }
    let width = u32::from_be_bytes(bytes[16..20].try_into().map_err(|_| "Avatar PNG width is unavailable")?);
    let height = u32::from_be_bytes(bytes[20..24].try_into().map_err(|_| "Avatar PNG height is unavailable")?);
    if !(1..=2048).contains(&width) || !(1..=2048).contains(&height) {
        return Err("Avatar texture dimensions exceed their bound".into());
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "Avatar PNG format could not be read")?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader.decode().map_err(|_| "Avatar PNG could not be decoded within its bound")?;
    if decoded.width() != width || decoded.height() != height {
        return Err("Avatar PNG decoded dimensions changed".into());
    }
    Ok(())

}

fn check_mesh(bytes: &[u8]) -> Result<(), String> {

    if bytes.len() < 25 || !bytes.starts_with(b"version 2.00\n") || bytes[13..17] != [12, 0, 40, 12] {
        return Err("Avatar mesh is not the verified version 2 input".into());
    }
    let vertices =
        u32::from_le_bytes(bytes[17..21].try_into().map_err(|_| "Avatar vertex count is unavailable")?) as usize;
    let faces = u32::from_le_bytes(bytes[21..25].try_into().map_err(|_| "Avatar face count is unavailable")?) as usize;
    if !(1..=100_000).contains(&vertices)
        || !(1..=200_000).contains(&faces)
        || bytes.len() != 25 + vertices * 40 + faces * 12
    {
        return Err("Avatar mesh geometry exceeds its bound".into());
    }
    let end = 25 + vertices * 40;
    for vertex in bytes[25..end].chunks_exact(40) {
        if vertex[..32].chunks_exact(4).any(|value| !f32::from_le_bytes(value.try_into().unwrap()).is_finite()) {
            return Err("Avatar mesh contains a non-finite vertex".into());
        }
    }
    for face in bytes[end..].chunks_exact(4) {
        if u32::from_le_bytes(face.try_into().unwrap()) as usize >= vertices {
            return Err("Avatar mesh face references a missing vertex".into());
        }
    }
    Ok(())

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/avatar/pack.rs"]
mod tests;
