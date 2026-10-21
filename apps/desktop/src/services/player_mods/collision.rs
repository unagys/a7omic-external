use super::*;

impl PlayerModsEngine {
    pub(super) fn apply_noclip(&mut self, process: &TargetProcess, character: usize, now: Instant) -> bool {

        let child_header = || -> Option<(usize, usize, usize)> {

            let list = process.read::<usize>(character + offsets::instance::children_start()).ok()?;
            if list == 0 {
                return Some((0, 0, 0));
            }
            Some((
                list,
                process.read::<usize>(list).ok()?,
                process.read::<usize>(list + offsets::instance::children_end()).ok()?,
            ))

        };
        let header = child_header();
        let cache_valid = !self.noclip_parts.is_empty()
            && header.is_some()
            && self.noclip_children_header == header
            && self
                .noclip_discovered_at
                .is_some_and(|at| now.saturating_duration_since(at) < Duration::from_secs(1))
            && self.noclip_parts.iter().all(|(address, primitive)| {

                let part = Instance::new(process, *address);
                part.primitive().ok().flatten() == Some(*primitive) && {

                    let mut current = Some(part);
                    let mut owned = false;
                    for _ in 0..=4 {

                        let Some(node) = current else { break };
                        if node.address == character {

                            owned = true;
                            break;

                        }
                        current = node.parent().ok().flatten();

                    }
                    owned

                }

            });
        let mut all_written = true;
        if !cache_valid {

            self.noclip_parts.clear();
            for (part, _) in Instance::new(process, character).descendants(192, 4).unwrap_or_default() {
                match part.primitive() {

                    Ok(Some(primitive)) => self.noclip_parts.push((part.address, primitive)),
                    Ok(None) => {}
                    Err(error) => {

                        self.fail(error.to_string());
                        all_written = false;

                    }

                }
            }
            self.noclip_discovered_at = Some(now);
            self.noclip_children_header = child_header().filter(|after| Some(*after) == header);

        }
        let mut wrote_any = false;
        for (_, primitive) in self.noclip_parts.clone() {

            let address = primitive + offsets::primitive::flags();
            let flags = match process.read::<u8>(address) {

                Ok(flags) => flags,
                Err(error) => {

                    self.fail(error.to_string());
                    all_written = false;
                    continue;

                }

            };
            self.collision_originals.entry(address).or_insert(flags);
            let next = flags & !(offsets::primitive_flags::can_collide() as u8);
            wrote_any = true;
            all_written &= self.write(process, address, &next);

        }
        if !wrote_any && self.state.last_error.is_none() {
            self.fail("no writable character primitives were found".to_string());
        }
        wrote_any && all_written

    }

    pub(super) fn restore_collision(&mut self, process: &dyn ProcessMemory) -> bool {

        let originals = std::mem::take(&mut self.collision_originals);
        let mut remaining = HashMap::new();
        for (address, flags) in originals {
            if !self.write(process, address, &flags) {
                remaining.insert(address, flags);
            }
        }
        let restored = remaining.is_empty();
        self.collision_originals = remaining;
        restored

    }

    fn write<T: bytemuck::Pod>(&mut self, process: &dyn ProcessMemory, address: usize, value: &T) -> bool {

        match write_value(process, address, value) {

            Ok(()) => {

                self.state.writes = self.state.writes.saturating_add(1);
                true

            }
            Err(error) => {

                self.fail(error.to_string());
                false

            }

        }

    }
}
