import { get_hotkeys } from "../../lib/input/__hotkeys";
import { shallow_equal } from "../../lib/settings/__use_settings";
import type { settings_snapshot } from "../../lib/settings/__store";

/**begin select_shell */
export function select_shell(snapshot: settings_snapshot) {

  return {
    behavior: snapshot.state?.settings.application.preferences.behavior,
    cleanup: snapshot.state?.cleanup_receipt,
    has_state: Boolean(snapshot.state),
    hotkeys: get_hotkeys(snapshot.state),
    interface: snapshot.state?.settings.application.preferences.interface,
    keybinds: snapshot.state?.settings.application.preferences.keybinds,
    menu_open: snapshot.state?.menu_open,
    panic_stopped: snapshot.state?.panic_stopped,
    save_state: snapshot.save_state,
    target_generation: snapshot.state?.target_generation,
    selected_game: snapshot.state?.selected_game,
    universal: snapshot.state?.settings.universal
  };

}

/**begin same_shell */
export function same_shell(left: ReturnType<typeof select_shell>, right: ReturnType<typeof select_shell>) {

  return (

    left.behavior === right.behavior &&
    left.has_state === right.has_state &&
    left.interface === right.interface &&
    left.keybinds === right.keybinds &&
    left.menu_open === right.menu_open &&
    left.panic_stopped === right.panic_stopped &&
    left.save_state === right.save_state &&
    left.target_generation === right.target_generation &&
    left.selected_game === right.selected_game &&
    left.universal === right.universal &&
    Boolean(left.cleanup) === Boolean(right.cleanup) &&
    left.cleanup?.status === right.cleanup?.status &&
    shallow_equal(left.cleanup?.pending, right.cleanup?.pending) &&
    shallow_equal(left.cleanup?.errors, right.cleanup?.errors) &&
    left.hotkeys.length === right.hotkeys.length &&
    left.hotkeys.every((item, index) => shallow_equal(item, right.hotkeys[index]))

  );

}
