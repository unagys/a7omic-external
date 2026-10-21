use super::*;

impl CaptureWriter {
    #[cfg(test)]
    pub(in crate::games::bladeball::auto_parry) fn start_paused(
        start: &GameObserverStart,
        records: Receiver<Vec<u8>>,
        counters: Arc<CaptureCounters>,
        accepting: Arc<AtomicBool>,
        before_start: bool,
    ) -> Result<(Self, String, Sender<()>), String> {

        let (resume, pause) = channel();
        let (writer, relative) = Self::start_with(start, records, counters, accepting, move |ready| {
            if ready != before_start {
                let _ = pause.recv();
            }
        })?;
        Ok((writer, relative, resume))

    }
}
