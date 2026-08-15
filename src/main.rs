mod boat;
mod pos3;
use crate::boat::*;
use crate::pos3::{Pos3, project};

use std::{
    f32::consts::PI,
    hash::{DefaultHasher, Hash, Hasher},
};

use eframe::egui::{self, Color32, FontId, Painter, Pos2, Stroke, TextureOptions, Ui, Vec2};

fn main() -> eframe::Result {
    env_logger::init(); // Log to stderr (if you run with `RUST_LOG=debug`).
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default(),
        renderer: eframe::Renderer::Glow,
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

struct MyApp {
    boat: Boat,
    last_hash: u64,
    panes: Vec<Pane>,
}

#[derive(Serialize, Deserialize)]
struct Pane {
    cam: Cam,
    window_pos: Vec2,
    window_size: Vec2,
    yaw: f32,
    pitch: f32,
    selected_view: usize,
}

impl Pane {
    fn draw_toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let views = ["Half Breadth", "Body Plan", "3D", "Profile View", "All"];
            egui::ComboBox::new("view", "").show_index(
                ui,
                &mut self.selected_view,
                views.len(),
                |i| views[i],
            );

            if ui.button("Reset view").clicked() {
                self.cam = Cam {
                    translate: Vec2::ZERO,
                    zoom: 1.0,
                };
            }
        });
    }
}

fn load_settings(fname: &str) -> Result<Vec<Pane>, Box<dyn std::error::Error>> {
    let contents = std::fs::read_to_string(fname)?;
    Ok(serde_lexpr::from_str(&contents)?)
}

impl Default for MyApp {
    fn default() -> Self {
        let panes = match load_settings("settings.s") {
            Ok(panes) => panes,
            Err(_) => vec![],
        };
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
            boat,
            last_hash: 0,
            panes,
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

fn interp(boat: &Boat, t: f32, h: f32) -> Option<f32> {
    // let n = self.boat.stations.len();
    let coarse = t.floor(); // as usize;
    let fine = t.fract();
    let points = boat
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

#[derive(Copy, Clone, PartialEq, Serialize, Deserialize)]
struct Cam {
    translate: Vec2,
    zoom: f32,
}

impl MyApp {
    fn draw_images(&mut self, ui: &mut Ui, cam: Cam) {
        for (i, image) in self.boat.images.iter_mut().enumerate() {
            let img_min = Vec2::from(image.origin);
            let img = egui::Image::new(format!("file://{}", image.path));

            // this is horrible
            if let Ok(a) = img.source(ui.ctx()).load(
                ui.ctx(),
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
        ui.horizontal(|ui| {
            if ui.button("Add pane").clicked() {
                self.panes.push(Pane {
                    cam: Cam {
                        translate: Vec2::ZERO,
                        zoom: 1.0,
                    },
                    window_pos: Vec2::ZERO,
                    window_size: Vec2::new(480.0, 480.0),
                    yaw: 0.0,
                    pitch: 0.0,
                    selected_view: 0,
                });
            }

            if ui.button("Add image").clicked() {
                if let Some(path) = rfd::FileDialog::new().pick_file() {
                    self.boat.images.push(PosImage {
                        path: path.display().to_string(),
                        origin: (0.0, 0.0),
                        scale: 100.0,
                        aspect: 10.0,
                    });
                }
            }

            ui.add(egui::DragValue::new(&mut self.boat.total_len));
        });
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

fn get_waterlines(boat: &Boat) -> Vec<f32> {
    let mut max_waterline = -100000.0;
    let mut min_waterline = 100000.0;

    for point in boat.stations.iter().flat_map(|s| &s.points) {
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
    waterlines
}

fn draw_waterlines_bodyplan(boat: &Boat, shapes: &mut Vec<Shape>) {
    let waterlines = get_waterlines(boat);
    for waterline in &waterlines {
        let a = Pos2::new(0.0, *waterline);
        let b = Pos2::new(boat.total_len, *waterline);
        line_thin((a, b), shapes);
    }
}

fn draw_waterlines_half_breadth(boat: &Boat, shapes: &mut Vec<Shape>) {
    let waterlines = get_waterlines(boat);

    for waterline in waterlines {
        // draw a point at each station
        for (i, station) in boat.stations.iter().enumerate() {
            let x = i as f32 * boat.station_spacing();
            let y = interp_station(&station.points, waterline);
            if let Some(y) = y {
                point(Pos2::new(x, y), shapes);
            }
        }

        // interpolate a spline between these points
        let mut points = Vec::new();
        let mut x = 0.0;
        while x < (boat.stations.len() - 1) as f32 {
            let y = interp(boat, x, waterline);
            if let Some(y) = y {
                points.push(Pos2::new(x * boat.station_spacing(), y));
            }
            x += 0.1;
        }

        // draw a line between each two points
        for (a, b) in points.iter().zip(points.iter().skip(1)) {
            let point1 = *a;
            let point2 = *b;
            line((point1, point2), shapes);
        }
    }
}

fn draw_bodyplan(boat: &Boat, shapes: &mut Vec<Shape>) {
    // draw a line in the middle of the stations
    line_thin(
        (
            (-Vec2::new(0.0, 100.0)).to_pos2(),
            (Vec2::new(0.0, 100.0)).to_pos2(),
        ),
        shapes,
    );
    draw_waterlines_bodyplan(boat, shapes);
    draw_stations_bodyplan(boat, shapes);
}

fn draw_stations_bodyplan(boat: &Boat, shapes: &mut Vec<Shape>) {
    for (i, station) in boat.stations.iter().enumerate() {
        let side = station.side.to_sign();
        let transform = |point: (f32, f32)| {
            Pos2::new(point.0 * side, point.1) + Vec2::new(boat.total_len / 2.0, 0.0)
        };
        shapes.push(Shape::Text(format!("{}", i), transform(station.points[0])));
        for (j, (&point1, &point2)) in station
            .points
            .iter()
            .zip(station.points.iter().skip(1))
            .enumerate()
        {
            line_point((transform(point1), transform(point2)), shapes);
        }
    }
}

fn draw_profile(boat: &Boat, shapes: &mut Vec<Shape>) {
    draw_sheerline_keel_profile(boat, shapes);
}

fn draw_sheerline_keel_profile(boat: &Boat, shapes: &mut Vec<Shape>) {
    for ((i, station0), (j, station1)) in boat
        .stations
        .iter()
        .enumerate()
        .zip(boat.stations.iter().enumerate().skip(1))
    {
        let y0_shear = station0.points[0].1;
        let y1_shear = station1.points[0].1;
        let y0_keel = station0.points.last().unwrap().1;
        let y1_keel = station1.points.last().unwrap().1;
        let x0 = i as f32 * boat.station_spacing();
        let x1 = j as f32 * boat.station_spacing();
        line_point((Pos2::new(x0, y0_shear), Pos2::new(x1, y1_shear)), shapes);
        line_point((Pos2::new(x0, y0_keel), Pos2::new(x1, y1_keel)), shapes);
    }
}

// TODO having an origin here is a bad idea. Really I think the origin should be specified when creating
// the shapes and then they can all be placed in the appropriate places near eachother more easily.
fn draw_shapes(shapes: &[Shape], mut cam: Cam, origin: Vec2, ui: &mut Ui) {
    cam.translate += origin;
    for shape in shapes {
        match shape {
            Shape::Point(pos) => draw_point(*pos, ui.painter(), &cam),
            Shape::Line(pos) => draw_line(*pos, ui.painter(), &cam),
            Shape::ThinLine(pos) => draw_line_thin(*pos, ui.painter(), &cam),
            Shape::Text(text, pos) => draw_text(*pos, text, ui.painter(), &cam),
        }
    }
}

impl eframe::App for MyApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // let a: Rgba = Color32::from_rgb(50, 90, 153).into();
        Color32::from_rgb(255, 0, 0).to_normalized_gamma_f32()
    }
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(41, 84, 122)))
            .show(ui, |ui| {
                self.draw_ui_buttons(ui);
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

                // 3D model, not triangulated
                // 3D model, triangulated
                // let mut tris = Vec::new();
                // if self.wireframe {
                //     let mut lines = Vec::new();
                //     for (i, s) in self.boat.stations.iter().enumerate() {
                //         let z = self.boat.station_spacing() * i as f32 - self.boat.total_len / 2.0;
                //         for (a, b) in s.points.iter().zip(s.points.iter().skip(1)) {
                //             let a3d = Pos3 { x: a.0, y: a.1, z };
                //             let b3d = Pos3 { x: b.0, y: b.1, z };
                //             lines.push((a3d, b3d));
                //         }
                //     }

                //     for ((j, station0), (k, station1)) in self
                //         .boat
                //         .stations
                //         .iter()
                //         .enumerate()
                //         .zip(self.boat.stations.iter().enumerate().skip(1))
                //     {
                //         let z0 = self.boat.station_spacing() * j as f32 - self.boat.total_len / 2.0;
                //         let z1 = self.boat.station_spacing() * k as f32 - self.boat.total_len / 2.0;

                //         for (s0_point, s1_point) in
                //             station0.points.iter().zip(station1.points.iter())
                //         {
                //             let a = Pos3 {
                //                 x: s0_point.0,
                //                 y: s0_point.1,
                //                 z: z0,
                //             };
                //             let b = Pos3 {
                //                 x: s1_point.0,
                //                 y: s1_point.1,
                //                 z: z1,
                //             };
                //             lines.push((a, b));
                //         }
                //     }

                //     for (a, b) in lines {
                //         let c = Pos3 {
                //             x: -a.x,
                //             y: a.y,
                //             z: a.z,
                //         };
                //         let d = Pos3 {
                //             x: -b.x,
                //             y: b.y,
                //             z: b.z,
                //         };
                //         let a = project(rotate_x(rotate_y(a, self.yaw), self.pitch)) + origin;
                //         let b = project(rotate_x(rotate_y(b, self.yaw), self.pitch)) + origin;
                //         let c = project(rotate_x(rotate_y(c, self.yaw), self.pitch)) + origin;
                //         let d = project(rotate_x(rotate_y(d, self.yaw), self.pitch)) + origin;
                //         line_point((a, b), &mut shapes);
                //         line_point((c, d), &mut shapes);
                //     }
                // } else {
                //     let total_len =
                //         self.boat.station_spacing() * (self.boat.stations.len() - 1) as f32;
                //     let mut z = 0.0;
                //     let step = 1.0;
                //     while z < total_len {
                //         let z0 = z;
                //         let z1 = z + step;

                //         let t0 = z0 / self.boat.station_spacing();
                //         let t1 = z1 / self.boat.station_spacing();
                //         for j in 0..(self.boat.stations[0].points.len() - 1) {
                //             let points: Vec<_> = self
                //                 .boat
                //                 .stations
                //                 .iter()
                //                 .enumerate()
                //                 .map(|(i, s)| {
                //                     Pos3::new(
                //                         s.points[j].0,
                //                         s.points[j].1,
                //                         i as f32 * self.boat.station_spacing(),
                //                     )
                //                 })
                //                 .collect();
                //             let points2: Vec<_> = self
                //                 .boat
                //                 .stations
                //                 .iter()
                //                 .enumerate()
                //                 .map(|(i, s)| {
                //                     Pos3::new(
                //                         s.points[j + 1].0,
                //                         s.points[j + 1].1,
                //                         i as f32 * self.boat.station_spacing(),
                //                     )
                //                 })
                //                 .collect();

                //             let points_no_y: Vec<_> =
                //                 points.iter().map(|p| Pos3::new(p.x, 0.0, p.z)).collect();
                //             let points2_no_y: Vec<_> =
                //                 points2.iter().map(|p| Pos3::new(p.x, 0.0, p.z)).collect();
                //             let a = drive_cardinal(points.clone(), t0.floor(), t0.fract());
                //             let b = drive_cardinal(points, t1.floor(), t1.fract());
                //             let c = drive_cardinal(points2.clone(), t0.floor(), t0.fract());
                //             let d = drive_cardinal(points2, t1.floor(), t1.fract());

                //             if a.is_none() || b.is_none() || c.is_none() || d.is_none() {
                //                 continue;
                //             }

                //             let mut a = a.unwrap() - Pos3::new(0.0, 0.0, halfway);
                //             let mut b = b.unwrap() - Pos3::new(0.0, 0.0, halfway);
                //             let mut c = c.unwrap() - Pos3::new(0.0, 0.0, halfway);
                //             let mut d = d.unwrap() - Pos3::new(0.0, 0.0, halfway);

                //             // a.y = lerp(&points, t0.floor(), t0.fract()).y;
                //             // b.y = lerp(&points, t1.floor(), t1.fract()).y;
                //             // c.y = lerp(&points2, t0.floor(), t0.fract()).y;
                //             // d.y = lerp(&points2, t1.floor(), t1.fract()).y;

                //             tris.push((a, b, c));
                //             // tris.push((b, d, c));
                //             let a = Pos3::new(-a.x, a.y, a.z);
                //             let b = Pos3::new(-b.x, b.y, b.z);
                //             let c = Pos3::new(-c.x, c.y, c.z);
                //             let d = Pos3::new(-d.x, d.y, d.z);
                //             tris.push((a, b, c));
                //             // tris.push((b, d, c));
                //         }
                //         z += step;
                //     }
                // }
                // egui::Window::new("My Window")
                //     .default_size([240.0, 240.0])
                //     .vscroll(false)
                //     .constrain_to(ui.available_rect_before_wrap())
                //     .drag_area(egui::WindowDrag::TitleBar)
                //     .show(ui, |ui| {
                //         self.draw_images(ui, self.cam1);
                //         let mut cam = self.cam1;
                //         cam.translate += ui.content_rect().min.to_vec2();
                //         for shape in &shapes {
                //             match shape {
                //                 Shape::Point(pos) => draw_point(*pos, ui.painter(), &cam),
                //                 Shape::Line(pos) => draw_line(*pos, ui.painter(), &cam),
                //                 Shape::ThinLine(pos) => draw_line_thin(*pos, ui.painter(), &cam),
                //                 Shape::Text(text, pos) => draw_text(*pos, text, ui.painter(), &cam),
                //             }
                //         }
                //         ui.allocate_space(ui.available_size());
                //     });

                let mut half_breadth_shapes = Vec::new();
                let mut bodyplan_shapes = Vec::new();
                let mut profile_shapes = Vec::new();
                draw_waterlines_half_breadth(&self.boat, &mut half_breadth_shapes);
                draw_bodyplan(&self.boat, &mut bodyplan_shapes);
                draw_sheerline_keel_profile(&self.boat, &mut profile_shapes);

                for i in 0..self.panes.len() {
                    let window = egui::Window::new(format!("My Window {}", i))
                        .default_size(self.panes[i].window_size)
                        .default_pos(self.panes[i].window_pos.to_pos2())
                        .vscroll(false)
                        .constrain_to(ui.available_rect_before_wrap())
                        .drag_area(egui::WindowDrag::TitleBar)
                        .show(ui, |ui| {
                            let pane = &mut self.panes[i];
                            pane.draw_toolbar(ui);

                            // drawing
                            egui::Frame::new().show(ui, |ui| {
                                let selected = self.panes[i].selected_view;
                                // if selected == 0 {
                                //     draw_waterlines_half_breadth(&self.boat, &mut shapes);
                                // }
                                if selected == 1 {
                                    let mut images_cam = self.panes[i].cam;
                                    images_cam.translate += Vec2::new(
                                        -self.boat.total_len / 2.0 * images_cam.zoom,
                                        0.0,
                                    ) + self.panes[i].window_pos;
                                    self.draw_images(ui, images_cam);

                                    draw_shapes(
                                        &bodyplan_shapes,
                                        self.panes[i].cam,
                                        self.panes[i].window_pos,
                                        ui,
                                    );
                                }
                                // if selected == 2 {}
                                // if selected == 3 {
                                //     draw_sheerline_keel_profile(&self.boat, &mut shapes);
                                // }
                                if selected == 4 {
                                    draw_shapes(
                                        &bodyplan_shapes,
                                        self.panes[i].cam,
                                        self.panes[i].window_pos,
                                        ui,
                                    );
                                    draw_shapes(
                                        &half_breadth_shapes,
                                        self.panes[i].cam,
                                        self.panes[i].window_pos
                                            + Vec2::new(0.0, 150.0) * self.panes[i].cam.zoom,
                                        ui,
                                    );
                                }

                                // let views = ["Half Breadth", "Body Plan", "3D", "Profile View", "All"];

                                ui.allocate_space(ui.available_size());
                            });

                            if !ui.ui_contains_pointer() {
                                return;
                            }

                            let pane = &mut self.panes[i];
                            ui.input(|input| {
                                let mouse = input.pointer.latest_pos();

                                if let Some(mouse) = mouse {
                                    let cam = &mut pane.cam;
                                    cam.translate += pane.window_pos;
                                    if input.pointer.button_down(egui::PointerButton::Primary) {
                                        cam.translate += input.pointer.delta();
                                    }
                                    if input.pointer.button_down(egui::PointerButton::Secondary) {
                                        pane.yaw -= input.pointer.delta().x / 100.0;
                                        pane.pitch += input.pointer.delta().y / 100.0;
                                    }
                                    cam.translate -= mouse.to_vec2();
                                    let delta = if input.smooth_scroll_delta.y > 0.0 {
                                        1.05
                                    } else {
                                        if input.smooth_scroll_delta.y < 0.0 {
                                            1.0 / 1.05
                                        } else {
                                            1.0
                                        }
                                    };
                                    cam.zoom *= delta;
                                    cam.translate *= delta;
                                    cam.translate += mouse.to_vec2();
                                    cam.translate -= pane.window_pos;
                                }
                            });
                        });
                    if let Some(window) = window {
                        let pane = &mut self.panes[i];
                        let rect = window.response.interact_rect;
                        pane.window_pos = rect.min.to_vec2();
                        pane.window_size = rect.size();
                    }
                }
                ui.ctx().request_repaint();

                let serialised = serde_lexpr::to_string(&self.boat).unwrap();
                let mut hasher = DefaultHasher::new();
                serialised.hash(&mut hasher);
                let hash = hasher.finish();
                if hash != self.last_hash {
                    std::fs::write("boat.s", serialised).unwrap();
                    self.last_hash = hash;
                }

                let ser = serde_lexpr::to_string(&self.panes).unwrap();
                std::fs::write("settings.s", ser).unwrap();
            });
    }
}
