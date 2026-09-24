use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(place_id: u64) -> RankedSnapshot {
        RankedSnapshot {
            universe_id: BLADE_BALL_UNIVERSE_ID,
            place_id,
            selected_game: 0,
            data_ready: true,
            game_loaded: true,
            display_name: "Player".to_string(),
            elo: Some(1_000),
            player_names: vec!["Player".to_string(), "Other".to_string()],
        }
    }

    #[test]
    fn classifies_recovered_ranked_places() {
        assert_eq!(
            classify(&snapshot(RANKED_LOBBY_PLACE_ID)),
            RankedPhase::Lobby
        );
        assert_eq!(
            classify(&snapshot(RANKED_MATCH_PLACE_ID)),
            RankedPhase::Match
        );
        assert_eq!(classify(&snapshot(1)), RankedPhase::Unsupported);
        assert_eq!(
            classify(&RankedSnapshot {
                selected_game: 1,
                ..snapshot(RANKED_LOBBY_PLACE_ID)
            }),
            RankedPhase::Unsupported
        );
    }

    #[test]
    fn tracks_lobby_match_stability_and_elo_delta() {
        let mut engine = RankedTrackerEngine::default();
        let settings = RankedTrackerSettings {
            enabled: true,
            webhook_url: String::new(),
        };
        let lobby = engine.tick(snapshot(RANKED_LOBBY_PLACE_ID), &settings);
        assert_eq!(lobby.last_event.as_deref(), Some("lobby_captured"));

        let mut state = engine.tick(snapshot(RANKED_MATCH_PLACE_ID), &settings);
        for _ in 1..30 {
            state = engine.tick(snapshot(RANKED_MATCH_PLACE_ID), &settings);
        }
        assert_eq!(state.last_event.as_deref(), Some("match_roster_stable"));

        let mut completed = snapshot(RANKED_LOBBY_PLACE_ID);
        completed.elo = Some(1_025);
        let state = engine.tick(completed, &settings);
        assert_eq!(state.elo_delta, Some(25));
        assert_eq!(state.last_event.as_deref(), Some("match_completed"));
    }
}
