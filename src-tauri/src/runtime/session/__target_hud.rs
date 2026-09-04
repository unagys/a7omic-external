use super::*;
use crate::shared::frame::DrawCommand;
use crate::shared::render::push_text_with_outline;
use crate::shared::shared_math::{Vec2, world_to_screen};

const __TARGET_COLOR: [u8; 4] = [91, 156, 255, 255];

impl EngineSession {
    pub(super) fn draw_home_target(
        &self,
        frame: &mut RenderFrame,
        source: &GameFrameSource,
        show_hud: bool,
    ) {
        let roster = &source.roster;
        let bounds = source.bounds;
        if roster.status != PlayerRosterStatus::Ready {
            return;
        }
        let actions = &self.home_player_actions;
        let combat_key = if !self.universal.state.input_allowed {
            None
        } else if self.universal.state.combat_v2_mode
            == crate::settings::UniversalCombatRuntimeMode::V2
        {
            self.universal
                .state
                .combat_v2_telemetry
                .as_ref()
                .and_then(|telemetry| {
                    telemetry
                        .target_player_address
                        .zip(telemetry.target_generation)
                        .map(
                            |(player_address, generation)| crate::services::players::PlayerKey {
                                player_address,
                                generation,
                            },
                        )
                })
        } else {
            self.universal
                .locked_player_key()
                .or(self.universal.silent_target)
                .or_else(|| {
                    roster
                        .players
                        .iter()
                        .find(|player| Some(player.address) == self.universal.trigger_target)
                        .map(|player| player.key)
                })
        };
        let Some(key) = actions.track_key.or(actions.spectate_key).or(combat_key) else {
            return;
        };
        let Some(player) = roster.players.iter().find(|player| player.key == key) else {
            return;
        };
        if actions.track_key == Some(key)
            && let Some(position) = player.position
            && let Some(point) = world_to_screen(
                position,
                source.view_projection,
                bounds.width as f32,
                bounds.height as f32,
            )
            && point.x >= 0.0
            && point.x <= frame.width as f32
            && point.y >= 0.0
            && point.y <= frame.height as f32
        {
            frame.commands.push(DrawCommand::Circle {
                center: point,
                radius: 9.0,
                color: __TARGET_COLOR,
                thickness: 2.0,
            });
            push_text_with_outline(
                &mut frame.commands,
                Vec2 {
                    x: point.x,
                    y: point.y + 15.0,
                },
                "TRACKED".to_string(),
                __TARGET_COLOR,
                true,
                11.0,
                false,
            );
        }
        if show_hud {
            draw_hud(frame, player);
        }
    }
}

fn draw_hud(frame: &mut RenderFrame, player: &PlayerData) {
    if frame.width < 220 || frame.height < 160 {
        return;
    }
    let width = 320.0f32.min(frame.width as f32 - 48.0);
    let left = 24.0;
    let top = frame.height as f32 - 118.0;
    let commands = &mut frame.commands;
    commands.push(DrawCommand::FilledRoundedRect {
        min: Vec2 { x: left, y: top },
        max: Vec2 {
            x: left + width,
            y: top + 94.0,
        },
        radius: 14.0,
        color: [20, 22, 28, 236],
    });
    let label = if player.display_name.is_empty() {
        &player.name
    } else {
        &player.display_name
    };
    push_text_with_outline(
        commands,
        Vec2 {
            x: left + 16.0,
            y: top + 13.0,
        },
        short_text(label, ((width - 32.0) / 15.0) as usize),
        [245, 247, 252, 255],
        false,
        15.0,
        false,
    );
    let valid_health =
        player.health.is_finite() && player.max_health.is_finite() && player.max_health > 0.0;
    let health = if valid_health {
        format!(
            "{:.0} / {:.0} HP",
            player.health.max(0.0),
            player.max_health
        )
    } else {
        "Health unavailable".to_string()
    };
    push_text_with_outline(
        commands,
        Vec2 {
            x: left + 16.0,
            y: top + 38.0,
        },
        short_text(&health, ((width - 32.0) / 12.0) as usize),
        [174, 183, 199, 255],
        false,
        12.0,
        false,
    );
    if player.distance.is_finite() && player.distance >= 0.0 {
        push_text_with_outline(
            commands,
            Vec2 {
                x: left + 16.0,
                y: top + 57.0,
            },
            short_text(
                &format!("{:.0} studs", player.distance),
                ((width - 32.0) / 11.0) as usize,
            ),
            [140, 152, 173, 255],
            false,
            11.0,
            false,
        );
    }
    let bar = Vec2 {
        x: left + 16.0,
        y: top + 79.0,
    };
    commands.push(DrawCommand::FilledRoundedRect {
        min: bar,
        max: Vec2 {
            x: left + width - 16.0,
            y: bar.y + 4.0,
        },
        radius: 2.0,
        color: [45, 51, 64, 255],
    });
    if valid_health && player.health > 0.0 {
        commands.push(DrawCommand::FilledRoundedRect {
            min: bar,
            max: Vec2 {
                x: bar.x + (width - 32.0) * (player.health / player.max_health).clamp(0.0, 1.0),
                y: bar.y + 4.0,
            },
            radius: 2.0,
            color: __TARGET_COLOR,
        });
    }
}

fn short_text(value: &str, limit: usize) -> String {
    let mut chars = value.chars();
    let mut text = chars
        .by_ref()
        .take(limit.saturating_sub(1))
        .collect::<String>();
    if let Some(last) = chars.next() {
        text.push(if chars.next().is_some() { '…' } else { last });
    }
    text
}
