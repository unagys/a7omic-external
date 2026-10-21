use super::*;
use crate::process::ProcessError;
use std::sync::mpsc;

struct Memory {
    bytes: Mutex<HashMap<usize, u8>>,
    reads: Mutex<Vec<usize>>,
}
impl Memory {
    fn put<T: bytemuck::Pod>(&self, address: usize, value: T) {

        let mut bytes = self.bytes.lock();
        for (offset, byte) in bytemuck::bytes_of(&value).iter().enumerate() {
            bytes.insert(address + offset, *byte);
        }

    }
}
impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.lock().push(address);
        let bytes = self.bytes.lock();
        for (offset, byte) in buffer.iter_mut().enumerate() {
            *byte = bytes.get(&(address + offset)).copied().unwrap_or(0);
        }
        Ok(())

    }
}

fn idle_reader() -> FuryReader {

    FuryReader { mailbox: Arc::new(Mailbox::default()), thread: None }

}

#[test]
fn pending_discovery_is_replaced_and_never_queued() {

    let reader = idle_reader();
    reader.request((1, 2, 3), false);
    reader.request((4, 5, 6), true);
    let mut state = reader.mailbox.state.lock();
    assert_eq!(state.request.take().unwrap().scope, (4, 5, 6));
    assert!(state.request.is_none());

}

#[test]
fn stale_discovery_cannot_survive_reset_respawn_or_age() {

    let reader = idle_reader();
    let now = Instant::now();
    let scope = (1, 2, 3);
    for (result_scope, generation, completed) in
        [((1, 9, 3), 0, now), (scope, 0, now - Duration::from_secs(1)), (scope, 1, now)]
    {

        reader.mailbox.state.lock().result = Some(Discovery {
            request: Request { scope: result_scope, generation, wide: true },
            label: Some((10, 1, vec![(10, 1), (1, 2)])),
            completed,
        });
        assert_eq!(reader.poll(scope, now), None);

    }
    reader.clear();
    reader.mailbox.state.lock().result = Some(Discovery {
        request: Request { scope, generation: 0, wide: true },
        label: Some((10, 1, vec![(10, 1), (1, 2)])),
        completed: now,
    });
    assert_eq!(reader.poll(scope, now), None);

}

#[test]
fn busy_mailbox_never_blocks_control() {

    let reader = idle_reader();
    let _held = reader.mailbox.state.lock();
    reader.request((1, 2, 3), true);
    assert_eq!(reader.poll((1, 2, 3), Instant::now()), None);
    reader.clear();

}

#[test]
fn blocked_remote_discovery_does_not_block_control_reads() {

    struct SlowProcess {
        entered: mpsc::Sender<()>,
        release: Mutex<Option<mpsc::Receiver<()>>>,
    }
    impl ProcessIo for SlowProcess {
        fn read_bytes(&self, _: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

            if let Some(release) = self.release.lock().take() {

                self.entered.send(()).unwrap();
                release.recv_timeout(Duration::from_secs(3)).unwrap();

            }
            buffer.fill(0);
            Ok(())

        }
    }
    struct ControlProcess;
    impl ProcessIo for ControlProcess {
        fn read_bytes(&self, _: usize, _: &mut [u8]) -> Result<(), ProcessError> {

            panic!("discovery read escaped onto the control thread")

        }
    }
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let reader =
        FuryReader::spawn(Box::new(SlowProcess { entered: entered_tx, release: Mutex::new(Some(release_rx)) }))
            .unwrap();
    let mut cache = ReadCache { slashes_fury_reader: Some(reader), ..Default::default() };
    let now = Instant::now();
    assert_eq!(
        cache.read_slashes_fury_counter(&ControlProcess, 0x1000, 0x2000, 0x3000, true, now),
        None
    );
    entered_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    let result =
        cache.read_slashes_fury_counter(&ControlProcess, 0x1000, 0x2000, 0x3000, true, now + Duration::from_millis(50));
    cache.clear_slashes_fury_counter();
    release_tx.send(()).unwrap();
    assert_eq!(result, None);

}

#[test]
fn visual_ball_combo_counter_is_found_at_zero_and_other_balls_are_excluded() {

    let process = Memory {
        bytes: Mutex::new(HashMap::new()),
        reads: Mutex::new(Vec::new()),
    };
    fn node(process: &Memory, address: usize, name: &[u8], class: &[u8], parent: usize, child_list: &[usize]) {

        let data = address + 0x400;
        process.put(address + offsets::instance::name_container(), data);
        for (i, byte) in name.iter().enumerate() {
            process.put(data + offsets::instance::name() + i, *byte);
        }
        process.put(data + offsets::instance::name() + offsets::misc::string_length(), name.len() as u64);
        process.put(address + offsets::instance::class_descriptor(), data + 0x100);
        process.put(data + 0x100 + offsets::instance::class_name(), data + 0x180);
        for (i, byte) in class.iter().enumerate() {
            process.put(data + 0x180 + i, *byte);
        }
        process.put(data + 0x180 + offsets::misc::string_length(), class.len() as u64);
        process.put(address + offsets::instance::parent(), parent);
        process.put(address + offsets::instance::children_start(), data + 0x200);
        process.put(data + 0x200, data + 0x280);
        process.put(data + 0x200 + offsets::instance::children_end(), data + 0x280 + child_list.len() * 16);
        for (i, child) in child_list.iter().enumerate() {
            process.put(data + 0x280 + i * 16, [*child, 0_usize]);
        }

    }
    let folder = 0x10000;
    let ball = 0x20000;
    let visual = 0x30000;
    let counter = 0x40000;
    let label = 0x50000;
    node(&process, folder, b"Balls", b"Folder", 0, &[ball, visual]);
    node(&process, ball, b"248", b"Part", folder, &[]);
    node(&process, visual, b"248", b"Part", folder, &[counter]);
    node(&process, counter, b"ComboCounter", b"BillboardGui", visual, &[label]);
    node(&process, label, b"TextLabel", b"TextLabel", counter, &[]);
    process.put(label + offsets::gui_object::visible(), 1_u8);
    process.put(label + offsets::gui_object::text(), b'0');
    process.put(label + offsets::gui_object::text() + offsets::misc::string_length(), 1_u64);
    let request = Request { scope: (ball, 0, 0), generation: 0, wide: false };
    assert_eq!(
        discover(&process, request, &mut HashMap::new(), &|| true),
        Some((
            label,
            visual,
            vec![(label, counter), (counter, visual), (visual, folder)]
        ))
    );
    node(&process, visual, b"249", b"Part", folder, &[counter]);
    assert_eq!(
        discover(&process, request, &mut HashMap::new(), &|| true),
        None
    );

}

#[test]
fn exact_ball_counter_skips_unrelated_roots_and_reads_current_text() {

    let process = Memory {
        bytes: Mutex::new(HashMap::new()),
        reads: Mutex::new(Vec::new()),
    };
    let ball = 0x1000_usize;
    let label = 0x2000_usize;
    let character = 0x9000_usize;
    let player = 0xa000_usize;
    process.put(ball + offsets::instance::children_start(), 0x3000_usize);
    process.put(0x3000, 0x4000_usize);
    process.put(0x3000 + offsets::instance::children_end(), 0x4010_usize);
    process.put(0x4000, [label, 0_usize]);
    process.put(ball + offsets::instance::parent(), 0xb000_usize);
    process.put(label + offsets::instance::parent(), ball);
    process.put(label + offsets::instance::class_descriptor(), 0x5000_usize);
    process.put(0x5000 + offsets::instance::class_name(), 0x6000_usize);
    process.put(0x6000, *b"TextLabel");
    process.put(0x6000 + offsets::misc::string_length(), 9_u64);
    process.put(label + offsets::gui_object::visible(), 1_u8);
    process.put(label + offsets::gui_object::text(), *b"32/35");
    process.put(label + offsets::gui_object::text() + offsets::misc::string_length(), 5_u64);
    let scope = (ball, character, player);
    let found = discover(&process, Request { scope, generation: 0, wide: true }, &mut HashMap::new(), &|| true);
    assert_eq!(
        found,
        Some((label, ball, vec![(label, ball), (ball, 0xb000)]))
    );
    assert!(
        !process
            .reads
            .lock()
            .contains(&(character + offsets::instance::children_start()))
    );
    assert!(
        !process
            .reads
            .lock()
            .contains(&(player + offsets::instance::children_start()))
    );

    process.put(label + offsets::gui_object::text(), *b"35/35");
    process.reads.lock().clear();
    let mut cache = ReadCache {
        slashes_fury_scope: scope,
        slashes_fury_label: Some(label),
        slashes_fury_label_root: Some(ball),
        slashes_fury_label_parents: found.unwrap().2,
        slashes_fury_counter_value: Some(32),
        ..Default::default()
    };
    assert_eq!(
        cache.read_slashes_fury_counter(
            &process,
            ball,
            character,
            player,
            true,
            Instant::now()
        ),
        Some(35)
    );
    assert!(
        !process
            .reads
            .lock()
            .contains(&(ball + offsets::instance::children_start()))
    );

    let now = Instant::now();
    cache.slashes_fury_counter_value = Some(5);
    cache.slashes_fury_counter_observed_at = Some(now);
    process.put(label + offsets::gui_object::text(), *b"1");
    process.put(label + offsets::gui_object::text() + offsets::misc::string_length(), 1_u64);
    process.put(label + offsets::instance::parent(), 0_usize);
    assert_eq!(
        cache.read_slashes_fury_counter(
            &process,
            ball,
            character,
            player,
            true,
            now + Duration::from_millis(151),
        ),
        None
    );
    assert!(cache.slashes_fury_label.is_none());

    cache.slashes_fury_label = Some(label);
    cache.slashes_fury_label_root = Some(ball);
    cache.slashes_fury_label_parents = vec![(label, ball), (ball, 0xb000)];
    cache.slashes_fury_counter_value = None;
    process.put(label + offsets::instance::parent(), ball);
    process.put(ball + offsets::instance::parent(), 0_usize);
    assert_eq!(
        cache.read_slashes_fury_counter(
            &process,
            ball,
            character,
            player,
            true,
            now + Duration::from_millis(200),
        ),
        None
    );

    struct DetachOnText<'a> {
        process: &'a Memory,
        label: usize,
    }
    impl ProcessIo for DetachOnText<'_> {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

            self.process.read_bytes(address, buffer)?;
            if address == self.label + offsets::gui_object::text() {
                self.process.put(self.label + offsets::instance::parent(), 0_usize);
            }
            Ok(())

        }
    }
    process.put(ball + offsets::instance::parent(), 0xb000_usize);
    process.put(label + offsets::instance::parent(), ball);
    cache.slashes_fury_label = Some(label);
    cache.slashes_fury_label_root = Some(ball);
    cache.slashes_fury_label_parents = vec![(label, ball), (ball, 0xb000)];
    cache.slashes_fury_counter_value = None;
    assert_eq!(
        cache.read_slashes_fury_counter(
            &DetachOnText {
                process: &process,
                label
            },
            ball,
            character,
            player,
            true,
            now + Duration::from_millis(250),
        ),
        None
    );

}
