use super::*;

#[test]
fn rejects_overflowing_pose_offsets() {

    assert_eq!(part_offset(usize::MAX, 1), None);
    assert_eq!(part_offset(0x1000, 0x188), Some(0x1188));

}
