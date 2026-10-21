use super::*;

impl CombatEngine {
    pub(in crate::games::bladeball::combat) fn revalidate_preparry(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        telemetry: &BallTelemetryDto,
        players: &PlayerRosterSnapshot,
        now: Instant,
    ) -> Result<bool, String> {

        let now = now.max(Instant::now());
        let Some(context) = &self.preparry.pending else {
            return Ok(false);
        };
        if now > context.deadline || preparry_guard(telemetry).is_some() {
            return Ok(false);
        }
        let Some(opponent) = players.players.iter().find(|player| {
            player.key == context.opponent
                && player.character_address == context.character
                && player.name == context.target
                && player.health > 0.0
                && unix_ms().saturating_sub(player.updated_at_ms) <= max_age_ms as u64
        }) else {
            return Ok(false);
        };
        let Some((ball, local)) =
            self.auto_parry.preparry_snapshot(process, workspace, local_player, context.local_model, now)?
        else {
            return Ok(false);
        };
        if ball.target != context.target
            || format!("{:016x}", ball.address) != context.ball_id
            || !ball.snapshot_consistent
            || !ball.reported_velocity_valid
            || !finite(ball.reported_velocity)
        {
            return Ok(false);
        }
        let elapsed = now.saturating_duration_since(context.sampled_at).as_secs_f32();
        let target_position = add(context.opponent_position, scale(context.opponent_velocity, elapsed));
        if opponent.position.is_none()
            || ball
                .command_velocity
                .is_some_and(|velocity| {
                !contact_matches(context, ball.position, velocity, local, target_position)
            })
        {
            return Ok(false);
        }
        Ok(contact_matches(context, ball.position, ball.reported_velocity, local, target_position))

    }

    pub(in crate::games::bladeball::combat) fn dispatch_preparry(
        &mut self,
        mut ball: BallTelemetryDto,
        settings: &AppSettings,
        external2: bool,
        now: Instant,
    ) -> BallTelemetryDto {

        let now = now.max(Instant::now());
        let Some(context) = self.preparry.pending.take() else {
            return ball;
        };
        if self.preparry.blocks()
            || preparry_guard(&ball).is_some()
            || now > context.deadline
            || ball.ball_id.as_deref() != Some(context.ball_id.as_str())
            || ball.target.as_deref() != Some(context.target.as_str())
            || ball.local_target
        {

            self.preparry.cancel("dispatch_context_changed");
            return ball;

        }
        let rally = self.observe_rally(&ball, now);
        self.preparry.observe_lifecycle(&ball, Some(context.local_model), &rally);
        let reservation = match self.action_ledger.reserve_preparry(&rally, context.encounter) {

            Ok(reservation) => reservation,
            Err(reason) => {

                ball.decision = reason.as_str().to_string();
                return ball;

            }

        };
        self.start_preparry(&mut ball, context, reservation, settings, external2);
        ball

    }
}
