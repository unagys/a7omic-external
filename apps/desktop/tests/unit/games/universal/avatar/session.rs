use super::*;

fn input() -> AvatarSessionInput {

    AvatarSessionInput {
        expected_revision: "1".into(),
        player: PathBuf::from("C:/missing/RobloxPlayerBeta.exe"),
        player_sha256: "a".repeat(64),
        recovery: PathBuf::from("C:/missing/avatar_recovery"),
        place_id: Some(7041939546),
        redirects: vec![AssetRedirect::new(115222697710464, 138824543245265).unwrap()],
        appearance: false,
    }

}

#[test]
fn rejects_invalid_launch_plan_before_starting_a_worker() {

    let control = SessionControl::default();
    let mut request = input();
    request.player_sha256 = "invalid".into();
    assert!(control.start(request, 2584360064, "b".repeat(64), None, Arc::new(|| Ok(()))).is_err());
    assert!(control.state().unwrap().is_none());
    let mut request = input();
    request.recovery = PathBuf::from("relative");
    assert!(control.start(request, 2584360064, "b".repeat(64), None, Arc::new(|| Ok(()))).is_err());
    assert!(control.state().unwrap().is_none());

}

#[test]
fn revoked_owner_does_not_queue_or_touch_player_files() {

    let control = SessionControl::default();
    let Err(error) = control.start(input(), 2584360064, "b".repeat(64), None, Arc::new(|| Err("revoked".into())))
    else {
        panic!("a revoked owner queued an avatar session");
    };
    assert_eq!(error, "revoked");
    assert!(control.state().unwrap().is_none());

}

#[test]
fn recovery_record_preserves_an_occupied_file() {

    let directory = std::env::temp_dir().join(format!("a7mc-avatar-session-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("result.json");
    std::fs::write(&path, b"independent").unwrap();
    assert!(save(&directory, "result.json", &serde_json::json!({"changed":true})).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"independent");
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(directory).unwrap();

}

#[test]
fn stop_preserves_terminal_status_while_worker_is_still_finishing() {

    for status in ["stopped", "recovery_required"] {

        let control = SessionControl::default();
        let state = Arc::new(Mutex::new(AvatarSessionState {
            revision: "owned".into(),
            status: status.into(),
            user_id: 2584360064,
            profile_sha256: "b".repeat(64),
            pid: None,
            proxy_revision: None,
            recovery: input().recovery,
            trust: None,
            cache: None,
            error: None,
            source_user_id: None,
            appearance: None,
            model: None,
            full_avatar_verified: false,
        }));
        let (cancel, receiver) = watch::channel(false);
        let (finish, waiting) = std::sync::mpsc::channel::<()>();
        let worker = thread::spawn(move || {
            let _ = waiting.recv();
        });
        *control.run.lock().unwrap() = Some(Run {
            state,
            cancel,
            thread: worker,
            appearance: Arc::new(Mutex::new(None)),
        });
        assert_eq!(control.stop("owned").unwrap().status, status);
        assert!(!*receiver.borrow());
        assert!(control.stop("stale").is_err());
        finish.send(()).unwrap();

    }

}

#[test]
fn owned_child_cleanup_recovers_a_poisoned_mutex() {

    use std::os::windows::process::CommandExt;
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .arg("--list")
        .creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let owner = Arc::new(Mutex::new(child));
    let poisoned = owner.clone();
    assert!(thread::spawn(move || {
        let _child = poisoned.lock().unwrap();
        panic!("simulate a failed child owner");
    }).join().is_err());
    let mut resources = Resources { child: Some(owner), proxy: None, trust: None, cache: None };
    resources.close_child().unwrap();
    assert!(resources.child.is_none());

}

#[test]
fn closed_cancel_channel_is_shutdown_instead_of_an_immediate_retry_loop() {

    let (sender, receiver) = watch::channel(false);
    assert!(!cancelled(&receiver));
    drop(sender);
    assert!(cancelled(&receiver));

}

#[test]
fn appearance_plan_requires_pinned_layout_and_cannot_mix_resource_routes_or_frontend_proof() {

    let mut request = input();
    request.appearance = true;
    request.player_sha256 = super::super::scene::executable_sha256.into();
    assert!(request.check().is_err());
    request.redirects.clear();
    request.check().unwrap();
    request.player_sha256 = "b".repeat(64);
    assert!(request.check().is_err());
    let value = serde_json::json!({
        "expectedRevision":"1", "player":request.player, "playerSha256":super::super::scene::executable_sha256,
        "recovery":request.recovery, "placeId":7041939546u64, "appearance":true, "sourceUserId":7,
        "ownerFences":[{"address":65536,"expected":7}]
    });
    assert!(serde_json::from_value::<AvatarSessionInput>(value).is_err());

}

#[test]
fn waiting_source_states_can_be_stopped_and_cannot_change_query_phase() {

    for status in ["waiting_source", "waiting_avatar_request"] {

        let control = SessionControl::default();
        let state = Arc::new(Mutex::new(AvatarSessionState {
            revision: "owned".into(),
            status: status.into(),
            user_id: 2584360064,
            profile_sha256: "b".repeat(64),
            pid: None,
            proxy_revision: None,
            recovery: input().recovery,
            trust: None,
            cache: None,
            error: None,
            source_user_id: None,
            appearance: None,
            model: None,
            full_avatar_verified: false,
        }));
        let (cancel, receiver) = watch::channel(false);
        let (finish, waiting) = std::sync::mpsc::channel::<()>();
        let worker = thread::spawn(move || {
            let _ = waiting.recv();
        });
        *control.run.lock().unwrap() = Some(Run {
            state,
            cancel,
            thread: worker,
            appearance: Arc::new(Mutex::new(None)),
        });
        assert!(control.set_appearance("owned", true).is_err());
        assert!(control.set_appearance("stale", false).is_err());
        assert_eq!(control.stop("owned").unwrap().status, "restoring");
        assert!(*receiver.borrow());
        finish.send(()).unwrap();

    }

}
