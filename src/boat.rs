use crate::PosImage;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub struct Station {
    pub points: Vec<(f32, f32)>,
    pub side: Side,
}

impl Station {
    pub fn new(points: Vec<(f32, f32)>, side: Side) -> Self {
        Self { points, side }
    }
}

#[derive(Deserialize, Serialize)]
pub struct Boat {
    pub stations: Vec<Station>,
    pub total_len: f32,
    pub images: Vec<PosImage>,
}

impl Boat {
    pub fn station_spacing(&self) -> f32 {
        self.total_len / self.stations.len() as f32
    }
}

pub fn load_boat(fname: &str) -> Result<Boat, Box<dyn std::error::Error>> {
    let contents = std::fs::read_to_string(fname)?;
    Ok(serde_lexpr::from_str(&contents)?)
}

#[derive(Copy, Clone, Deserialize, Serialize)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn to_sign(&self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}
