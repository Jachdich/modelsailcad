use std::{
    f32::consts::PI,
    hash::{DefaultHasher, Hash, Hasher},
};

use eframe::egui::{
    self, Color32, FontId, Painter, Pos2, SidePanel, Stroke, TextureOptions, Ui, Vec2,
};

fn main() -> eframe::Result {
    env_logger::init(); // Log to stderr (if you run with `RUST_LOG=debug`).
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default(),
        ..Default::default()
    };
    eframe::run_native(
        "ModelSailCad",
        options,
        Box::new(|cc| {
            // This gives us image support:
            egui_extras::install_image_loaders(&cc.egui_ctx);

            Ok(Box::<MyApp>::default())
        }),
    )
}

use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
struct PosImage {
    path: String,
    origin: (f32, f32),
    scale: f32,
    aspect: f32,
}

impl PosImage {
    fn get_max(&self) -> (f32, f32) {
        (
            self.origin.0 + self.scale,
            self.origin.1 + self.aspect * self.scale,
        )
    }

    fn size(&self) -> Vec2 {
        Vec2::new(1.0, self.aspect) * self.scale
    }
}

#[derive(Copy, Clone, Deserialize, Serialize)]
enum Side {
    Left,
    Right,
}

impl Side {
    fn to_sign(&self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}

#[derive(Deserialize, Serialize)]
struct Station {
    points: Vec<(f32, f32)>,
    side: Side,
}

impl Station {
    fn new(points: Vec<(f32, f32)>, side: Side) -> Self {
        Self { points, side }
    }
}

#[derive(Deserialize, Serialize)]
struct Boat {
    stations: Vec<Station>,
    total_len: f32,
    images: Vec<PosImage>,
}

impl Boat {
    fn station_spacing(&self) -> f32 {
        self.total_len / self.stations.len() as f32
    }
}

struct MyApp {
    boat: Boat,
    sel_point: Option<DragPoint>,
    yaw: f32,
    pitch: f32,
    cam1: Cam,
    cam2: Cam,
    wireframe: bool,
    next_click_action: Action,
    last_hash: u64,
}

enum Action {
    None,
    NewFrame,
    RemoveFrame,
    NewPoint,
    RemovePoint,
}

fn load_boat(fname: &str) -> Result<Boat, Box<dyn std::error::Error>> {
    let contents = std::fs::read_to_string(fname)?;
    Ok(serde_lexpr::from_str(&contents)?)
}

impl Default for MyApp {
    fn default() -> Self {
        let boat = match load_boat("boat.s") {
            Ok(boat) => boat,
            Err(_) => Boat {
                stations: vec![
                    Station::new(
                        vec![
                            (0.0, 0.0),
                            (0.0, 100.0),
                            (0.0, 200.0),
                            (0.0, 300.0),
                            (0.0, 400.0),
                        ],
                        Side::Right,
                    ),
                    Station::new(
                        vec![
                            (100.0, 100.0),
                            (100.0, 100.0),
                            (100.0, 200.0),
                            (100.0, 300.0),
                            (100.0, 400.0),
                        ],
                        Side::Left,
                    ),
                ],
                total_len: 250.0,
                images: Vec::new(),
            },
        };
        Self {
            yaw: PI / 3.0,
            pitch: PI / 5.0,

            sel_point: None,
            boat,
            cam1: Cam {
                translate: Vec2::new(0.0, 0.0),
                zoom: 2.0,
            },
            cam2: Cam {
                translate: Vec2::new(0.0, 0.0),
                zoom: 2.0,
            },
            wireframe: true,
            next_click_action: Action::None,
            last_hash: 0,
        }
    }
}

enum Shape {
    Line((Pos2, Pos2)),
    ThinLine((Pos2, Pos2)),
    Point(Pos2),
    Text(String, Pos2),
}

fn draw_line_point(pos: (Pos2, Pos2), painter: &Painter, cam: &Cam) {
    draw_line(pos, painter, cam);
    draw_point(pos.0, painter, cam);
    draw_point(pos.1, painter, cam);
}

fn draw_line(pos: (Pos2, Pos2), painter: &Painter, cam: &Cam) {
    painter.line_segment(
        [
            pos.0 * cam.zoom + cam.translate,
            pos.1 * cam.zoom + cam.translate,
        ],
        Stroke::new(2.0, Color32::from_rgb(217, 207, 138)),
    );
}

fn draw_line_thin(pos: (Pos2, Pos2), painter: &Painter, cam: &Cam) {
    painter.line_segment(
        [
            pos.0 * cam.zoom + cam.translate,
            pos.1 * cam.zoom + cam.translate,
        ],
        Stroke::new(1.0, Color32::from_rgb(142, 184, 200)),
    );
}

fn draw_point(pos: Pos2, painter: &Painter, cam: &Cam) {
    painter.circle(
        pos * cam.zoom + cam.translate,
        3.0,
        Color32::from_rgb(217, 207, 138),
        Stroke::NONE,
    );
}

fn line(pos: (Pos2, Pos2), shapes: &mut Vec<Shape>) {
    shapes.push(Shape::Line(pos));
}

fn line_thin(pos: (Pos2, Pos2), shapes: &mut Vec<Shape>) {
    shapes.push(Shape::ThinLine(pos));
}

fn point(pos: Pos2, shapes: &mut Vec<Shape>) {
    shapes.push(Shape::Point(pos));
}

fn line_point(pos: (Pos2, Pos2), shapes: &mut Vec<Shape>) {
    line(pos, shapes);
    point(pos.0, shapes);
    point(pos.1, shapes);
}

#[derive(Copy, Clone)]
struct DragPoint {
    pos: Pos2,
    transform: (Vec2, Vec2),
    original: (f32, f32),
    target: DragTarget,
}

#[derive(Copy, Clone)]
enum DragTarget {
    Station { station: usize, index: usize },
    ImageMin(usize),
    ImageMax(usize),
}

#[derive(Copy, Clone, Debug)]
struct Pos3 {
    x: f32,
    y: f32,
    z: f32,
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
    fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    fn cross(&self, other: Pos3) -> Pos3 {
        let a = self;
        let b = other;
        return Pos3::new(
            a.y * b.z - a.z * b.y,
            a.z * b.x - a.x * b.z,
            a.x * b.y - a.y * b.x,
        );
    }

    fn to_norm(&self) -> Pos3 {
        *self * (1.0 / self.mag())
    }

    fn mag(&self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    fn dot(&self, other: Pos3) -> f32 {
        let a = self;
        let b = other;

        a.x * b.x + a.y * b.y + a.z * b.z
    }
}

fn project(point: Pos3) -> Pos2 {
    return Pos2::new(point.x, point.y);
}

fn cos(x: f32) -> f32 {
    x.cos()
}
fn sin(x: f32) -> f32 {
    x.sin()
}

fn rotate_x(coords: Pos3, rad: f32) -> Pos3 {
    let cosa = cos(rad);
    let sina = sin(rad);
    let y = coords.y * cosa - coords.z * sina;
    let z = coords.y * sina + coords.z * cosa;
    Pos3 { x: coords.x, y, z }
}

fn rotate_y(coords: Pos3, rad: f32) -> Pos3 {
    let cosa = cos(rad);
    let sina = sin(rad);
    let z = coords.z * cosa - coords.x * sina;
    let x = coords.z * sina + coords.x * cosa;
    Pos3 { x, y: coords.y, z }
}

fn interp_station(station: &Vec<(f32, f32)>, waterline: f32) -> Option<f32> {
    let p1 = station
        .iter()
        .map(|x| Pos2::new(x.0, x.1))
        .filter(|x| x.y < waterline as f32)
        .last()?;
    let p2 = station
        .iter()
        .map(|x| Pos2::new(x.0, x.1))
        .filter(|x| x.y >= waterline as f32)
        .next()?;
    let t = (waterline as f32 - p1.y) / (p2.y - p1.y);
    let y = p1.x + (p2.x - p1.x) * t;
    Some(y)
}

fn cardinal(p: [Pos3; 4], t: f32, s: f32) -> Pos3 {
    let ts = [1.0, t, t * t, t * t * t];
    #[rustfmt::skip]
    let form = [
        0.0 * ts[0] - s *   ts[1] + 2.0 * s *         ts[2] - s *         ts[3],
        1.0 * ts[0] + 0.0 * ts[1] + (s - 3.0) *       ts[2] + (2.0 - s) * ts[3],
        0.0 * ts[0] + s *   ts[1] + (3.0 - 2.0 * s) * ts[2] + (s - 2.0) * ts[3],
        0.0 * ts[0] + 0.0 * ts[1] - s *               ts[2] + s *         ts[3],
    ];

    // element-wise multiplication then sum
    p.iter()
        .zip(form.iter())
        .map(|(&a, &b)| a * b)
        .reduce(|acc, e| acc + e)
        .unwrap()
}

fn drive_cardinal(mut points: Vec<Pos3>, coarse: f32, fine: f32) -> Option<Pos3> {
    if points.len() < 4 {
        return None;
    }

    let dy = points[1] - points[0];
    let mirror_1 = points[0] - dy;
    let end = points.len() - 1;
    let dy = points[end - 1] - points[end];
    let mirror_2 = points[end] - dy;
    points.insert(0, mirror_1);
    points.push(mirror_2);

    // if first_point_idx > coarse {
    //     return None;
    // }
    let points = points
        .into_iter()
        // .skip_while(|p| p.y < coarse - 1.0)
        .skip((coarse) as usize)
        .take(4)
        .collect::<Vec<_>>();

    if points.len() < 4 {
        return None;
    }

    Some(cardinal(
        [points[0], points[1], points[2], points[3]],
        fine,
        0.5,
    ))
}

fn lerp(points: &[Pos3], coarse: f32, fine: f32) -> Pos3 {
    let p0 = points[coarse as usize];
    let p1 = points[coarse as usize + 1];
    return p0 + (p1 - p0) * fine;
}

#[derive(Copy, Clone, PartialEq)]
struct Cam {
    translate: Vec2,
    zoom: f32,
}

impl MyApp {
    fn interp(&self, t: f32, h: f32) -> Option<f32> {
        // let n = self.boat.stations.len();
        let coarse = t.floor(); // as usize;
        let fine = t.fract();
        let points = self
            .boat
            .stations
            .iter()
            .map(|s| interp_station(&s.points, h))
            .enumerate()
            .map(|(i, p)| Some(Pos3::new(p?, i as f32, 0.0)))
            .filter(|i| i.is_some())
            .map(|i| i.unwrap())
            .collect::<Vec<_>>();

        let first_y = points.first()?.y;
        if first_y > coarse {
            return None;
        }
        drive_cardinal(points, coarse - first_y, fine).map(|p| p.x)

        // let first_point_idx = points.iter().position(|p| p.is_some())?;
    }

    fn draw_images(&mut self, ui: &mut Ui, ctx: &egui::Context, cam: Cam) {
        for (i, image) in self.boat.images.iter_mut().enumerate() {
            let img_min = Vec2::from(image.origin);
            let img = egui::Image::new(format!("file://{}", image.path));

            // this is horrible
            if let Ok(a) = img.source(ctx).load(
                ctx,
                TextureOptions::LINEAR,
                egui::SizeHint::Scale(1.0.into()),
            ) {
                let size = a.size();
                if let Some(size) = size {
                    image.aspect = size.x / size.y;
                }
            }

            img.paint_at(
                ui,
                egui::Rect {
                    min: cam.translate.to_pos2() + img_min * cam.zoom,
                    max: cam.translate.to_pos2() + Vec2::from(image.get_max()) * cam.zoom,
                },
            );

            // drag_points.push(DragPoint {
            //     pos: self.translate.to_pos2() + img_min * scale,
            //     target: DragTarget::ImageMin(i),
            //     transform: (self.translate, Vec2::new(scale, scale)),
            //     original: img_min.into(),
            // });
            // drag_points.push(DragPoint {
            //     pos: self.translate.to_pos2() + Vec2::from(image.get_max()) * scale,
            //     target: DragTarget::ImageMax(i),
            //     transform: (self.translate, Vec2::new(scale, scale)),
            //     original: img_min.into(),
            // });
            draw_point(img_min.to_pos2(), ui.painter(), &cam);
            draw_point(img_min.to_pos2() + image.size(), ui.painter(), &cam);
        }
    }

    fn draw_ui_buttons(&mut self, ui: &mut Ui) {
        if ui.add(egui::Button::new("Add image")).clicked() {
            if let Some(path) = rfd::FileDialog::new().pick_file() {
                self.boat.images.push(PosImage {
                    path: path.display().to_string(),
                    origin: (0.0, 0.0),
                    scale: 100.0,
                    aspect: 10.0,
                });
            }
        }

        if ui.add(egui::Button::new("New frame after")).clicked() {
            self.next_click_action = Action::NewFrame;
        }
        if ui.add(egui::Button::new("Remove frame")).clicked() {
            self.next_click_action = Action::RemoveFrame;
        }
        if ui.add(egui::Button::new("New point after")).clicked() {
            self.next_click_action = Action::NewPoint;
        }
        if ui.add(egui::Button::new("Remove point")).clicked() {
            self.next_click_action = Action::RemovePoint;
        }

        ui.add(egui::DragValue::new(&mut self.boat.total_len));
    }
}

fn draw_text(pos: Pos2, text: &str, painter: &Painter, cam: &Cam) {
    painter.text(
        pos * cam.zoom + cam.translate,
        egui::Align2::CENTER_BOTTOM,
        text,
        FontId::proportional(15.0),
        Color32::from_rgb(217, 207, 138),
    );
}

impl eframe::App for MyApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // let a: Rgba = Color32::from_rgb(50, 90, 153).into();
        Color32::from_rgb(255, 0, 0).to_normalized_gamma_f32()
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(41, 84, 122)))
            .show(ctx, |ui| {
                self.draw_ui_buttons(ui);

                let mut drag_points: Vec<DragPoint> = Vec::new();

                let mut shapes: Vec<Shape> = Vec::new();

                let n_stations = self.boat.stations.len();
                let halfway = self.boat.total_len / 2.0;

                let origin_bodyplan = Vec2::new(150.0, 50.0);
                let origin = Vec2::new(150.0 + self.boat.total_len / 2.0, 50.0);

                let mut max_waterline = -100000.0;
                let mut min_waterline = 100000.0;

                for point in self.boat.stations.iter().flat_map(|s| &s.points) {
                    if point.1 < min_waterline {
                        min_waterline = point.1;
                    }
                    if point.1 > max_waterline {
                        max_waterline = point.1;
                    }
                }

                let n_waterlines = 10;
                let waterlines = (0..n_waterlines)
                    .map(|i| {
                        i as f32 * (max_waterline - min_waterline) / (n_waterlines as f32 - 0.99)
                            + min_waterline
                    })
                    .collect::<Vec<_>>();

                // draw waterlines on body plan
                for waterline in &waterlines {
                    let a = Pos2::new(origin_bodyplan.x, origin_bodyplan.y + waterline);
                    let b = Pos2::new(
                        origin_bodyplan.x + self.boat.total_len,
                        origin_bodyplan.y + waterline,
                    );
                    line_thin((a, b), &mut shapes);
                }

                // draw a line in the middle of the stations
                line_thin(
                    (
                        (origin - Vec2::new(0.0, 1000.0)).to_pos2(),
                        (origin + Vec2::new(0.0, 1000.0)).to_pos2(),
                    ),
                    &mut shapes,
                );

                let middle = n_stations / 2;
                for (i, station) in self.boat.stations.iter().enumerate() {
                    let side = station.side.to_sign();
                    let transform = |point: (f32, f32)| Pos2::new(point.0 * side, point.1) + origin;
                    shapes.push(Shape::Text(format!("{}", i), transform(station.points[0])));
                    for (j, (&point1, &point2)) in station
                        .points
                        .iter()
                        .zip(station.points.iter().skip(1))
                        .enumerate()
                    {
                        line_point((transform(point1), transform(point2)), &mut shapes);
                        drag_points.push(DragPoint {
                            pos: transform(point1),
                            target: DragTarget::Station {
                                station: i,
                                index: j,
                            },
                            transform: (origin, Vec2::new(side, 1.0)),
                            original: point2,
                        });
                        drag_points.push(DragPoint {
                            pos: transform(point2),
                            target: DragTarget::Station {
                                station: i,
                                index: j + 1,
                            },
                            transform: (origin, Vec2::new(side, 1.0)),
                            original: point2,
                        });
                    }
                }
                // shearline and keel
                for ((i, station0), (j, station1)) in self
                    .boat
                    .stations
                    .iter()
                    .enumerate()
                    .zip(self.boat.stations.iter().enumerate().skip(1))
                {
                    let y0_shear = station0.points[0].1;
                    let y1_shear = station1.points[0].1;
                    let y0_keel = station0.points.last().unwrap().1;
                    let y1_keel = station1.points.last().unwrap().1;
                    let x0 = i as f32 * self.boat.station_spacing();
                    let x1 = j as f32 * self.boat.station_spacing();
                    line_point(
                        (
                            Pos2::new(x0, y0_shear) + origin_bodyplan,
                            Pos2::new(x1, y1_shear) + origin_bodyplan,
                        ),
                        &mut shapes,
                    );
                    line_point(
                        (
                            Pos2::new(x0, y0_keel) + origin_bodyplan,
                            Pos2::new(x1, y1_keel) + origin_bodyplan,
                        ),
                        &mut shapes,
                    );
                }

                let origin = Vec2::new(150.0, 250.0);

                // for i in 0..self.boat.stations[0].len() - 1 {
                //     for ((j, station0), (k, station1)) in self
                //         .boat
                //         .stations
                //         .iter()
                //         .enumerate()
                //         .zip(self.boat.stations.iter().enumerate().skip(1))
                //     {
                //         let x0 = j as f32 * self.boat.station_spacing();
                //         let x1 = k as f32 * self.boat.station_spacing();
                //         let y0 = station0[i].x;
                //         let y1 = station1[i].x;
                //         for side in [-1.0, 1.0] {
                //             let point1 = Pos2::new(x0, y0 * side) * scale + origin;
                //             let point2 = Pos2::new(x1, y1 * side) * scale + origin;
                //             line_point((point1, point2), &mut shapes);
                //         }
                //     }
                // }

                for waterline in waterlines {
                    // draw a point at each station
                    for (i, station) in self.boat.stations.iter().enumerate() {
                        let x = i as f32 * self.boat.station_spacing();
                        let y = interp_station(&station.points, waterline);
                        if let Some(y) = y {
                            point(Pos2::new(x, y) + origin, &mut shapes);
                        }
                    }

                    // interpolate a spline between these points
                    let mut points = Vec::new();
                    let mut x = 0.0;
                    while x < (self.boat.stations.len() - 1) as f32 {
                        let y = self.interp(x, waterline);
                        if let Some(y) = y {
                            points.push(Pos2::new(x * self.boat.station_spacing(), y));
                        }
                        x += 0.1;
                    }

                    // draw a line between each two points
                    for (a, b) in points.iter().zip(points.iter().skip(1)) {
                        let point1 = *a + origin;
                        let point2 = *b + origin;
                        line((point1, point2), &mut shapes);
                    }
                }

                // 3D model, not triangulated
                let origin = Vec2::new(700.0, 200.0);
                // 3D model, triangulated
                let mut tris = Vec::new();
                if self.wireframe {
                    let mut lines = Vec::new();
                    for (i, s) in self.boat.stations.iter().enumerate() {
                        let z = self.boat.station_spacing() * i as f32 - self.boat.total_len / 2.0;
                        for (a, b) in s.points.iter().zip(s.points.iter().skip(1)) {
                            let a3d = Pos3 { x: a.0, y: a.1, z };
                            let b3d = Pos3 { x: b.0, y: b.1, z };
                            lines.push((a3d, b3d));
                        }
                    }

                    for ((j, station0), (k, station1)) in self
                        .boat
                        .stations
                        .iter()
                        .enumerate()
                        .zip(self.boat.stations.iter().enumerate().skip(1))
                    {
                        let z0 = self.boat.station_spacing() * j as f32 - halfway;
                        let z1 = self.boat.station_spacing() * k as f32 - halfway;

                        for (s0_point, s1_point) in
                            station0.points.iter().zip(station1.points.iter())
                        {
                            let a = Pos3 {
                                x: s0_point.0,
                                y: s0_point.1,
                                z: z0,
                            };
                            let b = Pos3 {
                                x: s1_point.0,
                                y: s1_point.1,
                                z: z1,
                            };
                            lines.push((a, b));
                        }
                    }

                    for (a, b) in lines {
                        let c = Pos3 {
                            x: -a.x,
                            y: a.y,
                            z: a.z,
                        };
                        let d = Pos3 {
                            x: -b.x,
                            y: b.y,
                            z: b.z,
                        };
                        let a = project(rotate_x(rotate_y(a, self.yaw), self.pitch)) + origin;
                        let b = project(rotate_x(rotate_y(b, self.yaw), self.pitch)) + origin;
                        let c = project(rotate_x(rotate_y(c, self.yaw), self.pitch)) + origin;
                        let d = project(rotate_x(rotate_y(d, self.yaw), self.pitch)) + origin;
                        line_point((a, b), &mut shapes);
                        line_point((c, d), &mut shapes);
                    }
                } else {
                    let total_len =
                        self.boat.station_spacing() * (self.boat.stations.len() - 1) as f32;
                    let mut z = 0.0;
                    let step = 1.0;
                    while z < total_len {
                        let z0 = z;
                        let z1 = z + step;

                        let t0 = z0 / self.boat.station_spacing();
                        let t1 = z1 / self.boat.station_spacing();
                        for j in 0..(self.boat.stations[0].points.len() - 1) {
                            let points: Vec<_> = self
                                .boat
                                .stations
                                .iter()
                                .enumerate()
                                .map(|(i, s)| {
                                    Pos3::new(
                                        s.points[j].0,
                                        s.points[j].1,
                                        i as f32 * self.boat.station_spacing(),
                                    )
                                })
                                .collect();
                            let points2: Vec<_> = self
                                .boat
                                .stations
                                .iter()
                                .enumerate()
                                .map(|(i, s)| {
                                    Pos3::new(
                                        s.points[j + 1].0,
                                        s.points[j + 1].1,
                                        i as f32 * self.boat.station_spacing(),
                                    )
                                })
                                .collect();

                            let points_no_y: Vec<_> =
                                points.iter().map(|p| Pos3::new(p.x, 0.0, p.z)).collect();
                            let points2_no_y: Vec<_> =
                                points2.iter().map(|p| Pos3::new(p.x, 0.0, p.z)).collect();
                            let a = drive_cardinal(points.clone(), t0.floor(), t0.fract());
                            let b = drive_cardinal(points, t1.floor(), t1.fract());
                            let c = drive_cardinal(points2.clone(), t0.floor(), t0.fract());
                            let d = drive_cardinal(points2, t1.floor(), t1.fract());

                            if a.is_none() || b.is_none() || c.is_none() || d.is_none() {
                                continue;
                            }

                            let mut a = a.unwrap() - Pos3::new(0.0, 0.0, halfway);
                            let mut b = b.unwrap() - Pos3::new(0.0, 0.0, halfway);
                            let mut c = c.unwrap() - Pos3::new(0.0, 0.0, halfway);
                            let mut d = d.unwrap() - Pos3::new(0.0, 0.0, halfway);

                            // a.y = lerp(&points, t0.floor(), t0.fract()).y;
                            // b.y = lerp(&points, t1.floor(), t1.fract()).y;
                            // c.y = lerp(&points2, t0.floor(), t0.fract()).y;
                            // d.y = lerp(&points2, t1.floor(), t1.fract()).y;

                            tris.push((a, b, c));
                            // tris.push((b, d, c));
                            let a = Pos3::new(-a.x, a.y, a.z);
                            let b = Pos3::new(-b.x, b.y, b.z);
                            let c = Pos3::new(-c.x, c.y, c.z);
                            let d = Pos3::new(-d.x, d.y, d.z);
                            tris.push((a, b, c));
                            // tris.push((b, d, c));
                        }
                        z += step;
                    }
                }
                let mut mesh = egui::Mesh::default();
                for (a, b, c) in tris {
                    // let norm = a.cross(c).to_norm();
                    let ab = b - a;
                    let ac = c - a;
                    let norm = ab.cross(ac).to_norm();
                    let a = rotate_x(rotate_y(a, self.yaw), self.pitch);
                    let b = rotate_x(rotate_y(b, self.yaw), self.pitch);
                    let c = rotate_x(rotate_y(c, self.yaw), self.pitch);
                    // if norm2.z > 0.0 {
                    let a = project(a) + origin;
                    let b = project(b) + origin;
                    let c = project(c) + origin;
                    line_point((a, b), &mut shapes);
                    // line_point((b, c), &mut shapes);
                    // line_point((c, a), &mut shapes);

                    let l = mesh.vertices.len() as u32;
                    let light = norm.dot(Pos3::new(0.0, -1.0, 0.0).to_norm());
                    let col = if light < 0.0 {
                        0
                    } else {
                        (light * 255.0) as u8
                    };
                    let r = col;
                    let g = col;
                    let bl = col;

                    // let r = (norm.x * 255.0) as u8;
                    // let g = (norm.y * 255.0) as u8;
                    // let bl = (norm.z * 255.0) as u8;

                    let colour = egui::Color32::from_rgb(r, g, bl);
                    mesh.colored_vertex(a, colour);
                    mesh.colored_vertex(b, colour);
                    mesh.colored_vertex(c, colour);
                    mesh.add_triangle(l + 0, l + 1, l + 2);
                    // painter.rect_filled(egui::Rect { min: Pos2::new()), max: () }, corner_radius, fill_color)
                    // }
                }

                egui::SidePanel::left("left")
                    .resizable(true)
                    .max_width(1920.0)
                    .min_width(1920.0 / 2.0)
                    .show_inside(ui, |ui| {
                        self.draw_images(ui, ctx, self.cam1);
                        let cam = &self.cam1;
                        for shape in &shapes {
                            match shape {
                                Shape::Point(pos) => draw_point(*pos, ui.painter(), cam),
                                Shape::Line(pos) => draw_line(*pos, ui.painter(), cam),
                                Shape::ThinLine(pos) => draw_line_thin(*pos, ui.painter(), cam),
                                Shape::Text(text, pos) => draw_text(*pos, text, ui.painter(), cam),
                            }
                        }
                    });
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    self.draw_images(ui, ctx, self.cam2);
                    let cam = &self.cam2;
                    for shape in &shapes {
                        match shape {
                            Shape::Point(pos) => draw_point(*pos, ui.painter(), cam),
                            Shape::Line(pos) => draw_line(*pos, ui.painter(), cam),
                            Shape::ThinLine(pos) => draw_line_thin(*pos, ui.painter(), cam),
                            Shape::Text(text, pos) => draw_text(*pos, text, ui.painter(), cam),
                        }
                    }
                    // ui.painter().add(egui::Shape::mesh(mesh));
                });
                ui.ctx().request_repaint();

                let serialised = serde_lexpr::to_string(&self.boat).unwrap();
                let mut hasher = DefaultHasher::new();
                serialised.hash(&mut hasher);
                let hash = hasher.finish();
                if hash != self.last_hash {
                    std::fs::write("boat.s", serialised).unwrap();
                    self.last_hash = hash;
                    println!("done");
                }

                ui.input(|input| {
                    if input.key_pressed(egui::Key::W) {
                        self.wireframe = !self.wireframe;
                    }
                    let mouse = input.pointer.latest_pos();
                    let p_rad = 4.0;
                    if input.pointer.button_pressed(egui::PointerButton::Primary) {
                        for p in &mut drag_points {
                            let pos = p.pos * self.cam1.zoom + self.cam1.translate;
                            let delta = (mouse.unwrap() - pos).length_sq();
                            if delta <= p_rad * p_rad {
                                match self.next_click_action {
                                    Action::None => (),
                                    Action::NewPoint => {
                                        if let DragTarget::Station { station: _, index } = p.target
                                        {
                                            for station in &mut self.boat.stations {
                                                let a = station.points[index];
                                                let b = station.points[index + 1];
                                                let new_point =
                                                    ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                                                station.points.insert(index + 1, new_point);
                                            }
                                            self.next_click_action = Action::None;
                                            continue;
                                        }
                                    }
                                    Action::RemovePoint => {
                                        if let DragTarget::Station { station: _, index } = p.target
                                        {
                                            for station in &mut self.boat.stations {
                                                station.points.remove(index);
                                            }
                                            self.next_click_action = Action::None;
                                            continue;
                                        }
                                    }
                                    Action::RemoveFrame => {
                                        if let DragTarget::Station { station, index: _ } = p.target
                                        {
                                            self.boat.stations.remove(station);
                                            self.next_click_action = Action::None;
                                            continue;
                                        }
                                    }
                                    Action::NewFrame => {
                                        if let DragTarget::Station { station, index: _ } = p.target
                                        {
                                            let new_station =
                                                if station == self.boat.stations.len() - 1 {
                                                    // last station: just offset it

                                                    self.boat.stations[station]
                                                        .points
                                                        .iter()
                                                        .map(|p| {
                                                            (
                                                                p.0 + 20.0
                                                                    * self.boat.stations[station]
                                                                        .side
                                                                        .to_sign(),
                                                                p.1,
                                                            )
                                                        })
                                                        .collect()
                                                } else {
                                                    // average of the middle two stations
                                                    self.boat.stations[station]
                                                        .points
                                                        .iter()
                                                        .zip(
                                                            self.boat.stations[station + 1]
                                                                .points
                                                                .iter(),
                                                        )
                                                        .map(|(a, b)| {
                                                            ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
                                                        })
                                                        .collect()
                                                };
                                            self.boat.stations.insert(
                                                station + 1,
                                                Station::new(
                                                    new_station,
                                                    self.boat.stations[station].side,
                                                ),
                                            );
                                            self.next_click_action = Action::None;
                                            continue;
                                        }
                                    }
                                }

                                p.original = match p.target {
                                    DragTarget::Station { station, index } => {
                                        self.boat.stations[station].points[index]
                                    }
                                    DragTarget::ImageMin(i) => self.boat.images[i].origin,
                                    DragTarget::ImageMax(i) => self.boat.images[i].get_max(),
                                };
                                self.sel_point = Some(*p);
                                break;
                            }
                        }
                    }
                    if input.pointer.button_released(egui::PointerButton::Primary) {
                        self.sel_point = None;
                    }

                    if let Some(mouse) = mouse {
                        if let Some(p) = self.sel_point {
                            let c = mouse - p.transform.0 * self.cam1.zoom - self.cam1.translate;
                            let un_transformed = (
                                c.x / (p.transform.1.x * self.cam1.zoom),
                                c.y / (p.transform.1.y * self.cam1.zoom),
                            );

                            let original = p.original;
                            match p.target {
                                DragTarget::Station { station, index } => {
                                    if input.modifiers.ctrl {
                                        let delta_x = un_transformed.0 - original.0;
                                        let delta_y = un_transformed.1 - original.1;
                                        if delta_x.abs() > delta_y.abs() {
                                            self.boat.stations[station].points[index].0 =
                                                un_transformed.0;
                                            self.boat.stations[station].points[index].1 =
                                                original.1;
                                        } else {
                                            self.boat.stations[station].points[index].0 =
                                                original.0;
                                            self.boat.stations[station].points[index].1 =
                                                un_transformed.1;
                                        }
                                    } else {
                                        self.boat.stations[station].points[index] = un_transformed;
                                    }
                                }
                                DragTarget::ImageMin(i) => {
                                    self.boat.images[i].origin = un_transformed;
                                }
                                DragTarget::ImageMax(i) => {
                                    self.boat.images[i].scale =
                                        un_transformed.0 - self.boat.images[i].origin.0;
                                }
                            }
                        } else {
                            let cam = if mouse.x < input.screen_rect().width() / 2.0 {
                                &mut self.cam1
                            } else {
                                &mut self.cam2
                            };
                            if input.pointer.button_down(egui::PointerButton::Primary) {
                                cam.translate += input.pointer.delta();
                            }
                            if input.pointer.button_down(egui::PointerButton::Secondary) {
                                self.yaw -= input.pointer.delta().x / 100.0;
                                self.pitch += input.pointer.delta().y / 100.0;
                            }
                            cam.translate -= mouse.to_vec2();
                            let delta = if input.raw_scroll_delta.y > 0.0 {
                                1.05
                            } else {
                                if input.raw_scroll_delta.y < 0.0 {
                                    1.0 / 1.05
                                } else {
                                    1.0
                                }
                            };
                            cam.zoom *= delta;
                            cam.translate *= delta;
                            cam.translate += mouse.to_vec2();
                        }
                    }
                });
            });
    }
}
