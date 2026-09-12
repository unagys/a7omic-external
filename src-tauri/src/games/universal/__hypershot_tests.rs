use super::*;
use crate::process::ProcessError;

#[derive(Default)]
struct Memory {
    bytes: HashMap<usize, u8>,
    next: usize,
}

impl Memory {
    fn alloc(&mut self, size: usize) -> usize {
        let address = self.next.max(0x1000);
        self.next = address + size.next_multiple_of(0x100);
        for index in 0..size {
            self.bytes.insert(address + index, 0);
        }
        address
    }

    fn set<T: bytemuck::Pod>(&mut self, address: usize, value: T) {
        for (index, byte) in bytemuck::bytes_of(&value).iter().enumerate() {
            self.bytes.insert(address + index, *byte);
        }
    }

    fn string(&mut self, address: usize, value: &str) {
        self.set(address + offsets::misc::__string_length, value.len() as u64);
        let data = if value.len() >= 16 {
            let data = self.alloc(value.len());
            self.set(address, data);
            data
        } else {
            address
        };
        for (index, byte) in value.bytes().enumerate() {
            self.bytes.insert(data + index, byte);
        }
    }

    fn instance(&mut self, name: &str, class: &str, parent: usize) -> usize {
        let instance = self.alloc(0x800);
        let container = self.alloc(0x100);
        let descriptor = self.alloc(0x100);
        let class_name = self.alloc(0x100);
        self.string(container + offsets::instance::__name, name);
        self.string(class_name, class);
        self.set(instance + offsets::instance::__name_container, container);
        self.set(instance + offsets::instance::__class_descriptor, descriptor);
        self.set(descriptor + offsets::instance::__class_name, class_name);
        self.set(instance + offsets::instance::__parent, parent);
        instance
    }

    fn children(&mut self, instance: usize, children: &[usize]) {
        let header = self.alloc(0x100);
        let entries = self.alloc((children.len() * 16).max(16));
        self.set(instance + offsets::instance::__children_start, header);
        self.set(header, entries);
        self.set(
            header + offsets::instance::__children_end,
            entries + children.len() * 16,
        );
        for (index, child) in children.iter().enumerate() {
            self.set(entries + index * 16, *child);
        }
    }

    fn flag(&mut self, instance: usize, name: &str) {
        let map = self.alloc(0x100);
        let slots = self.alloc(0x100);
        let component = self.alloc(0x100);
        let record = self.alloc(0x100);
        let key = self.alloc(0x100);
        let kind = self.alloc(0x100);
        let kind_name = self.alloc(0x100);
        self.set(instance + 0x38, map);
        self.set(map, [slots, slots + 16]);
        self.set(slots, [component, 10_usize]);
        self.set(
            component,
            [0_u64, record as u64, (1_u64 << 32) | 1, 0, 0, 0],
        );
        self.set(record, [key, kind, 0_usize]);
        self.string(key + 8, name);
        self.set(kind + 8, kind_name);
        self.string(kind_name, "bool");
        self.set(record + 0x18, 1_u64);
    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = *self.bytes.get(&(address + index)).unwrap_or(&0);
        }
        Ok(())
    }
}

#[test]
fn hypershot_resolves_live_rig_when_character_points_at_a_corpse() {
    let mut memory = Memory::default();
    let data = memory.instance("game", "DataModel", 0);
    let workspace = memory.instance("Workspace", "Workspace", data);
    let player = memory.instance("target", "Player", data);
    let corpse = memory.instance("target", "Model", data);
    let live = memory.instance("target", "Model", workspace);
    memory.set(data + offsets::data_model::__game_id, __universe_id);
    memory.flag(corpse, "CorpseClone");
    memory.flag(live, "GameNormalized");
    memory.children(workspace, &[live]);

    let resolve = |memory: &Memory| {
        Characters::read(memory, data, workspace)
            .unwrap()
            .unwrap()
            .resolve(
                Instance::new(memory, player),
                Some(Instance::new(memory, corpse)),
            )
            .map(|model| model.address)
    };
    assert_eq!(resolve(&memory), Some(live));

    let duplicate = memory.instance("target", "Model", workspace);
    memory.flag(duplicate, "GameNormalized");
    memory.children(workspace, &[live, duplicate]);
    assert_eq!(resolve(&memory), None);

    memory.children(workspace, &[]);
    assert_eq!(resolve(&memory), None);

    memory.set(data + offsets::data_model::__game_id, 42_u64);
    assert!(
        Characters::read(&memory, data, workspace)
            .unwrap()
            .is_none()
    );
}

#[test]
fn hypershot_does_not_replace_a_live_character_or_cross_player_names() {
    let mut memory = Memory::default();
    let player = memory.instance("target", "Player", 0);
    let current = memory.instance("target", "Model", 0);
    let unrelated = memory.instance("other", "Model", 0);
    memory.flag(unrelated, "CorpseClone");
    let characters = Characters {
        live: HashMap::from([("target".to_string(), Some(Instance::new(&memory, current)))]),
        models: vec![("target".to_string(), Instance::new(&memory, current))],
    };
    assert_eq!(
        characters
            .resolve(
                Instance::new(&memory, player),
                Some(Instance::new(&memory, current))
            )
            .unwrap()
            .address,
        current
    );
    assert!(
        characters
            .resolve(
                Instance::new(&memory, player),
                Some(Instance::new(&memory, unrelated))
            )
            .is_none()
    );
    assert_eq!(
        characters
            .resolve(Instance::new(&memory, player), None)
            .unwrap()
            .address,
        current
    );
}

#[test]
fn hypershot_lists_unclaimed_live_rigs_in_address_order() {
    let mut memory = Memory::default();
    let data = memory.instance("game", "DataModel", 0);
    let workspace = memory.instance("Workspace", "Workspace", data);
    let first = memory.instance("bot-b", "Model", workspace);
    let second = memory.instance("bot-a", "Model", workspace);
    memory.set(data + offsets::data_model::__game_id, __universe_id);
    memory.flag(first, "GameNormalized");
    memory.flag(second, "GameNormalized");
    memory.children(workspace, &[second, first]);

    let characters = Characters::read(&memory, data, workspace).unwrap().unwrap();
    let all = characters
        .unclaimed(&HashSet::new(), &HashSet::new())
        .into_iter()
        .map(|model| model.address)
        .collect::<Vec<_>>();
    let unclaimed = characters
        .unclaimed(&HashSet::from([first]), &HashSet::new())
        .into_iter()
        .map(|model| model.address)
        .collect::<Vec<_>>();

    assert_eq!(all, vec![first, second]);
    assert_eq!(unclaimed, vec![second]);

    let claimed_name = characters
        .unclaimed(&HashSet::new(), &HashSet::from(["bot-a".to_string()]))
        .into_iter()
        .map(|model| model.address)
        .collect::<Vec<_>>();

    assert_eq!(claimed_name, vec![first]);
}

#[test]
fn hypershot_reads_only_actor_bots_from_workspace_mobs() {
    let mut memory = Memory::default();
    let data = memory.instance("game", "DataModel", 0);
    let workspace = memory.instance("Workspace", "Workspace", data);
    let mobs = memory.instance("Mobs", "Folder", workspace);
    let bot = memory.instance("alpha__Bot", "Model", mobs);
    let humanoid = memory.instance("Humanoid", "Humanoid", bot);
    let root = memory.instance("HumanoidRootPart", "Part", bot);
    let sentry = memory.instance("Sentry", "Model", mobs);
    let fake_bot = memory.instance("fake__Bot", "Model", mobs);
    let fake_root = memory.instance("HumanoidRootPart", "Part", fake_bot);
    memory.set(data + offsets::data_model::__game_id, __universe_id);
    memory.flag(bot, "Bot");
    memory.flag(fake_bot, "Bot");
    memory.children(workspace, &[mobs]);
    memory.children(mobs, &[sentry, fake_bot, bot]);
    memory.children(bot, &[humanoid, root]);
    memory.children(fake_bot, &[fake_root]);

    let characters = Characters::read(&memory, data, workspace).unwrap().unwrap();
    let unclaimed = characters
        .unclaimed(&HashSet::new(), &HashSet::new())
        .into_iter()
        .map(|model| model.address)
        .collect::<Vec<_>>();

    assert_eq!(unclaimed, vec![bot]);
}
