use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::games::game_observer::{
    GameObserverErrorCode, GameObserverPhase, GameObserverProvenance, GameObserverStart,
    GameObserverStartDto, GameObserverStopReason,
};
use crate::shared::shared_math::Vec3;

use super::capture::CaptureRuntime;
use super::reader_types::{BallGeneration, BallSnapshot, BallSource};
use super::{AutoParryDecisionReceipt, AutoParryDecisionStatus};

fn test_artifact_root(label: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("Tauri crate must live under the project root")
        .join("work")
        .join("bladeball_observer_tests")
        .join(format!(
            "{label}-{}-{}",
            std::process::id(),
            crate::shared::time::unix_ms()
        ))
}

fn observer_start(artifact_root: &Path, run_id: &str) -> GameObserverStart {
    GameObserverStart {
        request: GameObserverStartDto {
            run_id: run_id.to_string(),
        },
        artifact_root: artifact_root.to_path_buf(),
        provenance: GameObserverProvenance {
            target_pid: 4242,
            target_version: "version-test".to_string(),
            target_executable: "RobloxPlayerBeta.exe".to_string(),
            target_identity_verified: true,
            universe_id: Some(4_777_817_887),
            place_id: Some(13772394625),
            auth_active: true,
            auth_build_id: "build-test".to_string(),
            auth_generation: "7".to_string(),
        },
        target_hwnd: 0x1234,
        target_identity_token: 7,
    }
}

fn generation() -> BallGeneration {
    BallGeneration {
        balls: vec![BallSnapshot {
            ball: 0x1234,
            source: BallSource::Normal,
            real_ball: true,
            pulsed: Some(false),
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
        nearest_alive: None,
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
        pulsed: Some(false),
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
    let artifact_root = test_artifact_root("ordered-clean");
    let mut capture = CaptureRuntime::default();
    capture
        .start(observer_start(&artifact_root, "ordered-clean"))
        .unwrap();
    let publisher = capture.publisher().unwrap();
    let generation = generation();

    publisher.publish(Some(&generation), &receipt(7, 3.5));
    publisher.publish(Some(&generation), &receipt(8, 7.25));
    let status = capture.stop(true).unwrap();

    assert_eq!(status.phase, GameObserverPhase::Finished);
    assert_eq!(status.stop_reason, Some(GameObserverStopReason::Explicit));
    assert_eq!(status.attempted, 2);
    assert_eq!(status.enqueued, 2);
    assert_eq!(status.written, 2);
    assert_eq!(status.dropped, 0);
    assert_eq!(status.oversize, 0);
    assert_eq!(status.writer_errors, 0);
    assert_eq!(status.publication_sha256.as_deref().map(str::len), Some(64));

    let artifact = artifact_root.join(status.artifact_path.as_deref().unwrap());
    let publications = fs::read_to_string(artifact.join("publications.v2.jsonl")).unwrap();
    let rows = publications
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["capture_sequence"], 1);
    assert_eq!(rows[1]["capture_sequence"], 2);
    assert_eq!(rows[0]["decision"]["sequence"], 7);
    assert_eq!(rows[1]["decision"]["sequence"], 8);
    assert_eq!(rows[0]["reader"]["balls"][0]["source"], "normal");
    assert_eq!(rows[0]["reader"]["balls"][0]["pulsed"], false);
    assert_eq!(rows[0]["decision"]["pulsed"], false);
    assert_eq!(rows[0]["decision"]["speed_bits"], 3.5_f32.to_bits());
    assert_eq!(rows[1]["decision"]["speed_bits"], 7.25_f32.to_bits());
    assert!(rows[0]["decision"].get("curve_inverse_inserted").is_some());
    assert!(rows[0]["decision"].get("curve_restored").is_none());
    assert!(!publications.contains("sensitive_player_name"));

    let start = fs::read_to_string(artifact.join("manifest.start.json")).unwrap();
    let end = fs::read_to_string(artifact.join("manifest.end.json")).unwrap();
    assert!(!start.contains("session_id"));
    assert!(!start.contains("device_id"));
    assert!(!start.contains("release_id"));
    let start = serde_json::from_str::<Value>(&start).unwrap();
    let end = serde_json::from_str::<Value>(&end).unwrap();
    assert_eq!(start["schema_version"], 2);
    assert_eq!(end["schema_version"], 2);
    assert_eq!(end["complete"], true);

    fs::remove_dir_all(&artifact_root).unwrap();
}

#[test]
fn observer_disables_after_one_nonblocking_capacity_drop_without_synthesizing_rows() {
    let artifact_root = test_artifact_root("capacity-drop");
    let mut capture = CaptureRuntime::default();
    let resume = capture
        .start_paused(observer_start(&artifact_root, "capacity-drop"), 1)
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
    assert_eq!(live.phase, GameObserverPhase::Failed);
    assert_eq!(
        live.last_error,
        Some(GameObserverErrorCode::CaptureQueueFull)
    );

    let status = capture.stop(true).unwrap();
    assert_eq!(status.phase, GameObserverPhase::Failed);
    assert_eq!(status.stop_reason, Some(GameObserverStopReason::Explicit));
    assert_eq!(
        status.last_error,
        Some(GameObserverErrorCode::CaptureQueueFull)
    );
    assert_eq!(status.attempted, 2);
    assert_eq!(status.enqueued, 1);
    assert_eq!(status.written, 1);
    assert_eq!(status.dropped, 1);
    assert_eq!(status.oversize, 0);
    assert_eq!(status.writer_errors, 0);

    let artifact = artifact_root.join(status.artifact_path.as_deref().unwrap());
    let publications = fs::read_to_string(artifact.join("publications.v2.jsonl")).unwrap();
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
    assert_eq!(end["error"], "capture_queue_full");

    fs::remove_dir_all(&artifact_root).unwrap();
}
