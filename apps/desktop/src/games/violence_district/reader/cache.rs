use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::process::TargetProcess;
use crate::sdk::Instance;
use crate::shared::math::Vec3;

use super::{animation, map, qte, role, ToolCache};
use crate::games::violence_district::types::{ObjectSnapshot, ViolenceDistrictRole};

#[derive(Default)]
pub(crate) struct ReaderCache {
    objects: Vec<ObjectSnapshot>,
    map_name: Option<String>,
    last_map_scan: Option<Instant>,
    motion_cursor: usize,
    motion_samples: HashMap<usize, Instant>,
    animation: animation::AnimationCache,
    qte: qte::QteCache,
    tool: ToolCache,
}

impl ReaderCache {
    pub(crate) fn refresh_map(&mut self, process: &TargetProcess, workspace: usize, now: Instant) {

        if self.last_map_scan.is_some_and(|last| now.duration_since(last) < Duration::from_secs(2)) {
            return;
        }
        self.last_map_scan = Some(now);
        if let Ok((map_name, mut objects)) = map::scan(process, workspace) {

            for object in &mut objects {
                if let Some(previous) = self.objects.iter().find(|previous| previous.address == object.address) {

                    object.position = previous.position;
                    object.velocity = previous.velocity;
                    object.motion_generation = previous.motion_generation;
                    object.updated_at_ms = previous.updated_at_ms;

                }
            }
            self.map_name = map_name;
            self.objects = objects;
            self.motion_samples
                .retain(|address, _| self.objects.iter().any(|object| object.address == *address));
            self.motion_cursor = self.motion_cursor.min(self.objects.len());

        }

    }

    pub(crate) fn refresh_motion(&mut self, process: &TargetProcess, now: Instant) {

        if self.objects.is_empty() {

            self.motion_cursor = 0;
            return;

        }
        let index = self.motion_cursor % self.objects.len();
        self.motion_cursor = (index + 1) % self.objects.len();
        let object = &mut self.objects[index];
        let Ok(Some(position)) = Instance::new(process, object.motion_address).position() else {
            return;
        };
        let elapsed = self
            .motion_samples
            .insert(object.address, now)
            .map(|sampled| now.saturating_duration_since(sampled).as_secs_f32())
            .filter(|elapsed| *elapsed > 0.000_1 && *elapsed <= 1.0);
        object.velocity = elapsed
            .map(|elapsed| velocity(object.position, position, elapsed))
            .filter(finite_vec3)
            .unwrap_or_default();
        object.position = position;
        object.motion_generation = object.motion_generation.wrapping_add(1).max(1);
        object.updated_at_ms = crate::shared::time::unix_ms();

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
        &mut self,
        process: &TargetProcess,
        local_player: usize,
        now: Instant,
    ) -> Option<String> {

        self.animation.read(process, local_player, now)

    }

    pub(crate) fn equipped_tool(
        &mut self,
        process: &TargetProcess,
        local_player: usize,
        now: Instant,
    ) -> Option<String> {

        self.tool.read(process, local_player, now)

    }

    pub(crate) fn qte(&mut self, process: &TargetProcess, local_player: usize, now: Instant) -> qte::QteSnapshot {

        self.qte.read(process, local_player, now)

    }
}

fn velocity(previous: Vec3, current: Vec3, elapsed: f32) -> Vec3 {

    Vec3 {
        x: (current.x - previous.x) / elapsed,
        y: (current.y - previous.y) / elapsed,
        z: (current.z - previous.z) / elapsed,
    }

}

fn finite_vec3(value: &Vec3) -> bool {

    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()

}
