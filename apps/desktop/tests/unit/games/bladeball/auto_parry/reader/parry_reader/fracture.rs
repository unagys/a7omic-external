use super::*;
use super::super::fracture::FractureReader;

fn scope() -> Option<FractureScope> {

    Some(FractureScope { player: 0x10000, gui: 0x20000, hotbar: 0x30000 })

}

fn memory() -> Memory {

    let memory = Memory::default();
    let mut parent = 0x10000;
    for (index, (name, class)) in [
        ("PlayerGui", "PlayerGui"),
        ("Hotbar", "ScreenGui"),
        ("Ability", "ImageButton"),
        ("ready", "ImageLabel"),
        ("counts", "TextLabel"),
    ]
    .into_iter()
    .enumerate()
    {

        let address = (index + 2) * 0x10000;
        memory.instance(address, parent, name, class);
        memory.children(parent, &[address]);
        parent = address;

    }
    memory.string(parent + offsets::gui_object::text(), "2");
    memory.set(parent + offsets::gui_object::visible(), 1_u8);
    memory

}

fn listings(memory: &Memory) -> usize {

    memory
        .reads
        .lock()
        .iter()
        .filter(|address| {
            (1..=5).any(|index| **address == index * 0x10000 + offsets::instance::children_start())
        })
        .count()

}

#[test]
fn charge_values_update_without_rediscovering_the_gui() {

    let memory = memory();
    let mut reader = FractureReader::default();
    let now = Instant::now();
    assert_eq!(reader.read(&memory, scope(), (1, 1), 1, now).unwrap().count, 2);
    // each discovery reads its header before and after the child list.
    assert_eq!(listings(&memory), 6);
    memory.string(0x60000 + offsets::gui_object::text(), "1");
    for millis in 1..20 {

        let sample = reader.read(&memory, scope(), (1, 1), 1, now + Duration::from_millis(millis)).unwrap();
        assert_eq!(sample.count, 1);

    }
    assert_eq!(listings(&memory), 6);

}

#[test]
fn missing_or_disabled_charge_reader_has_bounded_discovery() {

    let memory = memory();
    let mut reader = FractureReader::default();
    let now = Instant::now();
    let before = memory.reads.lock().len();
    assert!(reader.read(&memory, None, (1, 1), 1, now).is_none());
    assert_eq!(memory.reads.lock().len(), before);

    memory.children(0x30000, &[]);
    for millis in 0..100 {
        assert!(reader.read(&memory, scope(), (1, 1), 1, now + Duration::from_millis(millis)).is_none());
    }
    assert_eq!(listings(&memory), 2);
    assert!(reader.read(&memory, scope(), (1, 1), 1, now + missing_retry).is_none());
    assert_eq!(listings(&memory), 4);

}

#[test]
fn detached_hidden_or_non_numeric_charge_is_unknown() {

    let memory = memory();
    let mut reader = FractureReader::default();
    let now = Instant::now();
    assert!(reader.read(&memory, scope(), (1, 1), 1, now).is_some());
    memory.set(0x60000 + offsets::gui_object::visible(), 0_u8);
    assert!(reader.read(&memory, scope(), (1, 1), 1, now).is_none());
    memory.set(0x60000 + offsets::gui_object::visible(), 1_u8);
    memory.string(0x60000 + offsets::gui_object::text(), "");
    assert!(reader.read(&memory, scope(), (1, 1), 1, now).is_none());
    memory.string(0x60000 + offsets::gui_object::text(), "0");
    assert_eq!(reader.read(&memory, scope(), (1, 1), 1, now).unwrap().count, 0);
    memory.set(0x60000 + offsets::instance::parent(), 0x90000_usize);
    assert!(reader.read(&memory, scope(), (1, 1), 1, now).is_none());
    assert_eq!(listings(&memory), 6);

}

#[test]
fn charge_sample_requires_current_model_scope_and_freshness() {

    let now = Instant::now();
    let reader = ParryReader { mailbox: Arc::new(Mailbox::default()), thread: None };
    let gui = Some(FractureScope { player: 2, gui: 4, hotbar: 5 });
    reader.set_fracture(gui);
    reader.request(1);
    reader.mailbox.state.lock().fracture_sample =
        Some(FractureSample { model: 1, player: 2, label: 3, count: 2, observed: now });
    assert!(reader.poll_fracture(1, 2, now).is_some());
    assert!(reader.poll_fracture(9, 2, now).is_none());
    assert!(reader.poll_fracture(1, 9, now).is_none());
    assert!(reader.poll_fracture(1, 2, now + sample_max_age + Duration::from_millis(1)).is_none());
    let generation = reader.mailbox.state.lock().fracture_generation;
    reader.set_fracture(None);
    reader.set_fracture(gui);
    assert!(reader.mailbox.state.lock().fracture_generation > generation);
    assert!(reader.poll_fracture(1, 2, now).is_none());

}
