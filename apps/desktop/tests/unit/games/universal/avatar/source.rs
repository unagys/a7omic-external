use super::*;

#[derive(Default)]
struct Image {
    bytes: BTreeMap<usize, u8>,
    reads: Vec<(usize, usize)>,
}

impl Image {
    fn put(&mut self, address: usize, value: usize) {

        self.put_bytes(address, &(value as u64).to_le_bytes());

    }

    fn put_bytes(&mut self, address: usize, bytes: &[u8]) {

        for (index, value) in bytes.iter().enumerate() {
            self.bytes.insert(address + index, *value);
        }

    }

    fn class(&mut self, layout: &Layout, address: usize, descriptor: usize, name: &str) {

        assert!(name.len() < 16);
        self.put(address + layout.descriptor, descriptor);
        self.put(descriptor + layout.class_name, descriptor + 0x100);
        let mut header = [0u8; 24];
        header[..name.len()].copy_from_slice(name.as_bytes());
        header[16..].copy_from_slice(&(name.len() as u64).to_le_bytes());
        self.put_bytes(descriptor + 0x100, &header);

    }
}

impl Memory for Image {
    fn read(&mut self, address: usize, size: usize) -> Result<Vec<u8>, String> {

        self.reads.push((address, size));
        Ok((0..size).map(|index| *self.bytes.get(&(address + index)).unwrap_or(&0)).collect())

    }
}

fn fixture(players: bool) -> (SourceDiscovery, Image) {

    let layout = Layout::load().unwrap();
    let mut image = Image::default();
    image.put(0x10000000 + layout.fake, 0x20000000);
    image.put(0x20000000 + layout.real, 0x30000000);
    image.put(0x30000000 + layout.place, 7041939546);
    image.class(&layout, 0x30000000, 0x60000000, "DataModel");
    image.put(0x30000000 + layout.children, 0x70000000);
    image.put(0x70000000, 0x70001000);
    image.put(0x70000008, 0x70001000 + if players { 32 } else { 16 });
    image.put(0x70001000, 0x40000000);
    image.class(&layout, 0x40000000, 0x61000000, "Workspace");
    image.put(0x70001010, 0x41000000);
    image.class(&layout, 0x41000000, 0x62000000, "Players");
    image.put(0x41000000 + layout.parent, 0x30000000);
    image.class(&layout, 0x50000000, 0x63000000, "Player");
    image.put(0x50000000 + layout.parent, 0x41000000);
    image.put(0x50000000 + layout.user, 8577118279);
    let discovery = SourceDiscovery {
        layout,
        base: 0x10000000,
        pid: 7,
        creation: 9,
        expected_place: Some(7041939546),
        root: None,
        child_lists: 0,
    };
    (discovery, image)

}

#[test]
fn missing_players_reuses_one_root_generation_and_refreshes_only_when_it_changes() {

    let (mut discovery, mut image) = fixture(false);
    for _ in 0..8 {
        assert!(discovery.sample(&mut image).unwrap().is_none());
    }
    assert_eq!(discovery.child_lists, 1);
    image.put(0x70000008, 0x70001020);
    assert!(discovery.sample(&mut image).unwrap().is_none());
    assert_eq!(discovery.child_lists, 2);
    for _ in 0..8 {
        assert!(discovery.sample(&mut image).unwrap().is_none());
    }
    assert_eq!(discovery.child_lists, 2);
    image.put(0x41000000 + discovery.layout.local, 0x50000000);
    let proof = discovery.sample(&mut image).unwrap().unwrap();
    assert_eq!(proof.user_id, 8577118279);
    assert_eq!(discovery.child_lists, 2);
    image.reads.clear();
    for _ in 0..16 {
        proof.check(&mut image).unwrap();
    }
    assert!(!image.reads.iter().any(|(address, _)| (0x70000000..0x70002000).contains(address)));
    assert_eq!(image.reads.len(), proof.fields.len() * 2 * 16);

}

#[test]
fn source_proof_rejects_reparenting_account_and_model_replacement() {

    let (mut discovery, mut image) = fixture(true);
    image.put(0x41000000 + discovery.layout.local, 0x50000000);
    let proof = discovery.sample(&mut image).unwrap().unwrap();
    for address in [
        0x10000000 + discovery.layout.fake,
        0x20000000 + discovery.layout.real,
        0x30000000 + discovery.layout.place,
        0x41000000 + discovery.layout.local,
        0x41000000 + discovery.layout.parent,
        0x50000000 + discovery.layout.parent,
        0x50000000 + discovery.layout.descriptor,
        0x50000000 + discovery.layout.user,
    ] {

        let original = word(&mut image, address).unwrap();
        image.put(address, 0);
        assert!(proof.check(&mut image).is_err());
        image.put(address, original);
        proof.check(&mut image).unwrap();

    }
    assert_eq!(discovery.child_lists, 1);

}

#[test]
fn wrong_place_and_empty_model_do_not_enumerate_any_children() {

    let (mut discovery, mut image) = fixture(true);
    discovery.expected_place = Some(1);
    for _ in 0..8 {
        assert!(discovery.sample(&mut image).unwrap().is_none());
    }
    assert_eq!(discovery.child_lists, 0);
    image.put(0x10000000 + discovery.layout.fake, 0);
    assert!(discovery.sample(&mut image).unwrap().is_none());
    assert_eq!(discovery.child_lists, 0);

}

#[test]
fn replaced_service_slot_invalidates_cached_ownership_without_rescanning_in_place() {

    let (mut discovery, mut image) = fixture(true);
    assert!(discovery.sample(&mut image).unwrap().is_none());
    assert_eq!(discovery.child_lists, 1);
    image.class(&discovery.layout, 0x42000000, 0x64000000, "Folder");
    image.put(0x70001010, 0x42000000);
    image.put(0x41000000 + discovery.layout.local, 0x50000000);
    assert!(discovery.sample(&mut image).unwrap().is_none());
    assert_eq!(discovery.child_lists, 1);
    assert!(discovery.sample(&mut image).unwrap().is_none());
    assert_eq!(discovery.child_lists, 2);

}
