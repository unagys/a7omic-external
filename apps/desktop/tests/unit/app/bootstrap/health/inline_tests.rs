#![allow(non_upper_case_globals)]
use super::*;

const __release_id: &str = "7d45e443-f7c8-4d8f-88a7-bf27b3ab31fe";
const __token: &str = "0123456789abcdef0123456789abcdef";

fn args(values: &[&str]) -> Vec<OsString> {

    values.iter().map(OsString::from).collect()

}

#[test]
fn accepts_exact_managed_launch_context() {

    let context = parse_launch_context(
        args(&[
            "Fatomic.exe",
            &format!("--a7omic-bootstrap-health={__token}"),
            &format!("--a7omic-bootstrap-release={__release_id}"),
        ]),
        Some(__release_id),
    )
    .expect("managed launch should parse")
    .expect("managed launch should produce a context");

    assert_eq!(context.token, __token);
    assert_eq!(context.release_id.to_string(), __release_id);
    assert_eq!(
        pipe_name(&context),
        format!(r"\\.\pipe\A7omic.Bootstrap.Health.v1.{__token}")
    );
    assert_eq!(&ready_frame(&context)[..26], ready_prefix);
    assert_eq!(&ready_frame(&context)[26..], context.release_id.as_bytes());

}

#[test]
fn permits_a_direct_launch_without_bootstrap_arguments() {

    assert_eq!(
        parse_launch_context(args(&["Fatomic.exe"]), Some(__release_id)).unwrap(),
        None
    );

}

#[test]
fn rejects_partial_duplicate_or_malformed_context() {

    let cases = [
        args(&["Fatomic.exe", &format!("--a7omic-bootstrap-health={__token}")]),
        args(&["Fatomic.exe", &format!("--a7omic-bootstrap-release={__release_id}")]),
        args(&[
            "Fatomic.exe",
            &format!("--a7omic-bootstrap-health={__token}"),
            &format!("--a7omic-bootstrap-health={__token}"),
            &format!("--a7omic-bootstrap-release={__release_id}"),
        ]),
        args(&[
            "Fatomic.exe",
            "--a7omic-bootstrap-health=ABCDEF0123456789ABCDEF0123456789",
            &format!("--a7omic-bootstrap-release={__release_id}"),
        ]),
        args(&[
            "Fatomic.exe",
            &format!("--a7omic-bootstrap-health={__token}"),
            "--a7omic-bootstrap-release=7D45E443-F7C8-4D8F-88A7-BF27B3AB31FE",
        ]),
        args(&[
            "Fatomic.exe",
            &format!("--a7omic-bootstrap-health={__token}"),
            "--a7omic-bootstrap-release=11111111-1111-1111-8111-111111111111",
        ]),
    ];

    for case in cases {
        assert!(parse_launch_context(case, Some(__release_id)).is_err());
    }

}

#[test]
fn rejects_a_release_that_does_not_match_the_build() {

    assert!(
        parse_launch_context(
            args(&[
                "Fatomic.exe",
                &format!("--a7omic-bootstrap-health={__token}"),
                &format!("--a7omic-bootstrap-release={__release_id}"),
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
            &format!("--a7omic-bootstrap-health={__token}"),
            &format!("--a7omic-bootstrap-release={__release_id}"),
        ]),
        Some(__release_id),
    )
    .unwrap();

    assert!(validate_launch_policy(None, Some(__release_id), true).is_err());
    assert!(validate_launch_policy(context.as_ref(), None, true).is_err());
    assert!(validate_launch_policy(context.as_ref(), Some(__release_id), true).is_ok());
    assert!(validate_launch_policy(None, None, false).is_ok());

}
