use super::*;

impl ParryReader {
    pub(crate) fn spawn(process: Box<dyn ProcessIo>) -> Result<Self, String> {

        let mailbox = Arc::new(Mailbox::default());
        let shared = mailbox.clone();
        let thread = thread::Builder::new()
            .name("bladeball-parry-ack".into())
            .spawn(move || {

                let mut previous = None;
                let mut parrying = Attribute::default();
                let mut humanoid: Option<usize> = None;
                let mut humanoid_retry = None;
                let mut target = TargetCollider::default();
                let mut frozen = Frozen::default();
                let mut telekinesis = Telekinesis::default();
                let mut effects = Effects::default();
                let mut balls = balls::BallCatalog::default();
                let mut fracture = fracture::FractureReader::default();
                loop {

                    let request = {

                        let mut state = shared.state.lock();
                        while state.request.is_none() && !state.stopped {
                            shared.ready.wait(&mut state);
                        }
                        if state.stopped {
                            break;
                        }
                        state.request.take().unwrap()

                    };
                    let scope = (request.model, request.generation);
                    if previous != Some(scope) {

                        parrying = Attribute::default();
                        humanoid = None;
                        humanoid_retry = None;
                        previous = Some(scope);

                    }
                    let started = Instant::now();
                    let model = Instance::new(process.as_ref(), request.model);
                    if humanoid.is_some_and(|address| {
                        Instance::new(process.as_ref(), address)
                            .parent()
                            .ok()
                            .flatten()
                            .is_none_or(|parent| parent.address != request.model)
                    }) {

                        humanoid = None;
                        humanoid_retry = None;

                    }
                    if humanoid.is_none() && humanoid_retry.is_none_or(|retry| started >= retry) {

                        humanoid = model.find_class("Humanoid").ok().flatten().map(|value| value.address);
                        humanoid_retry = Some(started + missing_retry);

                    }
                    let active = parrying
                        .address(model, "Parrying", started)
                        .and_then(|address| address.checked_add(attribute_value))
                        .and_then(|address| read_value::<u8>(process.as_ref(), address).ok())
                        .filter(|value| *value <= 1)
                        .map(|value| value != 0);
                    let sample = ParrySample {
                        model: request.model,
                        started,
                        observed: Instant::now(),
                        parrying: active,
                    };
                    let fracture_sample = fracture.read(
                        process.as_ref(),
                        request.fracture_scope,
                        scope,
                        request.fracture_generation,
                        started,
                    );
                    let target_shape = target.read(process.as_ref(), request.target_model, request.target_generation);
                    let frozen_active = frozen.read(process.as_ref(), request.frozen_scope, request.frozen_generation);
                    let caster = telekinesis.read(
                        process.as_ref(),
                        request.casters.as_ref(),
                        request.caster_generation,
                        request.local_caster.as_deref(),
                    );
                    let (bounty, martyrdom) = effects.read(
                        process.as_ref(),
                        request.effects,
                        request.effect_generation,
                        request.local_caster.as_deref(),
                    );
                    let catalog =
                        balls.read(process.as_ref(), request.ball_scope, request.ball_generation, Instant::now());
                    let ball_signals = request.ball_signals.map(|signals| {
                        balls.signals(process.as_ref(), Some(signals), request.model, request.local_caster.as_deref())
                    });
                    let mut state = shared.state.lock();
                    if !state.stopped
                        && state.ball_scope == request.ball_scope
                        && state.ball_generation == request.ball_generation
                        && let Some(catalog) = catalog
                    {

                        state.balls = Some(catalog);
                        state.ball_revision = state.ball_revision.wrapping_add(1).max(1);

                    }
                    if !state.stopped
                        && state.ball_scope == request.ball_scope
                        && state.ball_generation == request.ball_generation
                        && state.ball_signals == request.ball_signals
                        && state.model == request.model
                        && state.generation == request.generation
                    {
                        if let Some(ball_signals) = ball_signals {
                            state.ball_signal_sample = ball_signals;
                        }
                    }
                    if !state.stopped
                        && state.effects == request.effects
                        && state.effect_generation == request.effect_generation
                    {
                        state.effect_sample = Some((Instant::now(), bounty, martyrdom));
                    }
                    if !state.stopped && state.caster_generation == request.caster_generation {
                        state.telekinesis = caster.map(|(key, model)| (Instant::now(), key, model));
                    }
                    if !state.stopped
                        && state.frozen_scope == request.frozen_scope
                        && state.frozen_generation == request.frozen_generation
                    {
                        state.frozen = Some((Instant::now(), frozen_active));
                    }
                    if !state.stopped
                        && state.target_model == request.target_model
                        && state.target_generation == request.target_generation
                    {
                        state.target_shape = target_shape;
                    }
                    if !state.stopped && state.model == request.model && state.generation == request.generation {

                        state.sample = Some(sample);
                        state.humanoid = humanoid;
                        if state.fracture_scope == request.fracture_scope
                            && state.fracture_generation == request.fracture_generation
                        {
                            state.fracture_sample = fracture_sample;
                        }

                    }

                }

            })
            .map_err(|error| format!("parry reader could not start: {error}"))?;
        Ok(Self { mailbox, thread: Some(thread) })

    }

    pub(crate) fn request(&self, model: usize) {

        if model == 0 {
            return;
        }
        let Some(mut state) = self.mailbox.state.try_lock() else {
            return;
        };
        if state.stopped {
            return;
        }
        if state.model != model {

            state.model = model;
            state.generation = state.generation.wrapping_add(1);
            state.sample = None;
            state.fracture_sample = None;
            state.humanoid = None;
            state.ball_signal_sample = Arc::from([]);

        }
        state.request = Some(Request {
            model,
            generation: state.generation,
            fracture_scope: state.fracture_scope,
            fracture_generation: state.fracture_generation,
            target_model: state.target_model,
            target_generation: state.target_generation,
            frozen_scope: state.frozen_scope,
            frozen_generation: state.frozen_generation,
            casters: state.casters.clone(),
            caster_generation: state.caster_generation,
            local_caster: state.local_caster.clone(),
            effects: state.effects,
            effect_generation: state.effect_generation,
            ball_scope: state.ball_scope,
            ball_generation: state.ball_generation,
            ball_signals: state.ball_signals,
        });
        self.mailbox.ready.notify_one();

    }

    pub(crate) fn poll(&self, model: usize, now: Instant) -> Option<ParrySample> {

        if model == 0 {
            return None;
        }
        let state = self.mailbox.state.try_lock()?;
        let sample = state.sample?;
        (!state.stopped
            && state.model == model
            && sample.model == model
            && now.saturating_duration_since(sample.observed) <= sample_max_age)
            .then_some(sample)

    }

    pub(crate) fn set_frozen(&self, scope: Option<(usize, usize, usize, usize)>) {

        let Some(mut state) = self.mailbox.state.try_lock() else {
            return;
        };
        if state.frozen_scope != scope {

            state.frozen_scope = scope;
            state.frozen_generation = state.frozen_generation.wrapping_add(1);
            state.frozen = None;

        }

    }

    pub(crate) fn poll_frozen(&self, scope: (usize, usize, usize, usize), now: Instant) -> bool {

        let Some(state) = self.mailbox.state.try_lock() else {
            return false;
        };
        !state.stopped
            && state.frozen_scope == Some(scope)
            && state.frozen.is_some_and(|(observed, active)| {
                active && now.checked_duration_since(observed).is_some_and(|age| age <= sample_max_age)
            })

    }

    pub(crate) fn set_casters(&self, workspace: usize, alive: Option<usize>, players: Option<&Arc<[PlayerSnapshot]>>) {

        let Some(mut state) = self.mailbox.state.try_lock() else {
            return;
        };
        let scope = alive.zip(players).map(|(alive, _)| (workspace, alive));
        if state.casters.as_ref().map(|(workspace, alive, _)| (*workspace, *alive)) != scope {

            state.telekinesis = None;
            state.caster_generation = state.caster_generation.wrapping_add(1);

        }
        state.casters = alive.zip(players).map(|(alive, players)| (workspace, alive, players.clone()));

    }

    pub(crate) fn poll_telekinesis(&self, workspace: usize, now: Instant) -> bool {

        let Some(state) = self.mailbox.state.try_lock() else {
            return false;
        };
        let Some((observed, key, model)) = state.telekinesis else {
            return false;
        };
        !state.stopped
            && now.checked_duration_since(observed).is_some_and(|age| age <= sample_max_age)
            && state.casters.as_ref().is_some_and(|(root, _, players)| {
                *root == workspace
                    && players.iter().chain(state.local_caster.as_deref()).any(|player| {
                        player.key == key && player.character_address == model && caster_current(player, unix_ms())
                    })
            })

    }

    pub(crate) fn set_local_caster(&self, player: Option<Arc<PlayerSnapshot>>) {

        if let Some(mut state) = self.mailbox.state.try_lock() {
            state.local_caster = player;
        }

    }

    pub(crate) fn set_effects(&self, request: Option<EffectRequest>) {

        if let Some(mut state) = self.mailbox.state.try_lock()
            && state.effects != request
        {

            state.effects = request;
            state.effect_generation = state.effect_generation.wrapping_add(1);
            state.effect_sample = None;

        }

    }

    pub(crate) fn poll_effects(&self, request: EffectRequest, now: Instant) -> (bool, bool) {

        let Some(state) = self.mailbox.state.try_lock() else {
            return (false, false);
        };
        let Some((observed, bounty, martyrdom)) = state.effect_sample else {
            return (false, false);
        };
        if !state.stopped
            && state.effects == Some(request)
            && now.checked_duration_since(observed).is_some_and(|age| age <= sample_max_age)
        {
            (request.bounty && bounty, request.martyrdom && martyrdom)
        } else {
            (false, false)
        }

    }

    pub(crate) fn humanoid(&self, model: usize) -> Option<usize> {

        let state = self.mailbox.state.try_lock()?;
        (!state.stopped && model != 0 && state.model == model).then_some(state.humanoid).flatten()

    }

    pub(crate) fn set_target(&self, model: usize, identity_changed: bool) {

        let Some(mut state) = self.mailbox.state.try_lock() else {
            return;
        };
        if state.target_model != model || identity_changed {

            state.target_model = model;
            state.target_generation = state.target_generation.wrapping_add(1);
            state.target_shape = None;

        }

    }

    pub(crate) fn poll_target(&self, model: usize, now: Instant) -> Option<TargetShape> {

        let state = self.mailbox.state.try_lock()?;
        let shape = state.target_shape?;
        (!state.stopped
            && model != 0
            && state.target_model == model
            && shape.model == model
            && now.checked_duration_since(shape.observed).is_some_and(|age| age <= sample_max_age))
        .then_some(shape)

    }

    #[cfg(test)]
    pub(crate) fn with_target(shape: TargetShape) -> Self {

        Self {
            mailbox: Arc::new(Mailbox {
                state: Mutex::new(State {
                    target_model: shape.model,
                    target_shape: Some(shape),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            thread: None,
        }

    }
}
impl Drop for ParryReader {
    fn drop(&mut self) {

        {

            let mut state = self.mailbox.state.lock();
            state.stopped = true;
            state.request = None;
            state.sample = None;

        }
        self.mailbox.ready.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }

    }
}
