use super::*;

fn gate(address: usize, powered: Option<bool>) -> Gate {
    Gate {
        key: WorldEntityKey {
            address,
            generation: 1,
        },
        value: address + 0x1000,
        powered,
    }
}

#[test]
fn enabling_with_a_powered_gate_only_establishes_the_baseline() {
    let ready = gate(0x1000, Some(true));
    let mut power = Power::default();
    power.update(Some(&[ready]), &[ready.key], 1, 1_000);
    assert!(power.take_notice().is_none());
    power.update(Some(&[ready]), &[ready.key], 2, 1_010);
    assert!(power.take_notice().is_none());
}

#[test]
fn an_unreadable_gate_does_not_suppress_another_gates_power_transition() {
    let mut ready = gate(0x1000, Some(false));
    let missing = gate(0x2000, None);
    let keys = [ready.key, missing.key];
    let mut power = Power::default();
    power.update(Some(&[ready, missing]), &keys, 1, 1_000);
    ready.powered = Some(true);
    power.update(Some(&[ready, missing]), &keys, 2, 1_010);
    let notice = power
        .take_notice()
        .expect("the independently observed gate should alert");
    assert_eq!(notice.source_key, ready.key.into());
    assert_eq!(notice.source_sequence, 2);
    assert_eq!(notice.observed_at_ms, 1_010);
    power.update(Some(&[ready, missing]), &keys, 2, 1_011);
    assert!(power.take_notice().is_none());
}

#[test]
fn gate_order_does_not_reset_the_baseline_or_replay_a_notice() {
    let mut first = gate(0x1000, Some(false));
    let second = gate(0x2000, Some(false));
    let mut power = Power::default();
    power.update(Some(&[first, second]), &[first.key, second.key], 1, 1_000);
    first.powered = Some(true);
    power.update(Some(&[second, first]), &[second.key, first.key], 1, 1_010);
    assert_eq!(power.take_notice().unwrap().source_key, first.key.into());
    power.update(Some(&[first, second]), &[first.key, second.key], 2, 1_020);
    assert!(power.take_notice().is_none());
}

#[test]
fn unknown_replaced_values_and_new_world_generations_do_not_form_edges() {
    for replacement in 0..3 {
        let mut sample = gate(0x1000, Some(false));
        let mut power = Power::default();
        power.update(Some(&[sample]), &[sample.key], 1, 1_000);
        match replacement {
            0 => {
                sample.powered = None;
                power.update(Some(&[sample]), &[sample.key], 1, 1_005);
            }
            1 => sample.value += 1,
            _ => sample.key.generation += 1,
        }
        sample.powered = Some(true);
        power.update(Some(&[sample]), &[sample.key], 2, 1_010);
        assert!(power.take_notice().is_none());
    }
}

#[test]
fn disabled_removed_and_rolled_back_worlds_discard_pending_notices() {
    for invalidation in 0..3 {
        let mut sample = gate(0x1000, Some(false));
        let mut power = Power::default();
        power.update(Some(&[sample]), &[sample.key], 10, 1_000);
        sample.powered = Some(true);
        power.update(Some(&[sample]), &[sample.key], 11, 1_010);
        match invalidation {
            0 => power.update(None, &[sample.key], 11, 1_020),
            1 => power.update(Some(&[]), &[], 12, 1_020),
            _ => power.update(Some(&[sample]), &[sample.key], 1, 1_020),
        }
        assert!(power.take_notice().is_none());
        power.update(Some(&[sample]), &[sample.key], 12, 1_030);
        assert!(power.take_notice().is_none());
    }
}

#[test]
fn simultaneous_power_changes_emit_one_deterministic_notice() {
    let mut first = gate(0x1000, Some(false));
    let mut second = gate(0x2000, Some(false));
    let keys = [second.key, first.key];
    let mut power = Power::default();
    power.update(Some(&[second, first]), &keys, 1, 1_000);
    first.powered = Some(true);
    second.powered = Some(true);
    power.update(Some(&[second, first]), &keys, 2, 1_010);
    assert_eq!(power.take_notice().unwrap().source_key, first.key.into());
    assert!(power.take_notice().is_none());
}
