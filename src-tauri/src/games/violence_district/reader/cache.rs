use std::time::{Duration, Instant};

use crate::process::TargetProcess;

use super::{animation, map, qte, role};
use crate::games::violence_district::types::{ObjectSnapshot, ViolenceDistrictRole};

#[derive(Default)]
pub(crate) struct ReaderCache {
    objects: Vec<ObjectSnapshot>,
    map_name: Option<String>,
    last_map_scan: Option<Instant>,
}

impl ReaderCache {
    pub(crate) fn refresh_map(&mut self, process: &TargetProcess, workspace: usize, now: Instant) {
        if self
            .last_map_scan
            .is_some_and(|last| now.duration_since(last) < Duration::from_secs(2))
        {
            return;
        }
        self.last_map_scan = Some(now);
        if let Ok((map_name, objects)) = map::scan(process, workspace) {
            self.map_name = map_name;
            self.objects = objects;
        }
    }

    pub(crate) fn objects(&self) -> &[ObjectSnapshot] {
        &self.objects
    }

    pub(crate) fn map_name(&self) -> Option<String> {
        self.map_name.clone()
    }

    pub(crate) fn role(&self, process: &TargetProcess, local_team: usize) -> ViolenceDistrictRole {
        role::read(process, local_team)
    }

    pub(crate) fn active_animation(
        &self,
        process: &TargetProcess,
        local_player: usize,
    ) -> Option<String> {
        animation::read(process, local_player)
    }

    pub(crate) fn qte(&self, process: &TargetProcess, local_player: usize) -> qte::QteSnapshot {
        qte::read(process, local_player)
    }
}
