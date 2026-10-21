use super::*;

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use bytemuck::{Pod, bytes_of};

    use super::*;

    #[derive(Default)]
    struct FakeProcess {
        bytes: Mutex<HashMap<usize, u8>>,
        reads: std::sync::atomic::AtomicUsize,
    }

    impl FakeProcess {
        fn set<T: Pod>(&self, address: usize, value: T) {

            let mut memory = self.bytes.lock().unwrap();
            for (index, byte) in bytes_of(&value).iter().enumerate() {
                memory.insert(address + index, *byte);
            }

        }

        fn set_bytes(&self, address: usize, value: &[u8]) {

            let mut memory = self.bytes.lock().unwrap();
            for (index, byte) in value.iter().enumerate() {
                memory.insert(address + index, *byte);
            }

        }
    }

    impl ProcessIo for FakeProcess {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

            self.reads.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let memory = self.bytes.lock().unwrap();
            for (index, byte) in buffer.iter_mut().enumerate() {
                *byte = *memory.get(&(address + index)).unwrap_or(&0);
            }
            Ok(())

        }
    }

    #[test]
    fn descendant_walk_is_bounded_and_cycle_safe() {

        let fake = FakeProcess::default();
        let root = 0x1000;
        let child = 0x2000;
        fake.set(root + offsets::instance::children_start(), 0x3000_usize);
        fake.set(0x3000, 0x3100_usize);
        fake.set(0x3000 + offsets::instance::children_end(), 0x3110_usize);
        fake.set(0x3100, child);
        fake.set(child + offsets::instance::children_start(), 0x4000_usize);
        fake.set(0x4000, 0x4100_usize);
        fake.set(0x4000 + offsets::instance::children_end(), 0x4110_usize);
        fake.set(0x4100, root);

        let found = Instance::new(&fake, root).descendants(100, 10).unwrap();

        assert_eq!(found.len(), 2);
        assert_eq!(found[0].1, 0);
        assert_eq!(found[1].1, 1);

    }

    #[test]
    fn decodes_a_boolean_attribute() {

        let fake = FakeProcess::default();
        let instance = 0x1000;
        let component = 0x2000;
        let entry = 0x3000;
        let listing = 0x4000;
        let key = 0x5000;
        fake.set(instance + attribute_component_map, component);
        fake.set(component, 0x2100_usize);
        fake.set(component + 0x8, 0x2110_usize);
        fake.set(0x2100, entry);
        fake.set(entry, 1_u32);
        fake.set(entry + 0x10, listing);
        fake.set(listing, key);
        fake.set_bytes(key + attribute_key_name, b"realBall");
        fake.set(key + attribute_key_name + offsets::misc::string_length(), 8_u64);
        fake.set(listing + attribute_value, 1_u8);

        assert_eq!(
            Instance::new(&fake, instance)
                .attribute_bool("realBall")
                .unwrap(),
            Some(true)
        );

    }

    #[test]
    fn decodes_a_number_attribute() {

        let fake = FakeProcess::default();
        let instance = 0x1000;
        let component = 0x2000;
        let entry = 0x3000;
        let listing = 0x4000;
        let key = 0x5000;
        fake.set(instance + attribute_component_map, component);
        fake.set(component, 0x2100_usize);
        fake.set(component + 0x8, 0x2110_usize);
        fake.set(0x2100, entry);
        fake.set(entry, 1_u32);
        fake.set(entry + 0x10, listing);
        fake.set(listing, key);
        fake.set_bytes(key + attribute_key_name, b"TornadoTime");
        fake.set(key + attribute_key_name + offsets::misc::string_length(), 11_u64);
        fake.set(listing + attribute_value, 1.75_f64);

        assert_eq!(
            Instance::new(&fake, instance)
                .attribute_number("TornadoTime")
                .unwrap(),
            Some(1.75)
        );

    }

    #[test]
    fn scans_attributes_past_invalid_component_counts() {

        let fake = FakeProcess::default();
        let instance = 0x1000;
        let component = 0x2000;
        let entry = 0x3000;
        let listing = 0x4000;
        let filler_key = 0x5000;
        let ability_key = 0x6000;
        let ability_name = 0x7000;
        let ability = listing + attribute_size * 4;
        fake.set(instance + attribute_component_map, component);
        fake.set(component, 0x2100_usize);
        fake.set(component + 0x8, 0x2110_usize);
        fake.set(0x2100, entry);
        fake.set(entry, 0_u32);
        fake.set(entry + 0x10, listing);
        for index in 0..4 {
            fake.set(listing + attribute_size * index, filler_key);
        }
        fake.set_bytes(filler_key + attribute_key_name, b"Other");
        fake.set(filler_key + attribute_key_name + offsets::misc::string_length(), 5_u64);
        fake.set(ability, ability_key);
        fake.set(ability_key + attribute_key_name, ability_name);
        fake.set_bytes(ability_name, b"CurrentlyEquippedAbility");
        fake.set(ability_key + attribute_key_name + offsets::misc::string_length(), 24_u64);
        fake.set_bytes(ability + attribute_value, b"Rapture");
        fake.set(ability + attribute_value + offsets::misc::string_length(), 7_u64);

        assert_eq!(
            Instance::new(&fake, instance)
                .attribute_string("CurrentlyEquippedAbility")
                .unwrap()
                .as_deref(),
            Some("Rapture")
        );

        fake.set(entry, 1_u32);
        assert_eq!(
            Instance::new(&fake, instance)
                .attribute_string("CurrentlyEquippedAbility")
                .unwrap()
                .as_deref(),
            Some("Rapture")
        );

    }

    #[test]
    fn rejects_overflowing_instance_addresses() {

        let fake = FakeProcess::default();
        let instance = Instance::new(&fake, usize::MAX);

        assert!(instance.attribute_names().is_err());

    }

    #[test]
    fn corrupt_name_container_returns_address_error() {

        let fake = FakeProcess::default();
        let address = 0x1000;
        fake.set(address + offsets::instance::name_container(), usize::MAX);

        assert!(matches!(
            Instance::new(&fake, address).name(),
            Err(ProcessError::AddressOverflow { base, .. }) if base == usize::MAX
        ));

    }

    #[test]
    fn corrupt_instance_address_and_primitive_return_errors() {

        let fake = FakeProcess::default();
        let corrupt = Instance::new(&fake, usize::MAX);
        assert!(matches!(
            corrupt.name(),
            Err(ProcessError::AddressOverflow { .. })
        ));
        assert!(matches!(
            corrupt.class(),
            Err(ProcessError::AddressOverflow { .. })
        ));
        assert!(matches!(
            corrupt.children(),
            Err(ProcessError::AddressOverflow { .. })
        ));
        assert!(matches!(
            corrupt.parent(),
            Err(ProcessError::AddressOverflow { .. })
        ));

        let address = 0x1000;
        fake.set(address + offsets::base_part::primitive(), usize::MAX);
        assert!(matches!(
            Instance::new(&fake, address).position(),
            Err(ProcessError::AddressOverflow { base, .. }) if base == usize::MAX
        ));

    }

    #[test]
    fn cached_attributes_validate_ancestry_without_rescanning_every_slot() {

        let fake = FakeProcess::default();
        fake.set(0x1000 + attribute_component_map, 0x2000_usize);
        fake.set(0x2000, 0x2100_usize);
        fake.set(0x2008, 0x2110_usize);
        fake.set(0x2100, 0x3000_usize);
        fake.set(0x3010, 0x4000_usize);
        fake.set(0x4000, 0x5000_usize);
        fake.set_bytes(0x5008, b"target");
        fake.set(0x5008 + offsets::misc::string_length(), 6_u64);
        let instance = Instance::new(&fake, 0x1000);
        let mut cache = None;
        assert_eq!(
            instance
                .cached_attribute_address("target", &mut cache)
                .unwrap(),
            Some(0x4000)
        );
        fake.reads.store(0, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(
            instance
                .cached_attribute_address("target", &mut cache)
                .unwrap(),
            Some(0x4000)
        );
        assert!(fake.reads.load(std::sync::atomic::Ordering::Relaxed) <= 10);
        // the old slot stays readable after reallocation.
        fake.set(0x3010, 0x6000_usize);
        fake.set(0x6000, 0x5000_usize);
        assert_eq!(
            instance
                .cached_attribute_address("target", &mut cache)
                .unwrap(),
            Some(0x6000)
        );
        fake.set_bytes(0x5008, b"others");
        assert_eq!(
            instance
                .cached_attribute_address("target", &mut cache)
                .unwrap(),
            None
        );
        assert!(cache.is_none());

    }

    #[test]
    fn cached_attribute_rejects_a_removed_component_and_shortened_vector() {

        let fake = FakeProcess::default();
        fake.set(0x1000 + attribute_component_map, 0x2000_usize);
        fake.set(0x2000, 0x2100_usize);
        fake.set(0x2008, 0x2110_usize);
        fake.set(0x2100, 0x3000_usize);
        fake.set(0x3000, 0x4000_usize);
        fake.set(0x3008, 0x4000 + attribute_size * 2);
        fake.set(0x4000 + attribute_size, 0x5000_usize);
        fake.set_bytes(0x5008, b"target");
        fake.set(0x5008 + offsets::misc::string_length(), 6_u64);
        let instance = Instance::new(&fake, 0x1000);
        let mut cache = None;
        assert_eq!(
            instance
                .cached_attribute_address("target", &mut cache)
                .unwrap(),
            Some(0x4058)
        );
        fake.set(0x3008, 0x4000 + attribute_size);
        assert_eq!(
            instance
                .cached_attribute_address("target", &mut cache)
                .unwrap(),
            None
        );
        fake.set(0x3008, 0x4000 + attribute_size * 2);
        assert_eq!(
            instance
                .cached_attribute_address("target", &mut cache)
                .unwrap(),
            Some(0x4058)
        );
        fake.set(0x1000 + attribute_component_map, 0_usize);
        assert_eq!(
            instance
                .cached_attribute_address("target", &mut cache)
                .unwrap(),
            None
        );

    }
}
