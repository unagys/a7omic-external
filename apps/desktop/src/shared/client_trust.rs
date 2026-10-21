use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const max_bundle: usize = 2 * 1024 * 1024;

mod cache;
pub(crate) use cache::{ClientCache, ClientCacheState};

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ClientTrustState {
    pub(crate) path: String,
    pub(crate) binary_sha256: String,
    pub(crate) original_sha256: String,
    pub(crate) patched_sha256: String,
    pub(crate) certificate_sha256: String,
    pub(crate) original_bytes: usize,
    pub(crate) installed: bool,
    pub(crate) recovery: Option<String>,
    #[serde(default)]
    pub(crate) recovery_sha256: Option<String>,
}

pub(crate) struct ClientTrust {
    executable: PathBuf,
    path: PathBuf,
    identity: (u64, u64),
    original: Vec<u8>,
    addition: Vec<u8>,
    state: ClientTrustState,
    attempted: bool,
}

impl ClientTrust {
    pub(crate) fn prepare(executable: &Path, expected_sha256: &str, certificate: &str) -> Result<Self, String> {

        checked(executable)?;
        let executable = fs::canonicalize(executable).map_err(|_| "Player executable path is unavailable")?;
        if executable.file_name().and_then(|name| name.to_str()) != Some("RobloxPlayerBeta.exe")
            || expected_sha256.len() != 64
            || digest(&read(
                &mut File::open(&executable).map_err(|_| "Player executable is unavailable")?,
                256 * 1024 * 1024,
            )?) != expected_sha256
        {
            return Err("Player executable identity changed".into());
        }
        let certificate = certificate.trim();
        if certificate.len() > 16 * 1024
            || !certificate.starts_with("-----BEGIN CERTIFICATE-----")
            || !certificate.ends_with("-----END CERTIFICATE-----")
            || certificate.matches("-----BEGIN CERTIFICATE-----").count() != 1
            || certificate.contains("PRIVATE KEY")
            || reqwest::Certificate::from_pem(certificate.as_bytes()).is_err()
        {
            return Err("Proxy CA must be one public certificate".into());
        }
        let path = executable.parent().ok_or("Player directory is unavailable")?.join("ssl/cacert.pem");
        checked(&path)?;
        let mut file = File::open(&path).map_err(|_| "Player CA bundle is unavailable")?;
        let identity = file_identity(&file)?;
        let original = read(&mut file, max_bundle)?;
        if original.is_empty()
            || original.windows(11).any(|part| part == b"PRIVATE KEY")
            || !original.windows(27).any(|part| part == b"-----BEGIN CERTIFICATE-----")
            || original.windows(certificate.len()).any(|part| part == certificate.as_bytes())
        {
            return Err("Player CA bundle is empty or already contains this issuer".into());
        }
        let addition = format!("\n{certificate}\n").into_bytes();
        if original.len() + addition.len() > max_bundle {
            return Err("Player CA bundle exceeds its bound".into());
        }
        let mut patched = original.clone();
        patched.extend_from_slice(&addition);
        let state = ClientTrustState {
            path: path.to_string_lossy().to_string(),
            binary_sha256: expected_sha256.to_string(),
            original_sha256: digest(&original),
            patched_sha256: digest(&patched),
            certificate_sha256: digest(certificate.as_bytes()),
            original_bytes: original.len(),
            installed: false,
            recovery: None,
            recovery_sha256: None,
        };
        Ok(Self {
            executable: executable.to_path_buf(),
            path,
            identity,
            original,
            addition,
            state,
            attempted: false,
        })

    }

    pub(crate) fn state(&self) -> ClientTrustState {

        self.state.clone()

    }

    pub(crate) fn command(&self, endpoint: &str, place_id: Option<u64>) -> Result<std::process::Command, String> {

        let url = reqwest::Url::parse(endpoint).map_err(|_| "Player proxy endpoint is invalid")?;
        if url.scheme() != "http"
            || url.host_str() != Some("127.0.0.1")
            || url.port().is_none_or(|port| port < 1024)
            || !url.username().is_empty()
            || url.password().is_some()
            || url.path() != "/"
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err("Player proxy must be its owned loopback endpoint".into());
        }
        let mut command = std::process::Command::new(&self.executable);
        command.current_dir(self.executable.parent().ok_or("Player launch directory is unavailable")?);
        if let Some(place_id) = place_id {

            if !(1..=9_007_199_254_740_991).contains(&place_id) {
                return Err("Player launch place ID is invalid".into());
            }
            command.arg(format!("roblox://experiences/start?placeId={place_id}"));

        }
        for name in [
            "ALL_PROXY",
            "HTTPS_PROXY",
            "HTTP_PROXY",
            "all_proxy",
            "https_proxy",
            "http_proxy",
        ] {
            command.env(name, endpoint);
        }
        for name in ["NO_PROXY", "no_proxy"] {
            command.env(name, "localhost,127.0.0.1,::1");
        }
        command
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {

            use std::os::windows::process::CommandExt;
            command.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);

        }
        Ok(command)

    }

    pub(crate) fn launch(&self, endpoint: &str, place_id: Option<u64>) -> Result<std::process::Child, String> {

        if !self.attempted || !self.state.installed {
            return Err("Player proxy trust must be installed before launch".into());
        }
        self.client_closed()?;
        let mut file = self.open()?;
        if digest(&read(&mut file, max_bundle)?) != self.state.patched_sha256 {
            return Err("Player proxy trust changed before launch".into());
        }
        drop(file);
        self.client_closed()?;
        self.command(endpoint, place_id)?
            .spawn()
            .map_err(|_| "Player could not start with its scoped proxy".to_string())

    }

    pub(crate) fn recover(
        executable: &Path,
        expected_sha256: &str,
        directory: &Path,
        expected_snapshot_sha256: &str,
    ) -> Result<Self, String> {

        checked(executable)?;
        checked(directory)?;
        let executable = fs::canonicalize(executable).map_err(|_| "Player executable path is unavailable")?;
        if executable.file_name().and_then(|name| name.to_str()) != Some("RobloxPlayerBeta.exe") {
            return Err("Player recovery executable is unsupported".into());
        }
        let path = executable.parent().ok_or("Player directory is unavailable")?.join("ssl/cacert.pem");
        let metadata_path = directory.join("client_trust.json");
        checked(&metadata_path)?;
        let metadata =
            read(&mut File::open(&metadata_path).map_err(|_| "Player recovery metadata is unavailable")?, 64 * 1024)?;
        if expected_snapshot_sha256.len() != 64 || digest(&metadata) != expected_snapshot_sha256 {
            return Err("Player recovery metadata does not match its recorded fingerprint".into());
        }
        let (mut state, identity): (ClientTrustState, (u64, u64)) =
            serde_json::from_slice(&metadata).map_err(|_| "Player recovery metadata is invalid")?;
        if state.binary_sha256 != expected_sha256
            || state.path != path.to_string_lossy()
            || state.installed
            || state.recovery.is_some()
            || state.recovery_sha256.is_some()
        {
            return Err("Player recovery belongs to another executable, path or state".into());
        }
        let original_path = directory.join("original_cacert.pem");
        let addition_path = directory.join("proxy_ca.pem");
        checked(&original_path)?;
        checked(&addition_path)?;
        let original = read(
            &mut File::open(&original_path).map_err(|_| "Original Player CA snapshot is unavailable")?,
            max_bundle,
        )?;
        let addition = read(
            &mut File::open(&addition_path).map_err(|_| "Player proxy certificate snapshot is unavailable")?,
            16 * 1024 + 2,
        )?;
        let certificate =
            std::str::from_utf8(&addition).map_err(|_| "Player proxy certificate snapshot is not UTF-8")?.trim();
        if original.len() != state.original_bytes
            || digest(&original) != state.original_sha256
            || digest(certificate.as_bytes()) != state.certificate_sha256
            || format!("\n{certificate}\n").as_bytes() != addition
            || certificate.contains("PRIVATE KEY")
            || reqwest::Certificate::from_pem(certificate.as_bytes()).is_err()
            || original.len() + addition.len() > max_bundle
        {
            return Err("Player recovery snapshot bytes changed".into());
        }
        let mut patched = original.clone();
        patched.extend_from_slice(&addition);
        if digest(&patched) != state.patched_sha256 {
            return Err("Player recovery patched fingerprint changed".into());
        }
        state.recovery = Some(directory.to_string_lossy().to_string());
        state.recovery_sha256 = Some(expected_snapshot_sha256.to_string());
        let mut recovered = Self {
            executable,
            path,
            identity,
            original,
            addition,
            state,
            attempted: false,
        };
        let mut file = recovered.open()?;
        let current = read(&mut file, max_bundle)?;
        if !current.starts_with(&recovered.original)
            || !recovered.addition.starts_with(&current[recovered.original.len()..])
        {
            return Err("Independent Player CA bytes were preserved during recovery".into());
        }
        recovered.attempted = current.len() > recovered.original.len();
        recovered.state.installed = digest(&current) == recovered.state.patched_sha256;
        Ok(recovered)

    }

    pub(crate) fn snapshot(&mut self, directory: &Path) -> Result<ClientTrustState, String> {

        if self.attempted || self.state.recovery.is_some() {
            return Err("Player CA snapshot was already prepared".into());
        }
        checked(directory)?;
        if !directory.is_dir() {
            return Err("Player CA recovery directory is unavailable".into());
        }
        let proof = serde_json::to_vec_pretty(&(self.state.clone(), self.identity))
            .map_err(|_| "Player CA recovery metadata could not be encoded")?;
        for (name, bytes) in [
            ("original_cacert.pem", self.original.as_slice()),
            ("proxy_ca.pem", self.addition.as_slice()),
            ("client_trust.json", proof.as_slice()),
        ] {

            let mut file = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(directory.join(name))
                .map_err(|_| "Player CA recovery file is occupied or unavailable")?;
            file.write_all(bytes).map_err(|_| "Player CA recovery write failed")?;
            file.sync_all().map_err(|_| "Player CA recovery flush failed")?;

        }
        self.state.recovery = Some(directory.to_string_lossy().to_string());
        self.state.recovery_sha256 = Some(digest(&proof));
        Ok(self.state())

    }

    pub(crate) fn apply(&mut self) -> Result<ClientTrustState, String> {

        if self.attempted {
            return Err("Player CA lease was already applied or needs restoration".into());
        }
        let recovery =
            self.state.recovery.as_ref().ok_or("Persist the Player CA recovery snapshot before application")?;
        checked(Path::new(recovery))?;
        let metadata_path = Path::new(recovery).join("client_trust.json");
        checked(&metadata_path)?;
        let metadata = read(
            &mut File::open(&metadata_path).map_err(|_| "Player CA recovery metadata is unavailable")?,
            64 * 1024,
        )?;
        if self.state.recovery_sha256.as_deref() != Some(digest(&metadata).as_str()) {
            return Err("Player CA recovery metadata changed".into());
        }
        if fs::read(Path::new(recovery).join("original_cacert.pem"))
            .map_err(|_| "Player CA recovery file is unavailable")?
            != self.original
            || fs::read(Path::new(recovery).join("proxy_ca.pem"))
                .map_err(|_| "Player CA recovery certificate is unavailable")?
                != self.addition
        {
            return Err("Player CA recovery snapshot changed".into());
        }
        self.client_closed()?;
        let mut file = self.open()?;
        if read(&mut file, max_bundle)? != self.original {
            return Err("An independent Player CA update was preserved".into());
        }
        self.client_closed()?;
        self.attempted = true;
        file.seek(SeekFrom::End(0)).map_err(|_| "Player CA append seek failed")?;
        file.write_all(&self.addition).map_err(|_| "Player CA append failed; restoration is required")?;
        file.sync_all().map_err(|_| "Player CA flush failed; restoration is required")?;
        let current = read(&mut file, max_bundle)?;
        if digest(&current) != self.state.patched_sha256 {
            return Err("Player CA append did not read back exactly".into());
        }
        self.state.installed = true;
        Ok(self.state())

    }

    pub(crate) fn restore(&mut self) -> Result<ClientTrustState, String> {

        if !self.attempted {
            return Ok(self.state());
        }
        self.client_closed()?;
        let mut file = self.open()?;
        let current = read(&mut file, max_bundle)?;
        if current.len() < self.original.len()
            || !current.starts_with(&self.original)
            || !self.addition.starts_with(&current[self.original.len()..])
        {
            return Err("An independent Player CA change was preserved during restoration".into());
        }
        self.client_closed()?;
        file.set_len(self.original.len() as u64).map_err(|_| "Player CA restoration failed")?;
        file.sync_all().map_err(|_| "Player CA restoration flush failed")?;
        if read(&mut file, max_bundle)? != self.original {
            return Err("Player CA restoration did not read back exactly".into());
        }
        self.state.installed = false;
        self.attempted = false;
        Ok(self.state())

    }

    fn open(&self) -> Result<File, String> {

        checked(&self.path)?;
        checked(&self.executable)?;
        if digest(&read(
            &mut File::open(&self.executable).map_err(|_| "Player executable is unavailable")?,
            256 * 1024 * 1024,
        )?) != self.state.binary_sha256
        {
            return Err("Player executable changed during its CA lease".into());
        }
        let mut options = OpenOptions::new();
        options.read(true).write(true);
        #[cfg(windows)]
        {

            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(0);

        }
        let file = options.open(&self.path).map_err(|_| "Player CA bundle could not be opened exclusively")?;
        if file_identity(&file)? != self.identity {
            return Err("A replacement Player CA file was preserved".into());
        }
        Ok(file)

    }

    fn client_closed(&self) -> Result<(), String> {

        #[cfg(windows)]
        {

            use windows::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER};
            use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
            use crate::platform::process::{find_processes, process_path};

            let expected = self.executable.to_str().ok_or("Player path is not Unicode")?;
            for pid in find_processes("RobloxPlayerBeta.exe").map_err(|error| error.to_string())? {

                // query-only handles remain valid until closed, even if the process exits.
                let handle = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {

                    Ok(handle) => handle,
                    Err(error) if error.code() == windows::core::HRESULT::from_win32(ERROR_INVALID_PARAMETER.0) => continue,
                    Err(_) => return Err("A Player process identity could not be verified".into()),

                };
                let path = process_path(handle);
                // this branch owns the query handle and no asynchronous operation uses it.
                let closed = unsafe { CloseHandle(handle) };
                closed.map_err(|_| "Player query handle could not be released")?;
                let path = path.ok_or("A Player process path is unavailable")?;
                if path.trim_start_matches("\\\\?\\").eq_ignore_ascii_case(expected.trim_start_matches("\\\\?\\")) {
                    return Err("Close this Player before changing its CA bundle".into());
                }

            }

        }
        Ok(())

    }
}

fn read(file: &mut File, bound: usize) -> Result<Vec<u8>, String> {

    file.seek(SeekFrom::Start(0)).map_err(|_| "Player file seek failed")?;
    let mut bytes = Vec::new();
    file.take(bound as u64 + 1).read_to_end(&mut bytes).map_err(|_| "Player file read failed")?;
    if bytes.len() > bound {
        return Err("Player file exceeds its read bound".into());
    }
    Ok(bytes)

}

fn digest(bytes: &[u8]) -> String {

    format!("{:x}", Sha256::digest(bytes))

}

fn checked(path: &Path) -> Result<(), String> {

    if !path.is_absolute() {
        return Err("Player trust path must be absolute".into());
    }
    for ancestor in path.ancestors() {

        let metadata = fs::symlink_metadata(ancestor).map_err(|_| "Player trust path is unavailable")?;
        #[cfg(windows)]
        {

            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes() & 0x400 != 0 {
                return Err("Linked Player trust paths are unsupported".into());
            }

        }
        if metadata.file_type().is_symlink() {
            return Err("Linked Player trust paths are unsupported".into());
        }

    }
    Ok(())

}

fn file_identity(file: &File) -> Result<(u64, u64), String> {

    #[cfg(windows)]
    {

        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle};

        let mut information = BY_HANDLE_FILE_INFORMATION::default();
        // the file owns its handle; the output lives throughout this synchronous call.
        unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut information) }
            .map_err(|_| "Player CA file identity is unavailable")?;
        if information.nNumberOfLinks != 1 || information.dwFileAttributes & 0x400 != 0 {
            return Err("Player CA bundle must be one regular file".into());
        }
        Ok((
            u64::from(information.dwVolumeSerialNumber),
            (u64::from(information.nFileIndexHigh) << 32) | u64::from(information.nFileIndexLow),
        ))

    }
    #[cfg(not(windows))]
    {

        use std::os::unix::fs::MetadataExt;
        let metadata = file.metadata().map_err(|_| "Player CA file identity is unavailable")?;
        if metadata.nlink() != 1 {
            return Err("Player CA bundle must have one link".into());
        }
        Ok((metadata.dev(), metadata.ino()))

    }

}

#[cfg(test)]
#[path = "../../tests/unit/shared/client_trust.rs"]
mod tests;
