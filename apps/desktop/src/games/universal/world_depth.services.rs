use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::scene::ExactSceneCache;
use super::{PlayerData, VisibilityCache, VisibilityCapability};
use crate::process::TargetProcess;
use crate::shared::frame::DepthMesh;
use crate::shared::latest_slot::LatestSlot;

const __max_age: Duration = Duration::from_millis(750);

#[derive(Debug)]
struct Request {
    epoch: u64,
    workspace: usize,
    local_root: usize,
    players: Arc<[PlayerData]>,
    ignored_parts: Arc<[usize]>,
}

#[derive(Debug)]
struct Completion {
    epoch: u64,
    meshes: Arc<[DepthMesh]>,
    full_meshes: Arc<[DepthMesh]>,
    observed_at: Instant,
}

#[derive(Debug, Default)]
struct Mailbox {
    request: LatestSlot<Option<Request>>,
    result: LatestSlot<Completion>,
}

struct Scope {
    workspace: usize,
    local_root: usize,
    players: Arc<[PlayerData]>,
    ignored_parts: Arc<[usize]>,
}

pub(super) struct WorldDepth {
    mailbox: Arc<Mailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    scope: Option<Scope>,
    epoch: u64,
    latest: Option<Completion>,
}

impl WorldDepth {
    pub(super) fn sample(&self, now: Instant) -> Option<crate::shared::frame::WorldGeometry> {

        let now = Instant::now().max(now);
        let latest = self.latest.as_ref().filter(|latest| fresh(latest.observed_at, now))?;
        Some(crate::shared::frame::WorldGeometry {
            meshes: Arc::clone(&latest.full_meshes),
            observed_at: latest.observed_at,
        })

    }

    pub(super) fn full_depth(&self, now: Instant) -> Arc<[DepthMesh]> {

        // a completion can arrive after the caller's control timestamp.
        let now = Instant::now().max(now);
        self.latest
            .as_ref()
            .filter(|latest| fresh(latest.observed_at, now))
            .map_or_else(|| Arc::from([]), |latest| Arc::clone(&latest.full_meshes))

    }

    pub(super) fn spawn(process: TargetProcess) -> Result<Self, String> {

        let mailbox = Arc::new(Mailbox::default());
        let running = Arc::new(AtomicBool::new(true));
        let worker_mailbox = Arc::clone(&mailbox);
        let worker_running = Arc::clone(&running);
        let thread = thread::Builder::new()
            .name("a7omic-world-depth".to_string())
            .spawn(move || run(process, worker_mailbox, worker_running))
            .map_err(|error| format!("world depth worker could not start: {error}"))?;
        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
            scope: None,
            epoch: 0,
            latest: None,
        })

    }

    pub(super) fn refresh(
        &mut self,
        workspace: usize,
        local_root: usize,
        players: Arc<[PlayerData]>,
        ignored_parts: Arc<[usize]>,
        now: Instant,
    ) -> Result<Arc<[DepthMesh]>, String> {

        if self.thread.as_ref().is_some_and(JoinHandle::is_finished) {

            self.latest = None;
            return Err("world depth worker stopped before profile cleanup".to_string());

        }

        let changed = self.scope.as_ref().is_none_or(|scope| {
            scope.workspace != workspace
                || scope.local_root != local_root
                || !same_roster(&scope.players, &players)
                || !(Arc::ptr_eq(&scope.ignored_parts, &ignored_parts)
                    || scope.ignored_parts.as_ref() == ignored_parts.as_ref())
        });
        if changed {

            self.epoch = self.epoch.wrapping_add(1).max(1);
            self.scope = Some(Scope {
                workspace,
                local_root,
                players: Arc::clone(&players),
                ignored_parts: Arc::clone(&ignored_parts),
            });
            self.latest = None;

        } else if let Some(scope) = self.scope.as_mut() {
            scope.players = Arc::clone(&players);
        }
        let completed = self.mailbox.result.take();
        let consumed_at = Instant::now().max(now);
        if let Some(completed) = completed
            && completed.epoch == self.epoch
            && fresh(completed.observed_at, consumed_at)
            && self.latest.as_ref().is_none_or(|latest| completed.observed_at >= latest.observed_at)
        {
            self.latest = Some(completed);
        }
        self.mailbox.request.publish(Some(Request {
            epoch: self.epoch,
            workspace,
            local_root,
            players,
            ignored_parts,
        }));
        Ok(self.latest.as_ref().map_or_else(|| Arc::from([]), |latest| Arc::clone(&latest.meshes)))

    }
}

impl Drop for WorldDepth {
    fn drop(&mut self) {

        self.running.store(false, Ordering::Release);
        self.mailbox.request.publish(None);
        // the worker owns its reader until the current batch finishes.
        drop(self.thread.take());

    }
}

fn run(process: TargetProcess, mailbox: Arc<Mailbox>, running: Arc<AtomicBool>) {

    let mut visibility = VisibilityCache::default();
    let mut scene = ExactSceneCache::world_cache();
    let mut epoch = 0;
    while running.load(Ordering::Acquire) {

        let Some(mut request) = mailbox.request.wait_blocking() else {
            break;
        };
        loop {

            if !running.load(Ordering::Acquire) {
                return;
            }
            if epoch != request.epoch {

                visibility = VisibilityCache::default();
                scene.clear_world_depth();
                epoch = request.epoch;

            }
            let sampled_at = Instant::now();
            let status = visibility.update_world_geometry(
                &process,
                request.workspace,
                request.local_root,
                &request.players,
                sampled_at,
            );
            if !running.load(Ordering::Acquire) {
                return;
            }
            if visibility.world_update_pending() {

                if let Some(next) = mailbox.request.take() {

                    let Some(next) = next else {
                        return;
                    };
                    request = next;

                }
                // finish bounded scan chunks without waiting for another control frame.
                continue;

            }
            // mesh preparation must not freshen cached geometry.
            let observed_at = visibility.geometry_published_at().unwrap_or(sampled_at);
            let meshes = if status.capability == VisibilityCapability::Ready {

                let (geometry, generation) = visibility.exact_geometry();
                scene.bind_assets(&process);
                scene.world_depth(geometry, generation, request.ignored_parts)

            } else {
                Arc::from([])
            };
            if !running.load(Ordering::Acquire) {
                return;
            }
            let full_meshes = if status.capability == VisibilityCapability::Ready {
                scene.full_world_depth()
            } else {
                Arc::from([])
            };
            mailbox.result.publish(Completion { epoch, meshes, full_meshes, observed_at });
            break;

        }

    }

}

fn same_roster(left: &Arc<[PlayerData]>, right: &Arc<[PlayerData]>) -> bool {

    Arc::ptr_eq(left, right)
        || (left.len() == right.len()
            && left.iter().zip(right.iter()).all(|(player, aligned)| {

                let current = if player.key == aligned.key {
                    Some(aligned)
                } else {
                    right.iter().find(|candidate| candidate.key == player.key)
                };
                current.is_some_and(|current| {
                    current.character_address == player.character_address
                        && current.part_addresses == player.part_addresses
                })

            }))

}

fn fresh(observed_at: Instant, now: Instant) -> bool {

    now.checked_duration_since(observed_at).is_some_and(|age| age <= __max_age)

}

#[cfg(test)]
#[path = "../../../tests/unit/games/universal/world_depth.services/inline_tests.rs"]
mod tests;
