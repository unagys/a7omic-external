use std::sync::Arc;

use bytemuck::{Pod, Zeroable};

use super::shared_math::{Mat4, Vec2, Vec3};

#[derive(Clone, Debug)]
pub struct AvatarImage {
    pub key: u64,
    pub width: u32,
    pub height: u32,
    pub pixels: Arc<[u8]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct MeshVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub joints: [u32; 4],
    pub weights: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct SkinnedMesh {
    pub vertices: Arc<[MeshVertex]>,
    pub indices: Arc<[u32]>,
    pub bones: Arc<[Mat4]>,
    pub model: Mat4,
    pub occluded_color: [u8; 4],
    pub style: ExactMeshStyle,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ExactMeshStyle {
    #[default]
    OccludedFill,
    Silhouette,
    Outline,
    SilhouetteGlow,
}

#[derive(Clone, Debug)]
pub struct DepthMesh {
    pub vertices: Arc<[Vec3]>,
    pub indices: Arc<[u32]>,
    pub model: Mat4,
}

#[derive(Clone, Debug)]
pub(crate) struct WorldGeometry {
    pub meshes: Arc<[DepthMesh]>,
    pub observed_at: std::time::Instant,
}

#[derive(Clone, Debug)]
pub struct ExactScene {
    pub view_projection: Mat4,
    pub depth_meshes: Arc<[DepthMesh]>,
    pub avatars: Arc<[SkinnedMesh]>,
}

#[derive(Clone, Copy, Debug)]
pub struct WorldMeshInstance {
    pub model: Mat4,
    pub fill_color: [u8; 4],
    pub outline_color: [u8; 4],
}

#[derive(Clone, Debug)]
pub struct WorldMeshBatch {
    pub key: u64,
    pub vertices: Arc<[MeshVertex]>,
    pub indices: Arc<[u32]>,
    pub instances: Arc<[WorldMeshInstance]>,
}

#[derive(Clone, Debug)]
pub struct WorldScene {
    pub generation: u64,
    pub view_projection: Mat4,
    pub depth_meshes: Arc<[DepthMesh]>,
    pub batches: Arc<[WorldMeshBatch]>,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq)]
pub enum TextFont {
    Inter,
    InterMedium,
    Monospace,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextSegment {
    pub text: String,
    pub color: [u8; 4],
}

#[derive(Clone, Debug)]
pub enum DrawCommand {
    TextLine {
        position: Vec2,
        segments: Vec<TextSegment>,
        size: f32,
        font: TextFont,
        centered: bool,
        outline: bool,
    },
    Line {
        start: Vec2,
        end: Vec2,
        color: [u8; 4],
        thickness: f32,
    },
    Rect {
        min: Vec2,
        max: Vec2,
        color: [u8; 4],
        thickness: f32,
    },
    FilledRoundedRect {
        min: Vec2,
        max: Vec2,
        radius: f32,
        color: [u8; 4],
    },
    FilledMesh {
        points: Vec<Vec2>,
        indices: Arc<[u32]>,
        color: [u8; 4],
    },
    AvatarCircle {
        center: Vec2,
        radius: f32,
        alpha: u8,
        image: Option<AvatarImage>,
        fallback_color: [u8; 4],
    },
    TextureRect {
        min: Vec2,
        max: Vec2,
        alpha: u8,
        radius: f32,
        image: AvatarImage,
    },
    Circle {
        center: Vec2,
        radius: f32,
        color: [u8; 4],
        thickness: f32,
    },
    FilledCircle {
        center: Vec2,
        radius: f32,
        color: [u8; 4],
    },
    Polygon {
        points: Vec<Vec2>,
        color: [u8; 4],
        filled: bool,
        thickness: f32,
    },
}

#[derive(Clone, Debug, Default)]
pub struct RenderFrame {
    pub width: u32,
    pub height: u32,
    pub commands: Vec<DrawCommand>,
    pub exact_scene: Option<ExactScene>,
    pub world_scene: Option<WorldScene>,
}
