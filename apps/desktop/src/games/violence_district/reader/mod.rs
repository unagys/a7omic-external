use std::time::{Duration, Instant};

use crate::process::TargetProcess;
use crate::sdk::Instance;

mod animation;
mod cache;
mod map;
pub(crate) mod qte;
mod role;

pub(crate) use cache::ReaderCache;
pub(crate) use qte::QteSnapshot;

pub(crate) fn local_character<'a>(process: &'a TargetProcess, local_player: usize) -> Option<Instance<'a>> {

    Instance::new(process, local_player).model().ok().flatten()

}

#[derive(Default)]
pub(super) struct ToolCache {
    character: usize,
    tool: usize,
    scanned_at: Option<Instant>,
}

impl ToolCache {
    pub(super) fn read(&mut self, process: &TargetProcess, local_player: usize, now: Instant) -> Option<String> {

        let character = local_character(process, local_player)?;

        if self.character != character.address {

            self.character = character.address;
            self.tool = 0;
            self.scanned_at = None;

        }

        let interval = if self.tool == 0 {
            Duration::from_millis(20)
        } else {
            Duration::from_millis(250)
        };

        if self.scanned_at.is_none_or(|at| now.saturating_duration_since(at) >= interval) {

            self.tool = character
                .children()
                .ok()?
                .into_iter()
                .find(|child| child.class().ok().as_deref() == Some("Tool"))
                .map_or(0, |tool| tool.address);
            self.scanned_at = Some(now);

        }

        if self.tool == 0 {
            return None;
        }

        let tool = Instance::new(process, self.tool);
        if tool.parent().ok().flatten().is_none_or(|parent| parent.address != character.address)
            || tool.class().ok().as_deref() != Some("Tool")
        {

            self.tool = 0;
            self.scanned_at = None;
            return None;

        }

        tool.name().ok().filter(|name| !name.trim().is_empty())

    }
}
