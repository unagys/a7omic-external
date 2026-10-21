#![allow(non_upper_case_globals)]

use std::sync::Arc;
use std::thread::{self, JoinHandle};

use parking_lot::{Condvar, Mutex};

use crate::offsets;
use crate::platform::process_session::PingAddresses;
use crate::process::{ProcessIo, TargetProcess, read_value};
use crate::sdk::Instance;

#[derive(Clone, Copy)]
struct PingLayout {
    vtable_offset: usize,
    accessor_offset: usize,
    mean_load_offset: usize,
}

fn ping_layout(version: &str) -> Option<PingLayout> {

    match version {

        "version-2366ba214ec740ca" => Some(PingLayout {
            vtable_offset: 0x6cca8c8,
            accessor_offset: 0x316b4b0,
            mean_load_offset: 0x316b4d1,
        }),
        "version-02c37bc51a384b8f" => Some(PingLayout {
            vtable_offset: 0x6d18aa8,
            accessor_offset: 0x313dd30,
            mean_load_offset: 0x313dd51,
        }),
        _ => None,

    }

}
const ping_accessor_slot: usize = 76 * 8;
const ping_average_offset: usize = 0xc8;
const ping_mean_offset: usize = 0x10;
const ping_load_bytes: [u8; 12] = [0x48, 0x8b, 0x99, 0xc8, 0x00, 0x00, 0x00, 0xf2, 0x0f, 0x10, 0x73, 0x10];

pub(super) fn resolve_ping(
    process: &dyn ProcessIo,
    base: usize,
    data_model: usize,
    version: &str,
) -> Option<PingAddresses> {

    let layout = ping_layout(version)?;

    let mut ancestry = [data_model, 0, 0, 0, 0];
    let mut item = Instance::new(process, data_model).find_class("Stats").ok()??;
    ancestry[1] = item.address;
    for (index, name) in ["Network", "ServerStatsItem", "Data Ping"].iter().enumerate() {

        item = item.find_child(name).ok()??;
        ancestry[index + 2] = item.address;

    }
    if item.class().ok()?.as_str() != "RunningAverageItemInt" {
        return None;
    }

    bind_ping(process, base, ancestry, offsets::instance::parent(), layout)

}

fn bind_ping(
    process: &dyn ProcessIo,
    base: usize,
    ancestry: [usize; 5],
    parent_offset: usize,
    layout: PingLayout,
) -> Option<PingAddresses> {

    if !ancestry.iter().copied().all(valid_address) {
        return None;
    }

    let item = ancestry[4];
    let vtable = base.checked_add(layout.vtable_offset)?;
    if read_value::<usize>(process, item).ok()? != vtable
        || read_value::<usize>(process, vtable.checked_add(ping_accessor_slot)?).ok()?
            != base.checked_add(layout.accessor_offset)?
    {
        return None;
    }

    let bytes = read_value::<[u8; 12]>(process, base.checked_add(layout.mean_load_offset)?).ok()?;
    if bytes != ping_load_bytes {
        return None;
    }

    let average = read_value::<usize>(process, item.checked_add(ping_average_offset)?).ok()?;
    if !valid_address(average) {
        return None;
    }

    let ping = PingAddresses {
        ancestry,
        vtable,
        average,
        parent_offset,
        data_model_slot: base.checked_add(offsets::fake_data_model::pointer())?,
        data_model_offset: offsets::fake_data_model::real_data_model(),
    };

    matches_owner(process, &ping).then_some(ping)

}

pub(crate) fn read_ping(process: &dyn ProcessIo, ping: Option<&PingAddresses>) -> Option<f32> {

    let ping = ping?;
    if !matches_owner(process, ping) {
        return None;
    }

    // the verified accessor reads a live double mean already expressed in milliseconds.
    let value = read_value::<f64>(process, ping.average.checked_add(ping_mean_offset)?).ok()?;
    if !value.is_normal() || !(0.0..=2_000.0).contains(&value) {
        return None;
    }

    let ping_ms = value as f32;
    (ping_ms > 0.0 && matches_owner(process, ping)).then_some(ping_ms)

}

fn matches_owner(process: &dyn ProcessIo, ping: &PingAddresses) -> bool {

    let current_data_model = read_value::<usize>(process, ping.data_model_slot)
        .ok()
        .filter(|address| valid_address(*address))
        .and_then(|fake| fake.checked_add(ping.data_model_offset))
        .and_then(|address| read_value::<usize>(process, address).ok());
    if current_data_model != Some(ping.ancestry[0]) {
        return false;
    }
    let item = ping.ancestry[4];
    if read_value::<usize>(process, item).ok() != Some(ping.vtable)
        || item.checked_add(ping_average_offset).and_then(|address| read_value::<usize>(process, address).ok())
            != Some(ping.average)
    {
        return false;
    }
    ping.ancestry.windows(2).all(|pair| {
        pair[1]
            .checked_add(ping.parent_offset)
            .and_then(|address| read_value::<usize>(process, address).ok())
            == Some(pair[0])
    })

}

fn valid_address(address: usize) -> bool {

    (0x1000..0x0000_8000_0000_0000).contains(&address)

}

#[derive(Default)]
struct PingState {
    request: Option<usize>,
    desired: usize,
    result: Option<(usize, Option<PingAddresses>)>,
    stopped: bool,
}

#[derive(Default)]
struct PingMailbox {
    state: Mutex<PingState>,
    ready: Condvar,
}

pub(super) struct PingWorker {
    mailbox: Arc<PingMailbox>,
    thread: Option<JoinHandle<()>>,
}

impl PingWorker {
    pub(super) fn spawn(process: TargetProcess) -> Result<Self, String> {

        let mailbox = Arc::new(PingMailbox::default());
        let worker_mailbox = mailbox.clone();
        let thread = thread::Builder::new()
            .name("a7omic-ping".to_string())
            .spawn(move || {

                let mut cached: Option<PingAddresses> = None;
                loop {

                    let data_model = {

                        let mut state = worker_mailbox.state.lock();
                        while state.request.is_none() && !state.stopped {
                            worker_mailbox.ready.wait(&mut state);
                        }
                        if state.stopped {
                            break;
                        }
                        state.request.take().unwrap()

                    };
                    if !cached
                        .as_ref()
                        .is_some_and(|ping| ping.ancestry[0] == data_model && matches_owner(&process, ping))
                    {
                        cached = resolve_ping(&process, process.module_base, data_model, &process.version);
                    }
                    let mut state = worker_mailbox.state.lock();
                    if state.desired == data_model && !state.stopped {
                        state.result = Some((data_model, cached.clone()));
                    }

                }

            })
            .map_err(|error| format!("ping worker could not start: {error}"))?;
        Ok(Self { mailbox, thread: Some(thread) })

    }

    pub(super) fn request(&self, data_model: usize) {

        let mut state = self.mailbox.state.lock();
        if state.desired != data_model {
            state.result = None;
        }

        state.desired = data_model;
        state.request = Some(data_model);
        self.mailbox.ready.notify_one();

    }

    pub(super) fn poll(&self) -> Option<(usize, Option<PingAddresses>)> {

        self.mailbox.state.lock().result.take()

    }
}

impl Drop for PingWorker {
    fn drop(&mut self) {

        self.mailbox.state.lock().stopped = true;
        self.mailbox.ready.notify_one();

        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }

    }
}

#[cfg(test)]
#[path = "../../../tests/unit/runtime/session/ping_tests.rs"]
mod tests;
