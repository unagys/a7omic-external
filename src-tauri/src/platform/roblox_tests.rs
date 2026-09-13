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
        fake.set(root + offsets::instance::__children_start, 0x3000_usize);
        fake.set(0x3000, 0x3100_usize);
        fake.set(0x3000 + offsets::instance::__children_end, 0x3110_usize);
        fake.set(0x3100, child);
        fake.set(child + offsets::instance::__children_start, 0x4000_usize);
        fake.set(0x4000, 0x4100_usize);
        fake.set(0x4000 + offsets::instance::__children_end, 0x4110_usize);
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
        fake.set(instance + __attribute_component_map, component);
        fake.set(component, 0x2100_usize);
        fake.set(component + 0x8, 0x2110_usize);
        fake.set(0x2100, entry);
        fake.set(entry, 1_u32);
        fake.set(entry + 0x10, listing);
        fake.set(listing, key);
        fake.set_bytes(key + __attribute_key_name, b"realBall");
        fake.set(
            key + __attribute_key_name + offsets::misc::__string_length,
            8_u64,
        );
        fake.set(listing + __attribute_value, 1_u8);

        assert_eq!(
            Instance::new(&fake, instance)
                .attribute_bool("realBall")
                .unwrap(),
            Some(true)
        );
    }

    #[test]
    fn rejects_non_boolean_attribute_bytes() {
        let fake = FakeProcess::default();
        let instance = 0x1000;
        let component = 0x2000;
        let entry = 0x3000;
        let listing = 0x4000;
        let key = 0x5000;
        fake.set(instance + __attribute_component_map, component);
        fake.set(component, 0x2100_usize);
        fake.set(component + 0x8, 0x2110_usize);
        fake.set(0x2100, entry);
        fake.set(entry, 1_u32);
        fake.set(entry + 0x10, listing);
        fake.set(listing, key);
        fake.set_bytes(key + __attribute_key_name, b"IsHooked");
        fake.set(
            key + __attribute_key_name + offsets::misc::__string_length,
            8_u64,
        );
        fake.set(listing + __attribute_value, 0x40_u8);

        assert_eq!(
            Instance::new(&fake, instance)
                .attribute_bool("IsHooked")
                .unwrap(),
            None
        );
    }

    #[test]
    fn decodes_a_numeric_attribute() {
        let fake = FakeProcess::default();
        let instance = 0x1000;
        let component = 0x2000;
        let entry = 0x3000;
        let listing = 0x4000;
        let key = 0x5000;
        fake.set(instance + __attribute_component_map, component);
        fake.set(component, 0x2100_usize);
        fake.set(component + 0x8, 0x2110_usize);
        fake.set(0x2100, entry);
        fake.set(entry, 1_u32);
        fake.set(entry + 0x10, listing);
        fake.set(listing, key);
        fake.set_bytes(key + __attribute_key_name, b"RepairProgress");
        fake.set(
            key + __attribute_key_name + offsets::misc::__string_length,
            14_u64,
        );
        fake.set(listing + __attribute_value, 0.63_f64);

        assert_eq!(
            Instance::new(&fake, instance)
                .attribute_number("RepairProgress")
                .unwrap(),
            Some(0.63)
        );
    }

    #[test]
    fn typed_attribute_reads_the_requested_record_before_a_noisy_neighbor() {
        let fake = FakeProcess::default();
        let instance = 0x1000;
        let map = 0x2000;
        let slots = 0x3000;
        let component = 0x4000;
        let records = 0x5000;
        let key = 0x6000;
        let kind = 0x7000;
        let kind_name = 0x8000;
        fake.set(instance + __attribute_component_map, map);
        fake.set(map, [slots, slots + 0x10]);
        fake.set(slots, [component, 13_usize]);
        fake.set(
            component,
            [0_u64, records as u64, (2_u64 << 32) | 2, 0, 0, 0],
        );
        fake.set(records, [key, kind, 0_usize]);
        fake.set_bytes(key + 0x8, b"Team");
        fake.set(key + 0x18, 4_u64);
        fake.set(kind + 0x8, kind_name);
        fake.set_bytes(kind_name, b"double");
        fake.set(kind_name + 0x10, 6_u64);
        fake.set(records + 0x18, -1.0_f64);
        fake.set(records + 0x58, [0_usize, 0, 0]);

        assert_eq!(
            Instance::new(&fake, instance)
                .typed_attribute("Team")
                .unwrap(),
            Some(AttributeValue::Number(-1.0))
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
        let ability = listing + __attribute_size * 4;
        fake.set(instance + __attribute_component_map, component);
        fake.set(component, 0x2100_usize);
        fake.set(component + 0x8, 0x2110_usize);
        fake.set(0x2100, entry);
        fake.set(entry, 0_u32);
        fake.set(entry + 0x10, listing);
        for index in 0..4 {
            fake.set(listing + __attribute_size * index, filler_key);
        }
        fake.set_bytes(filler_key + __attribute_key_name, b"Other");
        fake.set(
            filler_key + __attribute_key_name + offsets::misc::__string_length,
            5_u64,
        );
        fake.set(ability, ability_key);
        fake.set(ability_key + __attribute_key_name, ability_name);
        fake.set_bytes(ability_name, b"CurrentlyEquippedAbility");
        fake.set(
            ability_key + __attribute_key_name + offsets::misc::__string_length,
            24_u64,
        );
        fake.set_bytes(ability + __attribute_value, b"Rapture");
        fake.set(
            ability + __attribute_value + offsets::misc::__string_length,
            7_u64,
        );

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
    fn rejects_overflowing_class_descriptor_addresses() {
        let fake = FakeProcess::default();
        let instance = 0x1000;
        fake.set(instance + offsets::instance::__class_descriptor, usize::MAX);

        assert!(Instance::new(&fake, instance).class().is_err());
    }

    #[test]
    fn name_rejects_overflowing_instance_addresses() {
        let fake = FakeProcess::default();

        assert!(matches!(
            Instance::new(&fake, usize::MAX).name(),
            Err(ProcessError::InvalidString)
        ));
    }

    #[test]
    fn name_rejects_overflowing_container_addresses() {
        let fake = FakeProcess::default();
        let instance = 0x1000;
        fake.set(instance + offsets::instance::__name_container, usize::MAX);

        assert!(matches!(
            Instance::new(&fake, instance).name(),
            Err(ProcessError::InvalidString)
        ));
    }

    #[test]
    fn name_keeps_zero_container_empty() {
        let fake = FakeProcess::default();

        assert_eq!(Instance::new(&fake, 0x1000).name().unwrap(), "");
    }
}
