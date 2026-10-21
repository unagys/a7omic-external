#![allow(non_upper_case_globals)]

use std::time::{Duration, Instant};

use crate::offsets;
use crate::process::{ProcessIo, ProcessMemory, write_value};
use crate::sdk::Instance;
use crate::services::player_mods::AvatarVisualStateDto;

#[path = "avatar_visuals/access.rs"]
mod access;
use access::{address, error, partial_value, pointer, read_modifier, read_raw_modifier};

const discovery_retry: Duration = Duration::from_millis(500);
const max_children: usize = 256;
const hidden_modifier: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HeadTarget {
    player: usize,
    workspace: usize,
    character: usize,
    character_descriptor: usize,
    head: usize,
    descriptor: usize,
    name_container: usize,
    primitive: usize,
}

#[derive(Default)]
pub(crate) struct HeadCache {
    target: Option<HeadTarget>,
    owner: Option<(usize, usize, usize)>,
    retry_at: Option<Instant>,
}

impl HeadCache {
    /**begin resolve head */
    pub(crate) fn resolve(
        &mut self,
        process: &dyn ProcessIo,
        player: usize,
        workspace: usize,
        enabled: bool,
        now: Instant,
    ) -> Result<Option<HeadTarget>, String> {

        if !enabled {

            *self = Self::default();
            return Ok(None);

        }
        let character = pointer(process, player, offsets::player::model_instance())?;
        let owner = (player, workspace, character);
        if self.owner != Some(owner) {

            self.target = None;
            self.retry_at = None;
            self.owner = Some(owner);

        }
        if let Some(target) = self.target {

            if target.matches(process)? {
                return Ok(Some(target));
            }
            self.target = None;
            self.retry_at = None;

        }
        if character == 0 || self.retry_at.is_some_and(|retry| now < retry) {
            return Ok(None);
        }
        self.retry_at = Some(now + discovery_retry);
        self.target = discover_head(process, player, workspace, character)?;
        Ok(self.target)

    }
}

impl HeadTarget {
    fn matches(self, process: &dyn ProcessIo) -> Result<bool, String> {

        Ok(pointer(process, self.player, offsets::player::model_instance())? == self.character
            && pointer(process, self.character, offsets::instance::parent())? == self.workspace
            && pointer(process, self.character, offsets::instance::class_descriptor())? == self.character_descriptor
            && pointer(process, self.head, offsets::instance::parent())? == self.character
            && pointer(process, self.head, offsets::instance::class_descriptor())? == self.descriptor
            && pointer(process, self.head, offsets::instance::name_container())? == self.name_container
            && pointer(process, self.head, offsets::base_part::primitive())? == self.primitive)

    }

    fn modifier_address(self) -> Result<usize, String> {

        let offset = offsets::base_part::local_transparency_modifier();
        if offset == 0 {
            return Err("Headless is unavailable for this offset table".to_string());
        }
        address(self.head, offset)

    }
}

fn discover_head(
    process: &dyn ProcessIo,
    player: usize,
    workspace: usize,
    character: usize,
) -> Result<Option<HeadTarget>, String> {

    if pointer(process, character, offsets::instance::parent())? != workspace {
        return Ok(None);
    }
    if Instance::new(process, character).class().map_err(error)? != "Model" {
        return Ok(None);
    }
    let list = pointer(process, character, offsets::instance::children_start())?;
    if list == 0 {
        return Ok(None);
    }
    let start = pointer(process, list, 0)?;
    let end = pointer(process, list, offsets::instance::children_end())?;
    let Some(span) = end.checked_sub(start) else {
        return Err("Avatar child list is invalid".to_string());
    };
    if start == 0 || span % 0x10 != 0 || span / 0x10 > max_children {
        return Err("Avatar child list exceeds the discovery limit".to_string());
    }
    for index in 0..span / 0x10 {

        let head = pointer(process, start, index * 0x10)?;
        if head == 0 {
            continue;
        }
        let instance = Instance::new(process, head);
        if instance.name().map_err(error)? != "Head" {
            continue;
        }
        if !matches!(instance.class().map_err(error)?.as_str(), "Part" | "MeshPart") {
            return Err("Avatar Head is not a supported part".to_string());
        }
        let target = HeadTarget {
            player,
            workspace,
            character,
            character_descriptor: pointer(process, character, offsets::instance::class_descriptor())?,
            head,
            descriptor: pointer(process, head, offsets::instance::class_descriptor())?,
            name_container: pointer(process, head, offsets::instance::name_container())?,
            primitive: pointer(process, head, offsets::base_part::primitive())?,
        };
        if target.primitive == 0 || target.descriptor == 0 || target.name_container == 0 {
            return Ok(None);
        }
        return target.matches(process).map(|current| current.then_some(target));

    }
    Ok(None)

}

#[derive(Clone, Copy)]
struct HeadLease {
    target: HeadTarget,
    original: f32,
    confirmed: bool,
    restore_from: Option<f32>,
}

impl HeadLease {
    fn owns(self, current: f32) -> bool {

        if let Some(from) = self.restore_from {
            return partial_value(from, self.original, current);
        }
        if self.confirmed {
            return current.to_bits() == hidden_modifier.to_bits();
        }
        partial_value(self.original, hidden_modifier, current)

    }
}

#[derive(Default)]
pub(crate) struct AvatarVisuals {
    lease: Option<HeadLease>,
    blocked: Option<HeadTarget>,
    state: AvatarVisualStateDto,
}

impl AvatarVisuals {
    /**begin avatar state */
    pub(crate) fn state(&self) -> AvatarVisualStateDto {

        self.state.clone()

    }

    /**begin update avatar */
    pub(crate) fn update(
        &mut self,
        process: &dyn ProcessMemory,
        owner: (usize, usize),
        enabled: bool,
        target: Option<HeadTarget>,
        discovery_error: Option<&str>,
    ) -> AvatarVisualStateDto {

        if self.lease.is_some_and(|lease| (lease.target.player, lease.target.workspace) != owner) {
            self.lease = None;
        }
        let target = target.filter(|target| (target.player, target.workspace) == owner);
        let result = self.apply(process, enabled, target, discovery_error);
        if let Err(error) = result {

            self.state.status = "error".to_string();
            self.state.last_error = Some(error);

        }
        self.state()

    }

    fn apply(
        &mut self,
        process: &dyn ProcessMemory,
        enabled: bool,
        target: Option<HeadTarget>,
        discovery_error: Option<&str>,
    ) -> Result<(), String> {

        if !enabled {

            self.blocked = None;
            return self.restore(process);

        }
        if self.lease.is_some_and(|lease| lease.restore_from.is_some()) {
            self.restore(process)?;
        }
        if let Some(lease) = self.lease {
            if !lease.target.matches(process)? {
                // never restore a detached or replaced head.
                self.lease = None;
            } else {

                let current = read_modifier(process, lease.target)?;
                if current.to_bits() == hidden_modifier.to_bits() {

                    self.lease.as_mut().unwrap().confirmed = true;
                    self.set_status("write_confirmed");

                } else if lease.confirmed {

                    self.lease = None;
                    self.blocked = Some(lease.target);
                    self.set_status("overridden");

                }
                return Ok(());

            }
        }
        let Some(target) = target else {

            self.set_status("waiting_for_head");
            if let Some(error) = discovery_error {
                return Err(error.to_string());
            }
            return Ok(());

        };
        if self.blocked == Some(target) {

            self.set_status("overridden");
            return Ok(());

        }
        if !target.matches(process)? {

            self.set_status("waiting_for_head");
            return Ok(());

        }
        let original = read_modifier(process, target)?;
        if original == hidden_modifier {

            self.set_status("already_hidden");
            return Ok(());

        }
        self.lease = Some(HeadLease { target, original, confirmed: false, restore_from: None });
        if !target.matches(process)? {

            self.lease = None;
            self.set_status("waiting_for_head");
            return Ok(());

        }
        if read_modifier(process, target)?.to_bits() != original.to_bits() {

            self.lease = None;
            self.blocked = Some(target);
            self.set_status("overridden");
            return Ok(());

        }
        write_value(process, target.modifier_address()?, &hidden_modifier).map_err(error)?;
        self.state.writes = self.state.writes.saturating_add(1);
        if !target.matches(process)? {

            self.lease = None;
            self.set_status("waiting_for_head");
            return Ok(());

        }
        if read_modifier(process, target)? != hidden_modifier {
            return Err("Headless write was not confirmed".to_string());
        }
        self.lease.as_mut().unwrap().confirmed = true;
        self.set_status("write_confirmed");
        Ok(())

    }

    fn restore(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {

        let Some(lease) = self.lease else {

            self.set_status("disabled");
            return Ok(());

        };
        if !lease.target.matches(process)? {

            self.lease = None;
            self.set_status("disabled");
            return Ok(());

        }
        let current = read_raw_modifier(process, lease.target)?;
        if current.to_bits() == lease.original.to_bits() || !lease.owns(current) {

            self.lease = None;
            self.set_status("disabled");
            return Ok(());

        }
        if !lease.target.matches(process)? {

            self.lease = None;
            self.set_status("disabled");
            return Ok(());

        }
        if read_raw_modifier(process, lease.target)?.to_bits() != current.to_bits() {
            return Err("Avatar visibility changed during restore".to_string());
        }
        self.lease.as_mut().unwrap().restore_from.get_or_insert(current);
        write_value(process, lease.target.modifier_address()?, &lease.original).map_err(error)?;
        self.state.writes = self.state.writes.saturating_add(1);
        if read_modifier(process, lease.target)?.to_bits() != lease.original.to_bits() {
            return Err("Headless restore was not confirmed".to_string());
        }
        self.lease = None;
        self.set_status("disabled");
        Ok(())

    }

    fn set_status(&mut self, status: &str) {

        if self.state.status != status {
            self.state.status = status.to_string();
        }
        self.state.last_error = None;

    }
}

#[cfg(test)]
#[path = "../../../tests/unit/games/universal/avatar_visuals.services/inline_tests.rs"]
mod tests;
