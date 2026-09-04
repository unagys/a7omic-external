use std::collections::VecDeque;

use crate::offsets;
use crate::process::ProcessIo;
use crate::sdk::Instance;

use super::{Label, Link, ReadError, class, is_gui, link};

pub(super) fn find_labels(
    process: &dyn ProcessIo,
    root: usize,
    chain: &[Link],
) -> Result<Vec<Label>, ReadError> {
    let mut queue = VecDeque::from([(root, chain.to_vec(), 0)]);
    let mut labels = Vec::new();
    let mut visited = 0;
    while let Some((address, chain, depth)) = queue.pop_front() {
        visited += 1;
        if visited > 96 {
            return Err(ReadError::Discovery(root));
        }
        let instance = Instance::new(process, address);
        let instance_class = class(instance)?;
        if matches!(instance_class.as_str(), "TextLabel" | "TextButton") {
            let name = instance
                .name()
                .map_err(|_| ReadError::Name(address + offsets::instance::NAME_CONTAINER))?;
            let key_label = matches!(
                name.to_ascii_lowercase().as_str(),
                "key" | "keycode" | "keybind" | "inputkey" | "keyboardkey"
            );
            labels.push(Label {
                address,
                chain: chain.clone(),
                key_label,
                image: false,
            });
        } else if matches!(instance_class.as_str(), "ImageLabel" | "ImageButton") {
            labels.push(Label {
                address,
                chain: chain.clone(),
                key_label: false,
                image: true,
            });
        }
        let children = instance
            .children_complete(24)
            .map_err(|_| ReadError::Discovery(address))?;
        for child in children {
            if !is_gui(&class(child)?) {
                continue;
            }
            if depth >= 4 {
                return Err(ReadError::Discovery(child.address));
            }
            let mut child_chain = chain.clone();
            child_chain.push(link(
                child.address,
                address,
                Some(offsets::gui_object::VISIBLE),
            ));
            queue.push_back((child.address, child_chain, depth + 1));
        }
    }
    Ok(labels)
}
