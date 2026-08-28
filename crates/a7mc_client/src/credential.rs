use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::slice;

use thiserror::Error;
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::core::PCWSTR;
use zeroize::Zeroizing;

const __ENTROPY: &[u8] = b"A7MC.RememberedLicense.v1";
const __MAGIC: &[u8] = b"A7MC_LOGIN_V1\0";
const __MAX_LICENSE_BYTES: usize = 4 * 1024;
const __MAX_FILE_BYTES: usize = 64 * 1024;

pub trait CredentialStore {
    fn load(&self) -> Result<Option<Zeroizing<String>>, CredentialError>;
    fn save(&self, license: &str) -> Result<(), CredentialError>;
    fn clear(&self) -> Result<(), CredentialError>;
}

pub struct DpapiCredentialStore {
    path: PathBuf,
}

impl DpapiCredentialStore {
    pub fn for_current_user() -> Result<Self, CredentialError> {
        let mut path = local_app_data()?;
        path.push("Fatomic");
        path.push("auth");
        path.push("license.v1.bin");
        Ok(Self { path })
    }

    pub fn at(path: impl AsRef<Path>) -> Result<Self, CredentialError> {
        let path = path.as_ref().to_path_buf();
        if !path.is_absolute() {
            return Err(CredentialError::Path);
        }
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl CredentialStore for DpapiCredentialStore {
    fn load(&self) -> Result<Option<Zeroizing<String>>, CredentialError> {
        let parent = self.path.parent().ok_or(CredentialError::Path)?;
        if !parent.exists() {
            return Ok(None);
        }
        reject_reparse_chain(parent)?;
        let file = match open_no_follow(&self.path, false) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(CredentialError::Read),
        };
        reject_open_file_links(&file)?;
        let metadata = file.metadata().map_err(|_| CredentialError::Read)?;
        if !metadata.is_file() || metadata.len() == 0 || metadata.len() > __MAX_FILE_BYTES as u64 {
            return Err(CredentialError::Invalid);
        }
        let mut encrypted = Zeroizing::new(Vec::with_capacity(metadata.len() as usize));
        file.take((__MAX_FILE_BYTES + 1) as u64)
            .read_to_end(&mut encrypted)
            .map_err(|_| CredentialError::Read)?;
        if encrypted.len() <= __MAGIC.len()
            || encrypted.len() > __MAX_FILE_BYTES
            || !encrypted.starts_with(__MAGIC)
        {
            return Err(CredentialError::Invalid);
        }
        let plain = unprotect(&encrypted[__MAGIC.len()..])?;
        if plain.is_empty() || plain.len() > __MAX_LICENSE_BYTES {
            return Err(CredentialError::Invalid);
        }
        let license = std::str::from_utf8(&plain)
            .map_err(|_| CredentialError::Invalid)?
            .to_owned();
        validate_license(&license)?;
        Ok(Some(Zeroizing::new(license)))
    }

    fn save(&self, license: &str) -> Result<(), CredentialError> {
        validate_license(license)?;
        let encrypted = protect(license.as_bytes())?;
        let mut document = Zeroizing::new(Vec::with_capacity(__MAGIC.len() + encrypted.len()));
        document.extend_from_slice(__MAGIC);
        document.extend_from_slice(&encrypted);
        let parent = self.path.parent().ok_or(CredentialError::Path)?;
        create_directories_checked(parent)?;
        reject_reparse_chain(parent)?;
        reject_existing_link(&self.path)?;
        let temporary = parent.join(format!(".license.{}.tmp", uuid::Uuid::new_v4().simple()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|_| CredentialError::Write)?;
        let mut guard = TempGuard {
            path: temporary.clone(),
            parent: parent.to_path_buf(),
        };
        reject_open_file_links(&file)?;
        file.write_all(document.as_slice())
            .map_err(|_| CredentialError::Write)?;
        file.flush().map_err(|_| CredentialError::Write)?;
        file.sync_all().map_err(|_| CredentialError::Write)?;
        drop(file);
        reject_reparse_chain(parent)?;
        reject_existing_link(&self.path)?;
        reject_existing_link(&temporary)?;
        replace_file(&temporary, &self.path).map_err(|_| CredentialError::Write)?;
        guard.path.clear();
        sync_directory(parent)?;
        Ok(())
    }

    fn clear(&self) -> Result<(), CredentialError> {
        let parent = self.path.parent().ok_or(CredentialError::Path)?;
        if !parent.exists() {
            return Ok(());
        }
        reject_reparse_chain(parent)?;
        delete_no_follow(&self.path)
    }
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum CredentialError {
    #[error("saved login path is invalid")]
    Path,
    #[error("license key format is invalid")]
    Format,
    #[error("saved login could not be read")]
    Read,
    #[error("saved login is invalid")]
    Invalid,
    #[error("saved login encryption failed")]
    Protect,
    #[error("saved login could not be decrypted")]
    Unprotect,
    #[error("saved login could not be written")]
    Write,
    #[error("saved login could not be removed")]
    Clear,
}

pub fn validate_license(value: &str) -> Result<(), CredentialError> {
    if value.len() != 32 || !value.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(CredentialError::Format);
    }
    Ok(())
}

struct LocalBlob(CRYPT_INTEGER_BLOB);

struct TempGuard {
    path: PathBuf,
    parent: PathBuf,
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        if self.path.as_os_str().is_empty()
            || self.path.parent() != Some(self.parent.as_path())
            || !self
                .path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(".license.") && name.ends_with(".tmp"))
        {
            return;
        }
        if reject_reparse_chain(&self.parent).is_ok() && reject_existing_link(&self.path).is_ok() {
            let _ = fs::remove_file(&self.path);
        }
    }
}

impl Drop for LocalBlob {
    fn drop(&mut self) {
        if self.0.pbData.is_null() {
            return;
        }
        unsafe {
            self.0
                .pbData
                .write_bytes(0, usize::try_from(self.0.cbData).unwrap_or(0));
            let _ = LocalFree(Some(HLOCAL(self.0.pbData.cast())));
        }
        self.0.pbData = std::ptr::null_mut();
        self.0.cbData = 0;
    }
}

fn protect(plain: &[u8]) -> Result<Zeroizing<Vec<u8>>, CredentialError> {
    let input = input_blob(plain)?;
    let entropy = input_blob(__ENTROPY)?;
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(
            &input,
            PCWSTR::null(),
            Some(&entropy),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
        .map_err(|_| CredentialError::Protect)?;
    }
    copy_local_blob(LocalBlob(output))
}

fn unprotect(encrypted: &[u8]) -> Result<Zeroizing<Vec<u8>>, CredentialError> {
    let input = input_blob(encrypted)?;
    let entropy = input_blob(__ENTROPY)?;
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            Some(&entropy),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
        .map_err(|_| CredentialError::Unprotect)?;
    }
    copy_local_blob(LocalBlob(output))
}

fn input_blob(bytes: &[u8]) -> Result<CRYPT_INTEGER_BLOB, CredentialError> {
    Ok(CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(bytes.len()).map_err(|_| CredentialError::Invalid)?,
        pbData: bytes.as_ptr().cast_mut(),
    })
}

fn copy_local_blob(output: LocalBlob) -> Result<Zeroizing<Vec<u8>>, CredentialError> {
    let length = usize::try_from(output.0.cbData).map_err(|_| CredentialError::Invalid)?;
    if length == 0 || output.0.pbData.is_null() {
        return Err(CredentialError::Invalid);
    }
    let bytes = unsafe { slice::from_raw_parts(output.0.pbData, length) };
    Ok(Zeroizing::new(bytes.to_vec()))
}

fn local_app_data() -> Result<PathBuf, CredentialError> {
    let path = unsafe {
        SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DEFAULT, None)
            .map_err(|_| CredentialError::Path)?
    };
    let value = unsafe { path.to_string().map_err(|_| CredentialError::Path) };
    unsafe {
        CoTaskMemFree(Some(path.as_ptr().cast()));
    }
    value.map(PathBuf::from)
}

fn create_directories_checked(path: &Path) -> Result<(), CredentialError> {
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component.as_os_str());
        match fs::symlink_metadata(&current) {
            Ok(metadata) => reject_directory_metadata(&metadata)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::create_dir(&current).map_err(|_| CredentialError::Write)?;
                reject_directory_metadata(
                    &fs::symlink_metadata(&current).map_err(|_| CredentialError::Write)?,
                )?;
            }
            Err(_) => return Err(CredentialError::Path),
        }
    }
    Ok(())
}

fn reject_reparse_chain(path: &Path) -> Result<(), CredentialError> {
    if !path.is_absolute() {
        return Err(CredentialError::Path);
    }
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component.as_os_str());
        let metadata = fs::symlink_metadata(&current).map_err(|_| CredentialError::Path)?;
        reject_directory_metadata(&metadata)?;
    }
    Ok(())
}

#[cfg(windows)]
fn reject_directory_metadata(metadata: &fs::Metadata) -> Result<(), CredentialError> {
    use std::os::windows::fs::MetadataExt;

    if !metadata.is_dir() || metadata.file_attributes() & 0x400 != 0 {
        return Err(CredentialError::Path);
    }
    Ok(())
}

#[cfg(not(windows))]
fn reject_directory_metadata(metadata: &fs::Metadata) -> Result<(), CredentialError> {
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(CredentialError::Path);
    }
    Ok(())
}

fn reject_existing_link(path: &Path) -> Result<(), CredentialError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if !metadata.is_file() {
                return Err(CredentialError::Path);
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;

                if metadata.file_attributes() & 0x400 != 0 {
                    return Err(CredentialError::Path);
                }
            }
            if metadata.file_type().is_symlink() {
                return Err(CredentialError::Path);
            }
            let file = open_no_follow(path, false).map_err(|_| CredentialError::Path)?;
            reject_open_file_links(&file)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(CredentialError::Path),
    }
}

#[cfg(windows)]
fn reject_open_file_links(file: &fs::File) -> Result<(), CredentialError> {
    use std::os::windows::io::AsRawHandle;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };

    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    let handle = HANDLE(file.as_raw_handle());
    unsafe {
        GetFileInformationByHandle(handle, &mut information).map_err(|_| CredentialError::Path)?;
    }
    if information.nNumberOfLinks != 1 || information.dwFileAttributes & 0x400 != 0 {
        return Err(CredentialError::Path);
    }
    Ok(())
}

#[cfg(not(windows))]
fn reject_open_file_links(_file: &fs::File) -> Result<(), CredentialError> {
    Ok(())
}

#[cfg(windows)]
fn open_no_follow(path: &Path, write: bool) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;

    let mut options = OpenOptions::new();
    options.read(true).write(write).custom_flags(0x0020_0000);
    options.open(path)
}

#[cfg(not(windows))]
fn open_no_follow(path: &Path, write: bool) -> io::Result<File> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "symlink"));
    }
    OpenOptions::new().read(true).write(write).open(path)
}

#[cfg(windows)]
fn delete_no_follow(path: &Path) -> Result<(), CredentialError> {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;

    use windows::Win32::Storage::FileSystem::{
        CreateFileW, DELETE, FILE_DISPOSITION_FLAG_DELETE,
        FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE, FILE_DISPOSITION_FLAG_POSIX_SEMANTICS,
        FILE_DISPOSITION_INFO_EX, FILE_DISPOSITION_INFO_EX_FLAGS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        FileDispositionInfoEx, OPEN_EXISTING, SetFileInformationByHandle,
    };

    if !path.exists() {
        return Ok(());
    }
    reject_existing_link(path)?;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            (DELETE | FILE_READ_ATTRIBUTES).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT,
            None,
        )
        .map_err(|_| CredentialError::Clear)?
    };
    let file = unsafe { File::from_raw_handle(handle.0) };
    reject_open_file_links(&file)?;
    let disposition = FILE_DISPOSITION_INFO_EX {
        Flags: FILE_DISPOSITION_INFO_EX_FLAGS(
            FILE_DISPOSITION_FLAG_DELETE.0
                | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS.0
                | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE.0,
        ),
    };
    let result = unsafe {
        SetFileInformationByHandle(
            handle,
            FileDispositionInfoEx,
            (&disposition as *const FILE_DISPOSITION_INFO_EX).cast(),
            u32::try_from(std::mem::size_of_val(&disposition))
                .map_err(|_| CredentialError::Clear)?,
        )
    };
    result.map_err(|_| CredentialError::Clear)?;
    drop(file);
    Ok(())
}

#[cfg(not(windows))]
fn delete_no_follow(path: &Path) -> Result<(), CredentialError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(CredentialError::Clear),
    }
}

#[cfg(windows)]
fn sync_directory(path: &Path) -> Result<(), CredentialError> {
    use std::os::windows::ffi::OsStrExt;

    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FlushFileBuffers, OPEN_EXISTING,
    };

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            FILE_LIST_DIRECTORY.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            None,
        )
        .map_err(|_| CredentialError::Write)?
    };
    let _ = unsafe { FlushFileBuffers(handle) };
    unsafe {
        let _ = CloseHandle(handle);
    }
    Ok(())
}

#[cfg(not(windows))]
fn sync_directory(path: &Path) -> Result<(), CredentialError> {
    File::open(path)
        .and_then(|file| file.sync_all())
        .map_err(|_| CredentialError::Write)
}

#[cfg(windows)]
fn replace_file(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    use windows::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    use windows::core::PCWSTR;

    let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    unsafe {
        MoveFileExW(
            PCWSTR(source.as_ptr()),
            PCWSTR(destination.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .map_err(io::Error::other)
    }
}

#[cfg(not(windows))]
fn replace_file(source: &Path, destination: &Path) -> io::Result<()> {
    if destination.exists() {
        fs::remove_file(destination)?;
    }
    fs::rename(source, destination)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembered_license_uses_the_existing_dpapi_contract() {
        let directory = std::env::temp_dir().join(format!(
            "a7mc-shared-license-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&directory).unwrap();
        let store = DpapiCredentialStore::at(directory.join("license.v1.bin")).unwrap();
        let license = "0123456789ABCDEF0123456789ABCDEF";

        store.save(license).unwrap();

        let encrypted = fs::read(store.path()).unwrap();
        assert!(encrypted.starts_with(__MAGIC));
        assert!(
            !encrypted
                .windows(license.len())
                .any(|value| value == license.as_bytes())
        );
        assert_eq!(store.load().unwrap().unwrap().as_str(), license);
        store.clear().unwrap();
        assert!(store.load().unwrap().is_none());
        fs::remove_dir_all(directory).unwrap();
    }
}
