use super::*;

impl CaptureRuntime {
    #[cfg(test)]
    pub(in crate::games::bladeball::auto_parry) fn start_paused(
        &mut self,
        start: GameObserverStart,
        capacity: usize,
        before_start: bool,
    ) -> Result<Sender<()>, String> {

        self.poll();
        if self.session.is_some() {
            return Err("game observer is already active".to_string());
        }
        validate_run_id(&start.request.run_id)?;
        let counters = Arc::new(CaptureCounters::default());
        let accepting = Arc::new(AtomicBool::new(true));
        let (sender, receiver) = sync_channel(capacity);
        let (writer, artifact_path, resume) =
            CaptureWriter::start_paused(&start, receiver, counters.clone(), accepting.clone(), before_start)?;
        self.session = Some(CaptureSession {
            run_id: start.request.run_id,
            artifact_path,
            publisher: CapturePublisher { sender, counters, accepting },
            writer,
            stopping: false,
        });
        Ok(resume)

    }
}
