use super::*;
use crate::services::input::InputWorker;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

impl CombatEngine {
    pub(in crate::games::bladeball::combat) fn sync_test_config(
        &mut self,
        settings: &AppSettings,
        now: Instant,
    ) -> bool {

        self.sync_config(settings, now)

    }
}

type Guard = Arc<dyn Fn() -> bool + Send + Sync>;

struct GuardSink {
    submitted: Arc<Mutex<Option<Guard>>>,
    calls: Arc<AtomicUsize>,
}

impl InputSink for GuardSink {
    fn send_input(&mut self, _request: InputRequest) -> Result<InputDispatchReceipt, String> {

        self.calls.fetch_add(1, Ordering::AcqRel);
        Ok(InputDispatchReceipt::MouseMoved)

    }

    fn submit_guarded(&mut self, _request: InputRequest, guard: Option<Guard>) -> Result<InputSubmission, String> {

        *self.submitted.lock().unwrap() = guard;
        Ok(InputSubmission::Ready(InputDispatchReceipt::MouseMoved))

    }
}

#[test]
fn dispatcher_forwards_both_live_guards_without_freezing_their_values() {

    for (base_present, request_present) in [(false, false), (true, false), (false, true), (true, true)] {

        let submitted = Arc::new(Mutex::new(None));
        let base_valid = Arc::new(AtomicBool::new(true));
        let request_valid = Arc::new(AtomicBool::new(true));
        let mut dispatcher = InputDispatcher::with_sink(
            Box::new(GuardSink { submitted: submitted.clone(), calls: Arc::default() }),
            Instant::now(),
        );
        let base = base_valid.clone();
        dispatcher.guard = base_present.then(|| Arc::new(move || base.load(Ordering::Acquire)) as Guard);
        let request = request_valid.clone();
        let guard = request_present.then(|| Arc::new(move || request.load(Ordering::Acquire)) as Guard);
        dispatcher.submit_guarded(InputRequest::MoveMouse { x: 0, y: 0 }, guard).unwrap();
        let captured = submitted.lock().unwrap().clone();
        if !base_present && !request_present {

            assert!(captured.is_none());
            continue;

        }
        let captured = captured.unwrap();
        assert!(captured());
        base_valid.store(false, Ordering::Release);
        assert_eq!(captured(), !base_present);
        base_valid.store(true, Ordering::Release);
        request_valid.store(false, Ordering::Release);
        assert_eq!(captured(), !request_present);

    }

}

#[test]
fn dispatcher_preserves_request_deadline_through_the_actual_worker() {

    for expired in [true, false] {

        let calls = Arc::new(AtomicUsize::new(0));
        let worker = InputWorker::spawn(GuardSink { submitted: Arc::default(), calls: calls.clone() });
        let mut dispatcher = InputDispatcher::with_sink(Box::new(worker), Instant::now());
        dispatcher.guard = Some(Arc::new(|| true));
        let deadline = if expired {
            Instant::now() - Duration::from_secs(1)
        } else {
            Instant::now() + Duration::from_secs(30)
        };
        let result = dispatcher
            .submit_guarded(InputRequest::MoveMouse { x: 0, y: 0 }, Some(Arc::new(move || Instant::now() <= deadline)))
            .unwrap();
        let InputSubmission::Pending(mut ticket) = result else {
            panic!("real worker did not return a ticket")
        };
        let wait_deadline = Instant::now() + Duration::from_secs(2);
        let completion = loop {

            if let Some(completion) = ticket.poll() {
                break completion;
            }
            assert!(Instant::now() < wait_deadline, "worker did not finish the guarded request");
            std::thread::yield_now();

        };
        if expired {

            assert!(matches!(completion.result, Ok(InputDispatchReceipt::Cancelled)));
            assert!(!completion.attempted);
            assert_eq!(calls.load(Ordering::Acquire), 0);

        } else {

            assert!(matches!(completion.result, Ok(InputDispatchReceipt::MouseMoved)));
            assert!(completion.attempted);
            assert_eq!(calls.load(Ordering::Acquire), 1);

        }

    }

}
