use super::*;

#[test]
fn replaced_value_is_dropped_after_releasing_the_slot() {

    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Weak};

    struct Value {
        slot: Weak<LatestSlot<Value>>,
        unlocked: Arc<AtomicBool>,
    }

    impl Drop for Value {
        fn drop(&mut self) {

            if let Some(slot) = self.slot.upgrade() {
                self.unlocked.store(slot.value.try_lock().is_some(), Ordering::Relaxed);
            }

        }
    }

    let slot = Arc::new(LatestSlot::default());
    let unlocked = Arc::new(AtomicBool::new(false));
    slot.publish(Value { slot: Arc::downgrade(&slot), unlocked: unlocked.clone() });
    slot.publish(Value { slot: Weak::new(), unlocked: unlocked.clone() });

    assert!(
        unlocked.load(Ordering::Relaxed),
        "dropping a stale frame blocked access to the newest frame"
    );
    assert_eq!(slot.dropped(), 1);
    assert!(slot.take().is_some());

}

#[test]
fn slot_keeps_the_latest_value_and_counts_replaced_values() {

    let slot = LatestSlot::default();
    slot.publish(1_u8);
    slot.publish(2_u8);

    assert_eq!(slot.take(), Some(2));
    assert_eq!(slot.dropped(), 1);
    assert_eq!(slot.take(), None);

}

#[test]
fn wait_takes_a_published_value_without_sleeping() {

    let slot = LatestSlot::default();
    slot.publish("latest");

    assert_eq!(slot.wait(Duration::from_secs(1)), Some("latest"));

}
