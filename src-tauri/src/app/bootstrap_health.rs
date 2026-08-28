use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Mutex;

use uuid::{Uuid, Variant, Version};

const __HEALTH_ARG: &str = "--a7omic-bootstrap-health=";
const __READY_PREFIX: &[u8; 26] = b"A7OMIC_BOOTSTRAP_READY_V1\0";
const __RELEASE_ARG: &str = "--a7omic-bootstrap-release=";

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

        if let Some(value) = argument.strip_prefix(__HEALTH_ARG) {
            if token.replace(value.to_string()).is_some() {
                return Err("Duplicate bootstrapper health argument.".to_string());
            }
        } else if let Some(value) = argument.strip_prefix(__RELEASE_ARG) {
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

    if token.len() != 32
        || !token
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err("Invalid bootstrapper health argument.".to_string());
    }

    let parsed_release_id = Uuid::parse_str(&release_id)
        .map_err(|_| "Invalid bootstrapper release argument.".to_string())?;
    if parsed_release_id.to_string() != release_id
        || parsed_release_id.get_variant() != Variant::RFC4122
        || parsed_release_id.get_version() != Some(Version::Random)
    {
        return Err("Invalid bootstrapper release argument.".to_string());
    }
    if build_release_id.is_some_and(|expected| expected != release_id) {
        return Err("Bootstrapper release does not match this build.".to_string());
    }

    Ok(Some(LaunchContext {
        release_id: parsed_release_id,
        token,
    }))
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
    let context =
        context.ok_or_else(|| "Fatomic must be started by its bootstrapper.".to_string())?;
    let build_release_id =
        build_release_id.ok_or_else(|| "This build cannot accept a managed launch.".to_string())?;
    if context.release_id.to_string() != build_release_id {
        return Err("Bootstrapper release does not match this build.".to_string());
    }

    Ok(())
}

fn ready_frame(context: &LaunchContext) -> [u8; 42] {
    let mut frame = [0_u8; 42];
    frame[..__READY_PREFIX.len()].copy_from_slice(__READY_PREFIX);
    frame[__READY_PREFIX.len()..].copy_from_slice(context.release_id.as_bytes());
    frame
}

impl BootstrapHealth {
    pub(crate) fn from_env() -> Result<Self, String> {
        let build_release_id = option_env!("A7MC_APP_RELEASE_ID");
        let context = parse_launch_context(std::env::args_os(), build_release_id)?;
        validate_launch_policy(
            context.as_ref(),
            build_release_id,
            cfg!(not(debug_assertions)),
        )?;

        Ok(Self {
            context,
            reported: Mutex::new(false),
        })
    }

    pub(crate) fn report_ready(&self) -> Result<bool, String> {
        let Some(context) = self.context.as_ref() else {
            return Ok(false);
        };
        let mut reported = self
            .reported
            .lock()
            .map_err(|_| "Bootstrapper health state is unavailable.".to_string())?;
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
mod tests {
    use super::*;

    const __RELEASE_ID: &str = "7d45e443-f7c8-4d8f-88a7-bf27b3ab31fe";
    const __TOKEN: &str = "0123456789abcdef0123456789abcdef";

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn accepts_exact_managed_launch_context() {
        let context = parse_launch_context(
            args(&[
                "Fatomic.exe",
                &format!("--a7omic-bootstrap-health={__TOKEN}"),
                &format!("--a7omic-bootstrap-release={__RELEASE_ID}"),
            ]),
            Some(__RELEASE_ID),
        )
        .expect("managed launch should parse")
        .expect("managed launch should produce a context");

        assert_eq!(context.token, __TOKEN);
        assert_eq!(context.release_id.to_string(), __RELEASE_ID);
        assert_eq!(
            pipe_name(&context),
            format!(r"\\.\pipe\A7omic.Bootstrap.Health.v1.{__TOKEN}")
        );
        assert_eq!(&ready_frame(&context)[..26], __READY_PREFIX);
        assert_eq!(&ready_frame(&context)[26..], context.release_id.as_bytes());
    }

    #[test]
    fn permits_a_direct_launch_without_bootstrap_arguments() {
        assert_eq!(
            parse_launch_context(args(&["Fatomic.exe"]), Some(__RELEASE_ID)).unwrap(),
            None
        );
    }

    #[test]
    fn rejects_partial_duplicate_or_malformed_context() {
        let cases = [
            args(&[
                "Fatomic.exe",
                &format!("--a7omic-bootstrap-health={__TOKEN}"),
            ]),
            args(&[
                "Fatomic.exe",
                &format!("--a7omic-bootstrap-release={__RELEASE_ID}"),
            ]),
            args(&[
                "Fatomic.exe",
                &format!("--a7omic-bootstrap-health={__TOKEN}"),
                &format!("--a7omic-bootstrap-health={__TOKEN}"),
                &format!("--a7omic-bootstrap-release={__RELEASE_ID}"),
            ]),
            args(&[
                "Fatomic.exe",
                "--a7omic-bootstrap-health=ABCDEF0123456789ABCDEF0123456789",
                &format!("--a7omic-bootstrap-release={__RELEASE_ID}"),
            ]),
            args(&[
                "Fatomic.exe",
                &format!("--a7omic-bootstrap-health={__TOKEN}"),
                "--a7omic-bootstrap-release=7D45E443-F7C8-4D8F-88A7-BF27B3AB31FE",
            ]),
            args(&[
                "Fatomic.exe",
                &format!("--a7omic-bootstrap-health={__TOKEN}"),
                "--a7omic-bootstrap-release=11111111-1111-1111-8111-111111111111",
            ]),
        ];

        for case in cases {
            assert!(parse_launch_context(case, Some(__RELEASE_ID)).is_err());
        }
    }

    #[test]
    fn rejects_a_release_that_does_not_match_the_build() {
        assert!(
            parse_launch_context(
                args(&[
                    "Fatomic.exe",
                    &format!("--a7omic-bootstrap-health={__TOKEN}"),
                    &format!("--a7omic-bootstrap-release={__RELEASE_ID}"),
                ]),
                Some("c08ef263-d628-463f-a2b0-1e08fdf347be"),
            )
            .is_err()
        );
    }

    #[test]
    fn release_policy_requires_a_managed_context_and_bound_build() {
        let context = parse_launch_context(
            args(&[
                "Fatomic.exe",
                &format!("--a7omic-bootstrap-health={__TOKEN}"),
                &format!("--a7omic-bootstrap-release={__RELEASE_ID}"),
            ]),
            Some(__RELEASE_ID),
        )
        .unwrap();

        assert!(validate_launch_policy(None, Some(__RELEASE_ID), true).is_err());
        assert!(validate_launch_policy(context.as_ref(), None, true).is_err());
        assert!(validate_launch_policy(context.as_ref(), Some(__RELEASE_ID), true).is_ok());
        assert!(validate_launch_policy(None, None, false).is_ok());
    }
}
