#![allow(non_upper_case_globals)]

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread;

use super::*;
use super::catalog::PresetAsset;

const max_json_bytes: u64 = 1024 * 1024;
type PresetBatch = Vec<(usize, Result<Value, String>)>;

pub(super) fn preset_directory() -> Result<PathBuf, String> {

    if cfg!(debug_assertions) {
        return Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/fastflags"));
    }
    let executable = std::env::current_exe().map_err(|error| format!("FastFlag executable path: {error}"))?;
    let parent = executable.parent().ok_or_else(|| "FastFlag executable directory is unavailable".to_string())?;
    Ok(parent.join("assets/fastflags"))

}

pub(super) fn parse_preset(json: &str) -> Result<Value, String> {

    let value: Value = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let values = value.as_object().ok_or_else(|| "FastFlag preset must be a JSON object".to_string())?;
    for (name, value) in values {

        if name.is_empty() || name.len() > 96 || !name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            return Err(format!("Invalid FastFlag name: {name}"));
        }
        flag_bytes(value).map_err(|error| format!("{name}: {error}"))?;

    }
    Ok(value)

}

pub(super) fn load_preset(directory: &Path, asset: PresetAsset) -> Result<Value, String> {

    let file = match File::open(directory.join(asset.file)) {

        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return parse_preset(asset.json),
        Err(error) => return Err(format!("{}: {error}", asset.file)),

    };
    let mut json = String::new();
    file.take(max_json_bytes + 1)
        .read_to_string(&mut json)
        .map_err(|error| format!("{}: {error}", asset.file))?;
    if json.len() as u64 > max_json_bytes {
        return Err(format!("{} exceeds the 1 MiB JSON limit", asset.file));
    }
    parse_preset(&json).map_err(|error| format!("{}: {error}", asset.file))

}

pub(super) struct PresetReload {
    requests: SyncSender<[bool; 10]>,
    results: Receiver<PresetBatch>,
    pending: bool,
}

impl PresetReload {
    pub(super) fn spawn(directory: PathBuf) -> Result<Self, String> {

        let (requests, jobs) = mpsc::sync_channel::<[bool; 10]>(1);
        let (replies, results) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("fastflag-assets".to_string())
            .spawn(move || {
                while let Ok(selected) = jobs.recv() {

                    let batch = preset_assets
                        .iter()
                        .enumerate()
                        .filter(|(index, _)| selected[*index])
                        .map(|(index, asset)| (index, load_preset(&directory, *asset)))
                        .collect();
                    if replies.send(batch).is_err() {
                        break;
                    }

                }
            })
            .map_err(|error| format!("FastFlag reload worker: {error}"))?;
        Ok(Self { requests, results, pending: false })

    }

    pub(super) fn poll(&mut self, selected: [bool; 10]) -> Result<Option<PresetBatch>, String> {

        let batch = match self.results.try_recv() {

            Ok(batch) => {

                self.pending = false;
                Some(batch)

            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => return Err("FastFlag reload worker stopped".to_string()),

        };
        if !self.pending && selected.iter().any(|enabled| *enabled) {

            self.requests.try_send(selected).map_err(|error| format!("FastFlag reload request: {error}"))?;
            self.pending = true;

        }
        Ok(batch)

    }
}

#[cfg(test)]
#[path = "../../../tests/unit/services/fastflags/assets.rs"]
mod tests;
