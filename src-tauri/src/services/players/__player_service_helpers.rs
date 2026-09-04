use std::collections::HashSet;

use crate::services::signal::Signal;

use super::{PlayerIdentity, PlayerKey, PlayerSnapshot, PlayerValueChanged};

pub(super) fn identity(player: &PlayerSnapshot) -> PlayerIdentity {
    PlayerIdentity {
        name: player.name.clone(),
        display_name: player.display_name.clone(),
        bot: player.bot,
        staff_signal: player.staff_signal,
    }
}

pub(super) fn validate_roster(players: &[PlayerSnapshot]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for player in players {
        if player.key.player_address == 0 || player.character_address == 0 {
            return Err("player roster contains an invalid address".to_string());
        }
        if !seen.insert(player.key.player_address) {
            return Err("player roster contains a duplicate player".to_string());
        }
    }
    Ok(())
}

pub(super) fn emit_value<T: Clone + PartialEq + 'static>(
    signal: &Signal<PlayerValueChanged<T>>,
    player: PlayerKey,
    previous: &T,
    current: &T,
    updated_at_ms: u64,
    sequence: u64,
) {
    if previous == current {
        return;
    }
    signal.emit(&PlayerValueChanged {
        player,
        previous: previous.clone(),
        current: current.clone(),
        updated_at_ms,
        sequence,
    });
}

pub(super) fn emit_change<T: Clone + PartialEq + 'static>(
    signal: &Signal<PlayerValueChanged<T>>,
    player: PlayerKey,
    previous: &mut T,
    current: T,
    updated_at_ms: u64,
    sequence: u64,
) -> bool {
    if *previous == current {
        return false;
    }
    let event = PlayerValueChanged {
        player,
        previous: previous.clone(),
        current: current.clone(),
        updated_at_ms,
        sequence,
    };
    *previous = current;
    signal.emit(&event);
    true
}
