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
        let latest = self
            .latest
            .as_ref()
            .filter(|latest| fresh(latest.observed_at, now))?;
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
            && self
                .latest
                .as_ref()
                .is_none_or(|latest| completed.observed_at >= latest.observed_at)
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
        Ok(self
            .latest
            .as_ref()
            .map_or_else(|| Arc::from([]), |latest| Arc::clone(&latest.meshes)))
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
            mailbox.result.publish(Completion {
                epoch,
                meshes,
                full_meshes,
                observed_at,
            });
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
    now.checked_duration_since(observed_at)
        .is_some_and(|age| age <= __max_age)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offsets;
    use crate::process::read_value;
    use crate::sdk::Instance;
    use crate::shared::shared_math::{Mat4, Vec3};
    use std::sync::mpsc;

    fn worker() -> WorldDepth {
        WorldDepth {
            mailbox: Arc::new(Mailbox::default()),
            running: Arc::new(AtomicBool::new(true)),
            thread: None,
            scope: None,
            epoch: 0,
            latest: None,
        }
    }

    fn meshes() -> Arc<[DepthMesh]> {
        Arc::from([DepthMesh {
            vertices: Arc::from([Vec3::default()]),
            indices: Arc::from([0]),
            model: Mat4::default(),
        }])
    }

    fn refresh(worker: &mut WorldDepth, ignored: Arc<[usize]>, now: Instant) -> Arc<[DepthMesh]> {
        worker.refresh(7, 10, Arc::from([]), ignored, now).unwrap()
    }

    #[test]
    fn pending_requests_are_latest_only_and_keep_the_shared_roster() {
        let mut worker = worker();
        let ignored: Arc<[usize]> = Arc::from([41]);
        let first: Arc<[PlayerData]> = Arc::from([PlayerData::default()]);
        let latest: Arc<[PlayerData]> = Arc::from([PlayerData::default(), PlayerData::default()]);
        worker
            .refresh(7, 10, first, Arc::clone(&ignored), Instant::now())
            .unwrap();
        worker
            .refresh(
                7,
                10,
                Arc::clone(&latest),
                Arc::clone(&ignored),
                Instant::now(),
            )
            .unwrap();
        let request = worker.mailbox.request.take().unwrap().unwrap();
        assert!(Arc::ptr_eq(&request.players, &latest));
        assert!(Arc::ptr_eq(&request.ignored_parts, &ignored));
        assert_eq!(
            (request.workspace, request.local_root, request.epoch),
            (7, 10, 2)
        );
        assert_eq!(worker.mailbox.request.dropped(), 1);
        assert!(worker.mailbox.request.take().is_none());
    }

    fn player(address: usize) -> PlayerData {
        let mut player = PlayerData::default();
        player.key.player_address = address;
        player.key.generation = 1;
        player.character_address = address + 10;
        player
            .part_addresses
            .insert("Head".to_string(), address + 11);
        player
            .part_addresses
            .insert("HumanoidRootPart".to_string(), address + 12);
        player
    }

    #[test]
    fn player_geometry_identity_changes_invalidate_old_depth() {
        for change in 0..6 {
            let mut worker = worker();
            let original: Arc<[PlayerData]> = Arc::from([player(100), player(200)]);
            worker
                .refresh(7, 10, Arc::clone(&original), Arc::from([]), Instant::now())
                .unwrap();
            let epoch = worker.epoch;
            worker.mailbox.result.publish(Completion {
                full_meshes: meshes(),
                epoch,
                meshes: meshes(),
                observed_at: Instant::now(),
            });
            let mut players = original.to_vec();
            match change {
                0 => players[0].key.generation += 1,
                1 => players[0].character_address += 1,
                2 => {
                    players[0].part_addresses.insert("Head".to_string(), 800);
                }
                3 => players.push(player(300)),
                4 => {
                    players.pop();
                }
                _ => {
                    players[0].part_addresses.remove("Head");
                }
            }
            let depth = worker
                .refresh(7, 10, Arc::from(players), Arc::from([]), Instant::now())
                .unwrap();
            assert!(
                depth.is_empty(),
                "changed player geometry must discard the old completion"
            );
            assert_eq!(worker.epoch, epoch + 1);
            assert!(worker.latest.is_none());
        }
    }

    #[test]
    fn motion_health_and_roster_order_do_not_restart_world_scanning() {
        let mut worker = worker();
        let original: Arc<[PlayerData]> = Arc::from([player(100), player(200)]);
        worker
            .refresh(7, 10, Arc::clone(&original), Arc::from([]), Instant::now())
            .unwrap();
        let depth = meshes();
        worker.mailbox.result.publish(Completion {
            full_meshes: meshes(),
            epoch: worker.epoch,
            meshes: Arc::clone(&depth),
            observed_at: Instant::now(),
        });
        let mut current = original.to_vec();
        current[0].health = 50.0;
        current[0].position = Some(Vec3 {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        });
        current[0].parts.insert(
            "Head".to_string(),
            Vec3 {
                x: 4.0,
                y: 5.0,
                z: 6.0,
            },
        );
        current[0].sequence += 1;
        current[0].updated_at_ms += 1;
        current.reverse();
        let current: Arc<[PlayerData]> = Arc::from(current);
        let result = worker
            .refresh(7, 10, Arc::clone(&current), Arc::from([]), Instant::now())
            .unwrap();
        assert!(Arc::ptr_eq(&result, &depth));
        assert_eq!(worker.epoch, 1);
        assert!(Arc::ptr_eq(
            &worker.scope.as_ref().unwrap().players,
            &current
        ));
    }

    #[test]
    fn completed_depth_is_reused_while_the_next_request_is_pending() {
        let mut worker = worker();
        assert!(refresh(&mut worker, Arc::from([41]), Instant::now()).is_empty());
        let depth = meshes();
        worker.mailbox.result.publish(Completion {
            full_meshes: meshes(),
            epoch: worker.epoch,
            meshes: Arc::clone(&depth),
            observed_at: Instant::now(),
        });
        for _ in 0..8 {
            let current = refresh(&mut worker, Arc::from([41]), Instant::now());
            assert!(Arc::ptr_eq(&current, &depth));
            assert_eq!(worker.epoch, 1, "equal masks must retain the same scope");
        }
    }

    #[test]
    fn changed_scope_cannot_display_an_old_completion() {
        for change in 0..3 {
            let mut worker = worker();
            refresh(&mut worker, Arc::from([41]), Instant::now());
            worker.mailbox.result.publish(Completion {
                full_meshes: meshes(),
                epoch: worker.epoch,
                meshes: meshes(),
                observed_at: Instant::now(),
            });
            assert!(!refresh(&mut worker, Arc::from([41]), Instant::now()).is_empty());
            let old_epoch = worker.epoch;
            let (workspace, local_root, ignored): (_, _, Arc<[usize]>) = match change {
                0 => (8, 10, Arc::from([41])),
                1 => (7, 11, Arc::from([41])),
                _ => (7, 10, Arc::from([41, 42])),
            };
            worker.mailbox.result.publish(Completion {
                full_meshes: meshes(),
                epoch: old_epoch,
                meshes: meshes(),
                observed_at: Instant::now(),
            });
            let current = worker
                .refresh(
                    workspace,
                    local_root,
                    Arc::from([]),
                    ignored,
                    Instant::now(),
                )
                .unwrap();
            assert!(current.is_empty());
            assert_eq!(worker.epoch, old_epoch + 1);
            assert!(worker.latest.is_none());
        }
    }

    #[test]
    fn stale_future_and_backward_results_do_not_replace_or_blank_current_depth() {
        let mut worker = worker();
        let now = Instant::now();
        refresh(&mut worker, Arc::from([]), now);
        let depth = meshes();
        worker.mailbox.result.publish(Completion {
            full_meshes: meshes(),
            epoch: worker.epoch,
            meshes: Arc::clone(&depth),
            observed_at: now,
        });
        assert!(Arc::ptr_eq(
            &refresh(&mut worker, Arc::from([]), now),
            &depth
        ));
        for observed_at in [
            now - Duration::from_millis(1),
            now - __max_age - Duration::from_millis(1),
            now + Duration::from_secs(60),
        ] {
            worker.mailbox.result.publish(Completion {
                full_meshes: meshes(),
                epoch: worker.epoch,
                meshes: meshes(),
                observed_at,
            });
            assert!(Arc::ptr_eq(
                &refresh(&mut worker, Arc::from([]), now),
                &depth
            ));
        }
        assert!(Arc::ptr_eq(
            &refresh(
                &mut worker,
                Arc::from([]),
                now + __max_age + Duration::from_millis(1),
            ),
            &depth,
        ));
    }

    #[test]
    fn a_pending_scan_does_not_block_refresh_or_profile_cleanup() {
        let mut worker = worker();
        let mailbox = Arc::clone(&worker.mailbox);
        let (entered, entry) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        let (finished, completion) = mpsc::channel();
        worker.thread = Some(thread::spawn(move || {
            let request = mailbox.request.wait_blocking().unwrap();
            entered.send(()).unwrap();
            wait.recv().unwrap();
            mailbox.result.publish(Completion {
                full_meshes: meshes(),
                epoch: request.epoch,
                meshes: meshes(),
                observed_at: Instant::now(),
            });
            finished.send(()).unwrap();
        }));
        refresh(&mut worker, Arc::from([]), Instant::now());
        entry.recv_timeout(Duration::from_secs(1)).unwrap();
        let (refreshed, next_frame) = mpsc::channel();
        let (dropped, drop_result) = mpsc::channel();
        let cleanup = thread::spawn(move || {
            refresh(&mut worker, Arc::from([]), Instant::now());
            refreshed.send(()).unwrap();
            drop(worker);
            dropped.send(()).unwrap();
        });
        let rendered = next_frame.recv_timeout(Duration::from_secs(1));
        let released = drop_result.recv_timeout(Duration::from_secs(1));
        release.send(()).unwrap();
        completion.recv_timeout(Duration::from_secs(1)).unwrap();
        cleanup.join().unwrap();
        assert!(
            rendered.is_ok(),
            "the control caller must not wait for scanning"
        );
        assert!(
            released.is_ok(),
            "profile cleanup must not join an in-flight scan"
        );
    }

    #[test]
    fn character_depth_accepts_a_completion_published_during_the_control_tick() {
        let mut worker = worker();
        let tick = Instant::now() - Duration::from_millis(1);
        refresh(&mut worker, Arc::from([]), tick);
        let depth = meshes();
        worker.mailbox.result.publish(Completion {
            epoch: worker.epoch,
            meshes: Arc::clone(&depth),
            full_meshes: Arc::clone(&depth),
            observed_at: Instant::now(),
        });
        assert!(Arc::ptr_eq(
            &refresh(&mut worker, Arc::from([]), tick),
            &depth
        ));
        assert!(Arc::ptr_eq(&worker.full_depth(tick), &depth));
    }

    #[test]
    fn character_depth_rejects_expired_or_replaced_geometry() {
        let mut worker = worker();
        let now = Instant::now();
        refresh(&mut worker, Arc::from([]), now);
        worker.mailbox.result.publish(Completion {
            epoch: worker.epoch,
            meshes: meshes(),
            full_meshes: meshes(),
            observed_at: now,
        });
        refresh(&mut worker, Arc::from([]), now);
        assert!(!worker.full_depth(now).is_empty());
        assert!(
            worker
                .full_depth(now + __max_age + Duration::from_millis(1))
                .is_empty()
        );
        refresh(&mut worker, Arc::from([41]), now);
        assert!(worker.full_depth(now).is_empty());
    }

    #[test]
    #[ignore = "requires the verified live Violence District target"]
    fn live_verified_vd_world_depth_probe() {
        let expected_pid: u32 = std::env::var("A7OMIC_LIVE_PID")
            .expect("set A7OMIC_LIVE_PID to the verified target PID")
            .parse()
            .expect("A7OMIC_LIVE_PID must be a u32");
        let expected_name = std::env::var("A7OMIC_LIVE_ACCOUNT")
            .expect("set A7OMIC_LIVE_ACCOUNT to the verified target username");
        let expected_user_id: u64 = std::env::var("A7OMIC_LIVE_USER_ID")
            .expect("set A7OMIC_LIVE_USER_ID to the verified target UserId")
            .parse()
            .expect("A7OMIC_LIVE_USER_ID must be a u64");
        let auth = crate::auth::AuthControl::default();
        let process = TargetProcess::attach(crate::auth_services::AuthService::new(auth))
            .expect("live world depth probe could not attach to the verified target");
        assert_eq!(process.pid, expected_pid, "attached target PID changed");

        let fake: usize = read_value(
            &process,
            process.module_base + offsets::fake_data_model::__pointer,
        )
        .expect("read fake data model");
        let data_model: usize =
            read_value(&process, fake + offsets::fake_data_model::__real_data_model)
                .expect("read data model");
        let place_id: u64 = read_value(&process, data_model + offsets::data_model::__place_id)
            .expect("read place id");
        assert_eq!(
            place_id, 93_978_595_733_734,
            "target left Violence District"
        );

        let data = Instance::new(&process, data_model);
        let workspace = data
            .find_class("Workspace")
            .expect("enumerate data model")
            .expect("find Workspace");
        let mut workspace_children = workspace
            .children()
            .expect("enumerate Workspace")
            .into_iter()
            .map(|child| child.address)
            .collect::<Vec<_>>();
        workspace_children.sort_unstable();
        let players = data
            .find_class("Players")
            .expect("enumerate data model")
            .expect("find Players");
        let local_player: usize =
            read_value(&process, players.address + offsets::player::__local_player)
                .expect("read local player");
        let local = Instance::new(&process, local_player);
        let local_name = local.name().expect("read local username");
        let local_user_id: u64 = read_value(&process, local_player + offsets::player::__user_id)
            .expect("read local UserId");
        assert!(
            local_name.eq_ignore_ascii_case(&expected_name),
            "attached username changed: expected {expected_name}, got {local_name}"
        );
        assert_eq!(
            local_user_id, expected_user_id,
            "attached target UserId changed"
        );
        let local_character = local
            .model()
            .expect("read local character")
            .expect("local character is unavailable");
        let local_root = local_character
            .find_child("HumanoidRootPart")
            .expect("enumerate local character")
            .expect("local root is unavailable");

        let mut roster = Vec::new();
        for player in players.children().expect("enumerate Players") {
            let Some(character) = player.model().expect("read player character") else {
                continue;
            };
            let mut snapshot = PlayerData::default();
            snapshot.key.player_address = player.address;
            snapshot.key.generation = 1;
            snapshot.character_address = character.address;
            roster.push(snapshot);
        }

        let mut visibility = VisibilityCache::default();
        let scan_started = Instant::now();
        let deadline = scan_started + Duration::from_secs(2);
        let mut calls = 0_u64;
        let mut pending_calls = 0_u64;
        let mut non_ready_idle_calls = 0_u64;
        let mut capability = VisibilityCapability::Unsupported;
        let mut generation = 0_u64;
        let mut age_ms = None;
        while Instant::now() < deadline {
            let now = Instant::now();
            let status = visibility.update_world_geometry(
                &process,
                workspace.address,
                local_root.address,
                &roster,
                now,
            );
            let pending = visibility.scan_pending();
            calls += 1;
            pending_calls += pending as u64;
            non_ready_idle_calls +=
                (!pending && status.capability != VisibilityCapability::Ready) as u64;
            capability = status.capability;
            generation = status.generation;
            age_ms = status.age_ms;
            if !pending && capability == VisibilityCapability::Ready {
                break;
            }
            thread::yield_now();
        }

        let scan_elapsed = scan_started.elapsed();
        let published_age_ms = visibility.geometry_published_at().map(|published| {
            Instant::now()
                .saturating_duration_since(published)
                .as_millis()
        });
        let (geometry, geometry_generation) = visibility.exact_geometry();
        let geometry = geometry.to_vec();
        let mut depth: Arc<[DepthMesh]> = Arc::from([]);
        let mut full_depth: Arc<[DepthMesh]> = Arc::from([]);
        let mut scene = ExactSceneCache::world_cache();
        scene.bind_assets(&process);
        if capability == VisibilityCapability::Ready {
            let scene_deadline = Instant::now() + Duration::from_secs(1);
            while Instant::now() < scene_deadline {
                depth = scene.world_depth(&geometry, geometry_generation, Arc::from([]));
                full_depth = scene.full_world_depth();
                thread::sleep(Duration::from_millis(5));
            }
        }
        let asset_stats = scene.stats();
        let depth_triangles = depth
            .iter()
            .map(|mesh| mesh.indices.len() / 3)
            .sum::<usize>();
        let full_triangles = full_depth
            .iter()
            .map(|mesh| mesh.indices.len() / 3)
            .sum::<usize>();

        assert!(process.is_alive(), "target identity changed during probe");
        let current_fake: usize = read_value(
            &process,
            process.module_base + offsets::fake_data_model::__pointer,
        )
        .expect("reread fake data model");
        let current_data_model: usize = read_value(
            &process,
            current_fake + offsets::fake_data_model::__real_data_model,
        )
        .expect("reread data model");
        assert_eq!(current_fake, fake, "fake data model changed during probe");
        assert_eq!(
            current_data_model, data_model,
            "data model changed during probe"
        );
        let current_data = Instance::new(&process, current_data_model);
        let current_workspace = current_data
            .find_class("Workspace")
            .expect("reenumerate data model")
            .expect("Workspace disappeared during probe");
        assert_eq!(
            current_workspace.address, workspace.address,
            "Workspace changed during probe"
        );
        let mut current_workspace_children = current_workspace
            .children()
            .expect("reenumerate Workspace")
            .into_iter()
            .map(|child| child.address)
            .collect::<Vec<_>>();
        current_workspace_children.sort_unstable();
        if current_workspace_children != workspace_children {
            eprintln!(
                "vd world depth probe: Workspace roots changed during probe: before={} after={}",
                workspace_children.len(),
                current_workspace_children.len()
            );
        }
        let current_players = current_data
            .find_class("Players")
            .expect("reenumerate data model")
            .expect("Players disappeared during probe");
        assert_eq!(
            current_players.address, players.address,
            "Players changed during probe"
        );
        let current_local_player: usize = read_value(
            &process,
            current_players.address + offsets::player::__local_player,
        )
        .expect("reread local player");
        assert_eq!(
            current_local_player, local_player,
            "local player changed during probe"
        );
        let current_local = Instance::new(&process, current_local_player);
        assert!(
            current_local
                .name()
                .expect("reread local username")
                .eq_ignore_ascii_case(&local_name),
            "local username changed during probe"
        );
        assert_eq!(
            read_value::<u64>(&process, current_local_player + offsets::player::__user_id,)
                .expect("reread local UserId"),
            local_user_id,
            "local UserId changed during probe"
        );
        let current_character = current_local
            .model()
            .expect("reread local character")
            .expect("local character disappeared during probe");
        assert_eq!(
            current_character.address, local_character.address,
            "local character changed during probe"
        );
        let current_root = current_character
            .find_child("HumanoidRootPart")
            .expect("reenumerate local character")
            .expect("local root disappeared during probe");
        assert_eq!(
            current_root.address, local_root.address,
            "local root changed during probe"
        );
        assert_eq!(
            current_root
                .parent()
                .expect("reread local root parent")
                .expect("local root was detached")
                .address,
            current_character.address,
            "local root parent changed during probe"
        );
        assert!(process.is_alive(), "target identity changed after probe");

        eprintln!(
            "vd world depth probe: pid={} account={} user_id={} place_id={} roster={} capability={:?} status_generation={} geometry_generation={} geometry_parts={} scan_pending={} calls={} pending_calls={} non_ready_idle_calls={} scan_elapsed_ms={} status_age_ms={:?} published_age_ms={:?} depth_meshes={} depth_triangles={} full_meshes={} full_triangles={} asset_pending={} asset_ready={} asset_failed={} asset_scan={} asset_error={:?}",
            process.pid,
            local_name,
            local_user_id,
            place_id,
            roster.len(),
            capability,
            generation,
            geometry_generation,
            geometry.len(),
            visibility.scan_pending(),
            calls,
            pending_calls,
            non_ready_idle_calls,
            scan_elapsed.as_millis(),
            age_ms,
            published_age_ms,
            depth.len(),
            depth_triangles,
            full_depth.len(),
            full_triangles,
            asset_stats.pending,
            asset_stats.assets,
            asset_stats.failed,
            asset_stats.scan_status,
            asset_stats.asset_error,
        );

        assert_eq!(
            capability,
            VisibilityCapability::Ready,
            "full world scan did not publish within two seconds"
        );
    }

    #[test]
    #[ignore = "requires the verified live Violence District target"]
    fn live_verified_vd_world_depth_scope_probe() {
        use crate::runtime::session::EngineSession;
        use crate::settings::AppSettings;

        let expected_pid: u32 = std::env::var("A7OMIC_LIVE_PID")
            .expect("set A7OMIC_LIVE_PID to the verified target PID")
            .parse()
            .expect("A7OMIC_LIVE_PID must be a u32");
        let expected_name = std::env::var("A7OMIC_LIVE_ACCOUNT")
            .expect("set A7OMIC_LIVE_ACCOUNT to the verified target username");
        let expected_user_id: u64 = std::env::var("A7OMIC_LIVE_USER_ID")
            .expect("set A7OMIC_LIVE_USER_ID to the verified target UserId")
            .parse()
            .expect("A7OMIC_LIVE_USER_ID must be a u64");
        let auth = crate::auth::AuthControl::default();
        let mut session = EngineSession::attach(crate::auth_services::AuthService::new(auth))
            .expect("live scope probe could not attach to the verified target");
        assert_eq!(
            session.process.pid, expected_pid,
            "attached target PID changed"
        );
        let local = Instance::new(&session.process, session.addresses.local_player);
        assert!(
            local
                .name()
                .expect("read local username")
                .eq_ignore_ascii_case(&expected_name),
            "attached username changed"
        );
        assert_eq!(
            read_value::<u64>(
                &session.process,
                session.addresses.local_player + offsets::player::__user_id,
            )
            .expect("read local UserId"),
            expected_user_id,
            "attached target UserId changed"
        );

        let settings = AppSettings::default();
        let mut game = crate::games::registry::create(crate::state::GameProfile::ViolenceDistrict)
            .expect("create Violence District runtime");
        let process = session
            .process
            .try_clone_reader()
            .expect("clone verified target reader");
        let workspace = session.addresses.workspace;
        let mut previous: Option<Arc<[PlayerData]>> = None;
        let mut ignored: Arc<[usize]> = Arc::from([]);
        let mut epochs = Vec::new();
        let mut depths = Vec::new();
        let mut changes = Vec::new();
        for sample in 0..24 {
            session.request_player_scan(&settings, None, None);
            let deadline = Instant::now() + Duration::from_secs(1);
            let snapshot = loop {
                if let Some(snapshot) = session
                    .poll_player_scan()
                    .expect("poll production roster scan")
                {
                    break snapshot;
                }
                assert!(
                    Instant::now() < deadline,
                    "production roster scan timed out"
                );
                thread::sleep(Duration::from_millis(5));
            };
            let roster_changed = previous
                .as_ref()
                .is_some_and(|previous| !same_roster(previous, &snapshot.players));
            game.player_roster_committed(&settings, &snapshot)
                .expect("commit production roster to Violence District runtime");
            let mut changed_players = Vec::new();
            if let Some(previous) = previous.as_ref() {
                for player in previous.iter() {
                    let Some(current) = snapshot
                        .players
                        .iter()
                        .find(|current| current.key == player.key)
                    else {
                        changed_players.push(format!("{}:removed", player.name));
                        continue;
                    };
                    if current.character_address != player.character_address {
                        changed_players.push(format!("{}:character", player.name));
                    } else if current.part_addresses != player.part_addresses {
                        let removed = player
                            .part_addresses
                            .iter()
                            .filter(|(name, address)| {
                                current.part_addresses.get(*name) != Some(*address)
                            })
                            .map(|(name, _)| name.as_str())
                            .collect::<Vec<_>>();
                        let added = current
                            .part_addresses
                            .iter()
                            .filter(|(name, address)| {
                                player.part_addresses.get(*name) != Some(*address)
                            })
                            .map(|(name, _)| name.as_str())
                            .collect::<Vec<_>>();
                        changed_players.push(format!(
                            "{}:parts:{}->{}:-{:?}:+{:?}",
                            player.name,
                            player.part_addresses.len(),
                            current.part_addresses.len(),
                            removed,
                            added,
                        ));
                    }
                }
                for current in snapshot.players.iter() {
                    if !previous.iter().any(|player| player.key == current.key) {
                        changed_players.push(format!("{}:added", current.name));
                    }
                }
            }
            if let Some(observation) = game
                .observe_world(&mut session, Instant::now())
                .expect("poll production Violence District world observer")
            {
                let mut current = observation
                    .entities
                    .iter()
                    .flat_map(|entity| {
                        if entity.occlusion_parts.is_empty() {
                            entity
                                .geometry
                                .iter()
                                .map(|part| part.address)
                                .collect::<Vec<_>>()
                        } else {
                            entity.occlusion_parts.clone()
                        }
                    })
                    .filter(|address| *address != 0)
                    .collect::<Vec<_>>();
                current.sort_unstable();
                current.dedup();
                if current.as_slice() != ignored.as_ref() {
                    let removed = ignored
                        .iter()
                        .filter(|address| current.binary_search(address).is_err())
                        .copied()
                        .collect::<Vec<_>>();
                    let added = current
                        .iter()
                        .filter(|address| ignored.binary_search(address).is_err())
                        .copied()
                        .collect::<Vec<_>>();
                    changes.push(format!(
                        "sample={sample} ignored={}->{} removed={removed:x?} added={added:x?}",
                        ignored.len(),
                        current.len(),
                    ));
                    ignored = Arc::from(current);
                }
            }
            let depth = crate::games::universal::engine::refresh_world_depth(
                &mut session.universal,
                &process,
                workspace,
                session.local_root_address,
                Arc::clone(&snapshot.players),
                Arc::clone(&ignored),
                Instant::now(),
            )
            .expect("refresh production world depth");
            let worker = session.universal.world_depth.as_ref().unwrap();
            epochs.push(worker.epoch);
            depths.push(depth.len());
            if roster_changed || !changed_players.is_empty() {
                changes.push(format!("sample={sample} changes={changed_players:?}"));
            }
            previous = Some(snapshot.players);
            thread::sleep(Duration::from_millis(55));
        }

        eprintln!(
            "vd world depth scope probe: pid={} account={} user_id={} epochs={:?} depths={:?} latest={:?} changes={:?}",
            session.process.pid,
            expected_name,
            expected_user_id,
            epochs,
            depths,
            session
                .universal
                .world_depth
                .as_ref()
                .unwrap()
                .latest
                .as_ref()
                .map(|latest| (
                    latest.meshes.len(),
                    latest.full_meshes.len(),
                    latest.observed_at.elapsed().as_millis(),
                )),
            changes,
        );
        assert!(
            session.process.is_alive(),
            "target identity changed during scope probe"
        );
    }
}
