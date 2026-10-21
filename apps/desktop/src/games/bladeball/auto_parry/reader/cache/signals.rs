use super::*;

impl ReadCache {
    pub(crate) fn read_signals(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        model: usize,
        ball: usize,
        activity: FeatureActivity,
        now: Instant,
    ) -> SpecialSignals {

        if let Some(cached) = self.signals
            && cached.workspace == workspace
            && cached.model == model
            && cached.ball == ball
            && cached.aerodynamic_enabled == activity.aerodynamic_slash_detection
            && cached.singularity_enabled == activity.singularity_detection
            && cached.phantom_enabled == activity.anti_phantom
            && cached.pulse_enabled == activity.pulse_detection
            && cached.pulse_model == activity.pulse_model
            && now.checked_duration_since(cached.scanned_at).is_some_and(|elapsed| elapsed < signal_scan)
        {
            return cached.signals;
        }

        let runtime = (activity.aerodynamic_slash_detection || activity.anti_phantom)
            .then(|| {
                self.runtime_folder
                    .resolve(process, workspace, "Runtime", now)
            })
            .flatten();
        let tornado = activity
            .aerodynamic_slash_detection
            .then(|| {
                self.tornado
                    .resolve(process, runtime.map_or(0, |runtime| runtime.address), "Tornado", now)
                    .map(|instance| instance.address)
            })
            .flatten();
        let signals = SpecialSignals {
            singularity: activity.singularity_detection && singularity_active(process, model),
            aerodynamic_slash: self.aerodynamic.update(
                process,
                ball,
                tornado,
                activity.aerodynamic_slash_detection,
                now,
            ),
            phantom: activity.anti_phantom && phantom_active(process, runtime, &mut self.phantom, now),
            pulse: activity.pulse_detection
                && activity.pulse_model.is_some_and(|model| {

                    let character = Instance::new(process, model);
                    model_alive_parent(character).is_some_and(|alive| {
                        Instance::new(process, alive)
                            .parent()
                            .ok()
                            .flatten()
                            .is_some_and(|parent| parent.address == workspace)
                    }) && character.find_child("Pulsed").ok().flatten().is_some()

                }),
            ..Default::default()
        };
        self.signals = Some(SignalCache {
            workspace,
            model,
            ball,
            aerodynamic_enabled: activity.aerodynamic_slash_detection,
            singularity_enabled: activity.singularity_detection,
            phantom_enabled: activity.anti_phantom,
            pulse_enabled: activity.pulse_detection,
            pulse_model: activity.pulse_model,
            scanned_at: now,
            signals,
        });
        signals

    }
}
