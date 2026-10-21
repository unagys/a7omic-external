use std::collections::BTreeMap;
use std::os::windows::io::AsRawHandle;
use std::process::Child;

use sha2::{Digest, Sha256};
use windows::Win32::Foundation::{FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Threading::GetProcessTimes;

const offset_sha256: &str = "e5a9cba70e730aeb358c642f98cb7903a9651801d7290a8b4831c0c6e915e719";

pub(super) trait Memory {
    fn read(&mut self, address: usize, size: usize) -> Result<Vec<u8>, String>;
}

struct Native<'a> {
    child: &'a Child,
    reads: usize,
    bytes: usize,
}

impl Memory for Native<'_> {
    fn read(&mut self, address: usize, size: usize) -> Result<Vec<u8>, String> {

        if !(0x10000..0x800000000000).contains(&address)
            || size == 0
            || size > 16 * 1024
            || address.checked_add(size).is_none_or(|end| end > 0x800000000000)
            || self.reads >= 4096
            || size > (1024 * 1024usize).saturating_sub(self.bytes)
        {
            return Err("Owned avatar source read exceeds its bound".into());
        }
        self.reads += 1;
        self.bytes += size;
        let mut data = vec![0u8; size];
        let mut transferred = 0;
        // safety: child owns the borrowed handle; data is writable for size bytes during the synchronous read.
        unsafe {
            ReadProcessMemory(
                HANDLE(self.child.as_raw_handle()),
                address as *const _,
                data.as_mut_ptr().cast(),
                size,
                Some(&mut transferred),
            )
        }
        .map_err(|_| "Owned avatar source field is unreadable")?;
        if transferred != size {
            return Err("Owned avatar source field was partially read".into());
        }
        Ok(data)

    }
}

pub(super) fn word(memory: &mut dyn Memory, address: usize) -> Result<usize, String> {

    let data = memory.read(address, 8)?;
    usize::try_from(u64::from_le_bytes(data.try_into().map_err(|_| "Owned source word is invalid")?))
        .map_err(|_| "Owned source word exceeds the native address size".into())

}

pub(super) fn layout() -> Result<serde_json::Value, String> {

    let bytes = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/offsets/__offsets.json"));
    if format!("{:x}", Sha256::digest(bytes)) != offset_sha256 {
        return Err("Avatar source layout requires review for the bundled offsets".into());
    }
    serde_json::from_slice(bytes).map_err(|_| "Avatar source layout is invalid".into())

}

pub(super) fn offset(value: &serde_json::Value, group: &str, name: &str) -> Result<usize, String> {

    let value = &value["Offsets"][group][name];
    let number = value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| {
            text.strip_prefix("0x").and_then(|text| u64::from_str_radix(text, 16).ok()).or_else(|| text.parse().ok())
        }))
        .ok_or("Avatar source layout field is unavailable")?;
    usize::try_from(number).map_err(|_| "Avatar source layout field exceeds the native address size".into())

}

pub(super) fn text(memory: &mut dyn Memory, address: usize) -> Result<String, String> {

    let header = memory.read(address, 24)?;
    let length = usize::try_from(u64::from_le_bytes(header[16..24].try_into().unwrap()))
        .map_err(|_| "Owned avatar name length is invalid")?;
    if length > 255 {
        return Err("Owned avatar name exceeds its bound".into());
    }
    let data = if length < 16 {
        header[..length].to_vec()
    } else {

        let address = usize::try_from(u64::from_le_bytes(header[..8].try_into().unwrap()))
            .map_err(|_| "Owned avatar name storage is invalid")?;
        memory.read(address, length)?

    };
    String::from_utf8(data).map_err(|_| "Owned avatar name is invalid".into())

}

fn creation(child: &Child) -> Result<u64, String> {

    let (mut created, mut exit, mut kernel, mut user) =
        (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // safety: the child handle remains owned and all four output values are initialized writable FILETIMEs.
    unsafe { GetProcessTimes(HANDLE(child.as_raw_handle()), &mut created, &mut exit, &mut kernel, &mut user) }
        .map_err(|_| "Owned avatar child identity is unavailable")?;
    Ok((u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))

}

#[derive(Clone)]
pub(super) struct Layout {
    fake: usize,
    real: usize,
    place: usize,
    descriptor: usize,
    class_name: usize,
    pub(super) children: usize,
    pub(super) parent: usize,
    local: usize,
    user: usize,
}

impl Layout {
    fn load() -> Result<Self, String> {

        Self::from(&layout()?)

    }

    pub(super) fn from(value: &serde_json::Value) -> Result<Self, String> {

        let field = |group, name| offset(value, group, name);
        Ok(Self {
            fake: field("FakeDataModel", "Pointer")?,
            real: field("FakeDataModel", "RealDataModel")?,
            place: field("DataModel", "PlaceId")?,
            descriptor: field("Instance", "ClassDescriptor")?,
            class_name: field("Instance", "ClassName")?,
            children: field("Instance", "ChildrenStart")?,
            parent: field("Instance", "Parent")?,
            local: field("Player", "LocalPlayer")?,
            user: field("Player", "UserId")?,
        })

    }

    pub(super) fn class(&self, memory: &mut dyn Memory, instance: usize) -> Result<(usize, String), String> {

        let descriptor = word(memory, instance.checked_add(self.descriptor).ok_or("Source class address overflow")?)?;
        if descriptor == 0 {
            return Ok((descriptor, String::new()));
        }
        let name = word(memory, descriptor.checked_add(self.class_name).ok_or("Source class name address overflow")?)?;
        if name == 0 {
            return Ok((descriptor, String::new()));
        }
        Ok((descriptor, text(memory, name)?))

    }
}

#[derive(Clone)]
pub(super) struct SourceProof {
    pid: u32,
    creation: u64,
    pub(super) user_id: u64,
    player: usize,
    model: usize,
    fields: BTreeMap<usize, usize>,
}

impl SourceProof {
    pub(super) fn read<T>(
        &self,
        child: &Child,
        read: impl FnOnce(&mut dyn Memory, usize, usize) -> T,
    ) -> Result<T, String> {

        if child.id() != self.pid || creation(child)? != self.creation {
            return Err("Avatar model belongs to another owned child lifetime".into());
        }
        let mut memory = Native { child, reads: 0, bytes: 0 };
        self.check(&mut memory)?;
        let result = read(&mut memory, self.player, self.model);
        self.check(&mut memory)?;
        Ok(result)

    }

    fn check(&self, memory: &mut dyn Memory) -> Result<(), String> {

        for _ in 0..2 {
            for (&address, &expected) in &self.fields {
                if word(memory, address)? != expected {
                    return Err("Cached avatar source identity or ownership changed".into());
                }
            }
        }
        Ok(())

    }

    pub(super) fn check_child(&self, child: &Child) -> Result<(), String> {

        if child.id() != self.pid || creation(child)? != self.creation {
            return Err("Avatar source belongs to another child lifetime".into());
        }
        self.check(&mut Native { child, reads: 0, bytes: 0 })

    }
}

struct Root {
    model: usize,
    listing: usize,
    start: usize,
    end: usize,
    players: Option<(usize, usize)>,
}

pub(super) struct SourceDiscovery {
    layout: Layout,
    base: usize,
    pid: u32,
    creation: u64,
    expected_place: Option<u64>,
    root: Option<Root>,
    child_lists: u64,
}

impl SourceDiscovery {
    pub(super) fn child_lists(&self) -> u64 {

        self.child_lists

    }

    pub(super) fn new(child: &mut Child, binary_sha256: &str, expected_place: Option<u64>) -> Result<Self, String> {

        if binary_sha256 != super::scene::executable_sha256 {
            return Err("Avatar source discovery is unavailable for this executable".into());
        }
        let layout = Layout::load()?;
        let (base, size) = crate::process::child_module(child).map_err(|error| error.to_string())?;
        if layout.fake.checked_add(8).is_none_or(|end| end > size) {
            return Err("Avatar source pointer is outside the owned module".into());
        }
        Ok(Self {
            layout,
            base,
            pid: child.id(),
            creation: creation(child)?,
            expected_place,
            root: None,
            child_lists: 0,
        })

    }

    pub(super) fn poll(&mut self, child: &Child) -> Result<Option<SourceProof>, String> {

        if child.id() != self.pid || creation(child)? != self.creation {
            return Err("Avatar source discovery child lifetime changed".into());
        }
        self.sample(&mut Native { child, reads: 0, bytes: 0 })

    }

    fn sample(&mut self, memory: &mut dyn Memory) -> Result<Option<SourceProof>, String> {

        let fake = word(memory, self.base + self.layout.fake)?;
        if fake == 0 {
            return Ok(None);
        }
        let model = word(memory, fake.checked_add(self.layout.real).ok_or("Source model address overflow")?)?;
        if model == 0 {
            return Ok(None);
        }
        let (model_descriptor, model_class) = self.layout.class(memory, model)?;
        if model_class != "DataModel" {
            return Ok(None);
        }
        let place = word(memory, model + self.layout.place)?;
        if place == 0 || self.expected_place.is_some_and(|expected| expected != place as u64) {
            return Ok(None);
        }
        let listing = word(memory, model + self.layout.children)?;
        if listing == 0 {
            return Ok(None);
        }
        let header = memory.read(listing, 16)?;
        let start = usize::try_from(u64::from_le_bytes(header[..8].try_into().unwrap()))
            .map_err(|_| "Source child start is invalid")?;
        let end = usize::try_from(u64::from_le_bytes(header[8..].try_into().unwrap()))
            .map_err(|_| "Source child end is invalid")?;
        if end < start || end - start > 512 * 16 || (end - start) % 16 != 0 {
            return Err("Avatar source root list exceeds its bound".into());
        }
        let cached = self.root.as_ref().is_some_and(|root| root.model == model && root.listing == listing && root.start == start && root.end == end);
        if !cached {

            let data = if end > start {
                memory.read(start, end - start)?
            } else {
                Vec::new()
            };
            self.child_lists += 1;
            let mut players = None;
            let mut seen = std::collections::BTreeSet::new();
            for (index, entry) in data.chunks_exact(16).enumerate() {

                let address = usize::try_from(u64::from_le_bytes(entry[..8].try_into().unwrap()))
                    .map_err(|_| "Source root member is invalid")?;
                if !seen.insert(address) || !(0x10000..0x800000000000).contains(&address) {
                    return Err("Source root list contains duplicate or invalid members".into());
                }
                if self.layout.class(memory, address)?.1 == "Players"
                    && players.replace((address, start + index * 16)).is_some()
                {
                    return Err("Avatar source Players service is ambiguous".into());
                }

            }
            if word(memory, model + self.layout.children)? != listing || memory.read(listing, 16)? != header {
                return Ok(None);
            }
            self.root = Some(Root { model, listing, start, end, players });

        }
        let Some((players, slot)) = self.root.as_ref().and_then(|root| root.players) else {
            return Ok(None);
        };
        if word(memory, slot)? != players {

            self.root = None;
            return Ok(None);

        }
        let (players_descriptor, players_class) = self.layout.class(memory, players)?;
        if word(memory, players + self.layout.parent)? != model || players_class != "Players" {

            self.root = None;
            return Ok(None);

        }
        let player = word(memory, players + self.layout.local)?;
        if player == 0 {
            return Ok(None);
        }
        let (player_descriptor, player_class) = self.layout.class(memory, player)?;
        if player_class != "Player" || word(memory, player + self.layout.parent)? != players {
            return Ok(None);
        }
        let user_id = word(memory, player + self.layout.user)? as u64;
        if !(1..=9_007_199_254_740_991).contains(&user_id) {
            return Ok(None);
        }
        let mut fields = BTreeMap::new();
        for address in [
            self.base + self.layout.fake,
            fake + self.layout.real,
            model + self.layout.place,
            model + self.layout.descriptor,
            players + self.layout.parent,
            players + self.layout.descriptor,
            players + self.layout.local,
            player + self.layout.parent,
            player + self.layout.descriptor,
            player + self.layout.user,
        ] {
            fields.insert(address, word(memory, address)?);
        }
        if fields[&(self.base + self.layout.fake)] != fake
            || fields[&(fake + self.layout.real)] != model
            || fields[&(model + self.layout.place)] != place
            || fields[&(players + self.layout.parent)] != model
            || fields[&(players + self.layout.local)] != player
            || fields[&(player + self.layout.parent)] != players
            || fields[&(player + self.layout.user)] as u64 != user_id
            || fields[&(model + self.layout.descriptor)] != model_descriptor
            || fields[&(players + self.layout.descriptor)] != players_descriptor
            || fields[&(player + self.layout.descriptor)] != player_descriptor
        {
            return Ok(None);
        }
        let proof = SourceProof {
            pid: self.pid,
            creation: self.creation,
            user_id,
            player,
            model,
            fields,
        };
        proof.check(memory)?;
        Ok(Some(proof))

    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/avatar/source.rs"]
mod tests;
