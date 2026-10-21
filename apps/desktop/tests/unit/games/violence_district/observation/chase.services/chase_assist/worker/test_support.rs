use super::*;

impl Worker {
    #[cfg(test)]
    pub(crate) fn completed_for_test(source: Request) -> Self {

        let mailbox = Arc::new(Mailbox::default());
        let result = recommend(&source);
        let identity = Some((source.source_data_model, source.local.key, source.local.character_address));
        mailbox.result.publish((0, 1, Completion { source, result }));
        Self {
            mailbox,
            running: Arc::new(AtomicBool::new(true)),
            thread: None,
            sequence: 1,
            identity,
        }

    }
}
