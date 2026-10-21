use super::*;

impl Detection {
    pub(in crate::games::bladeball::assist) fn clear(&mut self, state: &mut AssistState) {

        *self = Self::default();
        state.dribblers.clear();
        state.detection_at_ms = 0;
        state.singularity_flash_at_ms = None;
        state.singularity_parry = "idle".into();

    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::games::bladeball::assist) fn observe(
        &mut self,
        worker: Option<&mut SignalWorker>,
        local: Scope,
        workspace: usize,
        alive: usize,
        players: Arc<[PlayerSnapshot]>,
        ball: &BallTelemetryDto,
        settings: &AssistSettings,
        state: &mut AssistState,
        now: Instant,
    ) -> bool {

        let scope = RequestScope {
            local,
            workspace,
            alive,
            singularity: settings.singularity_detection,
            dribble: settings.dribble_detection,
            response: settings.singularity_response,
        };
        if self.scope != Some(scope) {

            self.clear(state);
            self.scope = Some(scope);

        }
        if !settings.singularity_detection && !settings.dribble_detection {
            return false;
        }
        let sample = worker.and_then(|worker| worker.request(scope, players, now));
        let Some(sample) = sample else {

            self.release = None;
            state.dribblers.clear();
            state.singularity_parry = "signal_unknown".into();
            return false;

        };
        self.apply(&sample, ball, settings, state)

    }

    pub(super) fn apply(
        &mut self,
        sample: &Sample,
        ball: &BallTelemetryDto,
        settings: &AssistSettings,
        state: &mut AssistState,
    ) -> bool {

        state.dribblers = if settings.dribble_detection {
            sample
                .casts
                .iter()
                .filter(|cast| cast.ability.as_deref() == Some("Dribble"))
                .map(|cast| cast.player)
                .collect()
        } else {
            Vec::new()
        };
        state.detection_at_ms = sample.unix_ms;
        self.sampled_at_ms = sample.unix_ms;
        let mut warning = false;
        self.active.retain(|player| !sample.casts.iter().any(|cast| {
            cast.player.player_address == player.player_address && cast.player != *player
        }));
        for cast in &sample.casts {

            if !settings.singularity_detection {
                break;
            }
            if cast.ability.as_deref() == Some("Singularity") && !self.active.contains(&cast.player) {

                if self.active.len() == 128 {
                    self.active.remove(0);
                }
                self.active.push(cast.player);
                warning = true;
                if settings.singularity_response == SingularityResponse::WhiteFlash {
                    state.singularity_flash_at_ms = Some(crate::shared::time::unix_ms());
                }

            } else if (cast.ability_missing || cast.ability.as_deref().is_some_and(|ability| ability != "Singularity"))
                && cast.orbit == Some(false)
                && cast.locked == Some(false)
            {
                self.active.retain(|player| *player != cast.player);
            }

        }
        if !settings.singularity_detection || settings.singularity_response != SingularityResponse::AutoParry {

            self.release = None;
            return warning;

        }
        let now_ms = crate::shared::time::unix_ms();
        let valid_ball = ball.local_alive
            && ball.real_ball
            && ball.snapshot_consistent
            && ball.observation_age_ms.is_some_and(|age| age.is_finite() && (0.0..=50.0).contains(&age));
        let held: Vec<_> = sample
            .casts
            .iter()
            .filter(|cast| {
                cast.ability.as_deref() == Some("Singularity") || cast.orbit == Some(true) || cast.locked == Some(true)
            })
            .collect();
        if !valid_ball || held.len() > 1 {

            self.release = None;
            state.singularity_parry = "context_unknown".into();
            return warning;

        }
        if let Some(release) = &mut self.release {

            let cast = sample.casts.iter().find(|cast| cast.player == release.caster);
            let known = cast.is_some_and(|cast| (cast.ability.is_some() || cast.ability_missing)
                && cast.orbit.is_some() && cast.locked.is_some()
                && cast.ability.as_deref().is_none_or(|ability| ability.is_empty() || ability == "Singularity"));
            let target_valid = ball.local_target || ball.target.as_deref() == Some(release.name.as_str());
            if !known
                || ball.ball_id.as_deref() != Some(release.ball.as_str())
                || !target_valid
                || now_ms.saturating_sub(release.updated_at_ms) > 10_000
                || release.pass.is_some_and(|pass| !ball.local_target || ball.pass_generation != pass)
            {

                self.release = None;
                state.singularity_parry = "context_changed".into();

            } else if let Some(cast) = cast {

                if !release.released {
                    if (cast.ability_missing || cast.ability.as_deref() == Some(""))
                        && cast.orbit == Some(false)
                        && cast.locked == Some(false)
                    {
                        release.released = true;
                    } else {
                        release.updated_at_ms = now_ms;
                    }
                }
                if release.released && ball.local_target {

                    release.pass.get_or_insert(ball.pass_generation);
                    state.singularity_parry = "incoming".into();

                }

            }

        } else if let [cast] = held.as_slice()
            && cast.ability.as_deref() == Some("Singularity")
            && cast.orbit == Some(true)
            && !ball.local_target
            && ball.target.as_deref() == Some(cast.name.as_str())
            && let Some(id) = &ball.ball_id
        {

            self.release = Some(Release {
                caster: cast.player,
                name: cast.name.clone(),
                ball: id.clone(),
                released: false,
                pass: None,
                updated_at_ms: now_ms,
            });
            state.singularity_parry = "orbit".into();

        }
        warning

    }

    pub(in crate::games::bladeball::assist) fn parry(&self, ball: &BallTelemetryDto, now_ms: u64) -> bool {

        self.release.as_ref().is_some_and(|release| {
            release.released
                && release.pass == Some(ball.pass_generation)
                && ball.ball_id.as_deref() == Some(release.ball.as_str())
                && now_ms.saturating_sub(self.sampled_at_ms) <= 50
        }) && ball.local_alive
            && ball.local_target
            && ball.real_ball
            && ball.snapshot_consistent
            && !ball.predictive_return
            && !ball.curve_rejected
            && ball.curve_hold != Some(true)
            && ball.physical_turn_hold != Some(true)
            && ball.timing_candidate == Some(true)
            && ball.block_cooldown_known
            && !ball.block_cooldown_active
            && ball.block_input_active == Some(false)
            && ball.observation_age_ms.is_some_and(|age| age.is_finite() && (0.0..=50.0).contains(&age))
            && ball.closing_speed.is_some_and(|speed| speed.is_finite() && speed > 5.0)
            && ball.conservative_tti_ms.zip(ball.preferred_lead_ms).is_some_and(|(tti, lead)| {
                tti.is_finite() && tti >= 0.0 && lead.is_finite() && lead >= 0.0 && tti <= lead
            })

    }

    pub(in crate::games::bladeball::assist) fn consume(&mut self) {

        self.release = None;

    }
}
