use super::*;
use crate::services::players::{PlayerControlState, PlayerKey};

fn killer() -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey { player_address: 1, generation: 1 },
        character_address: 2,
        team_name: Some("Killer".into()),
        health: 100.0,
        max_health: 100.0,
        state_updated_at_ms: 1_000,
        updated_at_ms: 1_100,
        sequence: 8,
        control: PlayerControlState {
            spear_count: Some(3),
            spear_passive: Some(true),
            ..Default::default()
        },
        ..Default::default()
    }

}

#[test]
fn observed_resources_do_not_claim_overall_weapon_readiness() {

    let mut player = killer();
    assert_eq!(label(&player, 1_100), "Spears 3 · Passive ready");
    player.control.spear_count = Some(0);
    assert_eq!(label(&player, 1_100), "Spears 0 · Passive ready");
    player.control.spear_passive = Some(false);
    assert_eq!(label(&player, 1_100), "Spears 0 · Passive inactive");
    player.control.spear_passive = None;
    assert_eq!(label(&player, 1_100), "Spears 0 · Passive unknown");
    player.control.spear_count = None;
    player.control.spear_passive = Some(true);
    assert_eq!(label(&player, 1_100), "Spears unknown · Passive ready");
    player.control.spear_passive = Some(false);
    assert_eq!(label(&player, 1_100), "Spears unknown · Passive inactive");
    player.control.spear_passive = None;
    assert_eq!(label(&player, 1_100), "Readiness unknown");

}

#[test]
fn current_motion_cannot_renew_expired_or_future_resource_state() {

    let mut player = killer();
    player.updated_at_ms = 1_501;
    assert_eq!(label(&player, 1_500), "Spears 3 · Passive ready");
    assert_eq!(label(&player, 1_501), "Readiness unknown");
    for timestamp in [0, 1_502] {

        player.state_updated_at_ms = timestamp;
        assert_eq!(label(&player, 1_501), "Readiness unknown");

    }

}

#[test]
fn replaced_or_ineligible_actors_do_not_retain_a_resource_label() {

    let base = killer();
    let mut player = base.clone();
    player.character_address = 0;
    assert_eq!(label(&player, 1_100), "Readiness unknown");
    player = base.clone();
    player.key.generation = 0;
    assert_eq!(label(&player, 1_100), "Readiness unknown");
    player = base.clone();
    player.health = 0.0;
    assert_eq!(label(&player, 1_100), "Readiness unknown");
    player = base;
    player.team_name = Some("Survivors".into());
    assert_eq!(label(&player, 1_100), "Readiness unknown");

}

#[test]
#[ignore = "reads current verified VD resource attributes without input"]
fn read_live_item_resources() {

    use crate::offsets;
    use crate::process::{TargetProcess, read_value};
    use crate::sdk::Instance;
    use crate::services::players::CharacterHealth;

    let process = TargetProcess::attach(crate::auth_services::AuthService::new(crate::auth::AuthControl::default()))
        .expect("attach verified target");
    let fake = read_value::<usize>(&process, process.module_base + offsets::fake_data_model::__pointer)
        .expect("read fake model");
    let data_model =
        read_value::<usize>(&process, fake + offsets::fake_data_model::__real_data_model).expect("read data model");
    let players = Instance::new(&process, data_model)
        .find_class("Players")
        .expect("read services")
        .expect("find Players");
    let local =
        read_value::<usize>(&process, players.address + offsets::player::__local_player).expect("read local player");
    let mut samples = Vec::new();
    for player in players.children().expect("read players") {

        let Some(character) = player.model().expect("read current character") else {
            continue;
        };
        let team = read_value::<usize>(&process, player.address + offsets::player::__team)
            .ok()
            .filter(|address| *address != 0)
            .and_then(|address| Instance::new(&process, address).name().ok());
        let control = super::super::status_reader::read_actor_state(
            &process,
            character.address,
            CharacterHealth { current: None, maximum: None },
        )
        .1;
        if player.model().ok().flatten().map(|model| model.address) != Some(character.address) {
            continue;
        }
        samples.push(serde_json::json!({
            "player": format!("0x{:x}", player.address),
            "character": format!("0x{:x}", character.address),
            "local": player.address == local,
            "team": team,
            "spear_count": control.spear_count,
            "spear_passive": control.spear_passive,
        }));

    }
    let receipt = serde_json::json!({ "at_ms": crate::shared::time::unix_ms(), "samples": samples });
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repository root")
        .join("work/vd_item_resources_live_sep7.json");
    std::fs::write(&path, serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
    assert!(!receipt["samples"].as_array().unwrap().is_empty());
    eprintln!("resource observation receipt={}", path.display());

}
