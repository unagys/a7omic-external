#![allow(non_upper_case_globals)]

use super::*;

mod fury;
mod player;
mod signals;
pub(super) use fury::{fury_counter_candidate, fury_counter_progressed};
pub(crate) use fury::parse_slashes_fury_counter;

impl ReadCache {
    pub(crate) fn reset(&mut self) {

        self.workspace = 0;
        self.balls_folder = None;
        self.balls_resolved_at = None;
        self.alive_folder = None;
        self.runtime_folder = CachedChild::default();
        self.tornado = CachedChild::default();
        self.phantom = PhantomCache::default();
        self.ball = None;
        self.ball_candidates.clear();
        self.ball_markers.clear();
        self.ball_catalog_revision = 0;
        if let Some(reader) = &self.parry_reader {
            reader.set_balls(None);
        }
        self.player = None;
        self.last_ball_scan = None;
        self.last_player_scan = None;
        self.clear_slashes_fury_counter();
        self.signals = None;
        self.aerodynamic = AerodynamicState::default();

    }

    pub(crate) fn read_balls(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        now: Instant,
    ) -> Result<Vec<BallState>, String> {

        if workspace == 0 {

            self.reset();
            return Ok(Vec::new());

        }
        if self.workspace != workspace {

            self.reset();
            self.workspace = workspace;

        }
        if self.balls_folder.is_some_and(|folder| {
            !read_value::<usize>(process, folder + offsets::instance::parent()).is_ok_and(|parent| parent == workspace)
        }) {

            self.balls_folder = None;
            self.balls_resolved_at = None;
            self.ball = None;
            self.ball_candidates.clear();
            self.ball_markers.clear();
            self.ball_catalog_revision = 0;

        }
        #[cfg(test)]
        if self.parry_reader.is_none() && self.balls_folder.is_none() {

            if self.balls_resolved_at.is_some_and(|last| now.saturating_duration_since(last) < cache_validation) {
                return Ok(Vec::new());
            }
            self.balls_resolved_at = Some(now);
            let Some(folder) =
                Instance::new(process, workspace).find_child("Balls").map_err(|error| error.to_string())?
            else {
                return Ok(Vec::new());
            };
            self.balls_folder = Some(folder.address);

        }
        if let Some(ball) = &self.ball {
            self.ball_candidates.insert(ball.address, ball.clone());
        }
        if let Some(reader) = &self.parry_reader {

            let scope = (workspace, self.balls_folder.unwrap_or_default());
            reader.set_balls(Some(scope));
            if let Some(player) = &self.player {
                reader.request(player.model);
            }
            if let Some((revision, folder, catalog)) = reader.poll_balls(scope)
                && revision != self.ball_catalog_revision
            {

                self.ball_catalog_revision = revision;
                if folder != 0
                    && read_value::<usize>(process, folder + offsets::instance::parent())
                        .is_ok_and(|parent| parent == workspace)
                {
                    self.balls_folder = Some(folder);
                }
                self.ball_candidates.retain(|address, cached| {
                    catalog.iter().any(|ball| ball.address == *address && ball.primitive == cached.primitive)
                });
                for ball in catalog.iter() {
                    self.ball_candidates
                        .entry(ball.address)
                        .and_modify(|cached| {

                            cached.linear_velocity = ball.linear_velocity;
                            cached.linear_velocity_scanned_at = ball.linear_velocity_scanned_at;

                        })
                        .or_insert_with(|| ball.clone());
                }

            }

        }
        #[cfg(test)]
        if self.parry_reader.is_none()
            && self.ball_candidates.is_empty()
            && self.last_ball_scan.is_none_or(|last| now.saturating_duration_since(last) >= other_target_scan)
        {

            let Some(folder) = self.balls_folder else {
                return Ok(Vec::new());
            };
            let children = Instance::new(process, folder).children_complete(16).map_err(|error| error.to_string())?;
            self.last_ball_scan = Some(now);
            scan_ball_children(process, folder, children, None, now, &mut self.ball_candidates, &mut self.ball_markers);

        }
        let mut balls = Vec::with_capacity(self.ball_candidates.len());
        self.ball_candidates.retain(|_, cached| {
            if let Some(ball) = read_cached_ball(process, cached, now).ok().flatten() {

                balls.push(ball);
                true

            } else {
                false
            }
        });
        balls.sort_unstable_by_key(|ball| ball.address);
        Ok(balls)

    }

    pub(crate) fn select_ball(&mut self, address: usize) {

        self.ball = self.ball_candidates.get(&address).cloned();

    }

    pub(crate) fn selected_ball_current(&self, process: &dyn ProcessIo, workspace: usize) -> bool {

        self.workspace == workspace
            && self.ball.as_ref().is_some_and(|ball| {
                self.balls_folder == Some(ball.folder)
                    && read_value::<usize>(process, ball.folder + offsets::instance::parent())
                        .is_ok_and(|parent| parent == workspace)
            })

    }

    pub(crate) fn read_selected_ball(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        now: Instant,
    ) -> Result<Option<BallState>, String> {

        if !self.selected_ball_current(process, workspace) {
            return Ok(None);
        }
        let ball = self.ball.as_mut().map(|cached| read_cached_ball(process, cached, now)).transpose()?.flatten();
        Ok(ball.filter(|_| self.selected_ball_current(process, workspace)))

    }

    #[cfg(test)]
    pub(crate) fn read_ball(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_name: Option<&str>,
        now: Instant,
    ) -> Result<Option<BallState>, String> {

        if workspace == 0 {

            self.reset();
            return Ok(None);

        }
        if self.workspace != workspace {

            self.reset();
            self.workspace = workspace;

        }
        if self.balls_folder.is_some_and(|address| {
            !Instance::new(process, address)
                .parent()
                .ok()
                .flatten()
                .is_some_and(|parent| parent.address == workspace)
        }) {

            self.balls_folder = None;
            self.balls_resolved_at = None;
            self.ball = None;
            self.ball_candidates.clear();
            self.ball_markers.clear();
            self.last_ball_scan = None;

        }
        let folder = match self.balls_folder {

            Some(address) => address,
            None => {

                if self.balls_resolved_at.is_some_and(|checked| {
                    now.saturating_duration_since(checked) < cache_validation
                }) {
                    return Ok(None);
                }
                self.balls_resolved_at = Some(now);
                let workspace = Instance::new(process, workspace);
                let Some(folder) = workspace
                    .find_child("Balls")
                    .map_err(|error| error.to_string())?
                else {
                    return Ok(None);
                };
                self.balls_folder = Some(folder.address);
                folder.address

            }

        };

        let had_ball = self.ball.is_some();
        let mut current = self.ball.as_mut().and_then(|cached| read_cached_ball(process, cached, now).ok().flatten());
        if current.is_none() {
            self.ball = None;
        }
        let other_target = current
            .as_ref()
            .is_some_and(|ball| {
            local_name.is_some_and(|name| !ball.target.is_empty() && ball.target != name)
        });
        let scan_due = self.last_ball_scan.is_none_or(|last| now.saturating_duration_since(last) >= other_target_scan);
        let should_scan = (had_ball && current.is_none()) || (scan_due && (self.ball.is_none() || other_target));
        if should_scan {

            let children = Instance::new(process, folder).children().map_err(|error| error.to_string())?;
            self.last_ball_scan = Some(now);
            if current.as_ref().is_some_and(|ball| children.len() == 1 && children[0].address == ball.address) {
                return Ok(current);
            }
            self.ball = scan_ball_children(
                process,
                folder,
                children,
                local_name,
                now,
                &mut self.ball_candidates,
                &mut self.ball_markers,
            );
            current = self.ball.as_mut().and_then(|cached| read_cached_ball(process, cached, now).ok().flatten());

        }
        Ok(current)

    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FuryCounterCandidate {
    pub(super) value: u8,
    pub(super) score: u16,
    pub(super) strong_context: bool,
    pub(super) decisive: bool,
}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/bladeball/auto_parry/reader/cache/inline_scan_tests.rs"]
mod scan_tests;
