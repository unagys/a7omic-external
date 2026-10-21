use super::*;
use crate::settings::KeybindSettings;

#[test]
fn menu_hotkey_uses_the_selected_key_and_toggles_once_per_press() {

    let mut key = MenuKey::default();
    let mut settings = KeybindSettings { menu_keybind: 0x76, ..Default::default() };
    let mut open = false;

    for (down, expected) in [(true, Some(true)), (true, None), (false, None), (true, Some(false))] {

        let next = key.poll(&settings, open, true, |keybind| {

            assert_eq!(keybind, 0x76);
            down

        });

        assert_eq!(next, expected);
        if let Some(next) = next {
            open = next;
        }

    }
    settings.menu_keybind = 6;
    assert_eq!(
        key.poll(&settings, open, true, |keybind| keybind == 6),
        Some(true)
    );

}

#[test]
fn menu_hotkey_hold_closes_on_release() {

    let mut key = MenuKey::default();
    let settings = KeybindSettings { menu_key_mode: FeatureMode::Hold, ..Default::default() };

    assert_eq!(key.poll(&settings, false, true, |_| true), Some(true));
    assert_eq!(key.poll(&settings, true, true, |_| true), None);
    assert_eq!(key.poll(&settings, true, true, |_| false), Some(false));

}

#[test]
fn disabled_or_unbound_menu_hotkeys_do_not_read_input() {

    let mut key = MenuKey::default();
    let mut settings = KeybindSettings { menu_key_enabled: false, ..Default::default() };

    assert_eq!(
        key.poll(&settings, true, true, |_| panic!("disabled input read")),
        None
    );
    settings.menu_key_enabled = true;
    settings.menu_keybind = 0;
    settings.menu_key_mode = FeatureMode::Hold;
    assert_eq!(
        key.poll(&settings, true, true, |_| panic!("unbound input read")),
        None
    );

}

#[test]
fn a_press_outside_the_menu_focus_gate_is_not_replayed() {

    let mut key = MenuKey::default();
    let settings = KeybindSettings::default();

    assert_eq!(key.poll(&settings, false, false, |_| true), None);
    assert_eq!(key.poll(&settings, false, true, |_| true), None);
    assert_eq!(key.poll(&settings, false, true, |_| false), None);
    assert_eq!(key.poll(&settings, false, true, |_| true), Some(true));

}

#[test]
fn panic_key_fires_once_per_press_and_does_not_replay_captured_input() {

    let mut key = MenuKey::default();
    let settings = crate::settings::KeybindSettings::default();

    assert!(!key.poll_panic(&settings, false, |keybind| {
        assert_eq!(keybind, 123);
        true
    }));
    assert!(!key.poll_panic(&settings, true, |_| true));
    assert!(!key.poll_panic(&settings, true, |_| false));
    assert!(key.poll_panic(&settings, true, |_| true));
    assert!(!key.poll_panic(&settings, true, |_| true));

}

#[test]
fn global_shortcuts_disable_menu_and_panic_input() {

    let mut key = MenuKey::default();
    let settings = crate::settings::KeybindSettings { global_shortcuts: false, ..Default::default() };

    assert_eq!(
        key.poll(&settings, false, true, |_| panic!("menu read")),
        None
    );
    assert!(!key.poll_panic(&settings, true, |_| panic!("panic read")));

}

#[test]
fn v2_window_does_not_compete_for_the_menu_key() {

    let mut polls = 0;

    let focused = poll_runtime_menu(false, || {

        polls += 1;
        Some(true)

    });

    assert!(!focused);
    assert_eq!(polls, 0);

}
