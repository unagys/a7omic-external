use super::*;

#[test]
fn rejects_uninitialized_self_update() {

    let source = "local total = 0\nlocal sel0\nsel0 = sel0 + 1\nreturn sel0";
    let error = check_initialization(source).unwrap_err();

    assert!(error.contains("sel0"));

}

#[test]
fn accepts_initialized_update() {

    let source = "local total\ntotal = 0\ntotal = total + 1\nreturn total";

    assert!(check_initialization(source).is_ok());

}
