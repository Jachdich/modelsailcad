use eframe::egui::Pos2;

#[derive(Copy, Clone, Debug)]
pub struct Pos3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl std::ops::Mul<f32> for Pos3 {
    type Output = Pos3;
    fn mul(self, rhs: f32) -> Self::Output {
        Pos3::new(self.x * rhs, self.y * rhs, self.z * rhs)
    }
}
impl std::ops::Add for Pos3 {
    type Output = Pos3;
    fn add(self, rhs: Self) -> Self::Output {
        Pos3::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}
impl std::ops::Sub for Pos3 {
    type Output = Pos3;
    fn sub(self, rhs: Self) -> Self::Output {
        Pos3::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl Pos3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn cross(&self, other: Pos3) -> Pos3 {
        let a = self;
        let b = other;
        return Pos3::new(
            a.y * b.z - a.z * b.y,
            a.z * b.x - a.x * b.z,
            a.x * b.y - a.y * b.x,
        );
    }

    pub fn to_norm(&self) -> Pos3 {
        *self * (1.0 / self.mag())
    }

    pub fn mag(&self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn dot(&self, other: Pos3) -> f32 {
        let a = self;
        let b = other;

        a.x * b.x + a.y * b.y + a.z * b.z
    }
}

pub fn project(point: Pos3) -> Pos2 {
    return Pos2::new(point.x, point.y);
}
