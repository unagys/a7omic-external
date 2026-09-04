use crate::offsets;
use crate::process::{ProcessIo, read_value};
use crate::sdk::{Instance, read_string};
use crate::settings::ViolenceDistrictInputMode;

use super::__action_types::Action;

#[path = "__prompt_input.rs"]
mod input;
use input::{parse_binding, parse_input_image, plain};

#[path = "__prompt_read.rs"]
mod prompt_read;
use prompt_read::find_labels;

const __UI_CHILDREN: usize = 256;

#[derive(Clone, Copy)]
struct Link {
    address: usize,
    parent: usize,
    visible: Option<usize>,
}

#[derive(Clone)]
struct Label {
    address: usize,
    chain: Vec<Link>,
    key_label: bool,
    image: bool,
}

pub(super) struct Prompt {
    pub address: usize,
    pub action: Action,
    chain: Vec<Link>,
    labels: Vec<Label>,
    label_error: Option<ReadError>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ReadError {
    Parent(usize),
    Visibility(usize),
    Text(usize),
    Image(usize),
    Name(usize),
    Class(usize),
    KeyConflict(usize),
    ModeConflict(usize),
    Changed(usize),
    Discovery(usize),
    Missing { parent: usize, name: &'static str },
    Duplicate { parent: usize, name: &'static str },
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::Parent(address) => write!(
                formatter,
                "ancestry is unreadable or changed at {address:#x}"
            ),
            Self::Visibility(address) => write!(
                formatter,
                "visibility is unreadable or invalid at {address:#x}"
            ),
            Self::Text(address) => write!(formatter, "text is unreadable at {address:#x}"),
            Self::Image(address) => write!(formatter, "input icon is unreadable at {address:#x}"),
            Self::Name(address) => write!(formatter, "instance name is unreadable at {address:#x}"),
            Self::Class(address) => write!(
                formatter,
                "instance class is unreadable or incompatible at {address:#x}"
            ),
            Self::KeyConflict(address) => {
                write!(formatter, "visible key labels disagree at {address:#x}")
            }
            Self::ModeConflict(address) => write!(
                formatter,
                "visible press/hold labels disagree at {address:#x}"
            ),
            Self::Changed(address) => write!(
                formatter,
                "visibility changed during the read at {address:#x}"
            ),
            Self::Discovery(address) => {
                write!(formatter, "UI discovery is incomplete at {address:#x}")
            }
            Self::Missing { parent, name } => {
                write!(formatter, "required {name} is missing under {parent:#x}")
            }
            Self::Duplicate { parent, name } => write!(
                formatter,
                "multiple {name} instances exist under {parent:#x}"
            ),
        }
    }
}

pub(super) struct Mapping {
    pub prompts: Vec<Prompt>,
    pub prompt_error: Option<ReadError>,
    progress: Result<Option<Label>, ReadError>,
    progress_inputs: Result<Vec<Label>, ReadError>,
    checks: Result<Vec<Vec<Link>>, ReadError>,
}

impl Default for Mapping {
    fn default() -> Self {
        Self {
            prompts: Vec::new(),
            prompt_error: None,
            progress: Ok(None),
            progress_inputs: Ok(Vec::new()),
            checks: Ok(Vec::new()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Binding {
    pub key: Option<u16>,
    pub mode: Option<ViolenceDistrictInputMode>,
    pub action: Option<Action>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Progress {
    #[default]
    Hidden,
    Passive,
    RecoveryOffer(usize),
    Active(Option<Action>),
}

impl Progress {
    pub(super) fn offer_action(self, action: Action) -> Action {
        if matches!(self, Self::RecoveryOffer(_)) && action == Action::Heal {
            Action::SelfHeal
        } else {
            action
        }
    }
}

impl Mapping {
    pub(super) fn find(process: &dyn ProcessIo, player: usize) -> Result<Self, ReadError> {
        let gui = player_gui(Instance::new(process, player))?;
        let gui_link = link(gui.address, player, None);
        let roots = named_children(gui)?;
        let mut mapping = Self::default();
        if let Err(error) = mapping.find_prompts(process, gui, gui_link, &roots) {
            mapping.prompt_error.get_or_insert(error);
        }
        mapping.progress = find_progress(gui, gui_link, &roots);
        mapping.progress_inputs = find_progress_inputs(process, gui, gui_link, &roots);
        mapping.checks = find_checks(gui, gui_link, &roots);
        Ok(mapping)
    }

    fn find_prompts(
        &mut self,
        process: &dyn ProcessIo,
        gui: Instance<'_>,
        gui_link: Link,
        roots: &[(Instance<'_>, String)],
    ) -> Result<(), ReadError> {
        let Some(root) = named(roots, gui.address, "pcprompts")? else {
            return Ok(());
        };
        expect_class(root, "ScreenGui")?;
        let frame = child(root, "Frame")?;
        gui_class(frame)?;
        let chain = vec![
            gui_link,
            link(
                root.address,
                gui.address,
                Some(offsets::gui_object::ENABLED),
            ),
            link(
                frame.address,
                root.address,
                Some(offsets::gui_object::VISIBLE),
            ),
        ];
        for child in frame
            .children_complete(__UI_CHILDREN)
            .map_err(|_| ReadError::Discovery(frame.address))?
        {
            let name = match child.name() {
                Ok(name) => name,
                Err(_) => {
                    self.prompt_error.get_or_insert(ReadError::Name(
                        child.address + offsets::instance::NAME_CONTAINER,
                    ));
                    continue;
                }
            };
            let Some(action) = Action::prompt(&name) else {
                continue;
            };
            let class = gui_class(child);
            let mut chain = chain.clone();
            chain.push(link(
                child.address,
                frame.address,
                class.is_ok().then_some(offsets::gui_object::VISIBLE),
            ));
            let (labels, label_error) =
                match class.and_then(|()| find_labels(process, child.address, &chain)) {
                    Ok(labels) => (labels, None),
                    Err(error) => (Vec::new(), Some(error)),
                };
            self.prompts.push(Prompt {
                address: child.address,
                action,
                labels,
                label_error,
                chain,
            });
        }
        Ok(())
    }

    pub(super) fn progress(&self, process: &dyn ProcessIo) -> Result<Progress, ReadError> {
        let Some(label) = self.progress.as_ref().map_err(|error| *error)? else {
            return Ok(Progress::Hidden);
        };
        if !visible(process, &label.chain)? {
            return Ok(Progress::Hidden);
        }
        let address = label.address + offsets::gui_object::TEXT;
        let text = read_string(process, address).map_err(|_| ReadError::Text(address))?;
        if !visible(process, &label.chain)? {
            return Err(ReadError::Changed(label.address));
        }
        let text = plain(&text);
        if text.trim().eq_ignore_ascii_case("RECOVER") {
            return Ok(Progress::RecoveryOffer(label.address));
        }
        if passive_progress(&text) {
            return Ok(Progress::Passive);
        }
        Ok(Progress::Active(Action::progress(&text)))
    }

    pub(super) fn skill_check_visible(&self, process: &dyn ProcessIo) -> Result<bool, ReadError> {
        let mut active = false;
        for chain in self.checks.as_ref().map_err(|error| *error)? {
            active |= visible(process, chain)?;
        }
        Ok(active)
    }

    pub(super) fn progress_address(&self) -> Option<usize> {
        self.progress
            .as_ref()
            .ok()
            .and_then(|label| label.as_ref())
            .map(|label| label.address)
    }

    pub(super) fn progress_binding(&self, process: &dyn ProcessIo) -> Result<Binding, ReadError> {
        read_labels(
            process,
            self.progress_inputs.as_ref().map_err(|error| *error)?,
        )
    }
}

fn passive_progress(text: &str) -> bool {
    let text = text
        .trim()
        .trim_end_matches('.')
        .trim()
        .to_ascii_uppercase();
    matches!(text.as_str(), "ANTI CAMP" | "ANTI-CAMP" | "FIND HELP")
}

fn player_gui(player: Instance<'_>) -> Result<Instance<'_>, ReadError> {
    let mut found = None;
    for child in player
        .children_complete(__UI_CHILDREN)
        .map_err(|_| ReadError::Discovery(player.address))?
    {
        if class(child)? != "PlayerGui" {
            continue;
        }
        if found.is_some() {
            return Err(ReadError::Duplicate {
                parent: player.address,
                name: "PlayerGui",
            });
        }
        found = Some(child);
    }
    found.ok_or(ReadError::Missing {
        parent: player.address,
        name: "PlayerGui",
    })
}

fn named_children(parent: Instance<'_>) -> Result<Vec<(Instance<'_>, String)>, ReadError> {
    parent
        .children_complete(__UI_CHILDREN)
        .map_err(|_| ReadError::Discovery(parent.address))?
        .into_iter()
        .map(|child| {
            child
                .name()
                .map(|name| (child, name))
                .map_err(|_| ReadError::Name(child.address + offsets::instance::NAME_CONTAINER))
        })
        .collect()
}

fn named<'a>(
    children: &[(Instance<'a>, String)],
    parent: usize,
    name: &'static str,
) -> Result<Option<Instance<'a>>, ReadError> {
    let mut found = None;
    for (child, candidate) in children {
        if candidate != name {
            continue;
        }
        if found.is_some() {
            return Err(ReadError::Duplicate { parent, name });
        }
        found = Some(*child);
    }
    Ok(found)
}

fn child<'a>(parent: Instance<'a>, name: &'static str) -> Result<Instance<'a>, ReadError> {
    named(&named_children(parent)?, parent.address, name)?.ok_or(ReadError::Missing {
        parent: parent.address,
        name,
    })
}

fn class(instance: Instance<'_>) -> Result<String, ReadError> {
    instance
        .class()
        .map_err(|_| ReadError::Class(instance.address + offsets::instance::CLASS_DESCRIPTOR))
        .and_then(|class| {
            if class.is_empty() {
                Err(ReadError::Class(
                    instance.address + offsets::instance::CLASS_DESCRIPTOR,
                ))
            } else {
                Ok(class)
            }
        })
}

fn expect_class(instance: Instance<'_>, expected: &str) -> Result<(), ReadError> {
    if class(instance)? == expected {
        Ok(())
    } else {
        Err(ReadError::Class(
            instance.address + offsets::instance::CLASS_DESCRIPTOR,
        ))
    }
}

fn gui_class(instance: Instance<'_>) -> Result<(), ReadError> {
    if is_gui(&class(instance)?) {
        Ok(())
    } else {
        Err(ReadError::Class(
            instance.address + offsets::instance::CLASS_DESCRIPTOR,
        ))
    }
}

fn find_progress(
    gui: Instance<'_>,
    gui_link: Link,
    roots: &[(Instance<'_>, String)],
) -> Result<Option<Label>, ReadError> {
    let Some(root) = named(roots, gui.address, "ProgressPromptGui")? else {
        return Ok(None);
    };
    expect_class(root, "ScreenGui")?;
    let frame = child(root, "Frame")?;
    gui_class(frame)?;
    let label = child(frame, "TextLabel")?;
    expect_class(label, "TextLabel")?;
    Ok(Some(Label {
        address: label.address,
        key_label: false,
        image: false,
        chain: vec![
            gui_link,
            link(
                root.address,
                gui.address,
                Some(offsets::gui_object::ENABLED),
            ),
            link(
                frame.address,
                root.address,
                Some(offsets::gui_object::VISIBLE),
            ),
            link(
                label.address,
                frame.address,
                Some(offsets::gui_object::VISIBLE),
            ),
        ],
    }))
}

fn find_progress_inputs(
    process: &dyn ProcessIo,
    gui: Instance<'_>,
    gui_link: Link,
    roots: &[(Instance<'_>, String)],
) -> Result<Vec<Label>, ReadError> {
    let Some(root) = named(roots, gui.address, "ProgressPromptGui")? else {
        return Ok(Vec::new());
    };
    expect_class(root, "ScreenGui")?;
    let chain = vec![
        gui_link,
        link(
            root.address,
            gui.address,
            Some(offsets::gui_object::ENABLED),
        ),
    ];
    find_labels(process, root.address, &chain)
}

fn find_checks(
    gui: Instance<'_>,
    gui_link: Link,
    roots: &[(Instance<'_>, String)],
) -> Result<Vec<Vec<Link>>, ReadError> {
    let mut checks = Vec::new();
    for name in ["SkillCheckPromptGui", "SkillCheckPromptGui-con"] {
        let Some(root) = named(roots, gui.address, name)? else {
            continue;
        };
        expect_class(root, "ScreenGui")?;
        let check = child(root, "Check")?;
        gui_class(check)?;
        checks.push(vec![
            gui_link,
            link(
                root.address,
                gui.address,
                Some(offsets::gui_object::ENABLED),
            ),
            link(
                check.address,
                root.address,
                Some(offsets::gui_object::VISIBLE),
            ),
        ]);
    }
    Ok(checks)
}

impl Prompt {
    pub(super) fn read(&self, process: &dyn ProcessIo) -> Result<Option<Binding>, ReadError> {
        if !visible(process, &self.chain)? {
            return Ok(None);
        }
        if let Some(error) = self.label_error {
            return Err(error);
        }
        let binding = read_labels(process, &self.labels)?;
        if !visible(process, &self.chain)? {
            return Err(ReadError::Changed(self.address));
        }
        Ok(Some(binding))
    }
}

fn read_labels(process: &dyn ProcessIo, labels: &[Label]) -> Result<Binding, ReadError> {
    let mut binding = Binding::default();
    for label in labels {
        if !visible(process, &label.chain)? {
            continue;
        }
        let address = label.address
            + if label.image {
                offsets::gui_object::IMAGE
            } else {
                offsets::gui_object::TEXT
            };
        let text = read_string(process, address).map_err(|_| {
            if label.image {
                ReadError::Image(address)
            } else {
                ReadError::Text(address)
            }
        })?;
        if !visible(process, &label.chain)? {
            return Err(ReadError::Changed(label.address));
        }
        let candidate = if label.image {
            parse_input_image(&text)
        } else {
            parse_binding(&plain(&text), label.key_label)
        };
        if let Some(key) = candidate.key {
            if binding.key.is_some_and(|current| current != key) {
                return Err(ReadError::KeyConflict(label.address));
            }
            binding.key = Some(key);
        }
        if let Some(mode) = candidate.mode {
            if binding.mode.is_some_and(|current| current != mode) {
                return Err(ReadError::ModeConflict(label.address));
            }
            binding.mode = Some(mode);
        }
        binding.action = binding.action.or(candidate.action);
    }
    Ok(binding)
}

fn visible(process: &dyn ProcessIo, chain: &[Link]) -> Result<bool, ReadError> {
    let mut shown = true;
    for item in chain {
        let address = item.address + offsets::instance::PARENT;
        if read_value::<usize>(process, address).map_err(|_| ReadError::Parent(address))?
            != item.parent
        {
            return Err(ReadError::Parent(address));
        }
        if let Some(offset) = item.visible {
            let address = item.address + offset;
            shown &= match read_value::<u8>(process, address)
                .map_err(|_| ReadError::Visibility(address))?
            {
                0 => false,
                1 => true,
                _ => return Err(ReadError::Visibility(address)),
            };
        }
    }
    Ok(shown)
}

fn link(address: usize, parent: usize, visible: Option<usize>) -> Link {
    Link {
        address,
        parent,
        visible,
    }
}

fn is_gui(class: &str) -> bool {
    matches!(
        class,
        "Frame" | "TextLabel" | "TextButton" | "ImageLabel" | "ImageButton" | "ScrollingFrame"
    )
}

#[cfg(test)]
#[path = "__action_prompt_tests.rs"]
mod tests;
