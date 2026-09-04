use super::anti_phantom_action::{
    ActionFailure, ActionOutcome, apply_teleport, teleport_destination,
};
use super::anti_phantom_reader::{DetectorNode, checked_child_count, classify_nodes};
use crate::process::{ProcessError, ProcessIo, ProcessWrite};
use crate::shared::shared_math::Vec3;

#[test]
fn direct_marker_builds_the_recovered_teleport_target() {
    let nodes = [
        DetectorNode {
            address: 0xA7,
            name: "maxTransmission".to_string(),
            direct_children: vec!["WeldConstraint".to_string()],
        },
        DetectorNode {
            address: 0xB7,
            name: "transmissionpart".to_string(),
            direct_children: vec!["Folder".to_string()],
        },
    ];
    assert_eq!(classify_nodes(&nodes), Some(0xA7));
    assert_eq!(
        teleport_destination(
            Vec3 {
                x: 10.0,
                y: 5.0,
                z: 0.0,
            },
            Vec3 {
                x: 14.0,
                y: 5.0,
                z: 0.0,
            },
        ),
        Some(Vec3 {
            x: 11.5,
            y: 5.0,
            z: 0.0,
        })
    );
}

#[test]
fn malformed_or_oversized_direct_child_lists_are_unavailable() {
    assert_eq!(
        checked_child_count(0x2000, 0x1FF0),
        Err("direct child list end precedes start")
    );
    assert_eq!(
        checked_child_count(0x2000, 0x2001),
        Err("direct child list is malformed")
    );
    assert_eq!(
        checked_child_count(0x2000, 0x2000 + 4097 * 0x10),
        Err("direct child list exceeds 4096 entries")
    );
}

#[test]
fn cancelled_teleport_does_not_write_after_its_last_read() {
    struct NoWrite;
    impl ProcessIo for NoWrite {
        fn read_bytes(&self, _address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            buffer.fill(0);
            Ok(())
        }
    }
    impl ProcessWrite for NoWrite {
        fn write_bytes(&self, _address: usize, _buffer: &[u8]) -> Result<(), ProcessError> {
            panic!("cancelled teleport reached the write boundary")
        }
    }
    let mut outcome = ActionOutcome::default();
    let (failure, _) = apply_teleport(
        &NoWrite,
        0x1000,
        Vec3::default(),
        &mut || false,
        &mut outcome,
    )
    .unwrap_err();
    assert_eq!(failure, ActionFailure::Unavailable);
    assert!(!outcome.teleport_written);
}
