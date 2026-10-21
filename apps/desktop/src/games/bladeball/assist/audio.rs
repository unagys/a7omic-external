use std::f32::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows::core::PCWSTR;

use super::Cue;

#[derive(Clone, Copy)]
pub(super) struct SoundEvent {
    cue: Cue,
    volume: u8,
    epoch: u64,
    expires: Instant,
}

#[derive(Default)]
pub(super) struct AudioState {
    pub(super) pending: Option<SoundEvent>,
    pub(super) cancel: bool,
    stopped: bool,
    pub(super) error: Option<String>,
}

#[derive(Default)]
pub(super) struct AudioMailbox {
    pub(super) state: Mutex<AudioState>,
    ready: Condvar,
    epoch: AtomicU64,
}

pub(super) struct AudioWorker {
    pub(super) mailbox: Arc<AudioMailbox>,
    pub(super) thread: Option<JoinHandle<()>>,
}

pub(super) fn wav(cue: Cue, volume: u8) -> Vec<u8> {

    let rate = 48_000u32;
    let samples = 1920u32;
    let frequency = match cue {

        Cue::Prepare => 620.0,
        Cue::Parry => 1120.0,
        Cue::Singularity => 1600.0,
        _ => 420.0,

    };

    let mut bytes = Vec::with_capacity((44 + samples * 2) as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + samples * 2).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(samples * 2).to_le_bytes());

    for index in 0..samples {

        let envelope = (index as f32 / 120.0).min(1.0) * ((samples - index) as f32 / 240.0).min(1.0);
        let value =
            (TAU * frequency * index as f32 / rate as f32).sin() * envelope * 12000.0 * f32::from(volume) / 100.0;
        bytes.extend_from_slice(&(value as i16).to_le_bytes());

    }

    bytes

}

impl AudioWorker {
    pub(super) fn start() -> Result<Self, String> {

        let mailbox = Arc::new(AudioMailbox::default());
        let shared = mailbox.clone();

        let thread = thread::Builder::new()
            .name("bladeball-assist-audio".into())
            .spawn(move || {

                let mut resident: Option<Vec<u8>> = None;
                loop {

                    let (event, cancel, stopped) = {

                        let mut state = shared.state.lock();
                        while state.pending.is_none() && !state.cancel && !state.stopped {
                            shared.ready.wait(&mut state);
                        }
                        let cancel = std::mem::take(&mut state.cancel);
                        (state.pending.take(), cancel, state.stopped)

                    };

                    if resident.is_some() && (cancel || stopped || event.is_some()) {

                        // stop playback before releasing the buffer handed to winmm.
                        let stopped = unsafe { PlaySoundW(PCWSTR::null(), None, SND_NODEFAULT) }.as_bool();
                        if !stopped {

                            shared.state.lock().error = Some("Assist audio could not stop playback".into());
                            // winmm may still hold this pointer after a failed stop.
                            if let Some(bytes) = resident.take() {
                                let _ = Box::leak(bytes.into_boxed_slice());
                            }
                            break;

                        }
                        resident = None;

                    }

                    if stopped {
                        break;
                    }
                    let Some(event) = event else {
                        continue;
                    };
                    if event.epoch != shared.epoch.load(Ordering::Acquire) || Instant::now() > event.expires {
                        continue;
                    }

                    resident = Some(wav(event.cue, event.volume));
                    let bytes = resident.as_ref().unwrap();
                    // the worker owns immutable wav bytes until playback is stopped above.
                    let played = unsafe {
                        PlaySoundW(PCWSTR(bytes.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT)
                    }
                    .as_bool();

                    if !played {
                        shared.state.lock().error = Some("Assist audio playback is unavailable".into());
                    }

                }
                drop(resident);

            })
            .map_err(|error| format!("Assist audio could not start: {error}"))?;

        Ok(Self { mailbox, thread: Some(thread) })

    }

    pub(super) fn send(&self, cue: Cue, volume: u8, frame_ms: f32) -> bool {

        let Some(mut state) = self.mailbox.state.try_lock() else {
            return false;
        };

        state.pending = Some(SoundEvent {
            cue,
            volume,
            epoch: self.mailbox.epoch.load(Ordering::Acquire),
            expires: Instant::now() + Duration::from_secs_f32(frame_ms / 1000.0),
        });

        self.mailbox.ready.notify_one();
        true

    }

    pub(super) fn cancel(&self) {

        self.mailbox.epoch.fetch_add(1, Ordering::AcqRel);

        let mut state = self.mailbox.state.lock();
        state.pending = None;
        state.cancel = true;
        self.mailbox.ready.notify_one();

    }
}

impl Drop for AudioWorker {
    fn drop(&mut self) {

        {

            let mut state = self.mailbox.state.lock();
            state.stopped = true;
            state.pending = None;

        }

        self.mailbox.ready.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }

    }
}
