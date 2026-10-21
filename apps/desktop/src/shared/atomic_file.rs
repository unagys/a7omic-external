#![allow(non_upper_case_globals)]

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static temp_sequence: AtomicU64 = AtomicU64::new(0);

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {

    let parent = path.parent().ok_or_else(|| "destination directory is unavailable".to_string())?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;

    let sequence = temp_sequence.fetch_add(1, Ordering::Relaxed);
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("data");
    let temporary = parent.join(format!(".{name}.{}.{}.tmp", std::process::id(), sequence));

    let result = (|| {

        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        file.write_all(bytes).map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        drop(file);

        fs::rename(&temporary, path).map_err(|error| error.to_string())

    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }

    result

}
