use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

use super::*;

const __signal_limit: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SignalKind {
    Began,
    Ended,
}

#[derive(Clone)]
struct SignalSlot {
    callback: mlua::Function,
    connected: Arc<AtomicBool>,
    kind: SignalKind,
}

pub(super) struct InputSignals {
    initialized: bool,
    pressed: [bool; 256],
    slots: Vec<SignalSlot>,
}

impl Default for InputSignals {
    fn default() -> Self {
        Self {
            initialized: false,
            pressed: [false; 256],
            slots: Vec::new(),
        }
    }
}

#[derive(Clone)]
pub(super) struct LuaSignal {
    pub(super) host: LuaVmHost,
    pub(super) kind: SignalKind,
}

#[derive(Clone)]
struct LuaConnection {
    connected: Arc<AtomicBool>,
}

#[derive(Clone, Copy)]
struct LuaInputObject {
    key: u16,
    kind: SignalKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct InputTransition {
    key: u16,
    kind: SignalKind,
}

impl UserData for LuaSignal {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field(MetaMethod::Type.name(), "RBXScriptSignal");
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("Connect", |_, this, callback: mlua::Function| {
            connect_signal(this, callback)
        });
        methods.add_method("connect", |_, this, callback: mlua::Function| {
            connect_signal(this, callback)
        });
    }
}

fn connect_signal(this: &LuaSignal, callback: mlua::Function) -> mlua::Result<LuaConnection> {
    this.host.check()?;
    let connected = Arc::new(AtomicBool::new(true));
    let mut signals = this.host.input_signals.lock();
    signals
        .slots
        .retain(|slot| slot.connected.load(Ordering::Acquire));
    if signals.slots.len() >= __signal_limit {
        return Err(lua_error(format!(
            "external input signal limit of {__signal_limit} was reached"
        )));
    }
    signals.slots.push(SignalSlot {
        callback,
        connected: Arc::clone(&connected),
        kind: this.kind,
    });

    Ok(LuaConnection { connected })
}

impl UserData for LuaConnection {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field(MetaMethod::Type.name(), "RBXScriptConnection");
        fields.add_field_method_get("Connected", |_, this| {
            Ok(this.connected.load(Ordering::Acquire))
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("Disconnect", |_, this, ()| {
            this.connected.store(false, Ordering::Release);
            Ok(())
        });
        methods.add_method("disconnect", |_, this, ()| {
            this.connected.store(false, Ordering::Release);
            Ok(())
        });
    }
}

impl UserData for LuaInputObject {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field(MetaMethod::Type.name(), "InputObject");
        fields.add_field_method_get("KeyCode", |_, this| Ok(i64::from(this.key)));
        fields.add_field_method_get("UserInputType", |_, this| Ok(input_type(this.key)));
        fields.add_field_method_get("UserInputState", |_, this| {
            Ok(match this.kind {
                SignalKind::Began => "Begin",
                SignalKind::Ended => "End",
            })
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("InputObject({})", this.key))
        });
    }
}

pub(super) fn dispatch_input_signals(lua: &Lua, host: &LuaVmHost) -> mlua::Result<()> {
    let has_listeners = host
        .input_signals
        .lock()
        .slots
        .iter()
        .any(|slot| slot.connected.load(Ordering::Acquire));
    if !has_listeners {
        return Ok(());
    }
    host.check()?;
    let foreground = host.target.process.foreground();
    let current = sample_keys(foreground);
    let (transitions, slots) = {
        let mut signals = host.input_signals.lock();
        let transitions = update_transitions(&mut signals, current, foreground);
        let slots = signals.slots.clone();
        (transitions, slots)
    };
    for transition in transitions {
        for slot in slots
            .iter()
            .filter(|slot| slot.kind == transition.kind && slot.connected.load(Ordering::Acquire))
        {
            host.guard.check()?;
            let input = LuaInputObject {
                key: transition.key,
                kind: transition.kind,
            }
            .into_lua(lua)?;
            let thread = lua.create_thread(slot.callback.clone())?;
            super::__scheduler::schedule_callback(
                host,
                thread,
                MultiValue::from_vec(vec![input, Value::Boolean(false)]),
            )?;
        }
    }

    Ok(())
}

pub(super) fn has_input_signals(host: &LuaVmHost) -> bool {
    host.input_signals
        .lock()
        .slots
        .iter()
        .any(|slot| slot.connected.load(Ordering::Acquire))
}

pub(super) fn sample_keys(foreground: bool) -> [bool; 256] {
    let mut pressed = [false; 256];
    if !foreground {
        return pressed;
    }
    for key in 1_u16..=255 {
        pressed[usize::from(key)] = unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
    }

    pressed
}

fn update_transitions(
    signals: &mut InputSignals,
    current: [bool; 256],
    foreground: bool,
) -> Vec<InputTransition> {
    if !signals.initialized || !foreground {
        signals.pressed = current;
        signals.initialized = foreground;
        return Vec::new();
    }
    let mut transitions = Vec::new();
    for key in 1_u16..=255 {
        let index = usize::from(key);
        if current[index] == signals.pressed[index] {
            continue;
        }
        transitions.push(InputTransition {
            key,
            kind: if current[index] {
                SignalKind::Began
            } else {
                SignalKind::Ended
            },
        });
    }
    signals.pressed = current;

    transitions
}

fn input_type(key: u16) -> &'static str {
    match key {
        0x01 => "MouseButton1",
        0x02 => "MouseButton2",
        0x04 => "MouseButton3",
        0x05 => "MouseButton4",
        0x06 => "MouseButton5",
        _ => "Keyboard",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_input_transitions_rebaseline_across_focus_changes() {
        let mut signals = InputSignals::default();
        let mut keys = [false; 256];
        keys[0x41] = true;
        assert!(update_transitions(&mut signals, keys, true).is_empty());

        keys[0x42] = true;
        assert_eq!(
            update_transitions(&mut signals, keys, true),
            vec![InputTransition {
                key: 0x42,
                kind: SignalKind::Began,
            }]
        );
        keys[0x41] = false;
        assert_eq!(
            update_transitions(&mut signals, keys, true),
            vec![InputTransition {
                key: 0x41,
                kind: SignalKind::Ended,
            }]
        );
        assert!(update_transitions(&mut signals, [false; 256], false).is_empty());
        assert!(update_transitions(&mut signals, keys, true).is_empty());
    }
}
