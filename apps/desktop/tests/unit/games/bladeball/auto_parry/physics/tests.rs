use std::fs::{self, File};
use std::io::{BufRead, BufReader};

use serde_json::Value;

use super::super::timing::{self, TimingContext};
use super::*;

pub(super) fn point(x: f32) -> Vec3 {

    Vec3 { x, y: 0.0, z: 0.0 }

}

pub(super) fn identity() -> Mat3 {

    Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] }

}

pub(super) fn json_vec(value: &Value) -> Option<Vec3> {

    Some(Vec3 {
        x: value.get("x")?.as_f64()? as f32,
        y: value.get("y")?.as_f64()? as f32,
        z: value.get("z")?.as_f64()? as f32,
    })
    .filter(|value| valid_vec(*value))

}

#[path = "tests/motion.rs"]
mod motion;
#[path = "tests/replication.rs"]
mod replication;
