use std::collections::HashMap;

use super::*;

#[derive(Default)]
struct Memory(HashMap<usize, u8>);

impl Memory {
    fn put(&mut self, address: usize, value: u64) {
        for (offset, byte) in value.to_le_bytes().into_iter().enumerate() {
            self.0.insert(address + offset, byte);
        }
    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, bytes: &mut [u8]) -> Result<(), ProcessError> {
        for (offset, byte) in bytes.iter_mut().enumerate() {
            *byte = *self
                .0
                .get(&(address + offset))
                .ok_or(ProcessError::InvalidString)?;
        }
        Ok(())
    }
}

fn fixture() -> (Memory, AccountTarget) {
    let target = AccountTarget {
        base: 0x10000,
        fake: 0x20000,
        data: 0x30000,
        players: 0x40000,
        local: 0x50000,
        user_id: 8131952550,
    };
    let mut memory = Memory::default();
    for (address, value) in [
        (
            target.base + offsets::fake_data_model::__pointer,
            target.fake as u64,
        ),
        (
            target.fake + offsets::fake_data_model::__real_data_model,
            target.data as u64,
        ),
        (
            target.players + offsets::instance::__parent,
            target.data as u64,
        ),
        (
            target.players + offsets::player::__local_player,
            target.local as u64,
        ),
        (
            target.local + offsets::instance::__parent,
            target.players as u64,
        ),
        (target.local + offsets::player::__user_id, target.user_id),
    ] {
        memory.put(address, value);
    }
    (memory, target)
}

#[test]
fn account_requires_username_and_stable_user_id() {
    let account = parse(br#"{"username":"x28bian","user_id":8131952550}"#).unwrap();
    assert!(matches(&account, "X28BIAN", 8131952550));
    assert!(!matches(&account, "x28bian", 12));
    assert!(!matches(&account, "alt_account", 8131952550));
    assert!(!matches(&account, "alt_account", 12));
}

#[test]
fn malformed_account_never_disables_the_filter() {
    for json in [
        r#"{"username":"x28bian"}"#,
        r#"{"username":"x28bian","user_id":0}"#,
        r#"{"username":" x28bian","user_id":8131952550}"#,
        r#"{"username":"x28bian","user_id":8131952550,"fallback":true}"#,
    ] {
        assert!(parse(json.as_bytes()).is_err());
    }
}

#[test]
fn current_account_rejects_reconnect_and_stale_player_mapping() {
    let (memory, target) = fixture();
    assert!(target.current(&memory));
    for address in [
        target.base + offsets::fake_data_model::__pointer,
        target.fake + offsets::fake_data_model::__real_data_model,
        target.players + offsets::instance::__parent,
        target.players + offsets::player::__local_player,
        target.local + offsets::instance::__parent,
        target.local + offsets::player::__user_id,
    ] {
        let (mut changed, _) = fixture();
        changed.put(address, 0x99000);
        assert!(
            !target.current(&changed),
            "changed account evidence at {address:x}"
        );
    }
    assert!(!target.current(&Memory::default()));
}

#[test]
fn only_the_requested_account_survives_multiple_clients() {
    let account = parse(br#"{"username":"x28bian","user_id":8131952550}"#).unwrap();
    let clients = [
        (41472, "alt_one", 12),
        (66904, "x28bian", 8131952550),
        (62776, "alt_two", 13),
    ];
    let selected: Vec<_> = clients
        .iter()
        .filter(|(_, username, user_id)| matches(&account, username, *user_id))
        .collect();
    assert_eq!(selected, vec![&clients[1]]);
    assert!(
        !clients
            .iter()
            .filter(|(pid, _, _)| *pid != 66904)
            .any(|(_, username, user_id)| matches(&account, username, *user_id))
    );
    assert!(matches(&account, "x28bian", 8131952550));
}
