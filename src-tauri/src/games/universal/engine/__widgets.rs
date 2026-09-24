use super::*;
use crate::settings::UniversalUtilitiesSettings;

const MAX_PLAYERS: usize = 256;
const MAX_EVENTS: usize = 16;
const MAX_SNAPSHOT_AGE_MS: u64 = 250;
const MAX_SAMPLE_GAP_MS: u64 = 500;
const EVENT_TTL_MS: u64 = 650;

#[derive(Clone, Copy)]
pub(crate) struct WidgetContext<'a> {
    pub tracked: Option<&'a str>,
    pub spectated: Option<&'a str>,
    pub hide_identity: bool,
}

#[derive(Clone, Copy)]
struct HealthSample {
    current: f32,
    maximum: f32,
}

#[derive(Clone, Copy)]
struct DamageEvent {
    key: PlayerKey,
    amount: f32,
    at_ms: u64,
}

#[derive(Default)]
pub(super) struct WidgetState {
    sequence: Option<u64>,
    sampled_at_ms: u64,
    health: HashMap<PlayerKey, HealthSample>,
    events: VecDeque<DamageEvent>,
}

impl WidgetState {
    pub(super) fn clear(&mut self) {
        self.sequence = None;
        self.sampled_at_ms = 0;
        self.health.clear();
        self.events.clear();
    }

    fn observe(&mut self, players: &[PlayerData], now_ms: u64) {
        let Some(latest) = players
            .iter()
            .take(MAX_PLAYERS)
            .filter(|player| {
                player.updated_at_ms <= now_ms
                    && now_ms - player.updated_at_ms <= MAX_SNAPSHOT_AGE_MS
            })
            .max_by_key(|player| player.sequence)
        else {
            self.clear();
            return;
        };
        self.events
            .retain(|event| now_ms.saturating_sub(event.at_ms) < EVENT_TTL_MS);
        if self.sequence == Some(latest.sequence) {
            return;
        }
        if self.sequence.is_some()
            && (latest.updated_at_ms < self.sampled_at_ms
                || latest.updated_at_ms - self.sampled_at_ms > MAX_SAMPLE_GAP_MS)
        {
            self.clear();
        }
        let mut next = HashMap::with_capacity(players.len().min(MAX_PLAYERS));
        for player in players.iter().take(MAX_PLAYERS) {
            if player.sequence != latest.sequence
                || player.updated_at_ms != latest.updated_at_ms
                || !valid_health(player)
            {
                continue;
            }
            if let Some(previous) = self.health.get(&player.key)
                && (previous.maximum - player.max_health).abs() <= 0.1
                && previous.current > player.health + 0.1
            {
                self.events.push_back(DamageEvent {
                    key: player.key,
                    amount: previous.current - player.health,
                    at_ms: now_ms,
                });
                if self.events.len() > MAX_EVENTS {
                    self.events.pop_front();
                }
            }
            next.insert(
                player.key,
                HealthSample {
                    current: player.health,
                    maximum: player.max_health,
                },
            );
        }
        self.health = next;
        self.events
            .retain(|event| self.health.contains_key(&event.key));
        self.sequence = Some(latest.sequence);
        self.sampled_at_ms = latest.updated_at_ms;
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(
        &mut self,
        frame: &mut RenderFrame,
        players: &[PlayerData],
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &UniversalUtilitiesSettings,
        context: WidgetContext<'_>,
        combat_target: Option<PlayerKey>,
        now_ms: u64,
    ) {
        if !settings.target_hud_enabled && !settings.damage_reticles_enabled {
            self.clear();
            return;
        }
        self.observe(players, now_ms);
        if self.sequence.is_none() {
            return;
        }
        if settings.target_hud_enabled
            && let Some(player) = choose_target(players, context, combat_target)
            && self.health.contains_key(&player.key)
        {
            draw_hud(frame, player, context.hide_identity, bounds);
        }
        if settings.damage_reticles_enabled {
            for event in &self.events {
                let Some(player) = players.iter().find(|player| player.key == event.key) else {
                    continue;
                };
                let Some(world) = player.parts.get("Head").copied().or(player.position) else {
                    continue;
                };
                let Some(point) =
                    world_to_screen(world, matrix, bounds.width as f32, bounds.height as f32)
                else {
                    continue;
                };
                if !point_on_screen(point, bounds) {
                    continue;
                }
                let remaining = EVENT_TTL_MS.saturating_sub(now_ms.saturating_sub(event.at_ms));
                let alpha = ((remaining as f32 / EVENT_TTL_MS as f32) * 230.0) as u8;
                frame.commands.push(DrawCommand::Circle {
                    center: point,
                    radius: 13.0,
                    color: [255, 77, 89, alpha],
                    thickness: 2.0,
                });
                frame.commands.push(DrawCommand::TextLine {
                    position: Vec2 {
                        x: point.x,
                        y: point.y - 26.0,
                    },
                    segments: vec![TextSegment {
                        text: format!("-{:.0}", event.amount),
                        color: [255, 225, 229, alpha],
                    }],
                    size: 14.0,
                    font: TextFont::InterMedium,
                    centered: true,
                });
            }
        } else {
            self.events.clear();
        }
    }
}

fn valid_health(player: &PlayerData) -> bool {
    player.key.player_address != 0
        && player.max_health.is_finite()
        && player.health.is_finite()
        && player.max_health > 0.0
        && player.health >= 0.0
        && player.health <= player.max_health + 0.1
}

fn matches_selector(player: &PlayerData, selector: &str) -> bool {
    if let Some(user_id) = player.user_id {
        selector.parse::<u64>() == Ok(user_id)
    } else {
        player.name == selector
    }
}

fn choose_target<'a>(
    players: &'a [PlayerData],
    context: WidgetContext<'_>,
    combat_target: Option<PlayerKey>,
) -> Option<&'a PlayerData> {
    context
        .tracked
        .and_then(|key| {
            players
                .iter()
                .find(|player| matches_selector(player, key) && valid_health(player))
        })
        .or_else(|| {
            context.spectated.and_then(|key| {
                players
                    .iter()
                    .find(|player| matches_selector(player, key) && valid_health(player))
            })
        })
        .or_else(|| {
            combat_target.and_then(|key| {
                players
                    .iter()
                    .find(|player| player.key == key && valid_health(player))
            })
        })
}

fn draw_hud(
    frame: &mut RenderFrame,
    player: &PlayerData,
    hide_identity: bool,
    bounds: WindowBounds,
) {
    if !player.distance.is_finite()
        || player.distance < 0.0
        || bounds.width < 230
        || bounds.height < 100
    {
        return;
    }
    let left = (bounds.width as f32 - 212.0) * 0.5;
    let top = 28.0;
    let name = if hide_identity {
        "Player".to_string()
    } else {
        player.display_name.chars().take(24).collect::<String>()
    };
    frame.commands.push(DrawCommand::FilledRoundedRect {
        min: Vec2 { x: left, y: top },
        max: Vec2 {
            x: left + 212.0,
            y: top + 60.0,
        },
        radius: 7.0,
        color: [14, 18, 25, 224],
    });
    frame.commands.push(DrawCommand::TextLine {
        position: Vec2 {
            x: left + 12.0,
            y: top + 11.0,
        },
        segments: vec![TextSegment {
            text: name,
            color: [244, 248, 252, 255],
        }],
        size: 14.0,
        font: TextFont::InterMedium,
        centered: false,
    });
    frame.commands.push(DrawCommand::TextLine {
        position: Vec2 {
            x: left + 12.0,
            y: top + 31.0,
        },
        segments: vec![TextSegment {
            text: format!(
                "{:.0}/{:.0} HP  ·  {:.0} studs",
                player.health, player.max_health, player.distance
            ),
            color: [184, 198, 211, 255],
        }],
        size: 11.0,
        font: TextFont::Inter,
        centered: false,
    });
    frame.commands.push(DrawCommand::FilledRoundedRect {
        min: Vec2 {
            x: left + 12.0,
            y: top + 52.0,
        },
        max: Vec2 {
            x: left + 200.0,
            y: top + 56.0,
        },
        radius: 2.0,
        color: [63, 72, 85, 255],
    });
    frame.commands.push(DrawCommand::FilledRoundedRect {
        min: Vec2 {
            x: left + 12.0,
            y: top + 52.0,
        },
        max: Vec2 {
            x: left + 12.0 + 188.0 * (player.health / player.max_health).clamp(0.0, 1.0),
            y: top + 56.0,
        },
        radius: 2.0,
        color: [82, 224, 165, 255],
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(
        address: usize,
        generation: u64,
        sequence: u64,
        health: f32,
        now_ms: u64,
    ) -> PlayerData {
        PlayerData {
            key: PlayerKey {
                player_address: address,
                generation,
            },
            user_id: Some(address as u64),
            name: format!("name{address}"),
            display_name: format!("display{address}"),
            health,
            max_health: 100.0,
            updated_at_ms: now_ms,
            sequence,
            ..Default::default()
        }
    }

    #[test]
    fn first_sample_and_generation_change_do_not_create_damage() {
        let mut state = WidgetState::default();
        state.observe(&[player(1, 1, 1, 100.0, 1000)], 1000);
        assert!(state.events.is_empty());
        state.observe(&[player(1, 1, 2, 80.0, 1010)], 1010);
        assert_eq!(state.events.len(), 1);
        state.observe(&[player(1, 2, 3, 40.0, 1020)], 1020);
        assert!(state.events.is_empty());
    }

    #[test]
    fn damage_expires_and_stale_source_clears() {
        let mut state = WidgetState::default();
        state.observe(&[player(1, 1, 1, 100.0, 1000)], 1000);
        state.observe(&[player(1, 1, 2, 80.0, 1010)], 1010);
        state.observe(&[player(1, 1, 3, 80.0, 1400)], 1400);
        assert_eq!(state.events.len(), 1);
        state.observe(&[player(1, 1, 4, 80.0, 1660)], 1660);
        assert!(state.events.is_empty());
        state.observe(&[player(1, 1, 4, 80.0, 1660)], 2000);
        assert!(state.health.is_empty());
    }

    #[test]
    fn disappeared_players_lose_damage_events() {
        let mut state = WidgetState::default();
        state.observe(&[player(1, 1, 1, 100.0, 1000)], 1000);
        state.observe(&[player(1, 1, 2, 80.0, 1010)], 1010);
        state.observe(&[player(2, 1, 3, 100.0, 1020)], 1020);
        assert!(state.events.is_empty());
        assert!(!state.health.contains_key(&PlayerKey {
            player_address: 1,
            generation: 1,
        }));
    }

    #[test]
    fn target_priority_is_track_then_spectate_then_combat() {
        let players = [player(1, 1, 1, 90.0, 1000), player(2, 1, 1, 80.0, 1000)];
        let context = WidgetContext {
            tracked: Some("1"),
            spectated: Some("2"),
            hide_identity: true,
        };
        assert_eq!(
            choose_target(&players, context, Some(players[1].key))
                .unwrap()
                .key,
            players[0].key
        );
        let context = WidgetContext {
            tracked: Some("missing"),
            ..context
        };
        assert_eq!(
            choose_target(&players, context, Some(players[0].key))
                .unwrap()
                .key,
            players[1].key
        );
    }

    #[test]
    fn hud_masks_identity_when_privacy_is_enabled() {
        let mut frame = RenderFrame::default();
        let player = player(1, 1, 1, 80.0, 1000);
        let bounds = WindowBounds {
            width: 800,
            height: 600,
            ..Default::default()
        };
        draw_hud(&mut frame, &player, true, bounds);
        let labels = frame.commands.iter().filter_map(|command| match command {
            DrawCommand::TextLine { segments, .. } => Some(segments[0].text.as_str()),
            _ => None,
        });
        let labels = labels.collect::<Vec<_>>();
        assert!(labels.contains(&"Player"));
        assert!(!labels.iter().any(|label| label.contains("display1")));
    }
}
