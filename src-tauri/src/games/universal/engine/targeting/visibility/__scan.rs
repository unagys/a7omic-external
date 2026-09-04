use super::*;
use crate::process::{ProcessError, ProcessIo};

impl VisibilityCache {
    pub(in crate::games::universal::engine) fn update_world_geometry(
        &mut self, process: &dyn ProcessIo, workspace: usize, local_root: usize,
        players: &[PlayerData], now: Instant,
    ) -> VisibilityStatus {

        if workspace == 0 {
            self.scan = None;
            self.refresh = None;
            self.snapshot.clear();
            self.published_at = None;
            self.next_update_at = None;
            self.capability = VisibilityCapability::Unsupported;
            return self.status(now);
        }
        if self.scan.is_none() && (self.published_at.is_some()
            || self.next_update_at.is_none_or(|next| now >= next))
        {
            // anchored parts can still move, disappear, or be replaced.
            self.start_scan(process, workspace, local_root, players, now, false);
        }
        self.scan_step(process, now);
        self.status(Instant::now().max(now))

    }

    pub(in crate::games::universal::engine) fn scan_pending(&self) -> bool {

        self.scan.is_some()

    }

    pub(super) fn start_scan(
        &mut self, process: &dyn ProcessIo, workspace: usize, local_root: usize,
        players: &[PlayerData], now: Instant, query_only: bool,
    ) {

        let ignored = players.iter().flat_map(|player| player.part_addresses.values().copied()).collect();
        let mut ignored_roots = players.iter().map(|player| player.character_address)
            .filter(|address| *address != 0).collect::<HashSet<_>>();
        if local_root != 0
            && let Ok(Some(character)) = Instance::new(process, local_root).parent()
        {
            ignored_roots.insert(character.address);
        }
        self.refresh = None;
        self.scan = Some(VisibilityScan {
            started_at: now, query_only,
            queue: VecDeque::from([(workspace, None)]), seen: HashSet::new(),
            ignored, ignored_roots, parts: Vec::with_capacity(self.snapshot.len()),
        });
        if self.published_at.is_none() {
            self.capability = VisibilityCapability::Scanning;
        }

    }

    pub(super) fn scan_step(&mut self, process: &dyn ProcessIo, now: Instant) {

        let Some(scan) = self.scan.as_mut() else { return; };
        let started = Instant::now();
        while !scan.queue.is_empty() && started.elapsed() < __SCAN_BUDGET {
            let Some((address, parent)) = scan.queue.pop_front() else { break; };
            if !scan.seen.insert(address) || scan.ignored_roots.contains(&address) {
                continue;
            }
            let instance = Instance::new(process, address);
            match parent_matches(instance, parent) {
                Ok(true) => {}
                Ok(false) => continue,
                Err(_) if scan.query_only => continue,
                Err(_) => {
                    self.scan = None;
                    self.next_update_at = Some(now + __SCAN_RETRY);
                    return;
                }
            }
            if scan.query_only {
                if let Ok(children) = instance.children() {
                    scan.queue.extend(children.into_iter().map(|child| (child.address, Some(address))));
                }
            } else {
                let available = __MAX_SCAN_NODES.saturating_sub(scan.seen.len() + scan.queue.len());
                let Ok(children) = instance.children_complete(available) else {
                    self.scan = None;
                    self.next_update_at = Some(now + __SCAN_RETRY);
                    return;
                };
                scan.queue.extend(children.into_iter().map(|child| (child.address, Some(address))));
            }
            if scan.ignored.contains(&address) { continue; }
            let part = if scan.query_only {
                instance_primitive(process, address).and_then(|primitive| read_obb(process, address, primitive))
            } else {
                let Ok(part) = read_depth_part(process, address) else {
                    self.scan = None;
                    self.next_update_at = Some(now + __SCAN_RETRY);
                    return;
                };
                part
            };
            if let Some(part) = part {
                match parent_matches(instance, parent) {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(_) if scan.query_only => continue,
                    Err(_) => {
                        self.scan = None;
                        self.next_update_at = Some(now + __SCAN_RETRY);
                        return;
                    }
                }
                scan.parts.push(part);
                if scan.parts.len() > __MAX_PARTS {
                    self.scan = None;
                    self.snapshot.clear();
                    self.published_at = None;
                    self.next_update_at = Some(now + __SCAN_RETRY);
                    self.capability = VisibilityCapability::Overflow;
                    return;
                }
            }
        }
        if !scan.queue.is_empty() { return; }
        let Some(scan) = self.scan.take() else { return; };
        if self.published_at.is_none() || self.snapshot != scan.parts {
            self.snapshot = scan.parts;
            self.generation = self.generation.wrapping_add(1).max(1);
        }
        self.published_at = Some(scan.started_at);
        self.next_update_at = Some(now + __REFRESH_INTERVAL);
        self.capability = VisibilityCapability::Ready;

    }
}

fn parent_matches(instance: Instance<'_>, parent: Option<usize>) -> Result<bool, ProcessError> {

    if parent.is_none() { return Ok(true); }
    instance.parent().map(|actual| actual.map(|parent| parent.address) == parent)

}

#[cfg(test)]
#[path = "__scan_tests.rs"]
mod tests;
