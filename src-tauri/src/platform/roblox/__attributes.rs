use super::*;

#[derive(Clone, Debug)]
pub(crate) struct AttributeCache {
    address: usize,
    ancestry: Vec<(usize, usize)>,
}

impl Instance<'_> {
    pub(crate) fn cached_attribute_address(
        &self,
        name: &str,
        cache: &mut Option<AttributeCache>,
    ) -> Result<Option<usize>, ProcessError> {
        if let Some(cached) = cache.as_ref()
            && cached.ancestry.first().is_some_and(|(address, _)| {
                self.address.checked_add(__ATTRIBUTE_COMPONENT_MAP) == Some(*address)
            })
            && cached.ancestry.iter().all(|(address, expected)| {
                read_value::<usize>(self.process, *address).is_ok_and(|value| value == *expected)
            })
            && read_value::<usize>(self.process, cached.address)
                .ok()
                .and_then(|key| key.checked_add(__ATTRIBUTE_KEY_NAME))
                .and_then(|address| read_string(self.process, address).ok())
                .as_deref()
                == Some(name)
        {
            return Ok(Some(cached.address));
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
        let root = add(self.address, __ATTRIBUTE_COMPONENT_MAP)?;
        let component: usize = read_value(self.process, root)?;
        if component == 0 {
            return Ok(None);
        }
        let start: usize = read_value(self.process, component)?;
        let end: usize = read_value(self.process, add(component, 8)?)?;
        let Some(span) = end
            .checked_sub(start)
            .filter(|span| start != 0 && *span > 0 && *span <= __MAX_ATTRIBUTE_COMPONENT_SPAN)
        else {
            return Ok(None);
        };
        for offset in (0..span).step_by(__COMPONENT_STRIDE) {
            let slot = add(start, offset)?;
            let Ok(entry) = read_value::<usize>(self.process, slot) else {
                continue;
            };
            if entry == 0 {
                continue;
            }
            let vector_start = read_value::<usize>(self.process, entry).ok();
            let vector_end = add(entry, 8)
                .ok()
                .and_then(|address| read_value::<usize>(self.process, address).ok());
            let vector = vector_start.zip(vector_end).filter(|(start, end)| {
                plausible_user_address(*start)
                    && plausible_user_address(*end)
                    && end.checked_sub(*start).is_some_and(|span| {
                        span % __ATTRIBUTE_SIZE == 0
                            && (1..=__MAX_ATTRIBUTES_PER_LANE).contains(&(span / __ATTRIBUTE_SIZE))
                    })
            });
            for lane in __ATTRIBUTE_LANE_OFFSETS {
                if vector.is_some() && lane != 0 {
                    continue;
                }
                let pointer = add(entry, lane)?;
                let Ok(listing) = read_value::<usize>(self.process, pointer) else {
                    continue;
                };
                let count = vector.map_or(__MAX_ATTRIBUTES_PER_LANE, |(start, end)| {
                    (end - start) / __ATTRIBUTE_SIZE
                });
                let contains = plausible_user_address(listing)
                    && address.checked_sub(listing).is_some_and(|offset| {
                        offset % __ATTRIBUTE_SIZE == 0 && offset / __ATTRIBUTE_SIZE < count
                    });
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
