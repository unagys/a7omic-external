use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use crate::offsets;
use crate::process::{ProcessIo, ProcessWrite, TargetProcess};
use crate::sdk::Instance;

use super::native::{self, Patch, Transaction};
use super::pack::{Body, Pack, Role};

pub(super) const executable_sha256: &str = "11a30ada177d15a9ec1c1dc30957b28b46839c9c6407e53be6138d2f12f6f2fe";

fn refresh_flags(value: u32) -> Result<Option<[u8; 4]>, String> {

    if value & !3 != 0 {
        return Err("An independent avatar renderer request is preserved".into());
    }
    if value & 2 != 0 {
        return Ok(None);
    }
    // the native producer owns bit 1; setting it here would suppress its enqueue.
    Ok(Some((value | 2).to_le_bytes()))

}

#[derive(PartialEq, Eq)]
struct Node {
    address: usize,
    parent: usize,
    name: String,
    class: String,
}

pub(super) struct Scene {
    pub(super) character: usize,
    head: usize,
    fences: BTreeMap<usize, Vec<u8>>,
    inputs: Transaction,
    flags: Vec<usize>,
}

impl Scene {
    pub(super) fn capture(
        process: &TargetProcess,
        player: usize,
        model: usize,
        workspace: usize,
        pack: &Pack,
    ) -> Result<Self, String> {

        if process.identity_sha256() != executable_sha256 {
            return Err("Avatar native layout is unavailable for this executable".into());
        }
        if pack.body == Body::Target {
            return Err("Full target-body mounting is unavailable in the legacy local-file path".into());
        }
        let image = process.module_base
            ..process.module_base.checked_add(process.module_size).ok_or("Avatar image range overflow")?;
        let model_field = field(player, offsets::player::model_instance())?;
        let character = pointer(process, model_field)?;
        process.check_private_data(character, 8, false)?;
        let mut scene = Self {
            character,
            head: 0,
            fences: BTreeMap::new(),
            inputs: Transaction::default(),
            flags: Vec::new(),
        };
        let root = node(process, character)?;
        if root.class != "Model" {
            return Err("Avatar character is not the current workspace model".into());
        }
        if root.parent != workspace {

            let parent = node(process, root.parent)?;
            if parent.class != "Folder" || parent.parent != workspace {
                return Err("Avatar character is outside its verified workspace folder".into());
            }
            scene.owner(process, &parent)?;

        }
        scene.owner(process, &root)?;
        scene.fence(process, model_field)?;
        scene.fence(process, field(player, offsets::player::user_id())?)?;
        scene.fence(process, field(model, offsets::data_model::place_id())?)?;
        let root_children = children(process, character)?;
        let head = exact(&root_children, "Head", "Part")?;
        scene.head = head.address;
        let cap = exact(&root_children, "Pal Hair", "Accessory")?;
        let sword = exact(&root_children, "Base Sword", "Model")?;
        let shirt = exact_class(&root_children, "Shirt")?;
        let pants = exact_class(&root_children, "Pants")?;
        let head_children = children(process, head.address)?;
        let head_mesh = exact_class(&head_children, "SpecialMesh")?;
        let face = exact(&head_children, "face", "Decal")?;
        let cap_children = children(process, cap.address)?;
        let handle = exact(&cap_children, "Handle", "Part")?;
        let handle_children = children(process, handle.address)?;
        let cap_mesh = exact_class(&handle_children, "SpecialMesh")?;
        let sword_children = children(process, sword.address)?;
        let axe = exact(&sword_children, "KatanaMesh", "MeshPart")?;
        for owner in [head, cap, sword, shirt, pants, head_mesh, face, handle, cap_mesh, axe] {
            scene.owner(process, owner)?;
        }
        let mut patches = Vec::new();
        let face_address = field(face.address, 0x280)?;
        let original = native::read(process, face_address, 4)?;
        let transparency = f32::from_le_bytes(original.as_slice().try_into().map_err(|_| "Avatar face value changed")?);
        if !transparency.is_finite() || !(0.0..=1.0).contains(&transparency) {
            return Err("Avatar source face transparency is invalid".into());
        }
        // the source decal must not cover the target head's face.
        patches.push(Patch::new(face_address, original, 1.0f32.to_le_bytes().to_vec())?);
        if let Some(appearance) = &pack.appearance {

            let address = field(cap_mesh.address, 0xb4)?;
            let original = native::read(process, address, 12)?;
            if original
                .chunks_exact(4)
                .any(|bytes| !f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]).is_finite())
            {
                return Err("Avatar source cap scale is invalid".into());
            }
            let changed = appearance.cap_scale.iter().flat_map(|value| value.to_le_bytes()).collect();
            patches.push(Patch::new(address, original, changed)?);
            let color = appearance.colors.get("Head").ok_or("Avatar cache head color is missing")?;
            let address = field(head.address, 0x198)?;
            patches.push(Patch::new(address, native::read(process, address, 3)?, color.to_vec())?);

        }
        for (owner, offset, role) in [
            (head_mesh, 0xd8, Role::HeadMesh),
            (head_mesh, 0x108, Role::HeadTexture),
            (cap_mesh, 0xd8, Role::CapMesh),
            (cap_mesh, 0x108, Role::CapTexture),
            (shirt, 0xe0, Role::Shirt),
            (pants, 0xb0, Role::Pants),
            (axe, 0x2f0, Role::AxeMesh),
            (axe, 0x320, Role::AxeTexture),
        ] {

            let asset = pack.assets.get(&role).ok_or("Avatar cache lacks a required native slot")?;
            let address = field(owner.address, offset)?;
            patches.extend(
                native::content_patches(process, address, &asset.filename)
                    .map_err(|error| format!("Avatar {role:?} input: {error}"))?,
            );
            scene.fence(process, field(address, 16)?)?;
            scene.fence(process, field(address, 40)?)?;
            scene.fence(process, address)?;

        }
        let mut body_parts = BTreeSet::new();
        for body in root_children.iter().filter(|child| child.class == "CharacterMesh") {

            let address = field(body.address, 0x138)?;
            let original = native::read(process, address, 4)?;
            let part = u32::from_le_bytes(original.as_slice().try_into().map_err(|_| "Avatar body enum size changed")?);
            if !(1..=5).contains(&part) || !body_parts.insert(part) {
                return Err("Avatar source body mesh coverage is unsupported".into());
            }
            scene.owner(process, body)?;
            if pack.body == Body::Stock {
                // head is a valid enum; the stock r6 trial leaves body asset storage intact.
                patches.push(Patch::new(address, original, 0u32.to_le_bytes().to_vec())?);
            } else {

                scene.fences.insert(address, original);
                scene.fence_uri(process, field(body.address, 0xd8)?)?;

            }

        }
        if body_parts.len() != 5 {
            return Err("Avatar R6 source body is incomplete".into());
        }
        let mut clusters = BTreeSet::from([
            scene.binding(process, &image, head, &[head, head_mesh])?,
            scene.binding(process, &image, handle, &[handle, cap_mesh])?,
            scene.binding(process, &image, axe, &[axe])?,
        ]);
        for name in ["Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg"] {

            let part = exact(&root_children, name, "Part")?;
            scene.owner(process, part)?;
            if let Some(appearance) = &pack.appearance {

                let color = appearance.colors.get(name).ok_or("Avatar cache body color is missing")?;
                let address = field(part.address, 0x198)?;
                patches.push(Patch::new(address, native::read(process, address, 3)?, color.to_vec())?);

            }
            clusters.insert(scene.binding(process, &image, part, &[part])?);

        }
        scene.flags = clusters.into_iter().map(|cluster| field(cluster, 0x170)).collect::<Result<_, _>>()?;
        for address in &scene.flags {
            if native::read(process, *address, 4)? != [0; 4] {
                return Err("Avatar renderer already has pending work".into());
            }
        }
        for patch in &patches {
            process.check_private_data(patch.address, patch.original.len(), true)?;
        }
        for address in &scene.flags {
            process.check_private_data(*address, 4, true)?;
        }
        scene.inputs = Transaction::new(patches)?;
        scene.check(process)?;
        Ok(scene)

    }

    fn owner(&mut self, process: &dyn ProcessIo, owner: &Node) -> Result<(), String> {

        if node(process, owner.address)? != *owner {
            return Err("Avatar instance identity changed during discovery".into());
        }
        for offset in [
            offsets::instance::parent(),
            offsets::instance::class_descriptor(),
            offsets::instance::name_container(),
        ] {
            self.fence(process, field(owner.address, offset)?)?;
        }
        Ok(())

    }

    fn fence(&mut self, process: &dyn ProcessIo, address: usize) -> Result<(), String> {

        let value = native::read(process, address, 8)?;
        if self.fences.get(&address).is_some_and(|original| original != &value) {
            return Err("Avatar ownership changed during discovery".into());
        }
        self.fences.insert(address, value);
        Ok(())

    }

    fn fence_uri(&mut self, process: &dyn ProcessIo, address: usize) -> Result<(), String> {

        let header = native::read(process, address, 48)?;
        let pointer = usize::from_le_bytes(header[16..24].try_into().map_err(|_| "Avatar body URI pointer changed")?);
        let length = usize::from_le_bytes(header[32..40].try_into().map_err(|_| "Avatar body URI length changed")?);
        let capacity = usize::from_le_bytes(header[40..48].try_into().map_err(|_| "Avatar body URI capacity changed")?);
        if header[..4] != 1u32.to_le_bytes()
            || !matches!(u16::from_le_bytes([header[8], header[9]]), 5 | 7)
            || !matches!(capacity, 31 | 47)
            || !(16..=capacity).contains(&length)
        {
            return Err("Avatar body URI differs from its verified native layout".into());
        }
        let heap = native::read(process, pointer, capacity + 1)?;
        let uri = std::str::from_utf8(&heap[..length]).map_err(|_| "Avatar body URI is not ASCII")?;
        let id = uri.strip_prefix("rbxassetid://").or_else(|| uri.strip_prefix("http://www.roblox.com/asset/?id="));
        if heap[length] != 0
            || id.is_none_or(|id| id.is_empty() || id.len() > 16 || !id.bytes().all(|byte| byte.is_ascii_digit()))
        {
            return Err("Avatar body URI is not an owned numeric mesh input".into());
        }
        self.fences.insert(address, header);
        self.fences.insert(pointer, heap);
        Ok(())

    }

    fn binding(
        &mut self,
        process: &dyn ProcessIo,
        image: &Range<usize>,
        part: &Node,
        sources: &[&Node],
    ) -> Result<usize, String> {

        let mut bindings = BTreeMap::new();
        for source in sources {
            for offset in if source.class == "SpecialMesh" {
                &[0x48][..]
            } else {
                &[0x48, 0x50][..]
            } {

                let signal_address = field(source.address, *offset)?;
                let signal = pointer(process, signal_address)?;
                if signal == 0 {
                    continue;
                }
                let mut listener = pointer(process, field(signal, 8)?)?;
                let mut seen = BTreeSet::new();
                while listener != 0 {

                    if seen.len() >= 16 || !seen.insert(listener) {
                        return Err("Avatar renderer listener chain exceeds its bound".into());
                    }
                    let candidate = pointer(process, field(listener, 0x28)?)?;
                    if typed(process, image, candidate, b".?AVFastClusterBinding@Graphics@RBX@@").unwrap_or(false) {

                        let cluster = pointer(process, field(candidate, 0x60)?)?;
                        if pointer(process, field(listener, 0x20)?)? != signal
                            || pointer(process, field(candidate, 0x10)?)? != part.address
                            || !typed(process, image, cluster, b".?AVFastCluster@Graphics@RBX@@")?
                        {
                            return Err("Avatar renderer binding belongs to a different part or cluster".into());
                        }
                        let table = pointer(process, candidate)?;
                        let interface = pointer(process, field(cluster, 0x90)?)?;
                        if !image.contains(&interface)
                            || pointer(process, field(table, 0x50)?)? != field(image.start, 0x39aae00)?
                            || pointer(process, field(interface, 0x18)?)? != field(image.start, 0x3913b40)?
                        {
                            return Err("Avatar renderer callbacks differ from the pinned executable".into());
                        }
                        for address in [
                            signal_address,
                            field(listener, 0x20)?,
                            field(listener, 0x28)?,
                            candidate,
                            field(candidate, 0x10)?,
                            field(candidate, 0x60)?,
                            cluster,
                            field(cluster, 0x90)?,
                        ] {
                            self.fence(process, address)?;
                        }
                        bindings.insert(candidate, cluster);

                    }
                    listener = pointer(process, field(listener, 0x10)?)?;

                }

            }
        }
        if bindings.len() != 1 {
            return Err("Avatar native renderer binding is missing or ambiguous".into());
        }
        Ok(*bindings.values().next().ok_or("Avatar renderer cluster is unavailable")?)

    }

    pub(super) fn check(&self, process: &dyn ProcessIo) -> Result<(), String> {

        check(process, &self.fences)

    }

    pub(super) fn apply(
        &mut self,
        process: &TargetProcess,
        current: impl Fn() -> Result<(), String>,
    ) -> Result<(), String> {

        let fences = &self.fences;
        let guard = || {

            current()?;
            check(process, fences)

        };
        self.inputs.apply(process, &guard, |address, expected, changed| {
            process.write_private_data(address, changed, || {

                guard()?;
                if native::read(process, address, expected.len())? != expected {
                    return Err("An independent avatar input is preserved".into());
                }
                Ok(())

            })
        })?;
        self.refresh(process, false, current)

    }

    pub(super) fn restore(&mut self, process: &TargetProcess) -> Result<(), String> {

        if !self.inputs.pending() {
            return Ok(());
        }
        let fences = &self.fences;
        let character = self.character;
        let guard = || {

            process.check_private_data(character, 8, false)?;
            check(process, fences)

        };
        self.inputs.restore(process, &guard, |address, expected, original| {

            guard()?;
            process.check_private_data(address, original.len(), true)?;
            if native::read(process, address, expected.len())? != expected {
                return Err("An independent avatar restore input is preserved".into());
            }
            process.cleanup().write_bytes(address, original).map_err(|error| error.to_string())

        })?;
        self.refresh(process, true, || Ok(()))

    }

    fn refresh(
        &self,
        process: &TargetProcess,
        restoring: bool,
        current: impl Fn() -> Result<(), String>,
    ) -> Result<(), String> {

        for address in &self.flags {

            let expected = native::read(process, *address, 4)?;
            let value =
                u32::from_le_bytes(expected.as_slice().try_into().map_err(|_| "Avatar renderer flags changed")?);
            let Some(changed) = refresh_flags(value)? else {
                continue;
            };
            let guard = || {

                current()?;
                self.check(process)?;
                if native::read(process, *address, 4)? != expected {
                    return Err("Avatar renderer input changed before refresh".into());
                }
                Ok(())

            };
            if restoring {

                guard()?;
                process.check_private_data(*address, 4, true)?;
                process.cleanup().write_bytes(*address, &changed).map_err(|error| error.to_string())?;

            } else {
                process.write_private_data(*address, &changed, guard)?;
            }

        }
        Ok(())

    }

    pub(super) fn refreshed(&self, process: &dyn ProcessIo) -> Result<bool, String> {

        self.check(process)?;
        for address in &self.flags {
            if native::read(process, *address, 4)? != [0; 4] {
                return Ok(false);
            }
        }
        Ok(true)

    }

    pub(super) fn first_person(&self, process: &dyn ProcessIo) -> Result<bool, String> {

        let bytes = native::read(process, field(self.head, offsets::base_part::local_transparency_modifier())?, 4)?;
        let value = f32::from_le_bytes(bytes.try_into().map_err(|_| "Avatar camera visibility is unavailable")?);
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err("Avatar camera visibility is invalid".into());
        }
        Ok(value >= 0.999)

    }

    pub(super) fn pending(&self) -> bool {

        self.inputs.pending()

    }
}

fn check(process: &dyn ProcessIo, fences: &BTreeMap<usize, Vec<u8>>) -> Result<(), String> {

    for (address, expected) in fences {
        if native::read(process, *address, expected.len())? != *expected {
            return Err("Avatar ownership changed; stale writes are forbidden".into());
        }
    }
    Ok(())

}

fn field(address: usize, offset: usize) -> Result<usize, String> {

    address
        .checked_add(offset)
        .filter(|value| native::data_range(*value, 8))
        .ok_or_else(|| "Avatar field address exceeds its bound".into())

}

fn pointer(process: &dyn ProcessIo, address: usize) -> Result<usize, String> {

    Ok(u64::from_le_bytes(
        native::read(process, address, 8)?
            .as_slice()
            .try_into()
            .map_err(|_| "Avatar pointer size changed")?,
    ) as usize)

}

fn node(process: &dyn ProcessIo, address: usize) -> Result<Node, String> {

    if !native::data_range(address, 8) {
        return Err("Avatar instance address exceeds its bound".into());
    }
    let instance = Instance::new(process, address);
    Ok(Node {
        address,
        parent: instance.parent().map_err(|error| error.to_string())?.map_or(0, |parent| parent.address),
        name: instance.name().map_err(|error| error.to_string())?,
        class: instance.class().map_err(|error| error.to_string())?,
    })

}

fn children(process: &dyn ProcessIo, parent: usize) -> Result<Vec<Node>, String> {

    Instance::new(process, parent)
        .children_complete(96)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|child| {

            let child = node(process, child.address)?;
            if child.parent != parent {
                return Err("Avatar child changed parent during discovery".into());
            }
            Ok(child)

        })
        .collect()

}

fn exact<'a>(children: &'a [Node], name: &str, class: &str) -> Result<&'a Node, String> {

    let mut matches = children.iter().filter(|child| child.name == name && child.class == class);
    let found = matches.next().ok_or_else(|| format!("Avatar source {class} {name} is unavailable"))?;
    if matches.next().is_some() {
        return Err(format!("Avatar source {class} {name} is ambiguous"));
    }
    Ok(found)

}

fn exact_class<'a>(children: &'a [Node], class: &str) -> Result<&'a Node, String> {

    let mut matches = children.iter().filter(|child| child.class == class);
    let found = matches.next().ok_or_else(|| format!("Avatar source {class} is unavailable"))?;
    if matches.next().is_some() {
        return Err(format!("Avatar source {class} is ambiguous"));
    }
    Ok(found)

}

fn typed(process: &dyn ProcessIo, image: &Range<usize>, object: usize, name: &[u8]) -> Result<bool, String> {

    if object == 0 || !native::data_range(object, 8) {
        return Ok(false);
    }
    let table = pointer(process, object)?;
    if !image.contains(&table) || table < image.start + 8 {
        return Ok(false);
    }
    let locator = pointer(process, table - 8)?;
    if !image.contains(&locator) || locator.checked_add(24).is_none_or(|end| end > image.end) {
        return Ok(false);
    }
    let header = native::read(process, locator, 24)?;
    if header[..4] != 1u32.to_le_bytes() {
        return Ok(false);
    }
    let type_rva = u32::from_le_bytes(header[12..16].try_into().map_err(|_| "Avatar RTTI type changed")?) as usize;
    let self_rva = u32::from_le_bytes(header[20..24].try_into().map_err(|_| "Avatar RTTI image changed")?) as usize;
    if locator.checked_sub(self_rva) != Some(image.start) {
        return Ok(false);
    }
    let address = field(field(image.start, type_rva)?, 16)?;
    if address.checked_add(name.len() + 1).is_none_or(|end| end > image.end) {
        return Ok(false);
    }
    let bytes = native::read(process, address, name.len() + 1)?;
    Ok(&bytes[..name.len()] == name && bytes[name.len()] == 0)

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/avatar/source_capture.rs"]
mod source_capture;

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/avatar/scene.rs"]
mod tests;
