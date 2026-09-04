use super::*;
use crate::process::{ProcessError, ProcessIo};

struct FakeProcess {
    game_id_address: usize,
    game_id: u64,
}

impl ProcessIo for FakeProcess {

    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        if address != self.game_id_address || buffer.len() != std::mem::size_of::<u64>() {
            return Err(ProcessError::NotFound);
        }
        buffer.copy_from_slice(&self.game_id.to_ne_bytes());
        Ok(())
    }

}

#[test]
fn enrichment_accepts_only_the_blade_ball_universe() {

    let data_model = 0x1000;
    let game_id_address = data_model + crate::offsets::data_model::GAME_ID;

    assert!(blade_ball_loaded(
        &FakeProcess {
            game_id_address,
            game_id: 4_777_817_887,
        },
        data_model,
    ));
    assert!(!blade_ball_loaded(
        &FakeProcess {
            game_id_address,
            game_id: 123,
        },
        data_model,
    ));
    assert!(!blade_ball_loaded(
        &FakeProcess {
            game_id_address,
            game_id: 4_777_817_887,
        },
        0,
    ));
    assert!(!blade_ball_loaded(
        &FakeProcess {
            game_id_address,
            game_id: 4_777_817_887,
        },
        usize::MAX,
    ));

}

#[test]
fn rejected_universe_clears_stale_abilities() {

    let mut players = vec![
        PlayerData {
            equipped_ability: Some("Rapture".to_string()),
            ..Default::default()
        },
        PlayerData {
            bot: true,
            equipped_ability: Some("Infinity".to_string()),
            ..Default::default()
        },
    ];

    clear_player_abilities(&mut players);

    assert!(
        players
            .iter()
            .all(|player| player.equipped_ability.is_none())
    );

}

#[test]
fn ability_esp_draws_only_the_ability_pill() {
    let player = PlayerData {
        equipped_ability: Some("Rapture".to_string()),
        ..Default::default()
    };
    let settings = BladeBallEspSettings {
        enabled: true,
        ability_esp: true,
        ability_esp_color: "#FF6B6B".to_string(),
    };
    let mut frame = RenderFrame {
        width: 800,
        height: 600,
        ..Default::default()
    };

    draw_label(
        &mut frame,
        &player,
        Vec2 { x: 300.0, y: 200.0 },
        Vec2 { x: 400.0, y: 500.0 },
        &settings,
    );

    assert!(
        frame
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::FilledRoundedRect { .. }))
    );
    assert!(frame.commands.iter().any(|command| {
        matches!(
            command,
            DrawCommand::TextLine { segments, .. }
                if segments.iter().any(|segment| segment.text == "Rapture"
                    && segment.color == [255, 107, 107, 255])
        )
    }));
    assert!(
        !frame
            .commands
            .iter()
            .any(|command| { matches!(command, DrawCommand::AvatarCircle { .. }) })
    );
}

#[test]
fn disabled_ability_esp_does_not_draw() {
    let player = PlayerData {
        equipped_ability: Some("Rapture".to_string()),
        ..Default::default()
    };
    let mut frame = RenderFrame {
        width: 800,
        height: 600,
        ..Default::default()
    };

    draw_frame(
        &mut frame,
        &[ProjectedPlayer {
            player: &player,
            projection: crate::games::esp::CoreProjection {
                top: Vec2::default(),
                bottom: Vec2::default(),
                center: Vec2::default(),
                min: Vec2::default(),
                max: Vec2::default(),
            },
        }],
        WindowBounds {
            width: 800,
            height: 600,
            ..Default::default()
        },
        &BladeBallEspSettings::default(),
    );

    assert!(frame.commands.is_empty());
}
