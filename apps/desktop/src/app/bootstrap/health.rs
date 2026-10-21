#![allow(non_upper_case_globals)]

use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Mutex;

use uuid::{Uuid, Variant, Version};

const health_arg: &str = "--a7omic-bootstrap-health=";
const ready_prefix: &[u8; 26] = b"A7OMIC_BOOTSTRAP_READY_V1\0";
const release_arg: &str = "--a7omic-bootstrap-release=";

#[derive(Clone, Debug, Eq, PartialEq)]
struct LaunchContext {
    release_id: Uuid,
    token: String,
}

pub(crate) struct BootstrapHealth {
    context: Option<LaunchContext>,
    reported: Mutex<bool>,
}

fn parse_launch_context(
    args: impl IntoIterator<Item = OsString>,
    build_release_id: Option<&str>,
) -> Result<Option<LaunchContext>, String> {

    let mut token = None;
    let mut release_id = None;

    for argument in args.into_iter().skip(1) {

        let Some(argument) = argument.to_str() else {
            continue;
        };

        if let Some(value) = argument.strip_prefix(health_arg) {
            if token.replace(value.to_string()).is_some() {
                return Err("Duplicate bootstrapper health argument.".to_string());
            }
        } else if let Some(value) = argument.strip_prefix(release_arg) {
            if release_id.replace(value.to_string()).is_some() {
                return Err("Duplicate bootstrapper release argument.".to_string());
            }
        }

    }

    let (token, release_id) = match (token, release_id) {

        (None, None) => return Ok(None),
        (Some(token), Some(release_id)) => (token, release_id),
        _ => return Err("Incomplete bootstrapper launch context.".to_string()),

    };

    if token.len() != 32 || !token.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)) {
        return Err("Invalid bootstrapper health argument.".to_string());
    }

    let parsed_release_id =
        Uuid::parse_str(&release_id).map_err(|_| "Invalid bootstrapper release argument.".to_string())?;
    if parsed_release_id.to_string() != release_id
        || parsed_release_id.get_variant() != Variant::RFC4122
        || parsed_release_id.get_version() != Some(Version::Random)
    {
        return Err("Invalid bootstrapper release argument.".to_string());
    }
    if build_release_id.is_some_and(|expected| expected != release_id) {
        return Err("Bootstrapper release does not match this build.".to_string());
    }

    Ok(Some(LaunchContext { release_id: parsed_release_id, token }))

}

fn pipe_name(context: &LaunchContext) -> String {

    format!(r"\\.\pipe\A7omic.Bootstrap.Health.v1.{}", context.token)

}

fn validate_launch_policy(
    context: Option<&LaunchContext>,
    build_release_id: Option<&str>,
    managed_required: bool,
) -> Result<(), String> {

    if !managed_required {
        return Ok(());
    }
    let context = context.ok_or_else(|| "Fatomic must be started by its bootstrapper.".to_string())?;
    let build_release_id = build_release_id.ok_or_else(|| "This build cannot accept a managed launch.".to_string())?;
    if context.release_id.to_string() != build_release_id {
        return Err("Bootstrapper release does not match this build.".to_string());
    }

    Ok(())

}

fn ready_frame(context: &LaunchContext) -> [u8; 42] {

    let mut frame = [0_u8; 42];
    frame[..ready_prefix.len()].copy_from_slice(ready_prefix);
    frame[ready_prefix.len()..].copy_from_slice(context.release_id.as_bytes());
    frame

}

impl BootstrapHealth {
    pub(crate) fn from_env() -> Result<Self, String> {

        let build_release_id = option_env!("A7MC_APP_RELEASE_ID");
        let context = parse_launch_context(std::env::args_os(), build_release_id)?;
        validate_launch_policy(context.as_ref(), build_release_id, cfg!(not(debug_assertions)))?;

        Ok(Self { context, reported: Mutex::new(false) })

    }

    pub(crate) fn report_ready(&self) -> Result<bool, String> {

        let Some(context) = self.context.as_ref() else {
            return Ok(false);
        };

        let mut reported = self.reported.lock().map_err(|_| "Bootstrapper health state is unavailable.".to_string())?;
        if *reported {
            return Ok(false);
        }

        let mut pipe = OpenOptions::new()
            .write(true)
            .open(pipe_name(context))
            .map_err(|_| "Bootstrapper health channel is unavailable.".to_string())?;
        pipe.write_all(&ready_frame(context))
            .and_then(|_| pipe.flush())
            .map_err(|_| "Bootstrapper health confirmation failed.".to_string())?;
        *reported = true;

        Ok(true)

    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/bootstrap/health/inline_tests.rs"]
mod tests;
