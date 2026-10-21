use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::*;

const __player_signal_limit: usize = 64;
const __player_reconcile_interval: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PlayerSignalKind {
    Added,
    Removing,
}

#[derive(Clone)]
struct PlayerSignalSlot {
    callback: mlua::Function,
    connected: Arc<AtomicBool>,
    kind: PlayerSignalKind,
}

#[derive(Default)]
pub(super) struct PlayerSignals {
    initialized: bool,
    known: BTreeSet<usize>,
    slots: Vec<PlayerSignalSlot>,
    header: Option<(usize, usize, usize)>,
    scanned_at: Option<Instant>,
}

#[derive(Clone)]
pub(super) struct LuaPlayerSignal {
    pub(super) host: LuaVmHost,
    pub(super) kind: PlayerSignalKind,
}

#[derive(Clone)]
struct LuaPlayerConnection {
    connected: Arc<AtomicBool>,
}

impl UserData for LuaPlayerSignal {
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

fn connect_signal(signal: &LuaPlayerSignal, callback: mlua::Function) -> mlua::Result<LuaPlayerConnection> {

    signal.host.check()?;

    let connected = Arc::new(AtomicBool::new(true));
    let mut signals = signal.host.player_signals.lock();
    signals.slots.retain(|slot| slot.connected.load(Ordering::Acquire));
    if signals.slots.len() >= __player_signal_limit {
        return Err(lua_error(format!(
            "external player signal limit of {__player_signal_limit} was reached"
        )));
    }
    signals.slots.push(PlayerSignalSlot {
        callback,
        connected: Arc::clone(&connected),
        kind: signal.kind,
    });

    Ok(LuaPlayerConnection { connected })

}

impl UserData for LuaPlayerConnection {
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

pub(super) fn dispatch_player_signals(lua: &Lua, host: &LuaVmHost) -> mlua::Result<()> {

    if !has_player_signals(host) {
        return Ok(());
    }
    host.check()?;
    let players = host.target.addresses.players;
    if players == 0 {
        return Err(lua_error("Players service is unavailable"));
    }
    let process = host.target.process.as_ref();
    let list: usize =
        crate::process::read_value(process, players + crate::offsets::instance::children_start()).map_err(lua_error)?;
    let header = if list == 0 {
        (0, 0, 0)
    } else {

        let start = crate::process::read_value(process, list).map_err(lua_error)?;
        let end =
            crate::process::read_value(process, list + crate::offsets::instance::children_end()).map_err(lua_error)?;
        (list, start, end)

    };
    let now = Instant::now();
    if {

        let signals = host.player_signals.lock();
        signals.initialized
            && signals.header == Some(header)
            && signals.scanned_at.is_some_and(|at| now.saturating_duration_since(at) < __player_reconcile_interval)

    } {
        return Ok(());
    }
    let current = Instance::new(host.target.process.as_ref(), players)
        .children()
        .map_err(lua_error)?
        .into_iter()
        .map(|player| player.address)
        .collect::<BTreeSet<_>>();
    let (removed, added, slots) = {

        let mut signals = host.player_signals.lock();
        signals.header = Some(header);
        signals.scanned_at = Some(now);
        if !signals.initialized {

            signals.known = current;
            signals.initialized = true;
            return Ok(());

        }
        let removed = signals.known.difference(&current).copied().collect::<Vec<_>>();
        let added = current.difference(&signals.known).copied().collect::<Vec<_>>();
        signals.known = current;
        signals.slots.retain(|slot| slot.connected.load(Ordering::Acquire));
        (removed, added, signals.slots.clone())

    };
    for (kind, players) in [(PlayerSignalKind::Removing, removed), (PlayerSignalKind::Added, added)] {
        for player in players {
            for slot in slots.iter().filter(|slot| slot.kind == kind && slot.connected.load(Ordering::Acquire)) {

                host.guard.check()?;
                let thread = lua.create_thread(slot.callback.clone())?;
                super::scheduler::schedule_callback(
                    host,
                    thread,
                    MultiValue::from_vec(vec![host.instance(player).into_lua(lua)?]),
                )?;

            }
        }
    }

    Ok(())

}

pub(super) fn has_player_signals(host: &LuaVmHost) -> bool {

    host.player_signals.lock().slots.iter().any(|slot| slot.connected.load(Ordering::Acquire))

}
