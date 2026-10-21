use super::*;

const ball_limit: usize = 16;

#[derive(Clone, Copy)]
pub(super) struct BallSignals {
    scope: (usize, usize, usize, usize),
    observed: Instant,
    freeze: bool,
    bounty: bool,
    martyrdom: bool,
}

#[derive(Default)]
pub(super) struct BallCatalog {
    scope: Option<((usize, usize), u64)>,
    sampled_at: Option<Instant>,
    discovered_at: Option<Instant>,
    header: Option<(usize, usize, usize)>,
    children: Vec<usize>,
    candidates: std::collections::HashMap<usize, CachedBall>,
    markers: std::collections::HashMap<usize, Option<crate::sdk::AttributeCache>>,
    folder: Option<usize>,
    retry_at: Option<Instant>,
    frozen: std::collections::HashMap<usize, Frozen>,
    effects: std::collections::HashMap<usize, Effects>,
}

impl BallCatalog {
    pub(super) fn read(
        &mut self,
        process: &dyn ProcessIo,
        scope: Option<(usize, usize)>,
        generation: u64,
        now: Instant,
    ) -> Option<(usize, Arc<[CachedBall]>)> {

        let Some(scope) = scope else {

            if self.scope.is_some() {
                *self = Self::default();
            }
            return None;

        };
        if self.scope != Some((scope, generation)) {
            *self = Self { scope: Some((scope, generation)), ..Default::default() };
        }
        if self.sampled_at.is_some_and(|sampled| now.saturating_duration_since(sampled) < other_target_scan) {
            return None;
        }
        self.sampled_at = Some(now);
        let (workspace, hint) = scope;
        if hint != 0 {
            self.folder = Some(hint);
        }
        if self.folder.is_some_and(|folder| {
            !read_value::<usize>(process, folder + offsets::instance::parent()).is_ok_and(|parent| parent == workspace)
        }) {

            self.folder = None;
            self.retry_at = None;
            self.candidates.clear();
            self.markers.clear();
            self.header = None;

        }
        if self.folder.is_none() && self.retry_at.is_none_or(|retry| now >= retry) {

            self.retry_at = Some(now + missing_retry);
            self.folder =
                Instance::new(process, workspace).find_child("Balls").ok().flatten().map(|folder| folder.address);

        }
        let Some(folder) = self.folder else {
            return Some((0, Arc::from([])));
        };
        let attached = || read_value::<usize>(process, folder + offsets::instance::parent()).is_ok_and(|parent| parent == workspace);
        if !attached() {
            return Some((0, Arc::from([])));
        }
        let header_address = read_value::<usize>(process, folder + offsets::instance::children_start()).ok()?;
        let header = if header_address == 0 {
            (0, 0, 0)
        } else {
            (
                header_address,
                read_value::<usize>(process, header_address).ok()?,
                read_value::<usize>(process, header_address + offsets::instance::children_end()).ok()?,
            )
        };
        let stale = self.discovered_at.is_none_or(|last| now.saturating_duration_since(last) >= cache_validation);
        let removed = self.children.iter().any(|address| {
            !read_value::<usize>(process, address + offsets::instance::parent()).is_ok_and(|parent| parent == folder)
        });
        if self.header != Some(header) || stale || removed {

            let children = Instance::new(process, folder).children_complete(ball_limit).ok()?;
            self.children = children.iter().map(|child| child.address).collect();
            self.header = Some(header);
            self.discovered_at = Some(now);

        }
        let children = self.children.iter().map(|address| Instance::new(process, *address)).collect();
        scan_ball_children(process, folder, children, None, now, &mut self.candidates, &mut self.markers);
        attached().then(|| (folder, Arc::from(self.candidates.values().cloned().collect::<Vec<_>>())))

    }

    pub(super) fn signals(
        &mut self,
        process: &dyn ProcessIo,
        enabled: Option<(usize, bool, bool, bool)>,
        model: usize,
        local_caster: Option<&PlayerSnapshot>,
    ) -> Arc<[BallSignals]> {

        let Some((alive, freeze, bounty, martyrdom)) = enabled else {

            self.frozen.clear();
            self.effects.clear();
            return Arc::from([]);

        };
        let Some(((workspace, _), generation)) = self.scope else {
            return Arc::from([]);
        };
        self.frozen.retain(|address, _| freeze && self.candidates.contains_key(address));
        self.effects.retain(|address, _| (bounty || martyrdom) && self.candidates.contains_key(address));
        let mut result = Vec::with_capacity(self.candidates.len());
        for cached in self.candidates.values() {

            let scope = (workspace, cached.folder, cached.address, cached.primitive);
            let freeze =
                freeze && self.frozen.entry(cached.address).or_default().read(process, Some(scope), generation);
            let (bounty, martyrdom) = if alive != 0 && (bounty || martyrdom) {
                self.effects.entry(cached.address).or_default().read(
                    process,
                    Some(EffectRequest {
                        workspace,
                        alive,
                        model,
                        ball: cached.address,
                        folder: cached.folder,
                        primitive: cached.primitive,
                        bounty,
                        martyrdom,
                    }),
                    generation,
                    local_caster,
                )
            } else {
                (false, false)
            };
            result.push(BallSignals { scope, observed: Instant::now(), freeze, bounty, martyrdom });

        }
        Arc::from(result)

    }
}

impl ParryReader {
    pub(crate) fn set_balls(&self, scope: Option<(usize, usize)>) {

        let Some(mut state) = self.mailbox.state.try_lock() else {
            return;
        };
        if state.ball_scope != scope {

            state.ball_scope = scope;
            state.ball_generation = state.ball_generation.wrapping_add(1);
            state.balls = None;
            state.ball_signal_sample = Arc::from([]);

        }

    }

    pub(crate) fn poll_balls(&self, scope: (usize, usize)) -> Option<(u64, usize, Arc<[CachedBall]>)> {

        let state = self.mailbox.state.try_lock()?;
        (!state.stopped && state.ball_scope == Some(scope))
            .then(|| state.balls.clone().map(|(folder, balls)| (state.ball_revision, folder, balls)))
            .flatten()

    }

    pub(crate) fn set_ball_signals(&self, alive: Option<usize>, freeze: bool, bounty: bool, martyrdom: bool) {

        let Some(mut state) = self.mailbox.state.try_lock() else {
            return;
        };
        let signals = (freeze || bounty || martyrdom).then_some((alive.unwrap_or_default(), freeze, bounty, martyrdom));
        if state.ball_signals != signals {

            state.ball_signals = signals;
            state.ball_signal_sample = Arc::from([]);

        }

    }

    pub(crate) fn poll_ball_signals(&self, scope: (usize, usize, usize, usize), now: Instant) -> (bool, bool, bool) {

        let Some(state) = self.mailbox.state.try_lock() else {
            return (false, false, false);
        };
        state
            .ball_signal_sample
            .iter()
            .find(|sample| {
                !state.stopped
                    && sample.scope == scope
                    && now.checked_duration_since(sample.observed).is_some_and(|age| age <= sample_max_age)
            })
            .map_or((false, false, false), |sample| (sample.freeze, sample.bounty, sample.martyrdom))

    }
}
