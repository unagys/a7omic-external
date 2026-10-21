use super::*;

#[test]
fn inactive_mouse_calls_do_not_install_a_global_hook() {

    if std::env::var_os("A7OMIC_HOOK_COLD_TEST_CHILD").is_some() {

        disarm_mouse_hook();
        assert!(next_mouse_event().is_none());
        assert!(take_hook_error().is_none());
        assert!(!arm_mouse_hook(windows::Win32::Foundation::HWND::default(), false));
        assert!(!arm_mouse_hook(windows::Win32::Foundation::HWND::default(), true));
        assert!(hook_state.get().is_none(), "inactive cleanup installed the global mouse hook");
        return;

    }

    run_isolated("inactive_mouse_calls_do_not_install_a_global_hook");

}

#[test]
fn mouse_hook_is_removed_and_rearmed_without_input() {

    if std::env::var_os("A7OMIC_HOOK_COLD_TEST_CHILD").is_some() {

        let state = state();
        // a null target prevents interception while exercising the real worker.
        for _ in 0..2 {

            set_armed(state, true);
            wait_applied(state);
            assert!(state.ready.load(Ordering::Acquire), "native hook was not installed: {:?}", take_hook_error());
            disarm_mouse_hook();
            wait_applied(state);
            assert!(!state.ready.load(Ordering::Acquire), "disabled hook is still installed");
            assert!(take_hook_error().is_none());

        }

        for _ in 0..100 {

            set_armed(state, true);
            disarm_mouse_hook();

        }
        wait_applied(state);
        assert!(!state.ready.load(Ordering::Acquire), "stale activation installed a disabled hook");
        assert!(next_mouse_event().is_none());
        assert!(take_hook_error().is_none());
        return;

    }

    run_isolated("mouse_hook_is_removed_and_rearmed_without_input");

}

fn wait_applied(state: &MouseHookState) {

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while state.applied.load(Ordering::Acquire) != state.request.load(Ordering::Acquire) {

        assert!(std::time::Instant::now() < deadline, "mouse hook worker did not consume the latest state");
        std::thread::sleep(std::time::Duration::from_millis(1));

    }

}

fn run_isolated(name: &str) {

    // the singleton needs a fresh process, independent of other engine tests.
    let module = module_path!().split_once("::").unwrap().1;
    let test = format!("{module}::{name}");
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([test.as_str(), "--exact", "--test-threads=1"])
        .env("A7OMIC_HOOK_COLD_TEST_CHILD", "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}\n{}", String::from_utf8_lossy(&output.stderr));
    assert!(stdout.contains("1 passed;"), "isolated hook regression was not discovered: {stdout}");

}
