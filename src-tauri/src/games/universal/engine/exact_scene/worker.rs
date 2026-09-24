use super::*;

pub(super) fn preview_forward(live_pose: &HashMap<String, (Vec3, Mat3)>) -> [f32; 2] {
    let rotation = ["HumanoidRootPart", "LowerTorso", "Torso", "UpperTorso"]
        .iter()
        .find_map(|name| live_pose.get(*name).map(|(_, rotation)| *rotation));
    let Some(rotation) = rotation else {
        return [0.0, 1.0];
    };
    let forward = [-rotation.data[2], -rotation.data[8]];
    let length = (forward[0] * forward[0] + forward[1] * forward[1]).sqrt();

    if length.is_finite() && length > 0.00001 {
        [forward[0] / length, forward[1] / length]
    } else {
        [0.0, 1.0]
    }
}

pub(super) fn pose_worker(requests: Receiver<PoseRequest>, results: Sender<PoseResult>) {
    let mut process = None;
    while let Ok(request) = requests.recv() {
        match request {
            PoseRequest::Bind(reader) => process = Some(reader),
            PoseRequest::Scan(addresses) => {
                let mut poses = HashMap::with_capacity(addresses.len());
                if let Some(process) = process.as_ref() {
                    for address in addresses.iter().copied() {
                        if let Some(pose) = read_part_pose(process, address) {
                            poses.insert(address, pose);
                        }
                    }
                }
                if results.send(PoseResult { poses }).is_err() {
                    break;
                }
            }
        }
    }
}

fn read_part_pose(process: &TargetProcess, address: usize) -> Option<PartPose> {
    let primitive = Instance::new(process, address).primitive().ok().flatten()?;
    let position = process
        .read::<Vec3>(part_offset(primitive, offsets::primitive::position())?)
        .ok()?;
    let rotation = process
        .read::<Mat3>(part_offset(primitive, offsets::primitive::rotation())?)
        .ok()?;
    Some(PartPose { position, rotation })
}

fn part_offset(address: usize, offset: usize) -> Option<usize> {
    address.checked_add(offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_overflowing_pose_offsets() {
        assert_eq!(part_offset(usize::MAX, 1), None);
        assert_eq!(part_offset(0x1000, 0x188), Some(0x1188));
    }
}
