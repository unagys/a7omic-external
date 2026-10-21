mod catalog;

pub(crate) use catalog::AttributeCatalog;

use super::*;

#[derive(Clone, Debug)]
pub(crate) struct AttributeCache {
    address: usize,
    ancestry: Vec<(usize, usize)>,
}

#[cfg(test)]
#[path = "../../../tests/unit/platform/roblox/attribute_reads.rs"]
mod tests;

impl Instance<'_> {
    pub fn attribute_bool(&self, name: &str) -> Result<Option<bool>, ProcessError> {

        let Some(address) = self.find_attribute(name)? else {
            return Ok(None);
        };
        read_value::<u8>(self.process, add(address, attribute_value)?).map(|value| Some(value != 0))

    }

    pub fn attribute_string(&self, name: &str) -> Result<Option<String>, ProcessError> {

        let Some(address) = self.find_attribute(name)? else {
            return Ok(None);
        };
        read_string(self.process, add(address, attribute_value)?).map(Some)

    }

    pub fn attribute_number(&self, name: &str) -> Result<Option<f64>, ProcessError> {

        let Some(address) = self.find_attribute(name)? else {
            return Ok(None);
        };
        read_value(self.process, add(address, attribute_value)?).map(Some)

    }

    pub fn attribute_address(&self, name: &str) -> Result<Option<usize>, ProcessError> {

        self.find_attribute(name)

    }

    pub fn attribute_bool_at(&self, address: usize) -> Result<bool, ProcessError> {

        read_value::<u8>(self.process, add(address, attribute_value)?).map(|value| value != 0)

    }

    pub fn attribute_string_at(&self, address: usize) -> Result<String, ProcessError> {

        read_string(self.process, add(address, attribute_value)?)

    }

    pub fn attribute_names(&self) -> Result<Vec<String>, ProcessError> {

        let mut names = Vec::new();
        for address in self.attribute_addresses()? {

            let key: usize = read_value(self.process, address)?;
            if key == 0 {
                continue;
            }
            let Ok(key_name) = add(key, attribute_key_name) else {
                continue;
            };
            if let Ok(name) = read_string(self.process, key_name)
                && !name.is_empty()
                && !names.contains(&name)
            {
                names.push(name);
            }

        }
        Ok(names)

    }

    fn find_attribute(&self, name: &str) -> Result<Option<usize>, ProcessError> {

        for address in self.attribute_addresses()? {

            let key: usize = read_value(self.process, address)?;
            let Some(key_name) = key.checked_add(attribute_key_name) else {
                continue;
            };
            if key != 0 && read_string(self.process, key_name).ok().as_deref() == Some(name) {
                return Ok(Some(address));
            }

        }
        Ok(None)

    }

    fn attribute_addresses(&self) -> Result<Vec<usize>, ProcessError> {

        let component: usize = read_value(self.process, add(self.address, attribute_component_map)?)?;
        if component == 0 {
            return Ok(Vec::new());
        }
        let start: usize = read_value(self.process, component)?;
        let end: usize = read_value(self.process, add(component, 0x8)?)?;
        let Some(span) = end.checked_sub(start) else {
            return Ok(Vec::new());
        };
        if start == 0 || span == 0 || span > max_attribute_component_span {
            return Ok(Vec::new());
        }

        let mut attributes = Vec::new();
        for component_offset in (0..span).step_by(component_stride) {

            let Some(component_address) = start.checked_add(component_offset) else {
                continue;
            };
            let Ok(entry) = read_value::<usize>(self.process, component_address) else {
                continue;
            };
            if entry == 0 {
                continue;
            }
            let vector_start = read_value::<usize>(self.process, entry).ok();
            let vector_end = entry.checked_add(0x8).and_then(|address| read_value::<usize>(self.process, address).ok());
            let vector_count = vector_start.zip(vector_end).and_then(|(start, end)| {

                let span = end.checked_sub(start)?;
                (plausible_user_address(start) && plausible_user_address(end) && span % attribute_size == 0)
                    .then_some(span / attribute_size)
                    .filter(|count| (1..=max_attributes_per_lane).contains(count))

            });
            if let (Some(listing), Some(count)) = (vector_start, vector_count) {

                self.extend_attribute_addresses(listing, count, &mut attributes);
                continue;

            }
            for lane_offset in attribute_lane_offsets {

                let Some(lane_address) = entry.checked_add(lane_offset) else {
                    continue;
                };
                let Ok(listing) = read_value::<usize>(self.process, lane_address) else {
                    continue;
                };
                if plausible_user_address(listing) {
                    self.extend_attribute_addresses(listing, max_attributes_per_lane, &mut attributes);
                }

            }

        }
        attributes.sort_unstable();
        attributes.dedup();
        Ok(attributes)

    }

    fn extend_attribute_addresses(&self, listing: usize, count: usize, attributes: &mut Vec<usize>) {

        const chunk_size: usize = 16;
        let mut bytes = [0_u8; attribute_size * chunk_size];

        for first in (0..count).step_by(chunk_size) {

            let Some(start) = listing.checked_add(first * attribute_size) else {
                break;
            };
            let chunk_count = (count - first).min(chunk_size);
            let length = (chunk_count - 1) * attribute_size + size_of::<usize>();
            if start.checked_add(length - 1).is_some() && self.process.read_bytes(start, &mut bytes[..length]).is_ok() {

                for (index, slot) in bytes[..length].chunks(attribute_size).enumerate() {

                    let key = usize::from_ne_bytes(slot[..size_of::<usize>()].try_into().unwrap());
                    if key != 0 {
                        attributes.push(start + index * attribute_size);
                    }

                }
                continue;

            }

            // unreadable padding must not hide individually readable keys.
            for index in 0..chunk_count {

                let Some(address) = start.checked_add(index * attribute_size) else {
                    break;
                };
                if read_value::<usize>(self.process, address).is_ok_and(|key| key != 0) {
                    attributes.push(address);
                }

            }

        }

    }
}

fn plausible_user_address(address: usize) -> bool {

    (min_user_address..max_user_address).contains(&address)

}

impl Instance<'_> {
    pub(crate) fn current_attribute_address(&self, name: &str, cache: &AttributeCache) -> Option<usize> {

        let (root, _) = cache.ancestry.first()?;
        if self.address.checked_add(attribute_component_map) != Some(*root) {
            return None;
        }
        let valid_ancestry = cache.ancestry.iter().all(|(address, expected)| {
            read_value::<usize>(self.process, *address).is_ok_and(|value| value == *expected)
        });
        if !valid_ancestry {
            return None;
        }

        let key: usize = read_value(self.process, cache.address).ok()?;
        let key_name = key.checked_add(attribute_key_name)?;
        let current_name = read_string(self.process, key_name).ok()?;
        (current_name == name).then_some(cache.address)

    }

    pub(crate) fn cached_attribute_address(
        &self,
        name: &str,
        cache: &mut Option<AttributeCache>,
    ) -> Result<Option<usize>, ProcessError> {

        if let Some(address) = cache.as_ref().and_then(|cached| self.current_attribute_address(name, cached)) {
            return Ok(Some(address));
        }
        *cache = None;
        let Some(address) = self.find_attribute(name)? else {
            return Ok(None);
        };
        *cache = self.attribute_ancestry(address)?;
        // a moved container cannot make an old, still readable slot current.
        Ok(cache.as_ref().map(|cached| cached.address))

    }

    fn attribute_ancestry(&self, address: usize) -> Result<Option<AttributeCache>, ProcessError> {

        let root = add(self.address, attribute_component_map)?;
        let component: usize = read_value(self.process, root)?;
        if component == 0 {
            return Ok(None);
        }
        let start: usize = read_value(self.process, component)?;
        let end: usize = read_value(self.process, add(component, 8)?)?;
        let Some(span) = end
            .checked_sub(start)
            .filter(|span| start != 0 && *span > 0 && *span <= max_attribute_component_span)
        else {
            return Ok(None);
        };
        for offset in (0..span).step_by(component_stride) {

            let slot = add(start, offset)?;
            let Ok(entry) = read_value::<usize>(self.process, slot) else {
                continue;
            };
            if entry == 0 {
                continue;
            }
            let vector_start = read_value::<usize>(self.process, entry).ok();
            let vector_end = add(entry, 8).ok().and_then(|address| read_value::<usize>(self.process, address).ok());
            let vector = vector_start.zip(vector_end).filter(|(start, end)| {
                plausible_user_address(*start)
                    && plausible_user_address(*end)
                    && end.checked_sub(*start).is_some_and(|span| {
                        span % attribute_size == 0 && (1..=max_attributes_per_lane).contains(&(span / attribute_size))
                    })
            });
            for lane in attribute_lane_offsets {

                if vector.is_some() && lane != 0 {
                    continue;
                }

                let pointer = add(entry, lane)?;
                let Ok(listing) = read_value::<usize>(self.process, pointer) else {
                    continue;
                };

                let count = vector.map_or(max_attributes_per_lane, |(start, end)| (end - start) / attribute_size);
                let contains = plausible_user_address(listing)
                    && address
                        .checked_sub(listing)
                        .is_some_and(|offset| offset % attribute_size == 0 && offset / attribute_size < count);
                if !contains {
                    continue;
                }

                let mut ancestry = vec![
                    (root, component),
                    (component, start),
                    (add(component, 8)?, end),
                    (slot, entry),
                    (pointer, listing),
                ];
                if let Some((_, end)) = vector {
                    ancestry.push((add(entry, 8)?, end));
                }

                return Ok(Some(AttributeCache { address, ancestry }));

            }

        }
        Ok(None)

    }
}
