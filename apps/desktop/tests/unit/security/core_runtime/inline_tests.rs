use super::*;
use crate::auth::{AuthControl, VerifiedLease};
use crate::auth_clock::monotonic_ms;
use uuid::Uuid;

fn active_auth() -> AuthControl {

    let auth = AuthControl::default();
    let epoch = auth.begin_auth();
    auth.activate_initial(
        VerifiedLease {
            session_id: Uuid::parse_str("22222222-2222-4222-8222-222222222222").unwrap(),
            device_id: Uuid::parse_str("33333333-3333-4333-8333-333333333333").unwrap(),
            release_id: Uuid::parse_str("44444444-4444-4444-8444-444444444444").unwrap(),
            build_id: "a7mc-core-test".to_string(),
            generation: 1,
            sequence: 1,
            issued_at_s: 1_000,
            not_before_s: 1_000,
            expires_at_s: 1_090,
            server_time_s: 1_000,
        },
        epoch,
        monotonic_ms(),
    )
    .unwrap();
    auth

}

#[test]
fn executes_the_decrypted_core_before_issuing_a_permit() {

    let wasm = wat::parse_str(include_str!("../../../../a7mc-core/core.wat")).unwrap();
    let core = CoreRuntime::load(&wasm, &[7; 32]).unwrap();
    let auth = active_auth();
    let permit = core.authorize(auth.permit().unwrap(), CoreCapability::Input, 1, 1).unwrap();
    assert_eq!(permit.run_if_valid(CoreCapability::Input, || 7), Some(7));
    assert!(
        permit
            .run_if_valid(CoreCapability::MemoryWrite, || 7)
            .is_none()
    );

}

#[test]
fn rejects_a_core_without_the_locked_export() {

    let wasm = wat::parse_str("(module)").unwrap();
    assert!(CoreRuntime::load(&wasm, &[7; 32]).is_err());

}

#[test]
fn release_core_is_bound_to_the_derived_core_key() {

    let wasm = wat::parse_str(include_str!("../../../../a7mc-core/core.wat")).unwrap();
    let auth = active_auth();
    let first = CoreRuntime::load(&wasm, &[7; 32])
        .unwrap()
        .authorize(auth.permit().unwrap(), CoreCapability::Input, 1, 1)
        .unwrap();
    let second = CoreRuntime::load(&wasm, &[8; 32])
        .unwrap()
        .authorize(auth.permit().unwrap(), CoreCapability::Input, 1, 1)
        .unwrap();

    assert_ne!(first.result, second.result);

}

#[test]
fn rejects_constant_fake_core_receipts() {

    let wasm = wat::parse_str(
        r#"(module
            (func (export "a7mc_bind")
                (param i64 i64 i64 i64)
                (result i64)
                i64.const 1)
            (func (export "a7mc_clear"))
            (func (export "a7mc_authorize")
                (param i32 i64 i64 i64)
                (result i64)
                i64.const 1))"#,
    )
    .unwrap();

    assert!(CoreRuntime::load(&wasm, &[7; 32]).is_err());

}
