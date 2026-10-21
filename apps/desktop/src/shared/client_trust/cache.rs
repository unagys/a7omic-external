use std::sync::Arc;

use super::{File, OpenOptions, Path, PathBuf, Read, Serialize, Deserialize, Write, checked, digest, file_identity, fs};

const cache_names: [&str; 7] = [
    "rbx-storage.db",
    "rbx-storage.db-wal",
    "rbx-storage.db-shm",
    "rbx-storage.db-journal",
    "rbx-storage.id",
    "rbx-storage",
    "rbx-storage-sc",
];

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Fingerprint {
    identity: (u64, u64),
    bytes: u64,
    modified: u64,
    directory: bool,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    original: Option<Fingerprint>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Record {
    root: PathBuf,
    backup: PathBuf,
    root_identity: (u64, u64),
    backup_identity: (u64, u64),
    entries: Vec<Entry>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClientCacheState {
    pub(crate) root: String,
    pub(crate) backup: String,
    pub(crate) record_sha256: String,
    pub(crate) isolated: bool,
    pub(crate) restored: bool,
}

pub(crate) struct ClientCache {
    record: Record,
    state: ClientCacheState,
    guard: Arc<dyn Fn() -> Result<(), String> + Send + Sync>,
}

impl ClientCache {
    pub(crate) fn prepare() -> Result<Self, String> {

        let local = std::env::var_os("LOCALAPPDATA").ok_or("Local application data is unavailable")?;
        let root = PathBuf::from(local).join("Roblox");
        Self::capture(&root, Arc::new(players_closed))

    }

    fn capture(root: &Path, guard: Arc<dyn Fn() -> Result<(), String> + Send + Sync>) -> Result<Self, String> {

        guard()?;
        checked(root)?;
        let root = fs::canonicalize(root).map_err(|_| "Player cache root is unavailable")?;
        let root_identity = fingerprint(&root)?.identity;
        let mut entries = Vec::new();
        for name in cache_names {

            let original = existing(&root.join(name))?;
            if original
                .as_ref()
                .is_some_and(|value| value.directory != matches!(name, "rbx-storage" | "rbx-storage-sc"))
            {
                return Err("Player cache entry type differs from its known family".into());
            }
            entries.push(Entry { name: name.into(), original });

        }
        guard()?;
        let backup = root.join(format!("a7mc_cache_{}", uuid::Uuid::new_v4()));
        fs::create_dir(&backup).map_err(|_| "Player cache backup is occupied or unavailable")?;
        let backup_identity = fingerprint(&backup)?.identity;
        let record = Record { root, backup, root_identity, backup_identity, entries };
        let bytes = serde_json::to_vec_pretty(&record).map_err(|_| "Player cache record encoding failed")?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(record.backup.join("lease.json"))
            .map_err(|_| "Player cache recovery record is unavailable")?;
        file.write_all(&bytes).map_err(|_| "Player cache recovery record write failed")?;
        file.sync_all().map_err(|_| "Player cache recovery record flush failed")?;
        let state = ClientCacheState {
            root: record.root.to_string_lossy().into_owned(),
            backup: record.backup.to_string_lossy().into_owned(),
            record_sha256: digest(&bytes),
            isolated: false,
            restored: false,
        };
        Ok(Self { record, state, guard })

    }

    pub(crate) fn state(&self) -> ClientCacheState {

        self.state.clone()

    }

    pub(crate) fn recover(backup: &Path, expected_sha256: &str) -> Result<Self, String> {

        Self::recover_with(backup, expected_sha256, Arc::new(players_closed))

    }

    fn recover_with(
        backup: &Path,
        expected_sha256: &str,
        guard: Arc<dyn Fn() -> Result<(), String> + Send + Sync>,
    ) -> Result<Self, String> {

        checked(backup)?;
        let backup = fs::canonicalize(backup).map_err(|_| "Player cache backup is unavailable")?;
        let name = backup.file_name().and_then(|value| value.to_str()).ok_or("Player cache backup name is invalid")?;
        uuid::Uuid::parse_str(name.strip_prefix("a7mc_cache_").ok_or("Player cache backup is not an owned lease")?)
            .map_err(|_| "Player cache backup generation is invalid")?;
        let record_path = backup.join("lease.json");
        checked(&record_path)?;
        let mut file = File::open(record_path).map_err(|_| "Player cache recovery record disappeared")?;
        let mut bytes = Vec::new();
        (&mut file)
            .take(64 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Player cache recovery record read failed")?;
        if bytes.len() > 64 * 1024 || expected_sha256.len() != 64 || digest(&bytes) != expected_sha256 {
            return Err("Player cache recovery record does not match its recorded fingerprint".into());
        }
        let record: Record = serde_json::from_slice(&bytes).map_err(|_| "Player cache recovery record is invalid")?;
        if backup != record.backup
            || backup.parent() != Some(record.root.as_path())
            || record.entries.iter().map(|entry| entry.name.as_str()).collect::<Vec<_>>() != cache_names
        {
            return Err("Player cache recovery paths or entry coverage changed".into());
        }
        let state = ClientCacheState {
            root: record.root.to_string_lossy().into_owned(),
            backup: backup.to_string_lossy().into_owned(),
            record_sha256: expected_sha256.into(),
            isolated: true,
            restored: false,
        };
        let mut lease = Self { record, state, guard };
        lease.check()?;
        lease.state.restored = lease.saved_phase("restored")?;
        lease.state.isolated = lease.saved_phase("isolated")? && !lease.state.restored;
        Ok(lease)

    }

    fn check(&self) -> Result<(), String> {

        (self.guard)()?;
        checked(&self.record.root)?;
        checked(&self.record.backup)?;
        if self.record.backup.parent() != Some(self.record.root.as_path())
            || fingerprint(&self.record.root)?.identity != self.record.root_identity
            || fingerprint(&self.record.backup)?.identity != self.record.backup_identity
        {
            return Err("Player cache directory ownership changed".into());
        }
        let record_path = self.record.backup.join("lease.json");
        checked(&record_path)?;
        let mut file = File::open(record_path).map_err(|_| "Player cache recovery record disappeared")?;
        let mut bytes = Vec::new();
        (&mut file)
            .take(64 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Player cache recovery record read failed")?;
        if bytes.len() > 64 * 1024 || digest(&bytes) != self.state.record_sha256 {
            return Err("Player cache recovery record changed".into());
        }
        Ok(())

    }

    fn move_entry(&self, source: &Path, destination: &Path, expected: &Fingerprint) -> Result<(), String> {

        self.check()?;
        if source.parent() != Some(self.record.root.as_path()) && source.parent() != Some(self.record.backup.as_path())
        {
            return Err("Player cache source escaped its owner".into());
        }
        if destination.parent() != Some(self.record.root.as_path())
            && destination.parent() != Some(self.record.backup.as_path())
        {
            return Err("Player cache destination escaped its owner".into());
        }
        if fingerprint(source)? != *expected || existing(destination)?.is_some() {
            return Err("Player cache entry changed or its destination is occupied".into());
        }
        move_new(source, destination)?;
        if fingerprint(destination)? != *expected || existing(source)?.is_some() {
            return Err("Player cache move did not preserve its identity".into());
        }
        self.check()

    }

    fn saved_phase(&self, name: &str) -> Result<bool, String> {

        let path = self.record.backup.join(format!("{name}.sha256"));
        if existing(&path)?.is_none() {
            return Ok(false);
        }
        checked(&path)?;
        let mut file = File::open(path).map_err(|_| "Player cache phase record is unavailable")?;
        let mut bytes = Vec::new();
        (&mut file).take(65).read_to_end(&mut bytes).map_err(|_| "Player cache phase read failed")?;
        if bytes != self.state.record_sha256.as_bytes() {
            return Err("Player cache phase record changed".into());
        }
        Ok(true)

    }

    fn save_phase(&self, name: &str) -> Result<(), String> {

        self.check()?;
        let path = self.record.backup.join(format!("{name}.sha256"));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|_| "Player cache phase path is occupied or unavailable")?;
        file.write_all(self.state.record_sha256.as_bytes()).map_err(|_| "Player cache phase write failed")?;
        file.sync_all().map_err(|_| "Player cache phase flush failed".to_string())

    }

    pub(crate) fn isolate(&mut self) -> Result<ClientCacheState, String> {

        self.check()?;
        if self.state.isolated || self.state.restored {
            return Err("Player cache lease was already used".into());
        }
        for entry in &self.record.entries {
            if existing(&self.record.root.join(&entry.name))? != entry.original {
                return Err("Player cache changed after preparation".into());
            }
        }
        for entry in &self.record.entries {
            if let Some(original) = &entry.original {
                self.move_entry(&self.record.root.join(&entry.name), &self.record.backup.join(&entry.name), original)?;
            }
        }
        self.save_phase("isolated")?;
        self.state.isolated = true;
        Ok(self.state())

    }

    pub(crate) fn restore(&mut self) -> Result<ClientCacheState, String> {

        self.check()?;
        if self.saved_phase("restored")? {

            self.state.isolated = false;
            self.state.restored = true;
            return Ok(self.state());

        }
        let isolated = self.saved_phase("isolated")?;
        for entry in &self.record.entries {

            if entry.original.is_none() && !isolated {
                continue;
            }
            let source = self.record.root.join(&entry.name);
            let saved = self.record.backup.join(&entry.name);
            let original = existing(&saved)?;
            let current = existing(&source)?;
            if original.is_some() && original != entry.original {
                return Err("An independent cache backup update was preserved".into());
            }
            if original.is_none() && entry.original.is_some() {

                if current == entry.original {
                    continue;
                }
                return Err("The original Player cache entry is missing or changed".into());

            }
            if let Some(current) = current {
                self.move_entry(&source, &self.record.backup.join(format!("{}.fresh", entry.name)), &current)?;
            }
            if let Some(original) = original {
                self.move_entry(&saved, &source, &original)?;
            }
            if existing(&source)? != entry.original {
                return Err("Player cache restoration did not recover its original identity".into());
            }

        }
        self.save_phase("restored")?;
        self.state.isolated = false;
        self.state.restored = true;
        Ok(self.state())

    }
}

fn existing(path: &Path) -> Result<Option<Fingerprint>, String> {

    match fs::symlink_metadata(path) {

        Ok(_) => fingerprint(path).map(Some),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err("Player cache entry metadata is unavailable".into()),

    }

}

fn fingerprint(path: &Path) -> Result<Fingerprint, String> {

    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;

    checked(path)?;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)
        .map_err(|_| "Player cache entry could not be opened")?;
    let metadata = file.metadata().map_err(|_| "Player cache entry metadata is unavailable")?;
    Ok(Fingerprint {
        identity: file_identity(&file)?,
        bytes: if metadata.is_dir() { 0 } else { metadata.file_size() },
        modified: metadata.last_write_time(),
        directory: metadata.is_dir(),
    })

}

fn move_new(source: &Path, destination: &Path) -> Result<(), String> {

    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW};
    use windows::core::PCWSTR;

    let source: Vec<_> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<_> = destination.as_os_str().encode_wide().chain(Some(0)).collect();
    if source[..source.len() - 1].contains(&0) || destination[..destination.len() - 1].contains(&0) {
        return Err("Player cache move path contains a null".into());
    }
    // safety: both paths are checked owned entries with live nul-terminated buffers; zero flags forbid replacement and cross-volume copying.
    unsafe { MoveFileExW(PCWSTR(source.as_ptr()), PCWSTR(destination.as_ptr()), MOVE_FILE_FLAGS(0)) }
        .map_err(|error| format!("Player cache move failed: {error}"))

}

fn players_closed() -> Result<(), String> {

    use crate::platform::process::find_processes;

    for name in ["RobloxPlayerBeta.exe", "RobloxStudioBeta.exe"] {
        if !find_processes(name).map_err(|error| error.to_string())?.is_empty() {
            return Err("Close Player and Studio processes before moving their shared cache".into());
        }
    }
    Ok(())

}

#[cfg(test)]
#[path = "../../../tests/unit/shared/client_cache.rs"]
mod tests;
