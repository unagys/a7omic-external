use std::path::PathBuf;
use std::sync::LazyLock;

use serde::Deserialize;
use windows::Win32::Foundation::HANDLE;

use crate::offsets;
use crate::platform::roblox::Instance;

use super::{ProcessError, ProcessIo, read_value};

static __account: LazyLock<Result<Option<Account>, String>> = LazyLock::new(load);

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Account {
    username: String,
    user_id: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct AccountTarget {
    base: usize,
    fake: usize,
    data: usize,
    players: usize,
    local: usize,
    user_id: u64,
}

pub(super) struct AccountReader(pub usize);

impl ProcessIo for AccountReader {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        super::memory::read_handle(HANDLE(self.0 as *mut _), address, buffer)
    }
}

fn load() -> Result<Option<Account>, String> {
    let (path, required) = match std::env::var_os("A7OMIC_TARGET_ACCOUNT") {
        Some(path) if !path.is_empty() => (PathBuf::from(path), true),
        Some(_) => return Err("A7OMIC_TARGET_ACCOUNT is empty".into()),
        None => (
            PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is unavailable")?)
                .join("A7OMIC")
                .join("target_account.json"),
            false,
        ),
    };
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if !required && error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("target account cannot be read: {error}")),
    };
    parse(&bytes).map(Some)
}

fn parse(bytes: &[u8]) -> Result<Account, String> {
    let account: Account = serde_json::from_slice(bytes)
        .map_err(|error| format!("target account is invalid: {error}"))?;
    if account.user_id == 0
        || !(3..=20).contains(&account.username.len())
        || !account
            .username
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err("target account requires an exact username and nonzero UserId".into());
    }
    Ok(account)
}

pub(super) fn configured() -> Result<Option<&'static Account>, ProcessError> {
    __account
        .as_ref()
        .map(Option::as_ref)
        .map_err(|error| ProcessError::Identity(error.clone()))
}

pub(super) fn observe(
    process: &dyn ProcessIo,
    base: usize,
    account: &Account,
) -> Result<AccountTarget, ProcessError> {
    let fake = pointer(process, base + offsets::fake_data_model::__pointer)?;
    let data = pointer(process, fake + offsets::fake_data_model::__real_data_model)?;
    let players = Instance::new(process, data)
        .find_class("Players")?
        .ok_or_else(|| ProcessError::Identity("target account Players is unavailable".into()))?
        .address;
    let local = pointer(process, players + offsets::player::__local_player)?;
    let player = Instance::new(process, local);
    let user_id = read_value(process, local + offsets::player::__user_id)?;
    if player.class()? != "Player"
        || !matches(account, &player.name()?, user_id)
        || pointer(process, local + offsets::instance::__parent)? != players
        || pointer(process, players + offsets::instance::__parent)? != data
    {
        return Err(ProcessError::Identity(format!(
            "waiting for target account {}",
            account.username
        )));
    }
    let target = AccountTarget {
        base,
        fake,
        data,
        players,
        local,
        user_id,
    };
    if !target.current(process) {
        return Err(ProcessError::Identity(
            "target account changed during inspection".into(),
        ));
    }
    Ok(target)
}

fn matches(account: &Account, username: &str, user_id: u64) -> bool {
    account.username.eq_ignore_ascii_case(username) && account.user_id == user_id
}

fn pointer(process: &dyn ProcessIo, address: usize) -> Result<usize, ProcessError> {
    let value: usize = read_value(process, address)?;
    if !(0x1000..0x0000_8000_0000_0000).contains(&value) {
        return Err(ProcessError::Identity(
            "target account pointer is unavailable".into(),
        ));
    }
    Ok(value)
}

impl AccountTarget {
    pub(super) fn current(&self, process: &dyn ProcessIo) -> bool {
        // no hierarchy scans on the input or write path.
        pointer(process, self.base + offsets::fake_data_model::__pointer).ok() == Some(self.fake)
            && pointer(
                process,
                self.fake + offsets::fake_data_model::__real_data_model,
            )
            .ok()
                == Some(self.data)
            && pointer(process, self.players + offsets::instance::__parent).ok() == Some(self.data)
            && pointer(process, self.players + offsets::player::__local_player).ok()
                == Some(self.local)
            && pointer(process, self.local + offsets::instance::__parent).ok() == Some(self.players)
            && read_value::<u64>(process, self.local + offsets::player::__user_id).ok()
                == Some(self.user_id)
    }
}

#[cfg(test)]
#[path = "__account_tests.rs"]
mod tests;
