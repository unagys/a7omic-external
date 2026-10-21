use super::*;
use crate::games::bladeball::target::{rally_target, retain_target, select_target, target_max_age_ms};
use crate::process::WindowBounds;
use crate::services::players::PlayerSnapshot;
use crate::shared::math::{Mat4, Vec2};

impl CombatEngine {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn select_cursor_target(
        &self,
        players: &[PlayerSnapshot],
        workspace: usize,
        local_player: usize,
        local_root: usize,
        team_check: bool,
        activity: CombatActivity,
        input_allowed: bool,
        ball: &BallTelemetryDto,
        projection: Option<(Mat4, WindowBounds, Vec2)>,
        now_ms: u64,
    ) -> Option<CursorTarget> {

        if !input_allowed {
            return None;
        }
        let selected = projection.and_then(|(matrix, bounds, anchor)| {
            select_target(players, local_player, matrix, bounds, anchor, team_check, self.cursor_target(), now_ms)
                .or_else(|| {

                    if !(activity.auto_spam || activity.auto_parry)
                        || !crate::games::esp_geometry::point_on_screen(anchor, bounds)
                        || !matrix.data.iter().all(|value| value.is_finite())
                        || now_ms.saturating_sub(ball.updated_at_ms) > target_max_age_ms
                        || !self.cursor_target_in_rally(workspace, local_root, ball)
                    {
                        return None;
                    }
                    retain_target(players, local_player, team_check, self.cursor_target()?, now_ms)

                })
        });
        selected.or_else(|| {

            if !(activity.auto_spam || activity.auto_parry)
                || local_root == 0
                || now_ms.saturating_sub(ball.updated_at_ms) > target_max_age_ms
            {
                return None;
            }
            rally_target(players, local_player, team_check, ball, now_ms)

        })

    }

    pub(crate) fn set_cursor_target(&mut self, workspace: usize, local_root: usize, selected: Option<CursorTarget>) {

        self.auto_parry.set_return_target(selected.as_ref());
        if self.cursor_clash.select(workspace, local_root, selected.clone()) {

            self.cursor_turns.clear();
            self.auto_spam.pause();
            self.state.cursor_target_distance = None;

        }
        self.state.cursor_target = selected;

    }

    pub(crate) fn cursor_target(&self) -> Option<&CursorTarget> {

        self.state.cursor_target.as_ref()

    }

    fn track_cursor_ball(&mut self, ball: &BallTelemetryDto) {

        let auto_parry = &self.auto_parry;
        let identity = |id: Option<&str>| {
            id.and_then(|id| usize::from_str_radix(id, 16).ok())
                .and_then(|address| auto_parry.ball_generation_at(address))
        };
        let generation = identity(ball.ball_id.as_deref());
        if self.cursor_clash.ball_id == ball.ball_id
            && self.cursor_clash.ball_generation != 0
            && generation != Some(self.cursor_clash.ball_generation)
        {

            let context = self.cursor_clash.context;
            let selected = self.cursor_clash.selected.take();
            self.cursor_clash = CursorClash::default();
            self.cursor_clash.select(context.0, context.1, selected);

        }
        if ball.active_ball_count <= 1
            || !ball.real_ball
            || !ball.local_alive
            || !ball.snapshot_consistent
            || !ball.observation_age_ms.is_some_and(|age| (0.0..=100.0).contains(&age))
            || generation.is_none()
        {

            self.cursor_turns.clear();
            self.cursor_clash.ball_generation = generation.unwrap_or_default();
            return;

        }
        let generation = generation.unwrap();
        let context = self.cursor_clash.context;
        self.cursor_turns
            .retain(|turn| {
                turn.context == context && identity(turn.ball_id.as_deref()) == Some(turn.ball_generation)
            });
        if self.cursor_clash.ball_generation == generation && self.cursor_clash.ball_id == ball.ball_id {
            return;
        }

        let selected = self.cursor_target().cloned();
        let mut incoming = self
            .cursor_turns
            .iter()
            .position(|turn| turn.ball_generation == generation && turn.ball_id == ball.ball_id)
            .map(|index| self.cursor_turns.swap_remove(index))
            .unwrap_or_default();
        incoming.select(context.0, context.1, selected.clone());
        incoming.ball_generation = generation;
        let previous = std::mem::replace(&mut self.cursor_clash, incoming);
        let retained = previous
            .ball_id
            .as_deref()
            .and_then(|id| usize::from_str_radix(id, 16).ok())
            .and_then(|address| self.auto_parry.ball_generation_at(address));
        if previous.context == context
            && retained == Some(previous.ball_generation)
            && previous.selected.as_ref().zip(selected.as_ref()).is_some_and(|(old, new)| old.same_identity(new))
            && self.cursor_turns.len() < self.auto_parry.cache.ball_candidates.len()
        {
            self.cursor_turns.push(previous);
        }

    }

    pub(super) fn cursor_target_in_rally(&self, workspace: usize, local_root: usize, ball: &BallTelemetryDto) -> bool {

        workspace != 0
            && local_root != 0
            && self.cursor_clash.context == (workspace, local_root)
            && self.cursor_clash.ball_id.is_some()
            && self.cursor_clash.ball_id == ball.ball_id
            && self.cursor_clash.local_name == ball.local_player
            && self.cursor_target().is_some_and(|target| target.in_rally(ball))

    }

    pub(in crate::games::bladeball::combat) fn cursor_spam(
        &mut self,
        ball: &mut BallTelemetryDto,
        opponent_distance: Option<f32>,
        settings: &AppSettings,
        now: Instant,
    ) -> SourceSpamDecision {

        self.track_cursor_ball(ball);
        if self.cursor_target().is_some_and(|target| {
            !target.projected
                && (!target.in_rally(ball)
                    || self.cursor_clash.ball_id.as_ref().is_some_and(|id| Some(id) != ball.ball_id.as_ref()))
        }) {
            self.set_cursor_target(self.cursor_clash.context.0, self.cursor_clash.context.1, None);
        }
        let tuning = &settings.auto_spam.tuning;
        let spam_windows = auto_spam_windows(ball, settings);
        let target_window = spam_windows.map_or(0.0, |(_, target)| target);
        let return_window = Duration::from_millis(u64::from(tuning.clash_latch_ms));
        let mut reason = self.cursor_clash.observe(ball, now, return_window);
        self.cursor_clash.sample_spacing(opponent_distance, now);
        let spacing_ready = self.cursor_clash.spacing_ready(ball, opponent_distance, tuning, target_window, now);
        let opponent_reached = ball.from.as_deref() != ball.local_player.as_deref()
            || opponent_distance.is_some_and(|distance| {
                distance.is_finite()
                    && distance >= 0.0
                    && (distance <= tuning.clash_player_distance
                        || ball.outbound_peak_distance.or(ball.distance).is_some_and(|peak| {
                            peak.is_finite() && peak >= 0.0 && peak + tuning.contact_rescue_distance >= distance
                        }))
            });
        let slow_outbound = ball.from.as_deref() == ball.local_player.as_deref()
            && self.cursor_clash.preclick_speed(ball, tuning).is_none()
            && !self.cursor_clash.physical_return(ball, return_window);
        if self.cursor_clash.preparry_pending() && (!opponent_reached || slow_outbound) {

            // opponent proximity cannot prove a return while physical travel is still slow.
            self.cursor_clash.stage = CursorStage::Opponent;
            self.cursor_clash.predicted_at = None;
            self.cursor_clash.return_deadline_at = None;
            reason = if slow_outbound {
                "cursor_slow_outbound_hold"
            } else {
                "cursor_unproven_return"
            };

        }
        let outbound_preclick = spacing_ready
            && auto_spam_distance_ready(ball, opponent_distance, spam_windows)
            && self.cursor_clash.prepare_outbound(ball, opponent_distance, tuning, now).is_some();
        // an actual local return is already in clash, beyond the predictive stage.
        let physical_return = (self.cursor_clash.predictive_return()
            || (ball.local_target
                && self
                    .cursor_clash
                    .selected
                    .as_ref()
                    .is_some_and(|target| {
                        ball.from.as_deref() == Some(target.name.as_str())
                    })))
            && self.cursor_clash.physical_return(ball, return_window);
        if ball.curve_rejected && physical_return {
            ball.curve_override = true;
        }
        let incoming_handoff = self.cursor_clash.incoming_handoff(ball, tuning);
        let close_pair = !ball.slashes_fury_active
            && (self.cursor_clash.continuing(ball, tuning, now)
                || incoming_handoff
                || (ball.reported_velocity_valid
                    && ball.speed.is_some_and(|speed| {
                        speed.is_finite() && speed >= tuning.clash_minimum_speed
                    })
                    && ball.distance.is_some_and(|distance| {
                        distance.is_finite() && (0.0..=tuning.contact_rescue_distance).contains(&distance)
                    })))
            && self.cursor_clash.close_spam(ball, opponent_distance, tuning, target_window, now);
        // a submitted close exchange keeps pressing through curve slowdown while the pair stays near.
        let curve_hold = settings.auto_parry.dot_protection
            && ball.curve_rejected
            && !ball.curve_override
            && !close_pair
            && !outbound_preclick;
        if outbound_preclick {
            reason = "cursor_outbound_preclick";
        } else if curve_hold {
            reason = "cursor_curve_hold";
        } else if spacing_ready
            && auto_spam_distance_ready(ball, opponent_distance, spam_windows)
            && self.cursor_clash.preclick(ball, opponent_distance, tuning, now)
        {
            reason = "cursor_close_preclick";
        }
        self.state.cursor_clash_reason = reason.to_string();
        self.state.observed_ball_target = ball.target.clone();
        self.state.cursor_target_distance = opponent_distance;
        self.state.cursor_snapshot_age_ms =
            self.state.cursor_target.as_ref().map(|target| unix_ms().saturating_sub(target.sampled_at_ms));
        let speed = [ball.stable_speed, ball.derived_speed, ball.speed, ball.command_speed]
            .into_iter()
            .flatten()
            .filter(|speed| speed.is_finite() && *speed >= 0.0)
            .fold(0.0, f32::max);
        let tti = ball.conservative_tti_ms.or(ball.time_to_impact_ms);
        // physical return does not depend on spam range; input still requires eligible spacing.
        let fresh_return = physical_return && ball.observation_age_ms.is_some_and(|age| (0.0..=50.0).contains(&age));
        let predictive_return = (spacing_ready || fresh_return) && !curve_hold && self.cursor_clash.predictive_return();
        if predictive_return {

            ball.predictive_return = true;
            ball.target_state = "cursor_predicted_return".to_string();
            self.auto_parry.predictive_return = true;

        }
        let preparry = predictive_return && self.cursor_clash.preparry_pending();
        let close_return = ball
            .distance
            .is_some_and(|distance| {
            distance.is_finite() && (0.0..=tuning.contact_rescue_distance).contains(&distance)
        })
            && opponent_distance.is_some_and(|distance| {
                distance.is_finite() && (0.0..=tuning.clash_player_distance).contains(&distance)
            })
            && tti.is_some_and(|tti| {
            tti.is_finite() && (0.0..=tuning.contact_rescue_window_ms as f32).contains(&tti)
        });
        let fast_return = speed >= tuning.clash_minimum_speed
            && tti.is_some_and(|tti| {
                tti.is_finite() && (0.0..=tuning.clash_maximum_tti_ms).contains(&tti)
            });
        let physical_contact = close_return
            && ball.pass_phase == "outbound_proof"
            && !ball.outbound_motion_seen
            && ball.reported_velocity_valid
            && ball.reported_velocity_trusted
            && ball.from.as_deref().zip(ball.local_player.as_deref()).is_some_and(|(from, local)| from != local)
            && self
                .cursor_clash
                .physical_closing(ball)
                .is_some_and(|(closing, speed)| closing >= (speed * 0.65).max(40.0));
        let close_handoff = reason == "cursor_return" && incoming_handoff && close_pair;
        let observed_return = ball.from.as_deref()
            == self.cursor_clash.selected.as_ref().map(|target| target.name.as_str())
            && self.cursor_clash.physical_return(ball, return_window);
        let continuing_preparry = predictive_return
            && self.cursor_clash.preparry_sent()
            && (outbound_preclick || (physical_return && !self.spam_departing(ball)));
        let clash_ready = reason == "cursor_return"
            && ((inbound_clash_ready(ball) && (fast_return || close_return))
                || observed_return
                || physical_contact
                || close_handoff)
            && !ball.pulse_active
            && !self.spam_departing(ball);
        let close_spam = (self.cursor_clash.stage != CursorStage::Opponent
            || self.cursor_clash.continuing(ball, tuning, now)
            || ball
                .distance
                .is_some_and(|distance| {
                distance.is_finite() && distance <= tuning.contact_rescue_distance
            }))
            && self.cursor_clash.close_spam(ball, opponent_distance, tuning, target_window, now)
            && auto_spam_distance_ready(ball, opponent_distance, spam_windows);
        let ready = (preparry || continuing_preparry || close_spam || clash_ready)
            && !ball.pulse_active
            && !curve_hold
            && spacing_ready;
        self.state.cursor_clash_stage = self.cursor_clash.stage().to_string();
        self.state.cursor_pair = self.cursor_clash.pair();
        self.state.cursor_turn_generation = self.cursor_clash.turn_generation();
        self.state.cursor_preparry_sent = self.cursor_clash.preparry_sent();
        self.state.cursor_return_deadline_ms = self.cursor_clash.return_deadline_ms(now);
        self.state.cursor_last_input_ms = self.cursor_clash.last_input_ms(now);
        self.state.cursor_deadline_advanced = self.cursor_clash.deadline_advanced();
        SourceSpamDecision {
            ready,
            predictive_return,
            physical_return,
            preparry,
            close_spam,
            clash_ready,
            reason: if !spacing_ready && self.cursor_clash.continuing(ball, tuning, now) {
                "cursor_spacing_hold"
            } else if curve_hold {
                "cursor_curve_hold"
            } else if preparry {
                "cursor_preparry"
            } else if continuing_preparry {
                "cursor_return_spam"
            } else if close_spam {
                "cursor_close_spam"
            } else if reason == "cursor_return" && !ready {
                "cursor_waiting_for_contact"
            } else {
                reason
            },
            ..Default::default()
        }

    }
}
