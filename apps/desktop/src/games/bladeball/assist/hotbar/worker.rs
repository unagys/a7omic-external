use super::*;

impl HotbarWorker {
    pub(in super::super) fn start(process: Box<dyn ProcessIo>) -> Result<Self, String> {

        let mailbox = Arc::new(ReaderMailbox::default());
        let shared = mailbox.clone();
        let thread = thread::Builder::new()
            .name("bladeball-assist-reader".into())
            .spawn(move || {

                let mut cache = HotbarCache::default();
                loop {

                    let (scope, epoch) = {

                        let mut state = shared.state.lock();
                        while state.request.is_none() && !state.stopped {
                            shared.ready.wait(&mut state);
                        }
                        if state.stopped {
                            break;
                        }
                        state.request.take().unwrap()

                    };
                    if shared.epoch.load(Ordering::Acquire) != epoch {
                        continue;
                    }
                    let sample = cache.sample(&HotbarMemory(process.as_ref()), scope, Instant::now());
                    let mut state = shared.state.lock();
                    if shared.epoch.load(Ordering::Acquire) == epoch && !state.stopped {
                        state.result = sample.map(|sample| (sample, epoch));
                    }

                }

            })
            .map_err(|error| format!("Assist reader could not start: {error}"))?;
        Ok(Self { mailbox, thread: Some(thread), scope: None })

    }

    pub(in super::super) fn request(&mut self, scope: Scope, now: Instant) -> Option<CooldownSample> {

        let mut state = self.mailbox.state.try_lock()?;
        if self.scope != Some(scope) {

            self.mailbox.epoch.fetch_add(1, Ordering::AcqRel);
            state.result = None;
            self.scope = Some(scope);

        }
        let epoch = self.mailbox.epoch.load(Ordering::Acquire);
        state.request = Some((scope, epoch));
        let result = state
            .result
            .as_ref()
            .filter(|(sample, generation)| {
                *generation == epoch
                    && sample.scope == scope
                    && now.saturating_duration_since(sample.observed) <= sample_age
            })
            .map(|(sample, _)| sample.clone());
        self.mailbox.ready.notify_one();
        result

    }

    pub(in super::super) fn cancel(&mut self) {

        self.mailbox.epoch.fetch_add(1, Ordering::AcqRel);
        let mut state = self.mailbox.state.lock();
        state.request = None;
        state.result = None;
        self.scope = None;

    }
}

impl Drop for HotbarWorker {
    fn drop(&mut self) {

        {

            let mut state = self.mailbox.state.lock();
            state.stopped = true;
            state.request = None;

        }
        self.mailbox.ready.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }

    }
}
