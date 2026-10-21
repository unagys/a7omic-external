use super::*;

#[derive(Clone, Debug)]
pub(crate) struct AttributeCatalog {
    root: usize,
    bindings: Vec<(usize, usize)>,
    names: Vec<(String, usize, usize)>,
}

impl AttributeCatalog {
    pub(crate) fn current(&self, instance: &Instance<'_>) -> bool {

        instance.address.checked_add(attribute_component_map) == Some(self.root)
            && self.bindings.iter().all(|(address, expected)| {
                read_value::<usize>(instance.process, *address).is_ok_and(|value| value == *expected)
            })
            && self.names.iter().all(|(name, _, key)| {
                key.checked_add(attribute_key_name).and_then(|key| read_string(instance.process, key).ok()).as_ref()
                    == Some(name)
            })

    }

    pub(crate) fn address(&self, name: &str) -> Option<usize> {

        self.names.iter().find(|(current, _, _)| current == name).map(|(_, address, _)| *address)

    }
}

impl Instance<'_> {
    pub(crate) fn attribute_catalog(&self) -> Result<Option<AttributeCatalog>, ProcessError> {

        // only a complete, stable vector can prove an attribute absent.
        let root = add(self.address, attribute_component_map)?;
        let component: usize = read_value(self.process, root)?;
        let mut catalog = AttributeCatalog { root, bindings: vec![(root, component)], names: Vec::new() };
        if component == 0 {
            return Ok(catalog.current(self).then_some(catalog));
        }
        let start: usize = read_value(self.process, component)?;
        let end: usize = read_value(self.process, add(component, 8)?)?;
        let Some(span) = end
            .checked_sub(start)
            .filter(|span| *span <= 64 * component_stride && *span % component_stride == 0)
        else {
            return Ok(None);
        };
        if span > 0 && !plausible_user_address(start) {
            return Ok(None);
        }
        catalog.bindings.extend([(component, start), (add(component, 8)?, end)]);
        let mut slots = 0;
        for offset in (0..span).step_by(component_stride) {

            let slot = add(start, offset)?;
            let entry: usize = read_value(self.process, slot)?;
            catalog.bindings.push((slot, entry));
            if entry == 0 {
                continue;
            }
            let listing: usize = read_value(self.process, entry)?;
            let limit: usize = read_value(self.process, add(entry, 8)?)?;
            let Some(bytes) = limit
                .checked_sub(listing)
                .filter(|bytes| *bytes <= max_attributes_per_lane * attribute_size && *bytes % attribute_size == 0)
            else {
                return Ok(None);
            };
            if bytes > 0 && !plausible_user_address(listing) {
                return Ok(None);
            }
            slots += bytes / attribute_size;
            if slots > 512 {
                return Ok(None);
            }
            catalog.bindings.extend([(entry, listing), (add(entry, 8)?, limit)]);
            for index in 0..bytes / attribute_size {

                let address = add(listing, index * attribute_size)?;
                let key: usize = read_value(self.process, address)?;
                catalog.bindings.push((address, key));
                if key == 0 {
                    continue;
                }
                if !plausible_user_address(key) {
                    return Ok(None);
                }
                let name = read_string(self.process, add(key, attribute_key_name)?)?;
                if name.is_empty() || catalog.names.iter().any(|(previous, _, _)| previous == &name) {
                    return Ok(None);
                }
                catalog.names.push((name, address, key));

            }

        }
        Ok(catalog.current(self).then_some(catalog))

    }
}
