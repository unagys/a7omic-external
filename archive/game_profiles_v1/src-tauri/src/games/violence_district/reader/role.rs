use crate::games::violence_district::types::ViolenceDistrictRole;
use crate::process::TargetProcess;
use crate::sdk::Instance;

pub(crate) fn read(process: &TargetProcess, local_team: usize) -> ViolenceDistrictRole {
    if local_team == 0 {
        return ViolenceDistrictRole::Lobby;
    }
    let name = Instance::new(process, local_team)
        .name()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if name.contains("killer") {
        ViolenceDistrictRole::Killer
    } else if name.contains("survivor") {
        ViolenceDistrictRole::Survivor
    } else if name.contains("lobby") || name.contains("spectator") {
        ViolenceDistrictRole::Lobby
    } else {
        ViolenceDistrictRole::Unknown
    }
}
