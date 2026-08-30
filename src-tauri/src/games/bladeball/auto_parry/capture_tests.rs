use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::games::game_observer::{
    GameObserverProvenance, GameObserverStart, GameObserverStartDto,
};
use crate::shared::shared_math::Vec3;

use super::capture::CaptureRuntime;
use super::reader::{BallGeneration, BallSnapshot};
use super::{AutoParryDecisionReceipt, AutoParryDecisionStatus};

fn test_workspace(label: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("Tauri crate must live under the project root")
        .join("work")
        .join("bladeball_observer_tests")
        .join(format!(
            "{label}-{}-{}",
            std::process::id(),
            crate::shared::time::unix_ms()
        ));
    fs::create_dir_all(root.join("src-tauri")).unwrap();
    fs::write(root.join("src-tauri").join("Cargo.toml"), "[package]\n").unwrap();
    root
}

fn observer_start(workspace_root: &Path, run_id: &str) -> GameObserverStart {
    GameObserverStart {
        request: GameObserverStartDto {
            run_id: run_id.to_string(),
        },
        workspace_root: workspace_root.to_path_buf(),
        provenance: GameObserverProvenance {
            target_pid: 4242,
            target_version: "version-test".to_string(),
            target_executable: "RobloxPlayerBeta.exe".to_string(),
            target_sha256: "a".repeat(64),
            target_identity_verified: true,
            universe_id: Some(4_777_817_887),
            place_id: Some(13772394625),
            auth_active: true,
            auth_build_id: "build-test".to_string(),
            auth_generation: "7".to_string(),
        },
    }
}

fn generation() -> BallGeneration {
    BallGeneration {
        balls: vec![BallSnapshot {
            ball: 0x1234,
            real_ball: true,
            target: "sensitive_player_name".to_string(),
            ball_position: Vec3 {
                x: 1.25,
                y: -2.5,
                z: 3.75,
            },
            ball_velocity: Vec3 {
                x: -4.5,
                y: 5.25,
                z: -6.75,
            },
        }],
        local_player: "sensitive_player_name".to_string(),
        player_position: Vec3 {
            x: 10.0,
            y: 20.0,
            z: 30.0,
        },
        ping_ms: 41.5,
        cooldown_active: Some(false),
    }
}

fn receipt(sequence: u64, speed: f32) -> AutoParryDecisionReceipt {
    AutoParryDecisionReceipt {
        sequence,
        status: AutoParryDecisionStatus::Tracking,
        enabled: true,
        candidate_count: 1,
        ball: Some(0x1234),
        real_ball: Some(true),
        raw_target: Some("sensitive_player_name".to_string()),
        local_player: Some("sensitive_player_name".to_string()),
        local_target: true,
        speed: Some(speed),
        distance: Some(12.25),
        ..Default::default()
    }
}

#[test]
fn observer_writes_ordered_redacted_publications_and_a_complete_artifact() {
    let workspace = test_workspace("ordered-clean");
    let mut capture = CaptureRuntime::default();
    capture
        .start(observer_start(&workspace, "ordered-clean"))
        .unwrap();
    let publisher = capture.publisher().unwrap();
    let generation = generation();

    publisher.publish(Some(&generation), &receipt(7, 3.5));
    publisher.publish(Some(&generation), &receipt(8, 7.25));
    let status = capture.stop(true).unwrap();

    assert!(!status.active);
    assert!(status.complete);
    assert_eq!(status.attempted, 2);
    assert_eq!(status.enqueued, 2);
    assert_eq!(status.written, 2);
    assert_eq!(status.dropped, 0);
    assert_eq!(status.oversize, 0);
    assert_eq!(status.writer_errors, 0);
    assert_eq!(status.publication_sha256.as_deref().map(str::len), Some(64));

    let artifact = workspace.join(status.artifact_path.as_deref().unwrap());
    let publications = fs::read_to_string(artifact.join("publications.v1.jsonl")).unwrap();
    let rows = publications
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["capture_sequence"], 1);
    assert_eq!(rows[1]["capture_sequence"], 2);
    assert_eq!(rows[0]["decision"]["sequence"], 7);
    assert_eq!(rows[1]["decision"]["sequence"], 8);
    assert_eq!(rows[0]["decision"]["speed_bits"], 3.5_f32.to_bits());
    assert_eq!(rows[1]["decision"]["speed_bits"], 7.25_f32.to_bits());
    assert!(!publications.contains("sensitive_player_name"));

    let start = fs::read_to_string(artifact.join("manifest.start.json")).unwrap();
    let end = fs::read_to_string(artifact.join("manifest.end.json")).unwrap();
    assert!(!start.contains("session_id"));
    assert!(!start.contains("device_id"));
    assert!(!start.contains("release_id"));
    assert!(serde_json::from_str::<Value>(&end).unwrap()["complete"] == true);

    fs::remove_dir_all(&workspace).unwrap();
}

#[test]
fn observer_disables_after_one_nonblocking_capacity_drop_without_synthesizing_rows() {
    let workspace = test_workspace("capacity-drop");
    let mut capture = CaptureRuntime::default();
    let resume = capture
        .start_paused(observer_start(&workspace, "capacity-drop"), 1)
        .unwrap();
    let publisher = capture.publisher().unwrap();
    let (done_tx, done_rx) = channel();
    let publish = thread::spawn(move || {
        let generation = generation();
        publisher.publish(Some(&generation), &receipt(20, 1.0));
        publisher.publish(Some(&generation), &receipt(21, 2.0));
        publisher.publish(Some(&generation), &receipt(22, 3.0));
        done_tx.send(()).unwrap();
    });

    let nonblocking = done_rx.recv_timeout(Duration::from_millis(250));
    resume.send(()).unwrap();
    publish.join().unwrap();
    assert!(nonblocking.is_ok(), "publish waited for queue capacity");

    let live = capture.status();
    assert_eq!(live.attempted, 2);
    assert_eq!(live.enqueued, 1);
    assert_eq!(live.dropped, 1);
    assert_eq!(live.last_error.as_deref(), Some("capture_queue_full"));

    let status = capture.stop(true).unwrap();
    assert!(!status.active);
    assert!(!status.complete);
    assert_eq!(status.attempted, 2);
    assert_eq!(status.enqueued, 1);
    assert_eq!(status.written, 1);
    assert_eq!(status.dropped, 1);
    assert_eq!(status.oversize, 0);
    assert_eq!(status.writer_errors, 0);

    let artifact = workspace.join(status.artifact_path.as_deref().unwrap());
    let publications = fs::read_to_string(artifact.join("publications.v1.jsonl")).unwrap();
    let rows = publications
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["capture_sequence"], 1);
    assert_eq!(rows[0]["decision"]["sequence"], 20);

    let end = fs::read_to_string(artifact.join("manifest.end.json")).unwrap();
    let end = serde_json::from_str::<Value>(&end).unwrap();
    assert_eq!(end["complete"], false);
    assert_eq!(end["attempted"], 2);
    assert_eq!(end["enqueued"], 1);
    assert_eq!(end["written"], 1);
    assert_eq!(end["dropped"], 1);

    fs::remove_dir_all(&workspace).unwrap();
}
