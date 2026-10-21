use super::*;

fn addresses() -> ResolvedAddresses {

    ResolvedAddresses {
        data_model: 1,
        render_engine: 2,
        workspace: 3,
        players: 4,
        local_player: 5,
        ping: None,
    }

}

#[test]
fn player_owner_changes_on_each_shared_hierarchy_owner() {

    let previous = addresses();
    for field in 0..4 {

        let mut next = previous.clone();
        match field {

            0 => next.data_model += 1,
            1 => next.workspace += 1,
            2 => next.players += 1,
            3 => next.local_player += 1,
            _ => unreachable!(),

        }
        assert!(player_owner_changed(&previous, &next));

    }

}

#[test]
fn routine_resolution_and_render_engine_changes_preserve_player_owner() {

    let previous = addresses();
    assert!(!player_owner_changed(&previous, &previous.clone()));
    let mut next = previous.clone();
    next.render_engine += 1;
    assert!(!player_owner_changed(&previous, &next));

}
