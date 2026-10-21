use crate::offsets;
use crate::process::{ProcessIo, read_value};
use crate::sdk::Instance;

#[derive(Clone, Copy)]
struct Node {
    address: usize,
    parent: usize,
    flag: Option<usize>,
}

pub(super) struct Mapping {
    chain: [Node; 3],
    shield: Node,
    background: Node,
}

impl Mapping {
    pub(super) fn find(process: &dyn ProcessIo, data_model: usize) -> Result<Self, String> {

        if data_model == 0 {
            return Err("Roblox menu data model is unavailable".into());
        }

        let data_model = Instance::new(process, data_model);
        let core = child(data_model, "CoreGui", "CoreGui", 256)?;
        let gui = child(core, "RobloxGui", "ScreenGui", 128)?;
        let clip = child(gui, "SettingsClippingShield", "Frame", 128)?;
        let shield = child(clip, "SettingsShield", "ImageButton", 32)?;
        let background = child(clip, "DarkenBackground", "ImageButton", 32)?;
        Ok(Self {
            chain: [
                Node {
                    address: core.address,
                    parent: data_model.address,
                    flag: None,
                },
                Node {
                    address: gui.address,
                    parent: core.address,
                    flag: Some(offsets::gui_object::__enabled),
                },
                Node {
                    address: clip.address,
                    parent: gui.address,
                    flag: Some(offsets::gui_object::__visible),
                },
            ],
            shield: Node {
                address: shield.address,
                parent: clip.address,
                flag: Some(offsets::gui_object::__visible),
            },
            background: Node {
                address: background.address,
                parent: clip.address,
                flag: Some(offsets::gui_object::__visible),
            },
        })

    }

    pub(super) fn open(&self, process: &dyn ProcessIo) -> Result<bool, String> {

        let before = self.visibility(process)?;
        let after = self.visibility(process)?;
        if before != after {
            return Err("Roblox menu changed during observation".into());
        }
        Ok(before)

    }

    fn visibility(&self, process: &dyn ProcessIo) -> Result<bool, String> {

        let mut visible = true;
        for node in self.chain {
            visible &= node.visible(process)?;
        }
        let shield = self.shield.visible(process)?;
        let background = self.background.visible(process)?;
        Ok(visible && (shield || background))

    }
}

impl Node {
    fn visible(self, process: &dyn ProcessIo) -> Result<bool, String> {

        let parent = read_value::<usize>(process, self.address + offsets::instance::__parent)
            .map_err(|_| "Roblox menu ancestry is unreadable".to_string())?;
        if parent != self.parent {
            return Err("Roblox menu ancestry changed".into());
        }
        let Some(flag) = self.flag else {
            return Ok(true);
        };
        match read_value::<u8>(process, self.address + flag) {

            Ok(0) => Ok(false),
            Ok(1) => Ok(true),
            _ => Err("Roblox menu visibility is unreadable".into()),

        }

    }
}

fn child<'a>(parent: Instance<'a>, name: &str, class: &str, limit: usize) -> Result<Instance<'a>, String> {

    let mut found = None;
    let mut incompatible = false;
    for node in parent.children_complete(limit).map_err(|error| error.to_string())? {

        if node.name().map_err(|error| error.to_string())? != name {
            continue;
        }
        if node.class().map_err(|error| error.to_string())? != class
            || node
                .parent()
                .map_err(|error| error.to_string())?
                .is_none_or(|value| value.address != parent.address)
        {

            incompatible = true;
            continue;

        }
        if found.replace(node).is_some() {
            return Err(format!("Roblox menu {name} is ambiguous or incompatible"));
        }

    }
    found.ok_or_else(|| {
        if incompatible {
            format!("Roblox menu {name} is incompatible")
        } else {
            format!("Roblox menu {name} is unavailable")
        }
    })

}

#[cfg(test)]
#[path = "../../../tests/unit/runtime/session/input_menu_tests.rs"]
mod tests;
