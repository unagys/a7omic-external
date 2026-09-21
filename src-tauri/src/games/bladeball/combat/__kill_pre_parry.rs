use std::collections::HashMap;

use super::*;
use crate::services::players::{PlayerKey, PlayerRosterSnapshot, PlayerSnapshot};

const __KILL_EVIDENCE_WINDOW: Duration = Duration::from_millis(1_500);
const __KILL_PRE_PARRY_WINDOW: Duration = Duration::from_millis(3_000);
const __ROSTER_MAX_AGE_MS: u64 = 250;

#[derive(Clone)]
struct KillCandidate {
    player: PlayerKey,
    name: String,
    ball_id: String,
    pass_generation: u64,
    observed_at: Instant,
}

#[derive(Clone)]
struct ArmedKill {
    victim: String,
    ball_id: String,
    pass_generation: u64,
    expires_at: Instant,
}

#[derive(Clone, Copy)]
struct PlayerLife {
    health: f32,
    sequence: u64,
}

pub(super) struct KillPreParry {
    players: HashMap<PlayerKey, PlayerLife>,
    roster_sequence: Option<u64>,
    candidate: Option<KillCandidate>,
    armed: Option<ArmedKill>,
    reason: &'static str,
}

impl Default for KillPreParry {
    fn default() -> Self {
        Self {
            players: HashMap::new(),
            roster_sequence: None,
            candidate: None,
            armed: None,
            reason: "inactive",
        }
    }
}

impl KillPreParry {
    pub(super) fn observe(
        &mut self,
        enabled: bool,
        local_player: usize,
        roster: &PlayerRosterSnapshot,
        ball: &BallTelemetryDto,
        now_ms: u64,
        now: Instant,
    ) {
        if !enabled {
            self.reset("disabled");
            return;
        }
        if !ball.local_alive {
            self.reset("local_inactive");
            return;
        }
        self.expire(now);
        if now_ms.saturating_sub(roster.updated_at_ms) > __ROSTER_MAX_AGE_MS {
            self.reason = "roster_stale";
            return;
        }
        if self.roster_sequence == Some(roster.sequence) {
            self.record_candidate(local_player, &roster.players, ball, now_ms, now);
            return;
        }

        let mut next = HashMap::with_capacity(roster.players.len());
        let candidate_player = self.candidate.as_ref().map(|candidate| candidate.player);
        let mut candidate_died = false;
        for player in roster.players.iter() {
            let life = PlayerLife {
                health: player.health,
                sequence: player.sequence,
            };
            if player.address != local_player
                && player.health.is_finite()
                && player.health <= 0.0
                && self.players.get(&player.key).is_some_and(|previous| {
                    previous.health.is_finite()
                        && previous.health > 0.0
                        && player.sequence > previous.sequence
                })
            {
                candidate_died |= candidate_player == Some(player.key);
            }
            next.insert(player.key, life);
        }
        self.players = next;
        self.roster_sequence = Some(roster.sequence);

        if candidate_died
            && let Some(candidate) = self.candidate.as_ref()
            && now.saturating_duration_since(candidate.observed_at) <= __KILL_EVIDENCE_WINDOW
        {
            self.armed = Some(ArmedKill {
                victim: candidate.name.clone(),
                ball_id: candidate.ball_id.clone(),
                pass_generation: candidate.pass_generation,
                expires_at: now + __KILL_PRE_PARRY_WINDOW,
            });
            self.candidate = None;
            self.reason = "kill_confirmed";
            return;
        }

        self.record_candidate(local_player, &roster.players, ball, now_ms, now);
    }

    pub(super) fn ready(
        &mut self,
        ball: &BallTelemetryDto,
        minimum_speed: f32,
        input_blocked: bool,
        blocked_reason: Option<&'static str>,
        now: Instant,
    ) -> bool {
        self.expire(now);
        let Some(armed) = self.armed.as_ref() else {
            if self.reason != "disabled" && self.reason != "local_inactive" {
                self.reason = "waiting_for_kill";
            }
            return false;
        };
        if input_blocked {
            self.reason = "input_backoff";
            return false;
        }
        if let Some(reason) = blocked_reason {
            self.reason = reason;
            return false;
        }
        let next_pass = ball.pass_generation > armed.pass_generation
            || ball
                .ball_id
                .as_deref()
                .is_some_and(|ball_id| ball_id != armed.ball_id);
        if !next_pass {
            self.reason = "waiting_for_next_pass";
            return false;
        }
        let speed = ball.stable_speed.or(ball.derived_speed).or(ball.speed);
        let Some(speed) = speed.filter(|speed| speed.is_finite()) else {
            self.reason = "speed_unavailable";
            return false;
        };
        if speed < minimum_speed {
            self.reason = "below_minimum_speed";
            return false;
        }
        self.reason = "ready";
        true
    }

    pub(super) fn consume(&mut self, reason: &'static str) {
        self.armed = None;
        self.reason = reason;
    }

    pub(super) fn reset(&mut self, reason: &'static str) {
        self.players.clear();
        self.roster_sequence = None;
        self.candidate = None;
        self.armed = None;
        self.reason = reason;
    }

    pub(super) fn armed(&self) -> bool {
        self.armed.is_some()
    }

    pub(super) fn victim(&self) -> Option<&str> {
        self.armed.as_ref().map(|armed| armed.victim.as_str())
    }

    pub(super) fn reason(&self) -> &'static str {
        self.reason
    }

    fn expire(&mut self, now: Instant) {
        if self.candidate.as_ref().is_some_and(|candidate| {
            now.saturating_duration_since(candidate.observed_at) > __KILL_EVIDENCE_WINDOW
        }) {
            self.candidate = None;
        }
        if self
            .armed
            .as_ref()
            .is_some_and(|armed| now >= armed.expires_at)
        {
            self.armed = None;
            self.reason = "expired";
        }
    }

    fn record_candidate(
        &mut self,
        local_player: usize,
        players: &[PlayerSnapshot],
        ball: &BallTelemetryDto,
        now_ms: u64,
        now: Instant,
    ) {
        if !ball.real_ball || !ball.snapshot_consistent {
            return;
        }
        let (Some(local_name), Some(from), Some(target), Some(ball_id)) = (
            ball.local_player.as_deref(),
            ball.from.as_deref(),
            ball.target.as_deref(),
            ball.ball_id.as_deref(),
        ) else {
            return;
        };
        if !from.eq_ignore_ascii_case(local_name) || target.eq_ignore_ascii_case(local_name) {
            return;
        }
        let Some(player) = players.iter().find(|player| {
            player.address != local_player
                && player.name.eq_ignore_ascii_case(target)
                && player.health.is_finite()
                && player.health > 0.0
                && now_ms.saturating_sub(player.updated_at_ms) <= __ROSTER_MAX_AGE_MS
        }) else {
            return;
        };
        self.candidate = Some(KillCandidate {
            player: player.key,
            name: player.name.clone(),
            ball_id: ball_id.to_string(),
            pass_generation: ball.pass_generation,
            observed_at: now,
        });
        if self.armed.is_none() {
            self.reason = "tracking_local_hit";
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn player(
        player_address: usize,
        generation: u64,
        name: &str,
        health: f32,
        sequence: u64,
        updated_at_ms: u64,
    ) -> PlayerSnapshot {
        PlayerSnapshot {
            key: PlayerKey {
                player_address,
                generation,
            },
            address: player_address,
            character_address: player_address + 1,
            name: name.to_string(),
            health,
            max_health: 100.0,
            updated_at_ms,
            sequence,
            ..Default::default()
        }
    }

    fn roster(
        sequence: u64,
        updated_at_ms: u64,
        players: Vec<PlayerSnapshot>,
    ) -> PlayerRosterSnapshot {
        PlayerRosterSnapshot {
            sequence,
            updated_at_ms,
            players: Arc::from(players),
        }
    }

    fn local_hit() -> BallTelemetryDto {
        BallTelemetryDto {
            ball_id: Some("ball-a".to_string()),
            target: Some("Victim".to_string()),
            from: Some("Local".to_string()),
            local_player: Some("Local".to_string()),
            real_ball: true,
            local_alive: true,
            snapshot_consistent: true,
            pass_generation: 4,
            ..Default::default()
        }
    }

    #[test]
    fn attributed_death_arms_one_fast_next_pass() {
        let start = Instant::now();
        let mut state = KillPreParry::default();
        state.observe(
            true,
            1,
            &roster(1, 10_000, vec![player(2, 1, "Victim", 100.0, 1, 10_000)]),
            &local_hit(),
            10_000,
            start,
        );
        state.observe(
            true,
            1,
            &roster(2, 10_010, vec![player(2, 1, "Victim", 0.0, 2, 10_010)]),
            &local_hit(),
            10_010,
            start + Duration::from_millis(10),
        );

        assert!(state.armed());
        assert_eq!(state.victim(), Some("Victim"));
        let mut next = BallTelemetryDto {
            ball_id: Some("ball-a".to_string()),
            real_ball: true,
            local_target: true,
            local_alive: true,
            snapshot_consistent: true,
            pass_generation: 5,
            stable_speed: Some(149.0),
            ..Default::default()
        };
        assert!(!state.ready(&next, 150.0, false, None, start));
        assert_eq!(state.reason(), "below_minimum_speed");
        next.stable_speed = Some(150.0);
        assert!(state.ready(&next, 150.0, false, None, start));
        state.consume("fired");
        assert!(!state.ready(&next, 150.0, false, None, start));
    }

    #[test]
    fn unrelated_death_and_respawn_never_arm() {
        let start = Instant::now();
        let mut state = KillPreParry::default();
        let mut other_hit = local_hit();
        other_hit.from = Some("Other".to_string());
        state.observe(
            true,
            1,
            &roster(1, 10_000, vec![player(2, 1, "Victim", 100.0, 1, 10_000)]),
            &other_hit,
            10_000,
            start,
        );
        state.observe(
            true,
            1,
            &roster(2, 10_010, vec![player(2, 1, "Victim", 0.0, 2, 10_010)]),
            &other_hit,
            10_010,
            start + Duration::from_millis(10),
        );
        assert!(!state.armed());

        state.observe(
            true,
            1,
            &roster(3, 10_020, vec![player(2, 2, "Victim", 0.0, 1, 10_020)]),
            &local_hit(),
            10_020,
            start + Duration::from_millis(20),
        );
        assert!(!state.armed());
    }

    #[test]
    fn guard_and_same_pass_block_the_pre_parry() {
        let start = Instant::now();
        let mut state = KillPreParry {
            armed: Some(ArmedKill {
                victim: "Victim".to_string(),
                ball_id: "ball-a".to_string(),
                pass_generation: 4,
                expires_at: start + Duration::from_secs(1),
            }),
            ..Default::default()
        };
        let same = BallTelemetryDto {
            ball_id: Some("ball-a".to_string()),
            real_ball: true,
            local_target: true,
            local_alive: true,
            snapshot_consistent: true,
            pass_generation: 4,
            stable_speed: Some(500.0),
            ..Default::default()
        };
        assert!(!state.ready(&same, 150.0, false, None, start));
        let next = BallTelemetryDto {
            pass_generation: 5,
            ..same
        };
        assert!(!state.ready(&next, 150.0, false, Some("ability_takeover_hold"), start,));
        assert_eq!(state.reason(), "ability_takeover_hold");
    }
}
