#![allow(non_upper_case_globals)]

use super::*;
use crate::settings::UniversalUtilitiesSettings;

const max_players: usize = 256;
const max_events: usize = 16;
const max_snapshot_age_ms: u64 = 250;
const max_sample_gap_ms: u64 = 500;
const event_ttl_ms: u64 = 650;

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
            .take(max_players)
            .filter(|player| {
                player.updated_at_ms <= now_ms
                    && now_ms - player.updated_at_ms <= max_snapshot_age_ms
            })
            .max_by_key(|player| player.sequence)
        else {

            self.clear();
            return;

        };
        self.events.retain(|event| now_ms.saturating_sub(event.at_ms) < event_ttl_ms);
        if self.sequence == Some(latest.sequence) {
            return;
        }
        if self.sequence.is_some()
            && (latest.updated_at_ms < self.sampled_at_ms
                || latest.updated_at_ms - self.sampled_at_ms > max_sample_gap_ms)
        {
            self.clear();
        }
        let mut next = HashMap::with_capacity(players.len().min(max_players));
        for player in players.iter().take(max_players) {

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
                if self.events.len() > max_events {
                    self.events.pop_front();
                }

            }
            next.insert(player.key, HealthSample { current: player.health, maximum: player.max_health });

        }
        self.health = next;
        self.events.retain(|event| self.health.contains_key(&event.key));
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
                let Some(point) = world_to_screen(world, matrix, bounds.width as f32, bounds.height as f32) else {
                    continue;
                };
                if !point_on_screen(point, bounds) {
                    continue;
                }
                let remaining = event_ttl_ms.saturating_sub(now_ms.saturating_sub(event.at_ms));
                let alpha = ((remaining as f32 / event_ttl_ms as f32) * 230.0) as u8;
                frame.commands.push(DrawCommand::Circle {
                    center: point,
                    radius: 13.0,
                    color: [255, 77, 89, alpha],
                    thickness: 2.0,
                });
                frame.commands.push(DrawCommand::TextLine {
                    position: Vec2 { x: point.x, y: point.y - 26.0 },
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
    } else if let Some((address, character)) = selector.strip_prefix("addr:").and_then(|key| key.split_once(':')) {
        address.parse::<usize>() == Ok(player.key.player_address)
            && character.parse::<usize>() == Ok(player.character_address)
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

fn draw_hud(frame: &mut RenderFrame, player: &PlayerData, hide_identity: bool, bounds: WindowBounds) {

    let Some(distance) = player.distance.filter(|distance| distance.is_finite() && *distance >= 0.0) else {
        return;
    };
    if bounds.width < 230 || bounds.height < 100 {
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
        max: Vec2 { x: left + 212.0, y: top + 60.0 },
        radius: 7.0,
        color: [14, 18, 25, 224],
    });
    frame.commands.push(DrawCommand::TextLine {
        position: Vec2 { x: left + 12.0, y: top + 11.0 },
        segments: vec![TextSegment {
            text: name,
            color: [244, 248, 252, 255],
        }],
        size: 14.0,
        font: TextFont::InterMedium,
        centered: false,
    });
    frame.commands.push(DrawCommand::TextLine {
        position: Vec2 { x: left + 12.0, y: top + 31.0 },
        segments: vec![TextSegment {
            text: format!(
                "{:.0}/{:.0} HP  ·  {:.0} studs",
                player.health, player.max_health, distance
            ),
            color: [184, 198, 211, 255],
        }],
        size: 11.0,
        font: TextFont::Inter,
        centered: false,
    });
    frame.commands.push(DrawCommand::FilledRoundedRect {
        min: Vec2 { x: left + 12.0, y: top + 52.0 },
        max: Vec2 { x: left + 200.0, y: top + 56.0 },
        radius: 2.0,
        color: [63, 72, 85, 255],
    });
    frame.commands.push(DrawCommand::FilledRoundedRect {
        min: Vec2 { x: left + 12.0, y: top + 52.0 },
        max: Vec2 {
            x: left + 12.0 + 188.0 * (player.health / player.max_health).clamp(0.0, 1.0),
            y: top + 56.0,
        },
        radius: 2.0,
        color: [82, 224, 165, 255],
    });

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/engine/widgets/inline_tests.rs"]
mod tests;
