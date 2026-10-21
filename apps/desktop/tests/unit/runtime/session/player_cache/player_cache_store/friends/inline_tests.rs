use super::*;

fn snapshot() -> FriendSnapshot {

    FriendSnapshot {
        user_ids: Arc::new(HashSet::from([20])),
        user_names: Arc::new(HashSet::from(["friendly_name".to_string()])),
        updated_at_ms: 1,
    }

}

#[test]
fn matches_human_friends_by_user_id() {

    let player = PlayerSnapshot { user_id: Some(20), ..Default::default() };

    assert!(snapshot().matches(&player));

}

#[test]
fn matches_hypershot_friend_bots_by_username() {

    let player = PlayerSnapshot {
        name: "Friendly_Name__Bot".to_string(),
        bot: true,
        control: crate::services::players::PlayerControlState { profile_actor: true, ..Default::default() },
        ..Default::default()
    };

    assert!(snapshot().matches(&player));

}

#[test]
fn generic_bots_do_not_borrow_a_human_friend_identity() {

    let player = PlayerSnapshot {
        name: "Friendly_Name__Bot".to_string(),
        bot: true,
        ..Default::default()
    };

    assert!(!snapshot().matches(&player));

}
