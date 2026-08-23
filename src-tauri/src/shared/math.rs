use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Pod, Serialize, Zeroable)]
#[repr(C)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Pod, Serialize, Zeroable)]
#[repr(C)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Pod, Serialize, Zeroable)]
#[repr(C)]
pub struct Mat3 {
    pub data: [f32; 9],
}

impl Default for Mat3 {
    fn default() -> Self {
        Self { data: [0.0; 9] }
    }
}

#[derive(Clone, Copy, Debug, Pod, Zeroable)]
#[repr(C)]
pub struct Mat4 {
    pub data: [f32; 16],
}

impl Default for Mat4 {
    fn default() -> Self {
        Self { data: [0.0; 16] }
    }
}

impl Vec3 {
    pub fn distance(self, other: Self) -> f32 {
        let x = self.x - other.x;
        let y = self.y - other.y;
        let z = self.z - other.z;
        (x * x + y * y + z * z).sqrt()
    }
}

pub fn world_to_screen(world: Vec3, matrix: Mat4, width: f32, height: f32) -> Option<Vec2> {
    let x = world.x * matrix.data[0]
        + world.y * matrix.data[1]
        + world.z * matrix.data[2]
        + matrix.data[3];
    let y = world.x * matrix.data[4]
        + world.y * matrix.data[5]
        + world.z * matrix.data[6]
        + matrix.data[7];
    let w = world.x * matrix.data[12]
        + world.y * matrix.data[13]
        + world.z * matrix.data[14]
        + matrix.data[15];

    if w < 0.1 || width <= 0.0 || height <= 0.0 {
        return None;
    }

    let ndc_x = x / w;
    let ndc_y = y / w;

    Some(Vec2 {
        x: width * 0.5 * ndc_x + width * 0.5,
        y: -(height * 0.5 * ndc_y) + height * 0.5,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_identity_to_center() {
        let mut matrix = Mat4::default();
        matrix.data[0] = 1.0;
        matrix.data[5] = 1.0;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;

        let point = world_to_screen(Vec3::default(), matrix, 1920.0, 1080.0).unwrap();
        assert_eq!(point, Vec2 { x: 960.0, y: 540.0 });
    }

    #[test]
    fn rejects_points_behind_camera() {
        assert!(world_to_screen(Vec3::default(), Mat4::default(), 1920.0, 1080.0).is_none());
    }
}
