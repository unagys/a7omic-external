use std::collections::{HashSet, VecDeque};

use super::*;

#[derive(Debug, thiserror::Error)]
pub enum HierarchyError {
    #[error(transparent)]
    Read(#[from] ProcessError),
    #[error("instance hierarchy at 0x{address:x} is incomplete: {reason}")]
    Invalid { address: usize, reason: &'static str },
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Header {
    list: usize,
    start: usize,
    end: usize,
}

impl<'a> Instance<'a> {
    pub fn children(&self) -> Result<Vec<Self>, ProcessError> {

        if self.address == 0 {
            return Ok(Vec::new());
        }
        let list: usize = read_value(self.process, add(self.address, offsets::instance::children_start())?)?;
        if list == 0 {
            return Ok(Vec::new());
        }
        let start: usize = read_value(self.process, list)?;
        let end: usize = read_value(self.process, add(list, offsets::instance::children_end())?)?;
        if start == 0 || end < start {
            return Ok(Vec::new());
        }

        let count = ((end - start) / 0x10).min(4096);
        let mut children = Vec::with_capacity(count);
        for index in 0..count {

            let address: usize = read_value(self.process, add(start, index * 0x10)?)?;
            if address != 0 {
                children.push(Self::new(self.process, address));
            }

        }
        Ok(children)

    }

    pub fn find_child(&self, name: &str) -> Result<Option<Self>, ProcessError> {

        for child in self.children()? {
            if child.name()? == name {
                return Ok(Some(child));
            }
        }
        Ok(None)

    }

    pub fn find_class(&self, class: &str) -> Result<Option<Self>, ProcessError> {

        for child in self.children()? {
            if child.class()? == class {
                return Ok(Some(child));
            }
        }
        Ok(None)

    }

    #[allow(dead_code)]
    pub fn descendants(&self, max_nodes: usize, max_depth: u16) -> Result<Vec<(Self, u16)>, ProcessError> {

        self.descendants_from(None, max_nodes, max_depth)

    }

    pub(crate) fn descendants_from_children(
        &self,
        children: &[Self],
        max_nodes: usize,
        max_depth: u16,
    ) -> Result<Vec<(Self, u16)>, ProcessError> {

        self.descendants_from(Some(children), max_nodes, max_depth)

    }

    fn descendants_from(
        &self,
        root_children: Option<&[Self]>,
        max_nodes: usize,
        max_depth: u16,
    ) -> Result<Vec<(Self, u16)>, ProcessError> {

        if max_nodes == 0 {
            return Ok(Vec::new());
        }
        let mut found = Vec::new();
        let mut queue = VecDeque::from([(*self, 0_u16)]);
        let mut seen = HashSet::from([self.address]);
        while let Some((current, depth)) = queue.pop_front() {

            found.push((current, depth));
            if found.len() >= max_nodes {
                break;
            }
            if depth >= max_depth {
                continue;
            }
            if depth == 0
                && let Some(children) = root_children
            {
                for child in children {

                    if seen.len() >= max_nodes {
                        break;
                    }
                    if seen.insert(child.address) {
                        queue.push_back((*child, depth + 1));
                    }

                }
            } else {
                for child in current.children()? {

                    if seen.len() >= max_nodes {
                        break;
                    }
                    if seen.insert(child.address) {
                        queue.push_back((child, depth + 1));
                    }

                }
            }

            #[cfg(test)]
            {

                assert_eq!(seen.len(), found.len() + queue.len());
                assert!(seen.len() <= max_nodes);

            }

        }
        Ok(found)

    }

    pub fn children_complete(&self, limit: usize) -> Result<Vec<Self>, HierarchyError> {

        let invalid = |reason| HierarchyError::Invalid { address: self.address, reason };
        let header = self.children_header()?;
        let span = header.end.checked_sub(header.start).ok_or_else(|| invalid("reversed child range"))?;
        if span % 0x10 != 0 || (header.start == 0 && header.end != 0) || (header.start != 0 && !pointer(header.start)) {
            return Err(invalid("invalid child range"));
        }
        let count = span / 0x10;
        if count > limit {
            return Err(invalid("child limit exceeded"));
        }
        let mut children = Vec::with_capacity(count);
        if count > 0 {

            if !pointer(header.start) || header.end > max_user_address {
                return Err(invalid("invalid child storage"));
            }
            let mut bytes = vec![0; span];
            self.process.read_bytes(header.start, &mut bytes)?;
            for entry in bytes.chunks_exact(0x10) {

                let address = usize::try_from(u64::from_le_bytes(entry[..8].try_into().unwrap()))
                    .map_err(|_| invalid("child pointer overflow"))?;
                if !pointer(address) {
                    return Err(invalid("invalid child pointer"));
                }
                children.push(Self::new(self.process, address));

            }

        }
        if self.children_header()? != header {
            return Err(invalid("child header changed during the read"));
        }
        Ok(children)

    }

    pub fn descendants_complete(&self, max_nodes: usize, max_depth: u16) -> Result<Vec<(Self, u16)>, HierarchyError> {

        let invalid = |reason| HierarchyError::Invalid { address: self.address, reason };
        if max_nodes == 0 {
            return Err(invalid("node limit exceeded"));
        }
        let mut found = Vec::new();
        let mut queue = VecDeque::from([(*self, 0_u16)]);
        let mut seen = HashSet::new();
        while let Some((current, depth)) = queue.pop_front() {

            if !seen.insert(current.address) {
                return Err(invalid("cycle or duplicate child"));
            }
            found.push((current, depth));
            let available = max_nodes.saturating_sub(found.len() + queue.len());
            let children = current.children_complete(available)?;
            if depth == max_depth && !children.is_empty() {
                return Err(invalid("depth limit exceeded"));
            }
            for child in children {
                queue.push_back((child, depth + 1));
            }

        }
        Ok(found)

    }

    fn children_header(&self) -> Result<Header, HierarchyError> {

        let invalid = |reason| HierarchyError::Invalid { address: self.address, reason };
        if !pointer(self.address) {
            return Err(invalid("invalid instance pointer"));
        }
        let list: usize = read_value(self.process, add(self.address, offsets::instance::children_start())?)?;
        if list == 0 {
            return Ok(Header::default());
        }
        if !pointer(list) {
            return Err(invalid("invalid child header"));
        }
        let start = read_value(self.process, list)?;
        let end = read_value(self.process, add(list, offsets::instance::children_end())?)?;
        Ok(Header { list, start, end })

    }
}

fn pointer(address: usize) -> bool {

    (min_user_address..max_user_address).contains(&address) && address % 8 == 0

}

#[cfg(test)]
#[path = "../../../tests/unit/platform/roblox/children/tests.rs"]
mod tests;
