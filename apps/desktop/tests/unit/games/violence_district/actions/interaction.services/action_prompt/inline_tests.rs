use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use bytemuck::{Pod, bytes_of};

use crate::process::ProcessError;

use super::*;

mod round_tests {
    use super::*;

    fn memory() -> Memory {

        let mut memory = Memory::default();
        for (address, parent, name, class) in [
            (0x10000, 0x8000, "Local", "Player"),
            (0x20000, 0x10000, "PlayerGui", "PlayerGui"),
            (0x30000, 0x20000, "Survivor", "ScreenGui"),
            (0x40000, 0x30000, "Gen", "Frame"),
            (0x50000, 0x40000, "Gencount", "TextLabel"),
            (0x60000, 0x30000, "time", "Frame"),
            (0x70000, 0x60000, "TimerLabel", "TextLabel"),
        ] {
            memory.node(address, parent, name, class);
        }
        for (address, children) in [
            (0x10000, vec![0x20000]),
            (0x20000, vec![0x30000]),
            (0x30000, vec![0x40000, 0x60000]),
            (0x40000, vec![0x50000]),
            (0x60000, vec![0x70000]),
        ] {
            memory.children(address, &children);
        }
        memory.text(0x50000 + offsets::gui_object::__text, "5");
        memory.text(0x70000 + offsets::gui_object::__text, "09:12");
        memory

    }

    fn sample(memory: &dyn ProcessIo) -> round::Round {

        round::read_player(memory, Instance::new(memory, 0x10000)).unwrap()

    }

    #[test]
    fn live_hud_shapes_supply_counts_and_time_without_a_gate_phase_claim() {

        let mut memory = memory();
        assert_eq!(
            sample(&memory),
            round::Round {
                generators: Some(5),
                seconds: Some(552)
            }
        );
        memory.text(0x50000 + offsets::gui_object::__text, "0");
        memory.text(0x70000 + offsets::gui_object::__text, "00:00");
        assert_eq!(
            sample(&memory).label().as_deref(),
            Some("Generators 0 · 00:00")
        );

    }

    #[test]
    fn malformed_or_overflowing_values_stay_unknown_independently() {

        let mut memory = memory();
        for text in ["", "-1", "5.0", "5/7", "4294967296", "OPEN"] {

            memory.text(0x50000 + offsets::gui_object::__text, text);
            assert_eq!(
                sample(&memory),
                round::Round {
                    generators: None,
                    seconds: Some(552)
                }
            );

        }
        memory.text(0x50000 + offsets::gui_object::__text, "5");
        for text in ["", "9:2", "00:60", "-1:00", "01:02:03", "4294967295:00", "ESCAPE"] {

            memory.text(0x70000 + offsets::gui_object::__text, text);
            assert_eq!(
                sample(&memory),
                round::Round {
                    generators: Some(5),
                    seconds: None
                }
            );

        }

    }

    #[test]
    fn hidden_root_or_counter_parent_never_leaks_template_values() {

        let mut memory = memory();
        memory.set(0x30000 + offsets::gui_object::__enabled, 0_u8);
        assert_eq!(sample(&memory), round::Round::default());
        memory.set(0x30000 + offsets::gui_object::__enabled, 1_u8);
        memory.set(0x40000 + offsets::gui_object::__visible, 0_u8);
        assert_eq!(sample(&memory).generators, None);
        assert_eq!(sample(&memory).seconds, Some(552));

    }

    #[test]
    fn changed_or_ambiguous_counter_does_not_supply_a_number() {

        let mut memory = memory();
        memory.set(0x50000 + offsets::instance::__parent, 0x60000_usize);
        assert_eq!(sample(&memory).generators, None);
        memory.set(0x50000 + offsets::instance::__parent, 0x40000_usize);
        memory.node(0x80000, 0x40000, "Gencount", "TextLabel");
        memory.children(0x40000, &[0x50000, 0x80000]);
        assert_eq!(sample(&memory).generators, None);
        memory.children(0x40000, &[0x50000]);
        memory.class(0x50000, "StringValue");
        assert_eq!(sample(&memory).generators, None);

    }

    #[test]
    fn counter_hidden_during_read_does_not_survive_in_the_result() {

        let memory = ChangedLabel {
            memory: memory(),
            label: 0x50000,
            text_read: AtomicBool::new(false),
        };
        assert_eq!(
            sample(&memory),
            round::Round {
                generators: None,
                seconds: Some(552)
            }
        );

    }

    #[test]
    #[ignore = "reads the current verified local VD HUD without input"]
    fn read_live_round_hud() {

        use crate::process::TargetProcess;

        let process =
            TargetProcess::attach(crate::auth_services::AuthService::new(crate::auth::AuthControl::default()))
                .expect("attach verified target");
        let fake = read_value::<usize>(&process, process.module_base + offsets::fake_data_model::__pointer)
            .expect("fake data model");
        let data_model =
            read_value::<usize>(&process, fake + offsets::fake_data_model::__real_data_model).expect("data model");
        let players = Instance::new(&process, data_model).find_class("Players").unwrap().unwrap();
        let local = read_value::<usize>(&process, players.address + offsets::player::__local_player).unwrap();
        let player = Instance::new(&process, local);
        let character = player.model().unwrap().unwrap().address;
        let sample = round::read(&process, data_model, character);
        let at_ms = crate::shared::time::unix_ms();
        let receipt = serde_json::json!({
            "at_ms": at_ms,
            "target_pid": process.pid,
            "target_version": process.version,
            "username": player.name().unwrap(),
            "character": format!("{character:#x}"),
            "generators": sample.and_then(|sample| sample.generators),
            "seconds": sample.and_then(|sample| sample.seconds),
            "label": sample.and_then(round::Round::label),
            "player_class": player.class().ok(),
            "player_parent": player.parent().ok().flatten().map(|parent| format!("{:#x}", parent.address)),
            "players": format!("{:#x}", players.address),
            "players_parent": players.parent().ok().flatten().map(|parent| format!("{:#x}", parent.address)),
            "data_model": format!("{data_model:#x}"),
            "hud_result": format!("{:?}", round::read_player(&process, player)),
        });
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join(format!("work/vd_round_reader_live_sep7_{at_ms}.json"));
        std::fs::write(&path, serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
        eprintln!("round observation receipt={}", path.display());
        let sample = sample.expect("current local round observation");
        assert!(
            sample.generators.is_some() || sample.seconds.is_some(),
            "current HUD must expose at least one value for this live trial"
        );

    }

    #[test]
    fn round_reads_require_the_current_local_player_and_character() {

        let mut memory = memory();
        let data_model = 0x8000000;
        let players = 0x9000000;
        let character = 0xa000000;
        memory.node(data_model, 0, "Game", "DataModel");
        memory.node(players, data_model, "Players", "Players");
        memory.children(data_model, &[players]);
        memory.children(players, &[0x10000]);
        memory.set(0x10000 + offsets::instance::__parent, players);
        memory.set(0x10000 + offsets::player::__model_instance, character);
        memory.set(players + offsets::player::__local_player, 0x10000_usize);
        assert_eq!(
            round::read(&memory, data_model, character),
            Some(sample(&memory))
        );
        memory.set(0x10000 + offsets::player::__model_instance, character + 0x10000);
        assert_eq!(round::read(&memory, data_model, character), None);
        memory.set(0x10000 + offsets::player::__model_instance, character);
        memory.set(players + offsets::player::__local_player, 0_usize);
        assert_eq!(round::read(&memory, data_model, character), None);
        memory.set(players + offsets::player::__local_player, 0x10000_usize);
        memory.set(players + offsets::instance::__parent, 0_usize);
        assert_eq!(round::read(&memory, data_model, character), None);

    }
}

#[derive(Default)]
struct Memory(HashMap<usize, u8>);

impl Memory {
    fn set<T: Pod>(&mut self, address: usize, value: T) {

        self.0.extend(bytes_of(&value).iter().enumerate().map(|(index, byte)| (address + index, *byte)));

    }

    fn text(&mut self, address: usize, text: &str) {

        let data = if text.len() < 16 { address } else { address + 0x4000 };
        if data != address {
            self.set(address, data);
        }
        self.0.extend(text.bytes().enumerate().map(|(index, byte)| (data + index, byte)));
        self.set(address + offsets::misc::__string_length, text.len() as u64);

    }

    fn node(&mut self, address: usize, parent: usize, name: &str, class: &str) {

        self.class(address, class);
        self.set(address + offsets::instance::__parent, parent);
        self.set(address + offsets::instance::__name_container, address + 0x3000);
        self.text(address + 0x3000 + offsets::instance::__name, name);
        self.set(address + offsets::instance::__children_start, 0_usize);
        let visibility = if class == "ScreenGui" {
            offsets::gui_object::__enabled
        } else {
            offsets::gui_object::__visible
        };
        self.set(address + visibility, 1_u8);

    }

    fn class(&mut self, address: usize, class: &str) {

        self.set(address + offsets::instance::__class_descriptor, address + 0x1000);
        self.set(address + 0x1000 + offsets::instance::__class_name, address + 0x1100);
        self.text(address + 0x1100, class);

    }

    fn children(&mut self, address: usize, children: &[usize]) {

        let list = address + 0x2000;
        let entries = address + 0x8000;
        self.set(address + offsets::instance::__children_start, list);
        self.set(list, entries);
        self.set(list + offsets::instance::__children_end, entries + children.len() * 0x10);
        for (index, child) in children.iter().enumerate() {

            self.set(entries + index * 0x10, *child);
            self.set(entries + index * 0x10 + 8, 0_usize);

        }

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let expected = buffer.len();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = *self.0.get(&(address + index)).ok_or(ProcessError::PartialTransfer {
                address,
                actual: index,
                expected,
            })?;
        }
        Ok(())

    }
}

fn prompt(memory: &mut Memory, labels: &[(&str, bool)]) -> Prompt {

    let address = 0x10000;
    let parent = 0x5000;
    memory.set(address + offsets::instance::__parent, parent);
    memory.set(address + offsets::gui_object::__visible, 1_u8);
    let chain = vec![link(address, parent, Some(offsets::gui_object::__visible))];
    let labels = labels
        .iter()
        .enumerate()
        .map(|(index, (text, key_label))| {

            let label = 0x20000 + index * 0x10000;
            memory.set(label + offsets::instance::__parent, address);
            memory.set(label + offsets::gui_object::__visible, 1_u8);
            memory.text(label + offsets::gui_object::__text, text);
            let mut label_chain = chain.clone();
            label_chain.push(link(label, address, Some(offsets::gui_object::__visible)));
            Label {
                address: label,
                chain: label_chain,
                key_label: *key_label,
                image: false,
            }

        })
        .collect();
    Prompt {
        address,
        action: Action::Pallet,
        chain,
        labels,
        label_error: None,
    }

}

#[test]
fn readable_visible_labels_supply_the_actual_key_and_hold_mode() {

    let mut memory = Memory::default();
    let prompt = prompt(&mut memory, &[("Hold", false), ("[E]", false)]);
    assert_eq!(
        prompt.read(&memory),
        Ok(Some(Binding {
            key: Some(0x45),
            mode: Some(ViolenceDistrictInputMode::Hold),
            action: None
        }))
    );

}

#[test]
fn recovery_copy_disambiguates_the_shared_heal_prompt() {

    let mut memory = Memory::default();
    let mut prompt = prompt(&mut memory, &[("Hold LMB to recover", false)]);
    prompt.action = Action::Heal;
    assert_eq!(
        prompt.read(&memory).unwrap().unwrap().action,
        Some(Action::SelfHeal)
    );

}

#[test]
fn a_failed_text_read_is_not_an_empty_binding_or_a_hidden_prompt() {

    let mut memory = Memory::default();
    let prompt = prompt(&mut memory, &[("Space", true)]);
    let address = prompt.labels[0].address + offsets::gui_object::__text;
    memory.0.remove(&(address + offsets::misc::__string_length));
    assert_eq!(prompt.read(&memory), Err(ReadError::Text(address)));

}

#[test]
fn hidden_prompts_do_not_offer_fallback_input_after_discovery_failure() {

    let mut memory = Memory::default();
    let mut prompt = prompt(&mut memory, &[]);
    prompt.label_error = Some(ReadError::Discovery(prompt.address));
    assert_eq!(
        prompt.read(&memory),
        Err(ReadError::Discovery(prompt.address))
    );
    memory.set(prompt.address + offsets::gui_object::__visible, 0_u8);
    assert_eq!(prompt.read(&memory), Ok(None));

}

#[test]
fn hidden_label_text_is_ignored_but_visible_binding_conflicts_are_reported() {

    let mut memory = Memory::default();
    let prompt = prompt(&mut memory, &[("E", true), ("Q", true)]);
    assert_eq!(
        prompt.read(&memory),
        Err(ReadError::KeyConflict(prompt.labels[1].address))
    );
    memory.set(prompt.labels[0].address + offsets::gui_object::__visible, 0_u8);
    memory
        .0
        .remove(&(prompt.labels[0].address + offsets::gui_object::__text + offsets::misc::__string_length));
    assert_eq!(
        prompt.read(&memory),
        Ok(Some(Binding {
            key: Some(0x51),
            mode: None,
            action: None
        }))
    );
    let mut memory = Memory::default();
    let prompt = self::prompt(&mut memory, &[("Hold", false), ("Press", false)]);
    assert_eq!(
        prompt.read(&memory),
        Err(ReadError::ModeConflict(prompt.labels[1].address))
    );

}

#[test]
fn reparented_or_unreadable_visibility_has_an_attributable_field() {

    let mut memory = Memory::default();
    let prompt = prompt(&mut memory, &[("Space", true)]);
    let address = prompt.labels[0].address + offsets::instance::__parent;
    memory.set(address, 0_usize);
    assert_eq!(prompt.read(&memory), Err(ReadError::Parent(address)));
    memory.set(address, prompt.address);
    let address = prompt.labels[0].address + offsets::gui_object::__visible;
    memory.set(address, 2_u8);
    assert_eq!(prompt.read(&memory), Err(ReadError::Visibility(address)));
    memory.0.remove(&address);
    assert_eq!(prompt.read(&memory), Err(ReadError::Visibility(address)));

}

struct ChangedLabel {
    memory: Memory,
    label: usize,
    text_read: AtomicBool,
}

impl ProcessIo for ChangedLabel {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        if address == self.label + offsets::gui_object::__text + offsets::misc::__string_length {
            self.text_read.store(true, Ordering::Relaxed);
        }
        if address == self.label + offsets::gui_object::__visible && self.text_read.load(Ordering::Relaxed) {

            assert_eq!(buffer.len(), 1);
            buffer[0] = 0;
            return Ok(());

        }
        self.memory.read_bytes(address, buffer)

    }
}

#[test]
fn a_label_hidden_during_its_read_cannot_supply_a_binding() {

    let mut memory = Memory::default();
    let prompt = prompt(&mut memory, &[("Space", true)]);
    let process = ChangedLabel {
        memory,
        label: prompt.labels[0].address,
        text_read: AtomicBool::new(false),
    };
    assert_eq!(
        prompt.read(&process),
        Err(ReadError::Changed(process.label))
    );

}

#[test]
fn unreadable_label_children_are_not_mistaken_for_image_only_input() {

    let mut memory = Memory::default();
    let root = 0x10000;
    memory.class(root, "ImageLabel");
    assert!(
        matches!(find_labels(&memory, root, &[]), Err(ReadError::Discovery(address)) if address == root)
    );
    memory.set(root + offsets::instance::__children_start, 0_usize);
    assert_eq!(find_labels(&memory, root, &[]).unwrap().len(), 1);

}

#[test]
fn discovery_limits_report_incomplete_data_instead_of_guessing_a_key() {

    let mut memory = Memory::default();
    let root = 0x10000;
    memory.class(root, "Frame");
    memory.children(root, &(1..=25).map(|index| root + index * 0x10000).collect::<Vec<_>>());
    assert!(
        matches!(find_labels(&memory, root, &[]), Err(ReadError::Discovery(address)) if address == root)
    );
    for depth in 0..=5 {

        let address = root + depth * 0x10000;
        memory.class(address, "Frame");
        if depth == 5 {
            memory.children(address, &[]);
        } else {
            memory.children(address, &[address + 0x10000]);
        }

    }
    assert!(
        matches!(find_labels(&memory, root, &[]), Err(ReadError::Discovery(address)) if address == root + 5 * 0x10000)
    );

}

fn mapping_memory() -> Memory {

    let mut memory = Memory::default();
    for (address, parent, name, class) in [
        (0x10000, 0x8000, "Local", "Player"),
        (0x20000, 0x10000, "PlayerGui", "PlayerGui"),
        (0x30000, 0x20000, "pcprompts", "ScreenGui"),
        (0x40000, 0x30000, "Frame", "Frame"),
        (0x50000, 0x40000, "PalletDropPromptGui", "Frame"),
        (0x60000, 0x50000, "Key", "TextLabel"),
        (0x70000, 0x20000, "ProgressPromptGui", "ScreenGui"),
        (0x80000, 0x70000, "Frame", "Frame"),
        (0x90000, 0x80000, "TextLabel", "TextLabel"),
        (0xa0000, 0x20000, "SkillCheckPromptGui", "ScreenGui"),
        (0xb0000, 0xa0000, "Check", "Frame"),
    ] {
        memory.node(address, parent, name, class);
    }
    for (parent, children) in [
        (0x10000, vec![0x20000]),
        (0x20000, vec![0x30000, 0x70000, 0xa0000]),
        (0x30000, vec![0x40000]),
        (0x40000, vec![0x50000]),
        (0x50000, vec![0x60000]),
        (0x70000, vec![0x80000]),
        (0x80000, vec![0x90000]),
        (0xa0000, vec![0xb0000]),
    ] {
        memory.children(parent, &children);
    }
    memory.text(0x60000 + offsets::gui_object::__text, "Space");
    memory.text(0x90000 + offsets::gui_object::__text, "REPAIRING");
    memory.set(0xb0000 + offsets::gui_object::__visible, 0_u8);
    memory

}

#[test]
fn the_idle_recover_card_does_not_own_action_input() {

    let mut memory = mapping_memory();
    memory.text(0x90000 + offsets::gui_object::__text, "RECOVER");
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(
        mapping.progress(&memory),
        Ok(Progress::RecoveryOffer(0x90000))
    );
    assert_eq!(
        mapping
            .progress(&memory)
            .unwrap()
            .offer_action(Action::Heal),
        Action::SelfHeal
    );
    assert_eq!(
        mapping
            .progress(&memory)
            .unwrap()
            .offer_action(Action::Repair),
        Action::Repair
    );
    memory.set(0x80000 + offsets::gui_object::__visible, 0_u8);
    assert_eq!(mapping.progress(&memory), Ok(Progress::Hidden));
    assert_eq!(
        mapping
            .progress(&memory)
            .unwrap()
            .offer_action(Action::Heal),
        Action::Heal
    );

}

#[test]
fn recovery_help_supplies_the_visible_input_instead_of_the_fallback_key() {

    let mut memory = mapping_memory();
    let help = 0xc0000;
    memory.node(help, 0x70000, "Help", "ImageLabel");
    memory.text(help + offsets::gui_object::__image, "rbxassetid://123571635310131");
    memory.children(0x70000, &[0x80000, help]);
    memory.text(0x90000 + offsets::gui_object::__text, "RECOVER");
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(
        mapping.progress(&memory),
        Ok(Progress::RecoveryOffer(0x90000))
    );
    assert_eq!(
        mapping.progress_binding(&memory),
        Ok(Binding {
            key: Some(0x01),
            mode: None,
            action: Some(Action::SelfHeal),
        })
    );

}

#[test]
fn passive_status_bars_do_not_hide_real_action_prompts() {

    for text in ["ANTI CAMP", "ANTI-CAMP", "FIND HELP..."] {

        let mut memory = mapping_memory();
        memory.text(0x90000 + offsets::gui_object::__text, text);
        let mapping = Mapping::find(&memory, 0x10000).unwrap();
        assert_eq!(mapping.progress(&memory), Ok(Progress::Passive));
        assert!(mapping.prompts[0].read(&memory).unwrap().is_some());

    }

}

#[test]
fn the_visible_recovery_mouse_icon_supplies_its_actual_key() {

    let mut memory = mapping_memory();
    memory.node(0x60000, 0x50000, "ImageLabel", "ImageLabel");
    memory.text(0x60000 + offsets::gui_object::__image, "rbxassetid://123571635310131");
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(
        mapping.prompts[0].read(&memory),
        Ok(Some(Binding {
            key: Some(0x01),
            mode: None,
            action: None
        }))
    );

}

#[test]
fn mapping_reads_the_existing_custom_ui_and_positive_absence_separately() {

    let mut memory = mapping_memory();
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert!(mapping.prompt_error.is_none());
    assert_eq!(mapping.prompts.len(), 1);
    assert_eq!(mapping.prompts[0].action, Action::Pallet);
    assert_eq!(
        mapping.prompts[0].read(&memory).unwrap().unwrap().key,
        Some(0x20)
    );
    assert_eq!(
        mapping.progress(&memory),
        Ok(Progress::Active(Some(Action::Repair)))
    );
    assert_eq!(mapping.skill_check_visible(&memory), Ok(false));
    memory.children(0x20000, &[0x30000]);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(mapping.progress(&memory), Ok(Progress::Hidden));
    assert_eq!(mapping.skill_check_visible(&memory), Ok(false));
    assert_eq!(mapping.prompts.len(), 1);

}

#[test]
fn a_failed_progress_root_read_cannot_mean_that_no_action_is_in_progress() {

    let mut memory = mapping_memory();
    let field = 0x70000 + offsets::instance::__class_descriptor;
    memory.0.remove(&field);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(mapping.progress(&memory), Err(ReadError::Class(field)));
    assert_eq!(mapping.skill_check_visible(&memory), Ok(false));
    assert!(mapping.prompts[0].read(&memory).unwrap().is_some());

}

#[test]
fn a_failed_check_root_read_cannot_release_the_skill_check_input_owner() {

    let mut memory = mapping_memory();
    let field = 0xa0000 + offsets::instance::__class_descriptor;
    memory.0.remove(&field);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(
        mapping.skill_check_visible(&memory),
        Err(ReadError::Class(field))
    );
    assert_eq!(
        mapping.progress(&memory),
        Ok(Progress::Active(Some(Action::Repair)))
    );
    assert!(mapping.prompts[0].read(&memory).unwrap().is_some());

}

#[test]
fn unreadable_names_and_incomplete_child_ranges_are_not_successful_empty_mappings() {

    let mut memory = mapping_memory();
    let field = 0x70000 + offsets::instance::__name_container;
    memory.0.remove(&field);
    assert!(
        matches!(Mapping::find(&memory, 0x10000), Err(ReadError::Name(address)) if address == field)
    );
    let mut memory = mapping_memory();
    memory.set(0x20000 + 0x2000 + offsets::instance::__children_end, 0x20000 + 0x8000 - 0x10_usize);
    assert!(matches!(
        Mapping::find(&memory, 0x10000),
        Err(ReadError::Discovery(0x20000))
    ));
    let mut memory = mapping_memory();
    memory.children(0x10000, &[]);
    assert!(matches!(
        Mapping::find(&memory, 0x10000),
        Err(ReadError::Missing {
            parent: 0x10000,
            name: "PlayerGui"
        })
    ));

}

#[test]
fn known_ui_roots_require_their_real_class_and_required_children() {

    let mut memory = mapping_memory();
    memory.class(0x70000, "Frame");
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(
        mapping.progress(&memory),
        Err(ReadError::Class(
            0x70000 + offsets::instance::__class_descriptor
        ))
    );
    memory.class(0x70000, "ScreenGui");
    memory.children(0x70000, &[]);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(
        mapping.progress(&memory),
        Err(ReadError::Missing {
            parent: 0x70000,
            name: "Frame"
        })
    );
    let mut memory = mapping_memory();
    memory.node(0xc0000, 0x20000, "ProgressPromptGui", "ScreenGui");
    memory.children(0x20000, &[0x30000, 0x70000, 0xa0000, 0xc0000]);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(
        mapping.progress(&memory),
        Err(ReadError::Duplicate {
            parent: 0x20000,
            name: "ProgressPromptGui"
        })
    );

}

#[test]
fn one_prompt_class_failure_keeps_its_identity_and_other_readable_actions() {

    let mut memory = mapping_memory();
    memory.node(0xc0000, 0x40000, "SelfHeal", "Frame");
    memory.node(0xd0000, 0xc0000, "Key", "TextLabel");
    memory.text(0xd0000 + offsets::gui_object::__text, "Hold E");
    memory.children(0xc0000, &[0xd0000]);
    memory.children(0x40000, &[0x50000, 0xc0000]);
    let field = 0x50000 + offsets::instance::__class_descriptor;
    memory.0.remove(&field);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert!(mapping.prompt_error.is_none());
    assert_eq!(mapping.prompts.len(), 2);
    assert_eq!(
        mapping.prompts[0].read(&memory),
        Err(ReadError::Class(field))
    );
    assert_eq!(mapping.prompts[1].action, Action::SelfHeal);
    assert_eq!(
        mapping.prompts[1].read(&memory),
        Ok(Some(Binding {
            key: Some(0x45),
            mode: Some(ViolenceDistrictInputMode::Hold),
            action: None
        }))
    );

}

#[test]
fn action_discovery_does_not_silently_drop_the_thirty_third_child() {

    let mut memory = mapping_memory();
    let mut children = Vec::new();
    for index in 0..32 {

        let address = 0x100000 + index * 0x10000;
        memory.node(address, 0x40000, "Other", "Frame");
        children.push(address);

    }
    children.push(0x50000);
    memory.children(0x40000, &children);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert!(mapping.prompt_error.is_none());
    assert_eq!(mapping.prompts.len(), 1);
    assert_eq!(mapping.prompts[0].action, Action::Pallet);
    let children = (0..257).map(|index| 0x100000 + index * 0x10000).collect::<Vec<_>>();
    memory.children(0x40000, &children);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(mapping.prompt_error, Some(ReadError::Discovery(0x40000)));
    assert!(mapping.prompts.is_empty());

}

#[test]
fn unreadable_action_names_keep_valid_sibling_offers_but_not_discovery_completeness() {

    let mut memory = mapping_memory();
    memory.node(0xc0000, 0x40000, "SelfHeal", "Frame");
    let field = 0xc0000 + offsets::instance::__name_container;
    memory.0.remove(&field);
    memory.children(0x40000, &[0xc0000, 0x50000]);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(mapping.prompt_error, Some(ReadError::Name(field)));
    assert_eq!(mapping.prompts.len(), 1);
    assert_eq!(mapping.prompts[0].action, Action::Pallet);

}

#[test]
fn decorative_non_gui_children_do_not_invalidate_a_readable_binding() {

    let mut memory = mapping_memory();
    memory.node(0xc0000, 0x50000, "UIStroke", "UIStroke");
    memory.children(0x50000, &[0xc0000, 0x60000]);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert!(mapping.prompt_error.is_none());
    assert_eq!(
        mapping.prompts[0].read(&memory).unwrap().unwrap().key,
        Some(0x20)
    );

}
