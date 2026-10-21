use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FractureScope {
    pub(crate) player: usize,
    pub(crate) gui: usize,
    pub(crate) hotbar: usize,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FractureSample {
    pub(crate) model: usize,
    pub(crate) player: usize,
    pub(crate) label: usize,
    pub(crate) count: u8,
    pub(crate) observed: Instant,
}

#[derive(Default)]
pub(super) struct FractureReader {
    scope: Option<(FractureScope, usize, u64, u64)>,
    path: EffectPath,
}

impl FractureReader {
    pub(super) fn read(
        &mut self,
        process: &dyn ProcessIo,
        gui: Option<FractureScope>,
        model: (usize, u64),
        generation: u64,
        now: Instant,
    ) -> Option<FractureSample> {

        let Some(gui) = gui.filter(|gui| gui.player != 0 && gui.gui != 0 && gui.hotbar != 0 && model.0 != 0) else {

            *self = Self::default();
            return None;

        };
        let scope = (gui, model.0, model.1, generation);
        if self.scope != Some(scope) {

            *self = Self::default();
            self.scope = Some(scope);

        }
        if !self.path.resolve(process, now, || charge_path(process, gui)) {
            return None;
        }
        let label = self.path.links.last()?.address;
        let visible = read_value::<u8>(process, label + offsets::gui_object::visible()).ok()?;
        if visible != 1 {
            return None;
        }
        let text = crate::sdk::read_string(process, label + offsets::gui_object::text()).ok()?;
        let count = text.trim().parse::<u8>().ok()?;
        self.path.links.iter().all(|link| link.attached(process)).then_some(FractureSample {
            model: model.0,
            player: gui.player,
            label,
            count,
            observed: Instant::now(),
        })

    }
}

fn charge_path(process: &dyn ProcessIo, gui: FractureScope) -> Option<Vec<EffectLink>> {

    let mut parent = gui.hotbar;
    let mut links = vec![
        EffectLink { address: gui.gui, parent: gui.player, name: "PlayerGui", class: "PlayerGui" },
        EffectLink { address: gui.hotbar, parent: gui.gui, name: "Hotbar", class: "ScreenGui" },
    ];
    if !links.iter().all(|link| link.attached(process)) {
        return None;
    }
    for (name, class, limit) in [
        ("Ability", "ImageButton", 32),
        ("ready", "ImageLabel", 32),
        ("counts", "TextLabel", 16),
    ] {

        let children = Instance::new(process, parent).children_complete(limit).ok()?;
        let link = effect_child(process, &children, parent, name, class)?;
        parent = link.address;
        links.push(link);

    }
    Some(links)

}

impl ParryReader {
    #[cfg(test)]
    pub(crate) fn with_fracture(sample: FractureSample, scope: FractureScope) -> Self {

        Self {
            mailbox: Arc::new(Mailbox {
                state: Mutex::new(State {
                    model: sample.model,
                    fracture_scope: Some(scope),
                    fracture_sample: Some(sample),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            thread: None,
        }

    }

    pub(crate) fn set_fracture(&self, scope: Option<FractureScope>) {

        if let Some(mut state) = self.mailbox.state.try_lock()
            && state.fracture_scope != scope
        {

            state.fracture_scope = scope;
            state.fracture_generation = state.fracture_generation.wrapping_add(1);
            state.fracture_sample = None;

        }

    }

    pub(crate) fn poll_fracture(&self, model: usize, player: usize, now: Instant) -> Option<FractureSample> {

        let state = self.mailbox.state.try_lock()?;
        let sample = state.fracture_sample?;
        (!state.stopped
            && state.model == model
            && state.fracture_scope.is_some_and(|scope| scope.player == player)
            && sample.model == model
            && sample.player == player
            && now.checked_duration_since(sample.observed).is_some_and(|age| age <= sample_max_age))
        .then_some(sample)

    }
}
