use super::*;
use std::sync::atomic::AtomicUsize;

struct Memory {
    sample: RootPose,
    reads: AtomicUsize,
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), crate::process::ProcessError> {

        assert_eq!(address, 0x1000 + offsets::primitive::__rotation);
        self.reads.fetch_add(1, Ordering::Relaxed);
        buffer.copy_from_slice(&bytemuck::bytes_of(&self.sample)[..buffer.len()]);
        Ok(())

    }
}

#[test]
fn current_pose_layout_reads_position_rotation_and_velocity_together() {

    let mut memory = Memory {
        sample: RootPose {
            pose: PrimitivePose {
                rotation: Mat3 { data: [1.0; 9] },
                position: Vec3 { x: 1.0, y: 2.0, z: 3.0 },
            },
            velocity: Vec3 { x: 4.0, y: 5.0, z: 6.0 },
        },
        reads: AtomicUsize::new(0),
    };
    let (pose, velocity) = read_pose(&memory, 0x1000, true).unwrap();
    assert_eq!(memory.reads.load(Ordering::Relaxed), 1);
    assert_eq!(pose.position, memory.sample.pose.position);
    assert_eq!(velocity, Some(memory.sample.velocity));
    let (_, velocity) = read_pose(&memory, 0x1000, false).unwrap();
    assert_eq!(memory.reads.load(Ordering::Relaxed), 2);
    assert!(velocity.is_none());
    memory.sample.velocity.z = f32::NAN;
    assert!(read_pose(&memory, 0x1000, true).is_none());
    assert!(read_pose(&memory, 0x1000, false).is_some());
    memory.sample.pose.rotation.data[0] = f32::NAN;
    assert!(read_pose(&memory, 0x1000, false).is_none());

}
