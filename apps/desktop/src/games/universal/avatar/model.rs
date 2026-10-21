use std::collections::{BTreeMap, BTreeSet};
use std::process::Child;
use std::time::{Duration, Instant};

use serde::Serialize;

use super::source::{self, Layout, Memory, SourceProof, word};
use super::types::{AvatarDescription, AvatarRig};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ModelState {
    status: &'static str,
    observed_character_generation: u64,
    current_asset_ids: Vec<u64>,
    assets_match: Option<bool>,
    scales_match: Option<bool>,
    body_colors_match: Option<bool>,
    initial_fields_available: bool,
    initial_fields_match: Option<bool>,
    body_color_parts: usize,
    rig_matches: Option<bool>,
    head_vertices: Option<u32>,
    head_skinned: Option<bool>,
    character_child_lists: u64,
    description_child_lists: u64,
    sample_age_ms: u64,
    error: Option<String>,
    full_avatar_verified: bool,
    #[serde(skip)]
    updated: Instant,
}

#[derive(Default)]
struct Fields(BTreeMap<usize, Vec<u8>>);

struct Capture<'a> {
    memory: &'a mut dyn Memory,
    fields: &'a mut Fields,
}

impl Memory for Capture<'_> {
    fn read(&mut self, address: usize, size: usize) -> Result<Vec<u8>, String> {

        let data = self.memory.read(address, size)?;
        if self.fields.0.get(&address).is_some_and(|expected| *expected != data) {
            return Err("Avatar model ownership changed during discovery".into());
        }
        self.fields.0.insert(address, data.clone());
        Ok(data)

    }
}

impl Fields {
    fn check(&self, memory: &mut dyn Memory) -> Result<bool, String> {

        for (&address, expected) in &self.0 {
            if memory.read(address, expected.len())? != *expected {
                return Ok(false);
            }
        }
        Ok(true)

    }

    fn owner(
        &mut self,
        memory: &mut dyn Memory,
        layout: &Layout,
        address: usize,
        parent: usize,
        kind: &str,
    ) -> Result<(), String> {

        let memory = &mut Capture { memory, fields: self };
        if layout.class(memory, address)?.1 != kind || word(memory, address + layout.parent)? != parent {
            return Err("Avatar model class or parent changed".into());
        }
        Ok(())

    }

    fn member(&mut self, memory: &mut dyn Memory, slot: usize, expected: usize) -> Result<(), String> {

        if word(&mut Capture { memory, fields: self }, slot)? != expected {
            return Err("Avatar model child membership changed".into());
        }
        Ok(())

    }

    fn children(
        &mut self,
        memory: &mut dyn Memory,
        layout: &Layout,
        address: usize,
        count: &mut u64,
    ) -> Result<Vec<(usize, usize)>, String> {

        *count = count.saturating_add(1);
        let listing = word(&mut Capture { memory, fields: self }, address + layout.children)?;
        if listing == 0 {
            return Ok(Vec::new());
        }
        let header = Capture { memory, fields: self }.read(listing, 16)?;
        let start = usize::try_from(u64::from_le_bytes(header[..8].try_into().unwrap()))
            .map_err(|_| "Avatar child start is invalid")?;
        let end = usize::try_from(u64::from_le_bytes(header[8..].try_into().unwrap()))
            .map_err(|_| "Avatar child end is invalid")?;
        if end < start || end - start > 256 * 16 || (end - start) % 16 != 0 {
            return Err("Avatar model child list exceeds its bound".into());
        }
        let data = if end > start {
            memory.read(start, end - start)?
        } else {
            Vec::new()
        };
        let mut seen = BTreeSet::new();
        let mut children = Vec::new();
        for (index, value) in data.chunks_exact(16).enumerate() {

            let child = usize::try_from(u64::from_le_bytes(value[..8].try_into().unwrap()))
                .map_err(|_| "Avatar child address is invalid")?;
            if !(0x10000..0x800000000000).contains(&child) || !seen.insert(child) {
                return Err("Avatar model has duplicate or invalid children".into());
            }
            children.push((child, start + index * 16));

        }
        if memory.read(listing, 16)? != header {
            return Err("Avatar model child list changed during discovery".into());
        }
        Ok(children)

    }
}

struct ModelLayout {
    common: Layout,
    character: usize,
    name_container: usize,
    name: usize,
    rig: usize,
    color: usize,
    vertices: usize,
    skinned: usize,
    scalar_assets: Vec<usize>,
    scales: Vec<usize>,
    body_asset: usize,
    accessory_asset: usize,
}

impl ModelLayout {
    fn load() -> Result<Self, String> {

        let value = source::layout()?;
        let field = |group, name| source::offset(&value, group, name);
        let scalar_assets = [
            "Face",
            "GraphicTShirt",
            "MoodAnimation",
            "Pants",
            "Shirt",
            "ClimbAnimation",
            "FallAnimation",
            "IdleAnimation",
            "JumpAnimation",
            "RunAnimation",
            "SwimAnimation",
            "WalkAnimation",
        ]
        .into_iter()
        .map(|name| field("HumanoidDescription", name))
        .collect::<Result<_, _>>()?;
        let scales = [
            "HeightScale",
            "WidthScale",
            "HeadScale",
            "DepthScale",
            "ProportionScale",
            "BodyTypeScale",
        ]
        .into_iter()
        .map(|name| field("HumanoidDescription", name))
        .collect::<Result<_, _>>()?;
        Ok(Self {
            common: Layout::from(&value)?,
            character: field("Player", "ModelInstance")?,
            name_container: field("Instance", "NameContainer")?,
            name: field("Instance", "Name")?,
            rig: field("Humanoid", "RigType")?,
            color: field("BasePart", "Color3")?,
            vertices: field("MeshPart", "VertexCount")?,
            skinned: field("MeshPart", "HasSkinnedMesh")?,
            scalar_assets,
            scales,
            body_asset: field("BodyPartDescription", "AssetId")?,
            accessory_asset: field("AccessoryDescription", "AssetId")?,
        })

    }
}

struct Root {
    fields: Fields,
    humanoid: Option<usize>,
    colors: BTreeMap<String, (usize, [u8; 3])>,
    head: Option<usize>,
    error: Option<String>,
}

struct Description {
    fields: Fields,
    address: Option<usize>,
    asset_fields: Vec<usize>,
    error: Option<String>,
}

#[derive(Clone, PartialEq)]
struct Values {
    assets: BTreeSet<u64>,
    scalar_assets: Vec<u64>,
    duplicate_assets: bool,
    scales: Vec<f32>,
    colors_match: bool,
    colors: Vec<[u8; 3]>,
    rig: u32,
    vertices: Option<u32>,
    skinned: Option<bool>,
}

pub(super) struct ModelProbe {
    layout: ModelLayout,
    expected: BTreeSet<u64>,
    scalar_expected: Vec<u64>,
    scales: [f64; 6],
    colors: BTreeMap<String, [u8; 3]>,
    character: usize,
    root: Option<Root>,
    description: Option<Description>,
    initial: Option<Values>,
    latest: Option<Values>,
    state: ModelState,
    retry_at: Instant,
    retries: u32,
}

impl ModelProbe {
    pub(super) fn new(description: &AvatarDescription) -> Result<Self, String> {

        super::appearance::check_description(description).map_err(|error| error.to_string())?;
        if description.player_avatar_type != AvatarRig::R15 {
            return Err("Native avatar description observation requires an R15 target".into());
        }
        let colors = &description.body_color3s;
        let mut parts = BTreeMap::new();
        for (names, color) in [
            (&["Head"][..], &colors.head_color3),
            (&["UpperTorso", "LowerTorso"][..], &colors.torso_color3),
            (&["RightUpperArm", "RightLowerArm", "RightHand"][..], &colors.right_arm_color3),
            (&["LeftUpperArm", "LeftLowerArm", "LeftHand"][..], &colors.left_arm_color3),
            (&["RightUpperLeg", "RightLowerLeg", "RightFoot"][..], &colors.right_leg_color3),
            (&["LeftUpperLeg", "LeftLowerLeg", "LeftFoot"][..], &colors.left_leg_color3),
        ] {

            let rgb = (0..3)
                .map(|index| u8::from_str_radix(&color[index * 2..index * 2 + 2], 16))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "Avatar target color is invalid")?;
            for name in names {
                parts.insert((*name).to_string(), [rgb[0], rgb[1], rgb[2]]);
            }

        }
        let scales = &description.scales;
        let scalar_expected = [18, 2, 78, 12, 11, 48, 50, 51, 52, 53, 54, 55]
            .into_iter()
            .map(|kind| description.assets.iter().find(|asset| asset.asset_type.id == kind).map_or(0, |asset| asset.id))
            .collect();
        Ok(Self {
            layout: ModelLayout::load()?,
            expected: description.assets.iter().map(|asset| asset.id).collect(),
            scalar_expected,
            scales: [
                scales.height,
                scales.width,
                scales.head,
                scales.depth,
                scales.proportion,
                scales.body_type,
            ],
            colors: parts,
            character: 0,
            root: None,
            description: None,
            initial: None,
            latest: None,
            state: ModelState {
                status: "waiting_character",
                observed_character_generation: 0,
                current_asset_ids: Vec::new(),
                assets_match: None,
                scales_match: None,
                body_colors_match: None,
                initial_fields_available: false,
                initial_fields_match: None,
                body_color_parts: 0,
                rig_matches: None,
                head_vertices: None,
                head_skinned: None,
                character_child_lists: 0,
                description_child_lists: 0,
                sample_age_ms: 0,
                error: None,
                full_avatar_verified: false,
                updated: Instant::now(),
            },
            retry_at: Instant::now(),
            retries: 0,
        })

    }

    pub(super) fn state(&self) -> ModelState {

        self.state.current()

    }

    pub(super) fn poll(&mut self, child: &Child, source: &SourceProof) -> Result<ModelState, String> {

        source.read(child, |memory, player, model| self.observe(memory, player, model))

    }

    pub(super) fn capture_initial(&mut self) -> bool {

        if self.initial.is_none()
            && let Some(values) = self.latest.as_ref()
            && values.rig == 1
            && !values.duplicate_assets
            && values.colors.len() == 15
        {

            self.initial = Some(values.clone());
            self.state.initial_fields_available = true;
            self.state.initial_fields_match = Some(true);

        }
        self.initial.is_some()

    }

    fn observe(&mut self, memory: &mut dyn Memory, player: usize, model: usize) -> ModelState {

        if let Err(error) = self.sample(memory, player, model) {

            self.root = None;
            self.description = None;
            self.waiting("waiting_model");
            self.state.error = Some(error);
            self.retries = self.retries.saturating_add(1);
            self.retry_at = Instant::now() + Duration::from_millis(250u64 << self.retries.min(5));

        }
        self.state()

    }

    fn waiting(&mut self, status: &'static str) {

        self.state.status = status;
        self.state.current_asset_ids.clear();
        self.state.assets_match = None;
        self.state.scales_match = None;
        self.state.body_colors_match = None;
        self.state.initial_fields_match = None;
        self.latest = None;
        self.state.body_color_parts = 0;
        self.state.rig_matches = None;
        self.state.head_vertices = None;
        self.state.head_skinned = None;
        self.state.updated = Instant::now();
        self.state.error = None;

    }

    fn discover_root(&mut self, memory: &mut dyn Memory, player: usize, model: usize) -> Result<Root, String> {

        let layout = &self.layout.common;
        let mut fields = Fields::default();
        fields.member(memory, player + self.layout.character, self.character)?;
        let parent = word(memory, self.character + layout.parent)?;
        fields.owner(memory, layout, self.character, parent, "Model")?;
        let parent_kind = layout.class(memory, parent)?.1;
        let workspace = if parent_kind == "Folder" {

            let workspace = word(memory, parent + layout.parent)?;
            fields.owner(memory, layout, parent, workspace, "Folder")?;
            workspace

        } else {
            parent
        };
        fields.owner(memory, layout, workspace, model, "Workspace")?;
        let mut root = Root {
            fields,
            humanoid: None,
            colors: BTreeMap::new(),
            head: None,
            error: None,
        };
        let mut names = BTreeSet::new();
        let mut members = Vec::new();
        for (address, slot) in
            root.fields.children(memory, layout, self.character, &mut self.state.character_child_lists)?
        {

            members.push((slot, address));
            let kind = layout.class(&mut Capture { memory, fields: &mut root.fields }, address)?.1;
            if !kind.is_empty() {
                root.fields.owner(memory, layout, address, self.character, &kind)?;
            } else {
                word(&mut Capture { memory, fields: &mut root.fields }, address + layout.parent)?;
            }
            if kind == "Humanoid" {

                if root.humanoid.is_some() {
                    root.error = Some("Avatar Humanoid is ambiguous".into());
                } else {
                    root.humanoid = Some(address);
                }
                root.fields.member(memory, slot, address)?;

            } else if matches!(kind.as_str(), "Part" | "MeshPart") {

                let captured = &mut Capture { memory, fields: &mut root.fields };
                let container = word(captured, address + self.layout.name_container)?;
                if container == 0 {
                    continue;
                }
                let name = source::text(captured, container + self.layout.name)?;
                let Some(color) = self.colors.get(&name) else { continue };
                if !names.insert(name.clone()) {

                    root.error = Some("Avatar body part name is ambiguous".into());
                    continue;

                }
                root.fields.member(memory, slot, address)?;
                root.colors.insert(name.clone(), (address + self.layout.color, *color));
                if name == "Head" && kind == "MeshPart" {
                    root.head = Some(address);
                }

            }

        }
        if root.humanoid.is_none() || root.colors.len() != 15 {
            for (slot, address) in members {
                root.fields.member(memory, slot, address)?;
            }
        }
        Ok(root)

    }

    fn discover_description(&mut self, memory: &mut dyn Memory, humanoid: usize) -> Result<Description, String> {

        let layout = &self.layout.common;
        let mut result = Description {
            fields: Fields::default(),
            address: None,
            asset_fields: Vec::new(),
            error: None,
        };
        let mut members = Vec::new();
        for (address, slot) in
            result.fields.children(memory, layout, humanoid, &mut self.state.description_child_lists)?
        {

            members.push((slot, address));
            let kind = layout.class(&mut Capture { memory, fields: &mut result.fields }, address)?.1;
            if !kind.is_empty() {
                result.fields.owner(memory, layout, address, humanoid, &kind)?;
            } else {
                word(&mut Capture { memory, fields: &mut result.fields }, address + layout.parent)?;
            }
            if kind == "HumanoidDescription" {

                if result.address.is_some() {
                    result.error = Some("Avatar native description is ambiguous".into());
                } else {
                    result.address = Some(address);
                }
                result.fields.member(memory, slot, address)?;

            }

        }
        if result.address.is_none() {
            for (slot, address) in members {
                result.fields.member(memory, slot, address)?;
            }
        }
        if let Some(description) = result.address {
            for (address, slot) in
                result.fields.children(memory, layout, description, &mut self.state.description_child_lists)?
            {

                let kind = layout.class(&mut Capture { memory, fields: &mut result.fields }, address)?.1;
                result.fields.member(memory, slot, address)?;
                if !kind.is_empty() {
                    result.fields.owner(memory, layout, address, description, &kind)?;
                } else {
                    word(&mut Capture { memory, fields: &mut result.fields }, address + layout.parent)?;
                }
                let offset = match kind.as_str() {

                    "BodyPartDescription" => self.layout.body_asset,
                    "AccessoryDescription" => self.layout.accessory_asset,
                    _ => {

                        result.error = Some("Avatar description child layout is incomplete or unsupported".into());
                        continue;

                    },

                };
                result.asset_fields.push(address + offset);

            }
        }
        Ok(result)

    }

    fn values(&self, memory: &mut dyn Memory, root: &Root, description: &Description) -> Result<Values, String> {

        let address = description.address.ok_or("Avatar native description is unavailable")?;
        let mut assets = BTreeSet::new();
        let mut scalar_assets = Vec::new();
        let mut duplicate_assets = false;
        for field in self
            .layout
            .scalar_assets
            .iter()
            .map(|offset| address + offset)
            .chain(description.asset_fields.iter().copied())
        {

            let value = word(memory, field)? as u64;
            if value > 9_007_199_254_740_991 {
                return Err("Avatar native asset identity is invalid".into());
            }
            if scalar_assets.len() < self.layout.scalar_assets.len() {
                scalar_assets.push(value);
            }
            if value != 0 {
                duplicate_assets |= !assets.insert(value);
            }

        }
        let scales = self
            .layout
            .scales
            .iter()
            .map(|offset| {

                let value = f32::from_le_bytes(
                    memory.read(address + offset, 4)?.try_into().map_err(|_| "Avatar scale read is invalid")?,
                );
                if !value.is_finite() {
                    return Err("Avatar native scale is not finite".into());
                }
                Ok(value)

            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut colors_match = root.colors.len() == 15;
        let mut colors = Vec::with_capacity(root.colors.len());
        for (field, expected) in root.colors.values() {

            let actual: [u8; 3] = memory.read(*field, 3)?.try_into().map_err(|_| "Avatar color read is invalid")?;
            colors_match &= actual == *expected;
            colors.push(actual);

        }
        let rig = u32::from_le_bytes(memory.read(root.humanoid.unwrap() + self.layout.rig, 4)?.try_into().unwrap());
        let vertices = root
            .head
            .map(|head| memory.read(head + self.layout.vertices, 4)
                .map(|value| u32::from_le_bytes(value.try_into().unwrap())))
            .transpose()?;
        let skinned = root
            .head
            .map(|head| memory.read(head + self.layout.skinned, 1).and_then(|value| match value[0] {

                0 => Ok(false), 1 => Ok(true), _ => Err("Avatar native mesh flag is invalid".into()),

            }))
            .transpose()?;
        Ok(Values {
            assets,
            scalar_assets,
            duplicate_assets,
            scales,
            colors_match,
            colors,
            rig,
            vertices,
            skinned,
        })

    }

    fn sample(&mut self, memory: &mut dyn Memory, player: usize, model: usize) -> Result<(), String> {

        let character = word(memory, player + self.layout.character)?;
        if self.character != character {

            self.character = character;
            self.root = None;
            self.description = None;
            self.retry_at = Instant::now();
            self.retries = 0;
            if character != 0 {
                self.state.observed_character_generation = self.state.observed_character_generation.saturating_add(1);
            }

        }
        if character == 0 {

            self.waiting("waiting_character");
            return Ok(());

        }
        if Instant::now() < self.retry_at {
            return Ok(());
        }
        if let Some(root) = self.root.as_ref()
            && !root.fields.check(memory)?
        {

            self.root = None;
            self.description = None;

        }
        if self.root.is_none() {
            self.root = Some(self.discover_root(memory, player, model)?);
        }
        if let Some(error) = self.root.as_ref().unwrap().error.clone() {

            self.waiting("unsupported_rig");
            self.state.error = Some(error);
            return Ok(());

        }
        let Some(humanoid) = self.root.as_ref().unwrap().humanoid else {

            self.waiting("waiting_humanoid");
            return Ok(());

        };
        if let Some(description) = self.description.as_ref()
            && !description.fields.check(memory)?
        {
            self.description = None;
        }
        if self.description.is_none() {
            self.description = Some(self.discover_description(memory, humanoid)?);
        }
        if self.description.as_ref().unwrap().address.is_none() {

            self.waiting("waiting_description");
            return Ok(());

        }
        if let Some(error) = self.description.as_ref().unwrap().error.clone() {

            self.waiting("waiting_description");
            self.state.error = Some(error);
            return Ok(());

        }
        let root = self.root.as_ref().unwrap();
        let description = self.description.as_ref().unwrap();
        let first = self.values(memory, root, description)?;
        let second = self.values(memory, root, description)?;
        if first != second || !root.fields.check(memory)? || !description.fields.check(memory)? {
            return Err("Avatar native description changed during sampling".into());
        }
        let assets_match =
            first.assets == self.expected && first.scalar_assets == self.scalar_expected && !first.duplicate_assets;
        let scales_match = first
            .scales
            .iter()
            .zip(self.scales)
            .all(|(actual, expected)| (f64::from(*actual) - expected).abs() < 0.000001);
        let rig_matches = first.rig == 1;
        self.state.status = if assets_match && scales_match && first.colors_match && rig_matches {
            "target_description"
        } else {
            "other_description"
        };
        self.state.initial_fields_match = self.initial.as_ref().map(|initial| {
            first.assets == initial.assets
                && first.scalar_assets == initial.scalar_assets
                && first.scales == initial.scales
                && first.colors == initial.colors
                && first.rig == initial.rig
                && !first.duplicate_assets
        });
        self.state.current_asset_ids = first.assets.iter().copied().collect();
        self.state.assets_match = Some(assets_match);
        self.state.scales_match = Some(scales_match);
        self.state.body_colors_match = Some(first.colors_match);
        self.state.body_color_parts = root.colors.len();
        self.state.rig_matches = Some(rig_matches);
        self.state.head_vertices = first.vertices;
        self.state.head_skinned = first.skinned;
        self.state.updated = Instant::now();
        self.state.error = None;
        self.latest = Some(first);
        self.retries = 0;
        Ok(())

    }
}

impl ModelState {
    pub(super) fn current(&self) -> Self {

        let mut state = self.clone();
        state.sample_age_ms = u64::try_from(self.updated.elapsed().as_millis()).unwrap_or(u64::MAX);
        state

    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/avatar/model.rs"]
mod tests;
