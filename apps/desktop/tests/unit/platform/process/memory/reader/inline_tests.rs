use super::*;
use std::os::windows::io::AsRawHandle;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetProcessId};

#[test]
fn duplicate_keeps_the_same_process_after_the_original_closes() {

    let source = duplicate_handle(unsafe { GetCurrentProcess() }).unwrap();
    let duplicate = duplicate_handle(HANDLE(source.as_raw_handle())).unwrap();
    let expected = unsafe { GetCurrentProcessId() };
    drop(source);
    assert_eq!(
        unsafe { GetProcessId(HANDLE(duplicate.as_raw_handle())) },
        expected
    );

}

#[test]
fn duplicate_rejects_a_null_handle() {

    assert!(duplicate_handle(HANDLE::default()).is_err());

}

#[test]
fn cloned_reader_rejects_mismatched_cached_identity() {

    let path = r"D:\Lab\RobloxPlayerBeta.exe";
    let sha256 = "a".repeat(64);
    let mismatches = [
        (r"D:\Other\RobloxPlayerBeta.exe", sha256.as_str(), "version-test", 42),
        (path, "bbbb", "version-test", 42),
        (path, sha256.as_str(), "version-other", 42),
        (path, sha256.as_str(), "version-test", 84),
    ];

    for (observed_path, observed_sha256, observed_build, observed_start) in mismatches {
        assert!(
            verify_cloned_reader_identity(
                ReaderIdentityEvidence {
                    path,
                    sha256: &sha256,
                    build: "version-test",
                    start_time_100ns: 42,
                },
                ReaderIdentityEvidence {
                    path: observed_path,
                    sha256: observed_sha256,
                    build: observed_build,
                    start_time_100ns: observed_start,
                },
            )
            .is_err()
        );
    }

}
