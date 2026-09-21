use super::*;

const __frame_signal_limit: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum FrameSignalKind {
    RenderStepped,
    Heartbeat,
    Stepped,
}

#[derive(Clone)]
struct FrameSignalSlot {
    callback: mlua::Function,
    connected: Arc<AtomicBool>,
    kind: FrameSignalKind,
}

#[derive(Default)]
pub(super) struct FrameSignals {
    slots: Vec<FrameSignalSlot>,
}

#[derive(Clone)]
pub(super) struct LuaFrameSignal {
    pub(super) host: LuaVmHost,
    pub(super) kind: FrameSignalKind,
}

#[derive(Clone)]
struct LuaFrameConnection {
    connected: Arc<AtomicBool>,
}

impl UserData for LuaFrameSignal {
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

fn connect_signal(
    signal: &LuaFrameSignal,
    callback: mlua::Function,
) -> mlua::Result<LuaFrameConnection> {
    signal.host.check()?;
    let connected = Arc::new(AtomicBool::new(true));
    let mut signals = signal.host.frame_signals.lock();
    signals
        .slots
        .retain(|slot| slot.connected.load(Ordering::Acquire));
    if signals.slots.len() >= __frame_signal_limit {
        return Err(lua_error(format!(
            "external frame signal limit of {__frame_signal_limit} was reached"
        )));
    }
    signals.slots.push(FrameSignalSlot {
        callback,
        connected: Arc::clone(&connected),
        kind: signal.kind,
    });

    Ok(LuaFrameConnection { connected })
}

impl UserData for LuaFrameConnection {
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

pub(super) fn dispatch_frame_signals(
    lua: &Lua,
    host: &LuaVmHost,
    delta: Duration,
) -> mlua::Result<()> {
    let slots = {
        let mut signals = host.frame_signals.lock();
        signals
            .slots
            .retain(|slot| slot.connected.load(Ordering::Acquire));
        signals.slots.clone()
    };
    let delta = delta.as_secs_f64();
    for kind in [
        FrameSignalKind::Stepped,
        FrameSignalKind::Heartbeat,
        FrameSignalKind::RenderStepped,
    ] {
        for slot in slots
            .iter()
            .filter(|slot| slot.kind == kind && slot.connected.load(Ordering::Acquire))
        {
            host.guard.check()?;
            let thread = lua.create_thread(slot.callback.clone())?;
            super::__scheduler::schedule_callback(
                host,
                thread,
                MultiValue::from_vec(vec![Value::Number(delta)]),
            )?;
        }
    }

    Ok(())
}

pub(super) fn has_frame_signals(host: &LuaVmHost) -> bool {
    host.frame_signals
        .lock()
        .slots
        .iter()
        .any(|slot| slot.connected.load(Ordering::Acquire))
}
