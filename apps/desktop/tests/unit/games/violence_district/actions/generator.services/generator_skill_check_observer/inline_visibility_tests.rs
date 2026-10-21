use std::collections::HashMap;
use std::sync::atomic::AtomicUsize;

use bytemuck::{Pod, bytes_of};

use crate::process::ProcessError;

use super::*;

#[derive(Default)]
struct Memory(HashMap<usize, u8>);

impl Memory {
    fn set<T: Pod>(&mut self, address: usize, value: T) {

        self.0.extend(bytes_of(&value).iter().enumerate().map(|(index, byte)| (address + index, *byte)));

    }

    fn name(&mut self, address: usize, name: &str) {

        let container = address + 0x800;
        let string = container + offsets::instance::__name;
        self.set(address + offsets::instance::__name_container, container);
        let data = if name.len() >= 16 {

            self.set(string, string + 0x80);
            string + 0x80

        } else {
            string
        };
        self.0.extend(name.bytes().enumerate().map(|(index, value)| (data + index, value)));
        self.set(string + offsets::misc::__string_length, name.len() as u64);

    }

    fn children(&mut self, address: usize, children: &[usize]) {

        let list = address + 0x900;
        let entries = address + 0xa00;
        self.set(address + offsets::instance::__children_start, list);
        self.set(list, entries);
        self.set(list + offsets::instance::__children_end, entries + children.len() * 0x10);
        for (index, child) in children.iter().enumerate() {
            self.set(entries + index * 0x10, *child);
        }

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let expected = buffer.len();
        for (index, value) in buffer.iter_mut().enumerate() {
            *value = *self.0.get(&(address + index)).ok_or(ProcessError::PartialTransfer {
                address,
                actual: index,
                expected,
            })?;
        }
        Ok(())

    }
}

fn candidate(memory: &mut Memory, base: usize) -> GeneratorSkillCheckCandidate {

    let result = GeneratorSkillCheckCandidate {
        player: base,
        gui: base + 0x1000,
        prompt: base + 0x2000,
        check: base + 0x3000,
        goal: base + 0x4000,
        line: base + 0x5000,
    };
    for (child, parent) in [
        (result.gui, result.player),
        (result.prompt, result.gui),
        (result.check, result.prompt),
        (result.goal, result.check),
        (result.line, result.check),
    ] {
        memory.set(child + offsets::instance::__parent, parent);
    }
    memory.set(result.prompt + offsets::gui_object::__enabled, 1_u8);
    for child in [result.check, result.goal, result.line] {
        memory.set(child + offsets::gui_object::__visible, 1_u8);
    }
    result

}

#[test]
fn hidden_ancestors_or_markers_never_offer_a_skill_check() {

    for hidden in 0..4 {

        let mut memory = Memory::default();
        let candidate = candidate(&mut memory, 0x10000);
        assert_eq!(read_active(&memory, candidate), Some(true));
        let address = match hidden {

            0 => candidate.prompt + offsets::gui_object::__enabled,
            1 => candidate.check + offsets::gui_object::__visible,
            2 => candidate.goal + offsets::gui_object::__visible,
            _ => candidate.line + offsets::gui_object::__visible,

        };
        memory.set(address, 0_u8);
        assert_eq!(read_active(&memory, candidate), Some(false));

    }

}

#[test]
fn reparented_prompt_or_marker_is_unknown_not_a_current_check() {

    for child in 0..5 {

        let mut memory = Memory::default();
        let candidate = candidate(&mut memory, 0x10000);
        let address = [candidate.gui, candidate.prompt, candidate.check, candidate.goal, candidate.line][child];
        memory.set(address + offsets::instance::__parent, 0_usize);
        assert_eq!(read_active(&memory, candidate), None);
        assert!(
            select_active(
                &memory,
                GeneratorSkillCheckMapping {
                    candidates: [candidate, GeneratorSkillCheckCandidate::default()],
                }
            )
            .is_err()
        );

    }

}

#[test]
fn duplicate_mapping_is_one_prompt_but_two_visible_templates_are_ambiguous() {

    let mut memory = Memory::default();
    let first = candidate(&mut memory, 0x10000);
    let second = candidate(&mut memory, 0x20000);
    assert_eq!(
        select_active(
            &memory,
            GeneratorSkillCheckMapping {
                candidates: [first, first],
            }
        ),
        Ok(Some(first))
    );
    assert!(
        select_active(
            &memory,
            GeneratorSkillCheckMapping {
                candidates: [first, second],
            }
        )
        .is_err()
    );
    memory.set(second.prompt + offsets::gui_object::__enabled, 0_u8);
    assert_eq!(
        select_active(
            &memory,
            GeneratorSkillCheckMapping {
                candidates: [first, second],
            }
        ),
        Ok(Some(first))
    );
    memory.0.remove(&(second.prompt + offsets::gui_object::__enabled));
    assert!(
        select_active(
            &memory,
            GeneratorSkillCheckMapping {
                candidates: [first, second],
            }
        )
        .is_err()
    );

}

struct ChangingRotation {
    memory: Memory,
    address: usize,
    values: Vec<f32>,
    reads: AtomicUsize,
}

impl ProcessIo for ChangingRotation {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        if address == self.address && buffer.len() == 4 {

            let index = self.reads.fetch_add(1, Ordering::Relaxed).min(self.values.len() - 1);
            buffer.copy_from_slice(&self.values[index].to_le_bytes());
            return Ok(());

        }
        self.memory.read_bytes(address, buffer)

    }
}

#[test]
fn rotation_pair_retries_a_torn_line_and_uses_the_latest_stable_value() {

    let mut memory = Memory::default();
    let candidate = candidate(&mut memory, 0x10000);
    memory.set(candidate.goal + offsets::gui_object::__rotation, 90.0_f32);
    let changing = ChangingRotation {
        memory,
        address: candidate.line + offsets::gui_object::__rotation,
        values: vec![170.0, 171.0, 171.0, 171.0],
        reads: AtomicUsize::new(0),
    };
    assert_eq!(read_rotations(&changing, candidate), Some((90.0, 171.0)));
    assert_eq!(changing.reads.load(Ordering::Relaxed), 4);

}

#[test]
fn continuously_changing_rotations_do_not_produce_a_mixed_sample() {

    for changing_goal in [false, true] {

        let mut memory = Memory::default();
        let candidate = candidate(&mut memory, 0x10000);
        memory.set(candidate.goal + offsets::gui_object::__rotation, 90.0_f32);
        memory.set(candidate.line + offsets::gui_object::__rotation, 170.0_f32);
        let changing = ChangingRotation {
            memory,
            address: (if changing_goal { candidate.goal } else { candidate.line }) + offsets::gui_object::__rotation,
            values: vec![170.0, 171.0, 172.0, 173.0, 174.0, 175.0],
            reads: AtomicUsize::new(0),
        };
        assert_eq!(read_rotations(&changing, candidate), None);
        assert_eq!(changing.reads.load(Ordering::Relaxed), 6);

    }

}

fn reader_fixture() -> (Memory, GeneratorSkillCheckRequest, GeneratorSkillCheckCandidate) {

    let mut memory = Memory::default();
    let candidate = candidate(&mut memory, 0x10000);
    let request = GeneratorSkillCheckRequest {
        player: PlayerKey { player_address: candidate.player, generation: 1 },
        character: 0x90000,
    };
    memory.set(candidate.player + offsets::player::__model_instance, request.character);
    for (address, name) in [
        (candidate.gui, "PlayerGui"),
        (candidate.prompt, "SkillCheckPromptGui"),
        (candidate.check, "Check"),
        (candidate.goal, "Goal"),
        (candidate.line, "Line"),
    ] {
        memory.name(address, name);
    }
    memory.children(candidate.player, &[candidate.gui]);
    memory.children(candidate.gui, &[candidate.prompt]);
    memory.children(candidate.prompt, &[candidate.check]);
    memory.children(candidate.check, &[candidate.goal, candidate.line]);
    memory.set(candidate.goal + offsets::gui_object::__rotation, 90.0_f32);
    memory.set(candidate.line + offsets::gui_object::__rotation, 170.0_f32);
    (memory, request, candidate)

}

#[test]
fn an_unknown_character_read_preserves_the_check_generation() {

    for replacement in [None, Some(0_usize), Some(0xa0000_usize)] {

        let (mut memory, request, _) = reader_fixture();
        let mut reader = Reader::new(Instant::now());
        let first = reader.read(&memory, request);
        assert!(first.active && first.mapped);
        let field = request.player.player_address + offsets::player::__model_instance;
        match replacement {

            Some(value) => memory.set(field, value),
            None => {
                memory.0.remove(&field);
            }

        }
        let unknown = reader.read(&memory, request);
        assert!(!unknown.mapped);
        assert!(unknown.observed_at.is_none());
        assert_eq!(unknown.generation, first.generation);
        assert!(!unknown.active);
        memory.set(field, request.character);
        let recovered = reader.read(&memory, request);
        assert!(recovered.active && recovered.mapped);
        assert_eq!(recovered.generation, first.generation);

    }

}

#[test]
fn an_unreliable_rotation_gap_preserves_the_check_generation() {

    let (memory, request, candidate) = reader_fixture();
    let mut reader = Reader::new(Instant::now());
    let first = reader.read(&memory, request);
    assert!(first.active && first.mapped);

    let changing = ChangingRotation {
        memory,
        address: candidate.line + offsets::gui_object::__rotation,
        values: vec![170.0, 171.0, 172.0, 173.0, 174.0, 175.0],
        reads: AtomicUsize::new(0),
    };
    let unreliable = reader.read(&changing, request);
    assert!(!unreliable.active);
    assert!(!unreliable.mapped);
    assert!(unreliable.observed_at.is_some());
    assert_eq!(unreliable.generation, first.generation);

    let recovered = reader.read(&changing.memory, request);
    assert!(recovered.active && recovered.mapped);
    assert_eq!(recovered.generation, first.generation);

}

struct LostCharacter<'a> {
    memory: &'a Memory,
    field: usize,
    reads: AtomicUsize,
}

impl ProcessIo for LostCharacter<'_> {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        if address == self.field && self.reads.fetch_add(1, Ordering::Relaxed) == 1 {
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });
        }
        self.memory.read_bytes(address, buffer)

    }
}

#[test]
fn losing_the_character_after_reading_rotations_preserves_the_check_generation() {

    let (memory, request, _) = reader_fixture();
    let mut reader = Reader::new(Instant::now());
    let first = reader.read(&memory, request);
    assert!(first.active && first.mapped);
    let transient = LostCharacter {
        memory: &memory,
        field: request.player.player_address + offsets::player::__model_instance,
        reads: AtomicUsize::new(0),
    };
    let unknown = reader.read(&transient, request);
    assert!(!unknown.mapped);
    assert!(unknown.observed_at.is_none());
    assert!(!unknown.active);
    let recovered = reader.read(&memory, request);
    assert!(recovered.active && recovered.mapped);
    assert_eq!(recovered.generation, first.generation);

}

#[test]
fn an_unknown_read_across_a_line_wrap_does_not_rearm_the_same_check() {

    let (mut memory, request, candidate) = reader_fixture();
    let mut reader = Reader::new(Instant::now());
    let first = reader.read(&memory, request);
    memory.set(candidate.line + offsets::gui_object::__rotation, 200.0_f32);
    assert_eq!(reader.read(&memory, request).generation, first.generation);
    let transient = LostCharacter {
        memory: &memory,
        field: request.player.player_address + offsets::player::__model_instance,
        reads: AtomicUsize::new(0),
    };
    assert!(!reader.read(&transient, request).active);
    memory.set(candidate.line + offsets::gui_object::__rotation, 0.0_f32);
    assert_eq!(reader.read(&memory, request).generation, first.generation);
    memory.set(candidate.line + offsets::gui_object::__rotation, 10.0_f32);
    assert_eq!(reader.read(&memory, request).generation, first.generation);

}

#[test]
fn an_observed_hidden_check_and_a_new_character_still_start_new_cycles() {

    let (mut memory, mut request, candidate) = reader_fixture();
    let mut reader = Reader::new(Instant::now());
    let first = reader.read(&memory, request);
    assert!(first.mapped);
    memory.set(candidate.check + offsets::gui_object::__visible, 0_u8);
    let inactive = reader.read(&memory, request);
    assert!(!inactive.active);
    assert!(inactive.observed_at.is_some());
    memory.set(candidate.check + offsets::gui_object::__visible, 1_u8);
    let next = reader.read(&memory, request);
    assert!(next.mapped);
    assert_eq!(next.generation, first.generation + 1);
    request.character += 0x1000;
    memory.set(candidate.player + offsets::player::__model_instance, request.character);
    let respawn = reader.read(&memory, request);
    assert!(respawn.mapped);
    assert_eq!(respawn.generation, next.generation + 1);

}

#[test]
fn reused_visible_prompt_rearms_only_after_a_confirmed_line_restart() {

    let (mut memory, request, candidate) = reader_fixture();
    let mut reader = Reader::new(Instant::now());
    let first = reader.read(&memory, request);
    for cycle in 1..=3 {

        memory.set(candidate.line + offsets::gui_object::__rotation, 200.0_f32);
        assert_eq!(
            reader.read(&memory, request).generation,
            first.generation + cycle - 1
        );
        memory.set(candidate.line + offsets::gui_object::__rotation, 0.0_f32);
        assert_eq!(
            reader.read(&memory, request).generation,
            first.generation + cycle - 1
        );
        memory.set(candidate.line + offsets::gui_object::__rotation, 10.0_f32);
        assert_eq!(
            reader.read(&memory, request).generation,
            first.generation + cycle
        );

    }
    memory.set(candidate.line + offsets::gui_object::__rotation, 200.0_f32);
    let current = reader.read(&memory, request).generation;
    for line in [0.0_f32, 200.0, 205.0, 359.0, 0.0, 10.0] {

        memory.set(candidate.line + offsets::gui_object::__rotation, line);
        assert_eq!(
            reader.read(&memory, request).generation,
            current,
            "glitch or angle wrap at {line}"
        );

    }
    memory.set(candidate.goal + offsets::gui_object::__rotation, 110.0_f32);
    assert_eq!(reader.read(&memory, request).generation, current);

}

#[test]
fn generation_wraps_to_one_only_on_a_confirmed_new_check() {

    let (mut memory, request, candidate) = reader_fixture();
    let mut reader = Reader::new(Instant::now());
    reader.set_generation_for_test(u64::MAX);
    let first = reader.read(&memory, request);
    assert_eq!(first.generation, 1);
    memory.set(candidate.goal + offsets::gui_object::__rotation, 120.0_f32);
    assert_eq!(reader.read(&memory, request).generation, 1);
    memory.set(candidate.check + offsets::gui_object::__visible, 0_u8);
    assert!(!reader.read(&memory, request).active);
    memory.set(candidate.check + offsets::gui_object::__visible, 1_u8);
    assert_eq!(reader.read(&memory, request).generation, 2);

}

#[test]
fn every_mode_submits_once_in_each_of_three_reused_generator_checks() {

    use crate::games::violence_district::generator_skill_check::{
        GeneratorSkillCheckDecision, GeneratorSkillCheckEngine, GeneratorSkillCheckFrame,
    };
    use crate::settings::SkillCheckMode;
    for mode in [SkillCheckMode::Perfect, SkillCheckMode::Legit, SkillCheckMode::Randomize] {

        let (mut memory, request, candidate) = reader_fixture();
        let mut reader = Reader::new(Instant::now());
        let mut engine = GeneratorSkillCheckEngine::default();
        let mut sample_us = 0;
        for cycle in 0..3 {

            let mut submitted = 0;
            for step in 0..=135 {

                let line = step as f32 * 2.0;
                memory.set(candidate.line + offsets::gui_object::__rotation, line);
                let observed = reader.read(&memory, request);
                sample_us += 5_000;
                let decision = engine.update(GeneratorSkillCheckFrame {
                    active: observed.active,
                    enabled: true,
                    generation: observed.generation,
                    goal_degrees: observed.goal_degrees,
                    line_degrees: observed.line_degrees,
                    in_generator_range: true,
                    input_allowed: true,
                    local_is_survivor: true,
                    mapped: observed.mapped,
                    perfect_skill_check: false,
                    skill_check_mode: Some(mode),
                    sample_age_us: 0,
                    sample_us,
                    skill_check_delay_ms: 0,
                });
                if decision == GeneratorSkillCheckDecision::Fire {

                    submitted += 1;
                    engine.commit(observed.generation);

                }

            }
            assert_eq!(submitted, 1, "{mode:?} cycle {cycle}");

        }

    }

}
