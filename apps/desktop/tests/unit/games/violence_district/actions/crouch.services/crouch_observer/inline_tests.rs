use super::*;

fn sample(id: u64, playing: bool, time_position: f32) -> AnimationSample {

    AnimationSample {
        address: 0x1000,
        node: 0x2000,
        animation: 0x3000,
        id,
        playing,
        looped: false,
        time_position,
        speed: 1.0,
        named_attack: false,
    }

}

#[test]
fn only_the_exact_active_abyss_attack_arms_crouch() {

    let now = Instant::now();
    let mut actor = Actor::default();
    assert_eq!(
        sample_attack(&[sample(__abyss_attack, true, 0.05)], &mut actor, now),
        Some(1)
    );
    assert_eq!(
        sample_attack(&[sample(74968262036854, true, 0.05)], &mut actor, now),
        None
    );
    assert_eq!(
        sample_attack(
            &[sample(__abyss_attack, false, 0.05)],
            &mut actor,
            now + __clock_age + Duration::from_millis(1)
        ),
        None
    );

}

#[test]
fn a_restarted_track_gets_a_new_generation_without_a_release_delay() {

    let now = Instant::now();
    let mut actor = Actor::default();
    assert_eq!(
        sample_attack(&[sample(__abyss_attack, true, 0.10)], &mut actor, now),
        Some(1)
    );
    assert_eq!(
        sample_attack(
            &[sample(__abyss_attack, true, 0.30)],
            &mut actor,
            now + Duration::from_millis(10)
        ),
        Some(1)
    );
    assert_eq!(
        sample_attack(
            &[sample(__abyss_attack, true, 0.02)],
            &mut actor,
            now + Duration::from_millis(20)
        ),
        Some(2)
    );

}

#[test]
fn looped_or_invalid_clock_samples_never_arm_crouch() {

    let now = Instant::now();
    let mut actor = Actor::default();
    let mut track = sample(__abyss_attack, true, 0.05);
    track.looped = true;
    assert_eq!(sample_attack(&[track], &mut actor, now), None);
    track.looped = false;
    track.speed = 0.0;
    assert_eq!(sample_attack(&[track], &mut actor, now), None);
    track.speed = 1.0;
    track.time_position = f32::NAN;
    assert_eq!(sample_attack(&[track], &mut actor, now), None);

}

#[test]
#[ignore = "reads the current verified Violence District round without submitting input"]
fn read_live_auto_crouch_observer() {

    let process = TargetProcess::attach(crate::auth_services::AuthService::new(crate::auth::AuthControl::default()))
        .expect("attach verified target");
    let fake = read_value::<usize>(&process, process.module_base + offsets::fake_data_model::__pointer)
        .expect("read fake data model");
    let data_model =
        read_value::<usize>(&process, fake + offsets::fake_data_model::__real_data_model).expect("read data model");
    let players = Instance::new(&process, data_model)
        .find_class("Players")
        .expect("enumerate data model")
        .expect("find Players");
    let local_address =
        read_value::<usize>(&process, players.address + offsets::player::__local_player).expect("read local player");
    let local_player = Instance::new(&process, local_address);
    let local_character = local_player.model().expect("read local character").expect("current local character");
    let local_root = local_character
        .find_child("HumanoidRootPart")
        .expect("enumerate local character")
        .expect("find local root");
    let local_position = local_root.position().expect("read local root position").expect("current local root position");
    let team_name = |player: Instance<'_>| {

        let team = read_value::<usize>(&process, player.address + offsets::player::__team).ok()?;
        (team != 0).then(|| Instance::new(&process, team).name().ok()).flatten()

    };
    let local_team = team_name(local_player);
    let attributes = |instance: Instance<'_>| {

        match instance.typed_attributes() {

            Ok(Some(values)) => serde_json::json!({
                "read": "available",
                "crouchtoggle": values.get("crouchtoggle").map(|value| format!("{value:?}")),
                "Crouchingserver": values.get("Crouchingserver").map(|value| format!("{value:?}")),
                "Crouching": values.get("Crouching").map(|value| format!("{value:?}")),
            }),
            Ok(None) => serde_json::json!({ "read": "unavailable" }),
            Err(error) => serde_json::json!({ "read": "failed", "error": error.to_string() }),

        }

    };
    let initial_attributes = serde_json::json!({
        "player": attributes(local_player),
        "character": attributes(local_character),
    });
    let mut threats = Vec::new();
    let mut threat_receipt = Vec::new();
    for player in players.children().expect("enumerate players") {

        if player.address == local_address || team_name(player) != Some("Killer".into()) {
            continue;
        }
        let Some(character) = player.model().expect("read candidate character") else {
            continue;
        };
        let Some(root) = character.find_child("HumanoidRootPart").expect("enumerate candidate character") else {
            continue;
        };
        let Some(position) = root.position().expect("read candidate position") else {
            continue;
        };
        let distance = position.distance(local_position);
        let key = PlayerKey { player_address: player.address, generation: 1 };
        threats.push(ThreatRequest { player: key, character: character.address, distance });
        threat_receipt.push(serde_json::json!({
            "player": format!("0x{:x}", player.address),
            "character": format!("0x{:x}", character.address),
            "distance": distance,
        }));

    }
    threats.sort_by(|left, right| left.distance.total_cmp(&right.distance));
    let threats: Arc<[ThreatRequest]> = threats.into();
    let observer =
        CrouchObserver::spawn(process.try_clone_reader().expect("clone target reader")).expect("start crouch observer");
    let local_key = PlayerKey { player_address: local_address, generation: 1 };
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut samples = Vec::new();
    while Instant::now() < deadline {

        if let Some(sample) = observer.refresh(local_key, local_character.address, Arc::clone(&threats)) {
            samples.push(serde_json::json!({
                "fresh": sample.fresh(Instant::now()),
                "reliable": sample.reliable,
                "read_us": sample.read_span.as_micros(),
                "toggle": sample.state.toggle,
                "crouching": sample.state.crouching,
                "attack": sample.attack.map(|attack| serde_json::json!({
                    "player": format!("0x{:x}", attack.player.player_address),
                    "character": format!("0x{:x}", attack.character),
                    "generation": attack.generation,
                })),
            }));
        }
        std::thread::sleep(Duration::from_millis(5));

    }
    let receipt = serde_json::json!({
        "local_team": local_team,
        "local_player": format!("0x{local_address:x}"),
        "local_character": format!("0x{:x}", local_character.address),
        "initial_attributes": initial_attributes,
        "final_attributes": {
            "player": attributes(local_player),
            "character": attributes(local_character),
        },
        "threats": threat_receipt,
        "samples": samples,
    });
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repository root")
        .join("work/vd_auto_crouch_live_observer.json");
    std::fs::write(&path, serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
    eprintln!(
        "auto crouch observer: team={local_team:?} threats={} samples={} receipt={}",
        threats.len(),
        receipt["samples"].as_array().map_or(0, Vec::len),
        path.display(),
    );
    assert!(!receipt["samples"].as_array().unwrap().is_empty());

}
