//! The View Cube: an orientation cube with 26 clickable regions (faces, edges, corners), a compass
//! ring (N, E, S, W), the X, Y and Z axes from the corner O, three corner buttons (Home, Turn 180°,
//! View options) and the options menu.
//!
//! The cube is drawn as at most three flat faces. Building it from many tiny cells and guessing the
//! outline from which screen edges match makes the edges glow and wiggle as the view turns.

use std::f64::consts::{FRAC_PI_2, TAU};

use super::*;
use cad_values::Vec3;
use egui::{Align2, Color32, CornerRadius, CursorIcon, FontId, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, pos2, vec2};
use tanit_engine::geom::Vec3Geom;
use tanit_theme::Tokens;

use crate::prefs::{CubeCorners, CubeSkin};
use crate::ui_kit::type_face;

// Lengths are in model units: the cube spans -1..1 on each axis.
const DIST: f64 = 9.0;
/// One model unit on screen, as a share of the widget's size.
const UNIT: f64 = 0.1425;
/// With the ring shown, the cube's centre sits above the middle to leave the ring room below.
const RAISED_CENTER: f32 = 0.445;
/// Where a face's middle region ends and its edge and corner regions begin.
const SPLIT: f64 = 0.62;
const RING_Z: f64 = -1.3;
const RING_IN: f64 = 2.02;
const RING_OUT: f64 = 2.6;
const AXIS_LEN: f64 = 2.6;
const ORIGIN: Vec3 = Vec3::new(-1.0, -1.0, -1.0);
const LIGHT: Vec3 = Vec3::new(-0.35, -0.55, 0.76);
const FACE_TEXT: f64 = 0.46;
const FACE_TEXT_WIDTH: f64 = 1.5;
const RING_TEXT: f64 = 0.56;

/// Name, outward normal, the text's right and the text's up. Z is up, north is +Y.
const FACES: [(&str, Vec3, Vec3, Vec3); 6] = [
    ("FRONT", Vec3::new(0.0, -1.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
    ("BACK", Vec3::new(0.0, 1.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
    ("RIGHT", Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
    ("LEFT", Vec3::new(-1.0, 0.0, 0.0), Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
    ("TOP", Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)),
    ("BOTTOM", Vec3::new(0.0, 0.0, -1.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, -1.0, 0.0)),
];

/// The camera and the widget's place on screen.
#[derive(Clone, Copy)]
struct View {
    center: Pos2,
    /// Points per model unit.
    unit: f64,
    right: Vec3,
    up: Vec3,
    back: Vec3,
    perspective: bool,
}

impl View {
    fn project(&self, p: Vec3) -> Pos2 {
        let k = if self.perspective { DIST / (DIST - p.dot(self.back)).max(0.1) } else { 1.0 };
        let s = self.unit * k;
        pos2(self.center.x + (p.dot(self.right) * s) as f32, self.center.y - (p.dot(self.up) * s) as f32)
    }

    /// Whether the cube face with outward normal `n` faces the viewer.
    fn sees(&self, n: Vec3) -> bool {
        let d = n.dot(self.back);
        if self.perspective { DIST * d > 1.0 } else { d > 0.002 }
    }

    /// The rectangle `a` × `b` of the face plane (`n`, `right`, `up`), on screen.
    fn quad(&self, (n, right, up): (Vec3, Vec3, Vec3), a: (f64, f64), b: (f64, f64)) -> Vec<Pos2> {
        [(a.0, b.0), (a.1, b.0), (a.1, b.1), (a.0, b.1)].map(|(x, y)| self.project(n + right * x + up * y)).to_vec()
    }
}

/// The widget's colours, all from the theme.
#[derive(Clone, Copy)]
struct Look {
    t: Tokens,
    /// Edges, button glyphs and the hovered ring.
    muted: Color32,
}

fn in_poly(p: Pos2, pts: &[Pos2]) -> bool {
    let mut inside = false;
    let mut j = pts.len().saturating_sub(1);
    for i in 0..pts.len() {
        if (pts[i].y > p.y) != (pts[j].y > p.y) && p.x < (pts[j].x - pts[i].x) * (p.y - pts[i].y) / (pts[j].y - pts[i].y) + pts[i].x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Convex hull (monotone chain). The cube is convex, so this is exactly its outline on screen.
fn hull(mut pts: Vec<Pos2>) -> Vec<Pos2> {
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let cross = |o: Pos2, a: Pos2, b: Pos2| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let half = |it: &mut dyn Iterator<Item = &Pos2>| {
        let mut h: Vec<Pos2> = Vec::new();
        for &p in it {
            while h.len() >= 2 && cross(h[h.len() - 2], h[h.len() - 1], p) <= 0.0 {
                h.pop();
            }
            h.push(p);
        }
        h.pop();
        h
    };
    let mut out = half(&mut pts.iter());
    out.extend(half(&mut pts.iter().rev()));
    out
}

/// The outline of the cube with corners of radius `r` (0: sharp).
fn silhouette(view: &View, r: f64) -> Vec<Pos2> {
    let steps: i32 = if r > 0.0 { 6 } else { 0 };
    let angle = |i: i32| FRAC_PI_2 * f64::from(i) / f64::from(steps.max(1));
    let mut pts = Vec::new();
    for corner in 0..8 {
        let sign = |bit: i32| if corner & bit == 0 { -1.0 } else { 1.0 };
        let (sx, sy, sz) = (sign(1), sign(2), sign(4));
        for i in 0..=steps {
            for j in 0..=steps {
                let (a, b) = (angle(i), angle(j));
                let p = Vec3::new(sx * (1.0 - r + r * b.cos() * a.cos()), sy * (1.0 - r + r * b.cos() * a.sin()), sz * (1.0 - r + r * b.sin()));
                pts.push(view.project(p));
            }
        }
    }
    hull(pts)
}

/// Visit the nine regions of every visible face: the region's direction and its outline. `half` is
/// how far the face's flat part reaches from its centre.
fn regions(view: &View, half: f64, mut visit: impl FnMut((i32, i32, i32), Vec<Pos2>)) {
    let split = SPLIT * half;
    let span = |i: i32| match i {
        -1 => (-half, -split),
        0 => (-split, split),
        _ => (split, half),
    };
    for (_, n, right, up) in FACES {
        if !view.sees(n) {
            continue;
        }
        for i in -1..=1 {
            for j in -1..=1 {
                let d = n + right * f64::from(i) + up * f64::from(j);
                visit((d.x.round() as i32, d.y.round() as i32, d.z.round() as i32), view.quad((n, right, up), span(i), span(j)));
            }
        }
    }
}

fn region_dir(d: (i32, i32, i32)) -> Vec3 {
    Vec3::new(f64::from(d.0), f64::from(d.1), f64::from(d.2))
}

/// The Tanit sign (head, bar with raised arms, body), drawn on a 128 grid with y down.
fn tanit_sign(painter: &Painter, color: Color32, map: impl Fn(f64, f64) -> Pos2) {
    let fill = |pts: &[(f64, f64)]| {
        painter.add(Shape::convex_polygon(pts.iter().map(|&(x, y)| map(x, y)).collect(), color, Stroke::NONE));
    };
    let head: Vec<(f64, f64)> = (0..24).map(|i| (TAU * f64::from(i) / 24.0).sin_cos()).map(|(s, c)| (64.0 + 11.0 * c, 24.0 + 11.0 * s)).collect();
    fill(&head);
    // The arms overlap the bar, so no hairline shows where they meet.
    fill(&[(18.0, 34.0), (26.0, 34.0), (34.0, 44.0), (38.0, 51.0), (30.0, 51.0)]);
    fill(&[(102.0, 34.0), (110.0, 34.0), (98.0, 51.0), (90.0, 51.0), (94.0, 44.0)]);
    fill(&[(34.0, 44.0), (94.0, 44.0), (98.0, 51.0), (30.0, 51.0)]);
    fill(&[(64.0, 57.0), (104.0, 112.0), (24.0, 112.0)]);
}

/// Draw `text` lying flat on the plane at `origin` spanned by `right` and `up`, centred on it.
/// `height` is the type size and `max_width` the widest it may be, both in model units.
fn plane_text(painter: &Painter, view: &View, (origin, right, up): (Vec3, Vec3, Vec3), text: &str, height: f64, max_width: f64, color: Color32) {
    let px = (height * view.unit) as f32;
    let galley = painter.layout_no_wrap(text.to_owned(), type_face::semibold(px), color);
    let size = galley.size();
    let shrink = ((max_width * view.unit) as f32 / size.x.max(1.0)).min(1.0);
    let k = f64::from(shrink) / view.unit;
    let [w, h] = painter.ctx().fonts(|f| f.font_image_size());
    // Map every glyph corner through the camera: the text turns with its face and never flips.
    let mut mesh = Mesh::default();
    for row in &galley.rows {
        let base = mesh.vertices.len() as u32;
        for v in &row.visuals.mesh.vertices {
            let at = row.pos.to_vec2() + v.pos.to_vec2() - size * 0.5;
            let p = origin + right * (f64::from(at.x) * k) - up * (f64::from(at.y) * k);
            let uv = pos2(v.uv.x / w as f32, v.uv.y / h as f32);
            mesh.vertices.push(egui::epaint::Vertex { pos: view.project(p), uv, color: v.color });
        }
        mesh.indices.extend(row.visuals.mesh.indices.iter().map(|i| base + i));
    }
    painter.add(Shape::mesh(mesh));
}

/// Where the compass letters stand.
fn letter_pos(dir: Vec3) -> Vec3 {
    dir * ((RING_IN + RING_OUT) / 2.0) + Vec3::new(0.0, 0.0, RING_Z)
}

const LETTERS: [(&str, Vec3); 4] =
    [("N", Vec3::new(0.0, 1.0, 0.0)), ("E", Vec3::new(1.0, 0.0, 0.0)), ("S", Vec3::new(0.0, -1.0, 0.0)), ("W", Vec3::new(-1.0, 0.0, 0.0))];

fn circle(view: &View, center: Vec3, radius: f64, n: i32) -> Vec<Pos2> {
    (0..n)
        .map(|i| {
            let (s, c) = (TAU * f64::from(i) / f64::from(n)).sin_cos();
            view.project(center + Vec3::new(radius * c, radius * s, 0.0))
        })
        .collect()
}

/// What of the ring is under `p`: a letter's direction, or the bare band (`Some(None)`).
fn ring_hit(view: &View, p: Pos2, letter_radius: f32) -> Option<Option<Vec3>> {
    if let Some((_, dir)) = LETTERS.iter().find(|(_, d)| p.distance(view.project(letter_pos(*d))) < letter_radius) {
        return Some(Some(*dir));
    }
    let level = Vec3::new(0.0, 0.0, RING_Z);
    (in_poly(p, &circle(view, level, RING_OUT, 72)) && !in_poly(p, &circle(view, level, RING_IN, 72))).then_some(None)
}

/// The compass ring. Returns the letter under the pointer.
fn draw_ring(painter: &Painter, view: &View, look: Look, pointer: Option<Pos2>, letter_radius: f32) -> Option<Vec3> {
    let t = look.t;
    let level = Vec3::new(0.0, 0.0, RING_Z);
    let outer = circle(view, level, RING_OUT, 72);
    let inner = circle(view, level, RING_IN, 72);
    let hit = pointer.and_then(|p| ring_hit(view, p, letter_radius));
    let letter = hit.flatten();
    let fill = if hit == Some(None) { look.muted } else { t.border };

    let mut mesh = Mesh::default();
    for i in 0..outer.len() {
        let next = (i + 1) % outer.len();
        let base = mesh.vertices.len() as u32;
        for p in [outer[i], outer[next], inner[next], inner[i]] {
            mesh.colored_vertex(p, fill);
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    painter.add(Shape::mesh(mesh));
    // The mesh has hard edges; these smooth them.
    painter.add(Shape::closed_line(outer, Stroke::new(1.0, fill)));
    painter.add(Shape::closed_line(inner, Stroke::new(1.0, fill)));

    let below = view.back.z < 0.0;
    for (ch, dir) in LETTERS {
        // Letters lie on the ring with their tops to the middle; from below, keep them readable.
        let mut up = dir * -1.0;
        let mut right = Vec3::new(up.y, -up.x, 0.0);
        if below {
            up = dir;
            if up.dot(view.up) < -1e-9 {
                up = up * -1.0;
                right = right * -1.0;
            }
        }
        let origin = letter_pos(dir);
        let hovered = letter == Some(dir);
        let color = if ch == "N" {
            // North is the Tanit head.
            let disc = if hovered { t.accent.lerp_to_gamma(t.text, 0.15) } else { t.accent };
            painter.add(Shape::convex_polygon(circle(view, origin, 0.3, 24), disc, Stroke::NONE));
            t.on_accent
        } else if hovered {
            t.accent
        } else {
            t.text
        };
        plane_text(painter, view, (origin, right, up), ch, RING_TEXT, RING_TEXT, color);
    }
    letter
}

/// Text with a halo of the background colour, so it reads over lines.
fn tag(painter: &Painter, at: Pos2, text: &str, px: f32, halo: f32, color: Color32, background: Color32) {
    let font = type_face::bold(px);
    for i in 0..8 {
        let (s, c) = (std::f32::consts::TAU * i as f32 / 8.0).sin_cos();
        painter.text(at + vec2(c, s) * halo, Align2::CENTER_CENTER, text, font.clone(), background);
    }
    painter.text(at, Align2::CENTER_CENTER, text, font, color);
}

/// The X, Y and Z axes. Call once before the cube (`front` false) for the lines it hides, and once
/// after it for the lines, arrowheads, names and origin that stay on top. `u` is 1/400 of the size.
fn draw_axes(painter: &Painter, view: &View, look: Look, u: f32, front: bool) {
    let t = look.t;
    let background = t.dialog_body;
    let halo = (2.5 * u).max(1.0);
    let name_px = 30.0 * u;
    // Each axis runs along the edge between these two faces.
    let axes = [
        ("X", Vec3::X, [Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 0.0, -1.0)], t.error),
        ("Y", Vec3::Y, [Vec3::new(-1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0)], t.accent),
        ("Z", Vec3::Z, [Vec3::new(-1.0, 0.0, 0.0), Vec3::new(0.0, -1.0, 0.0)], t.warning),
    ];
    let o = view.project(ORIGIN);
    for (name, dir, faces, color) in axes {
        let end = view.project(ORIGIN + dir * AXIS_LEN);
        if faces.iter().any(|&n| view.sees(n)) == front {
            painter.line_segment([o, end], Stroke::new((4.0 * u).max(1.5), color));
        }
        if !front {
            continue;
        }
        let along = if (end - o).length() < 1.0 { vec2(0.0, -1.0) } else { (end - o).normalized() };
        let side = vec2(-along.y, along.x);
        let base = end - along * (3.0 * u);
        let head = vec![end + along * (10.0 * u), base + side * (6.0 * u), base - side * (6.0 * u)];
        painter.add(Shape::convex_polygon(head, color, Stroke::NONE));
        tag(painter, end + along * (28.0 * u), name, name_px, halo, color, background);
    }
    if !front {
        return;
    }
    let out = o - view.project(Vec3::ZERO);
    let out = if out.length() < 1.0 { vec2(0.0, 1.0) } else { out.normalized() };
    // Fainter when the origin corner is on the far side.
    let shown = [Vec3::X, Vec3::Y, Vec3::Z].iter().any(|&axis| view.sees(axis * -1.0));
    let mut painter = painter.clone();
    painter.multiply_opacity(if shown { 1.0 } else { 0.45 });
    painter.circle(o, 6.0 * u, t.text, Stroke::new((2.0 * u).max(1.0), background));
    tag(&painter, o + out * (24.0 * u), "O", name_px, halo, t.text, background);
}

/// The cube itself: faces, edges, names and the hover / current-view highlight.
fn draw_cube(painter: &Painter, view: &View, look: Look, radius: f64, u: f32, hovered: Option<(i32, i32, i32)>) {
    let t = look.t;
    let half = 1.0 - radius;
    let edge = Stroke::new((1.2 * u).max(1.0), look.muted);
    let outline = silhouette(view, radius);
    painter.add(Shape::convex_polygon(outline.clone(), t.dialog_body, Stroke::NONE));
    if radius > 0.0 {
        painter.add(Shape::closed_line(outline, edge));
    }

    // A soft light from the front, left and top.
    let shadow = Tokens::light().text;
    for (name, n, right, up) in FACES {
        if !view.sees(n) {
            continue;
        }
        let dim = (0.07 * (1.0 - n.dot(LIGHT).max(0.0))) as f32;
        let fill = t.dialog_body.lerp_to_gamma(shadow, dim);
        let face = view.quad((n, right, up), (-half, half), (-half, half));
        painter.add(Shape::convex_polygon(face.clone(), fill, Stroke::NONE));
        for i in 0..face.len() {
            painter.line_segment([face[i], face[(i + 1) % face.len()]], edge);
        }
        if name == "TOP" {
            tanit_sign(painter, fill.lerp_to_gamma(t.accent, 0.12), |x, y| {
                let s = 0.0105 * half;
                view.project(n + right * ((x - 64.0) * s) - up * ((y - 62.0) * s))
            });
        }
        plane_text(painter, view, (n, right, up), name, FACE_TEXT * half, FACE_TEXT_WIDTH * half, t.text_dim);
    }

    regions(view, half, |d, quad| {
        let dir = region_dir(d);
        if hovered == Some(d) {
            painter.add(Shape::convex_polygon(quad, t.accent.gamma_multiply(0.3), Stroke::new((1.6 * u).max(1.0), t.accent)));
        } else if dir.dot(view.back) / dir.dot(dir).sqrt() > 0.99999 {
            painter.add(Shape::convex_polygon(quad, t.accent.gamma_multiply(0.16), Stroke::NONE));
        }
    });
}

/// One corner button: its background when hovered, then `glyph` in the ink to use.
fn corner_button(
    ui: &mut egui::Ui,
    painter: &Painter,
    bounds: Rect,
    id: &str,
    tip: &str,
    look: Look,
    covered: bool,
    glyph: impl FnOnce(&Painter, Color32),
) -> egui::Response {
    let response = ui.interact(bounds, ui.scope_id().with(id), Sense::click()).backing_on_hover_text(tip);
    let hovered = response.hovered() && !covered;
    if hovered {
        painter.rect_filled(bounds, CornerRadius::same(6), look.t.dialog_body);
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    glyph(painter, if hovered { look.t.accent } else { look.muted });
    response
}

/// Drag origin check: returns true if pointer `p` is within the View Cube interactive area.
pub(super) fn drag_origin(app: &SolveApp, rect: Rect, p: Pos2) -> bool {
    axis_rect(app, rect).contains(p)
}

fn look_of(skin: CubeSkin, dark_mode: bool) -> Look {
    match skin {
        CubeSkin::Auto => {
            let t = Tokens::get();
            let muted = t.border.lerp_to_gamma(t.text_dim, if dark_mode { 1.0 } else { 0.62 });
            Look { t, muted }
        }
        CubeSkin::Light => {
            let t = Tokens::light();
            let muted = t.border.lerp_to_gamma(t.text_dim, 0.62);
            Look { t, muted }
        }
        CubeSkin::Dark => {
            let t = Tokens::dark();
            let muted = t.border.lerp_to_gamma(t.text_dim, 1.0);
            Look { t, muted }
        }
        CubeSkin::Cad => {
            let mut t = Tokens::dark();
            t.dialog_body = Color32::from_rgb(32, 44, 62);
            t.panel = Color32::from_rgb(45, 60, 82);
            t.accent = Color32::from_rgb(50, 150, 250);
            t.text = Color32::from_rgb(230, 240, 255);
            t.border = Color32::from_rgb(70, 95, 130);
            let muted = t.border.lerp_to_gamma(t.text, 0.5);
            Look { t, muted }
        }
        CubeSkin::Midnight => {
            let mut t = Tokens::dark();
            t.dialog_body = Color32::from_rgb(15, 20, 32);
            t.panel = Color32::from_rgb(24, 32, 50);
            t.accent = Color32::from_rgb(0, 210, 255);
            t.text = Color32::from_rgb(220, 235, 255);
            t.border = Color32::from_rgb(40, 60, 90);
            let muted = t.border.lerp_to_gamma(t.text, 0.6);
            Look { t, muted }
        }
        CubeSkin::Titanium => {
            let mut t = Tokens::dark();
            t.dialog_body = Color32::from_rgb(42, 46, 52);
            t.panel = Color32::from_rgb(60, 66, 74);
            t.accent = Color32::from_rgb(200, 210, 225);
            t.text = Color32::from_rgb(240, 245, 250);
            t.border = Color32::from_rgb(90, 100, 112);
            let muted = t.border.lerp_to_gamma(t.text, 0.5);
            Look { t, muted }
        }
        CubeSkin::Glass => {
            let mut t = Tokens::dark();
            t.dialog_body = Color32::from_rgba_unmultiplied(255, 255, 255, 30);
            t.panel = Color32::from_rgba_unmultiplied(255, 255, 255, 55);
            t.accent = Color32::from_rgb(255, 255, 255);
            t.text = Color32::from_rgb(255, 255, 255);
            t.border = Color32::from_rgba_unmultiplied(255, 255, 255, 100);
            let muted = Color32::from_rgba_unmultiplied(255, 255, 255, 140);
            Look { t, muted }
        }
    }
}

/// Render a live preview of the View Cube widget for Preferences with explicit parameters.
pub(crate) fn paint_preview_with_data(painter: &Painter, rect: Rect, skin: CubeSkin, corners: CubeCorners, ring: bool, axes: bool, opacity: f32) {
    let size = (rect.height() * 0.9).clamp(45.0, 120.0);
    let u = size / 400.0;
    let look = look_of(skin, Tokens::get().dialog_body.r() < 128);

    let mut painter = painter.clone();
    painter.multiply_opacity(opacity.clamp(0.3, 1.0));

    let center = if ring { pos2(rect.center().x, rect.center().y - size * 0.05) } else { rect.center() };

    let mut preview_cam = tanit_viewport::Camera::default();
    preview_cam.set_view(tanit_viewport::StandardView::Iso);
    let (right, up, back) = preview_cam.basis();

    let view = View { center, unit: f64::from(size) * UNIT, right, up, back, perspective: false };
    let radius = match corners {
        CubeCorners::Sharp => 0.0,
        c => f64::from(c.radius()),
    };
    let below = view.back.z < 0.0;
    let letter_radius = 19.0 * u;

    if ring && !below {
        draw_ring(&painter, &view, look, None, letter_radius);
    }
    if axes {
        draw_axes(&painter, &view, look, u, false);
    }
    draw_cube(&painter, &view, look, radius, u, None);
    if axes {
        draw_axes(&painter, &view, look, u, true);
    }
    if ring && below {
        draw_ring(&painter, &view, look, None, letter_radius);
    }
}

/// Render a live preview of the View Cube widget for Preferences.
#[allow(dead_code, unused)]
pub(crate) fn paint_preview(painter: &Painter, rect: Rect, app: &SolveApp) {
    paint_preview_with_data(
        painter,
        rect,
        app.preferences.cube_skin,
        app.preferences.cube_corners,
        app.preferences.cube_show_ring,
        app.preferences.cube_show_axes,
        app.preferences.cube_opacity,
    );
}

fn is_covered(app: &SolveApp, p: Option<Pos2>) -> bool {
    p.is_some_and(|p| crate::shell::covered(app, p) || app.agent_chat.panel_rect.is_some_and(|r| r.contains(p)))
}

/// Render the View Cube widget and act on clicks.
pub(super) fn show(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect, _focused_view: bool) {
    let box_rect = axis_rect(app, rect);
    if !box_rect.is_positive() || !box_rect.is_finite() {
        return;
    }

    let p_interact = ui.input(|i| i.pointer.interact_pos());
    let is_interact_covered = is_covered(app, p_interact);

    // Dragging the widget orbits the viewport camera.
    let orbiting = if is_interact_covered && app.viewport.axis_drag.is_none() { false } else { axis_view_orbit(app, ui, rect, true) };

    let size = app.preferences.cube_size;
    let u = size / 400.0;
    let look = look_of(app.preferences.cube_skin, ui.visuals().dark_mode);
    let t = look.t;

    let mut painter = ui.painter_at(box_rect);
    if let Some(chat_rect) = app.agent_chat.panel_rect.filter(|r| r.is_positive() && r.is_finite())
        && box_rect.intersects(chat_rect)
    {
        let safe_clip = box_rect.intersect(ui.clip_rect());
        if safe_clip.right() > chat_rect.left() {
            let clipped = Rect::from_min_max(safe_clip.min, pos2(chat_rect.left(), safe_clip.max.y));
            if clipped.is_positive() {
                painter = painter.with_clip_rect(clipped);
            }
        }
    }
    painter.multiply_opacity(app.preferences.cube_opacity.clamp(0.3, 1.0));

    let ring = app.preferences.cube_show_ring;
    let center = if ring { pos2(box_rect.center().x, box_rect.top() + size * RAISED_CENTER) } else { box_rect.center() };
    let (right, up, back) = app.cam.basis();
    let view = View { center, unit: f64::from(size) * UNIT, right, up, back, perspective: app.cam.fov > 0.0 };
    let radius = match app.preferences.cube_corners {
        CubeCorners::Sharp => 0.0,
        corners => f64::from(corners.radius()),
    };
    let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|p| box_rect.contains(*p) && !is_covered(app, Some(*p)));
    let below = view.back.z < 0.0;

    // Pick before drawing: whichever of the cube and the ring is in front wins.
    let letter_radius = 19.0 * u;
    let ring_blocks = below && ring && pointer.is_some_and(|p| ring_hit(&view, p, letter_radius).is_some());
    let mut hovered = None;
    if let Some(p) = pointer
        && !ring_blocks
    {
        regions(&view, 1.0, |d, quad| {
            if in_poly(p, &quad) {
                hovered = Some(d);
            }
        });
    }
    let ring_pointer = pointer.filter(|_| below || hovered.is_none());

    // The ring is behind the cube seen from above, and in front of it seen from below.
    let mut letter = None;
    if ring && !below {
        letter = draw_ring(&painter, &view, look, ring_pointer, letter_radius);
    }
    if app.preferences.cube_show_axes {
        draw_axes(&painter, &view, look, u, false);
    }
    draw_cube(&painter, &view, look, radius, u, hovered);
    if app.preferences.cube_show_axes {
        draw_axes(&painter, &view, look, u, true);
    }
    if ring && below {
        letter = draw_ring(&painter, &view, look, ring_pointer, letter_radius);
    }

    if orbiting {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if hovered.is_some() || letter.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    // Corner buttons
    let k = (size / 260.0).clamp(0.75, 1.0);
    let inset = 6.0 * k;
    let home_bounds = Rect::from_min_size(box_rect.min + vec2(inset, inset), vec2(28.0, 28.0) * k);
    let turn_bounds = Rect::from_min_size(pos2(box_rect.max.x - inset - 50.0 * k, box_rect.min.y + inset), vec2(50.0, 26.0) * k);
    let more_bounds = Rect::from_min_size(box_rect.max - vec2(inset + 24.0 * k, inset + 22.0 * k), vec2(24.0, 22.0) * k);

    let home_res = corner_button(ui, &painter, home_bounds, "vc_home", "Home view (H)", look, is_interact_covered, |painter, ink| {
        let c = home_bounds.center();
        let s = f64::from(18.0 * k) / 128.0;
        tanit_sign(painter, ink, |x, y| c + vec2(((x - 64.0) * s) as f32, ((y - 62.5) * s) as f32));
    });
    if home_res.clicked() && !is_interact_covered {
        app.animate_view("home");
    }

    let turn_res = corner_button(ui, &painter, turn_bounds, "vc_turn", "Turn around 180° (T)", look, is_interact_covered, |painter, ink| {
        // A clockwise arrow on a 24 grid, then "180°".
        let g = 16.0 * k / 24.0;
        let origin = pos2(turn_bounds.min.x + 5.0 * k, turn_bounds.center().y - 8.0 * k);
        let at = |x: f32, y: f32| origin + vec2(x, y) * g;
        let mut arc: Vec<Pos2> = (0..=21)
            .map(|i| {
                let (s, c) = (i as f32 * 15.0).to_radians().sin_cos();
                at(12.0 + 9.0 * c, 12.0 + 9.0 * s)
            })
            .collect();
        arc.push(at(21.0, 8.0));
        let stroke = Stroke::new(2.2 * g, ink);
        painter.add(Shape::line(arc, stroke));
        painter.add(Shape::line(vec![at(21.0, 3.0), at(21.0, 8.0), at(16.0, 8.0)], stroke));
        let px = 10.0 * k;
        painter.text(pos2(origin.x + 19.0 * k, turn_bounds.center().y), Align2::LEFT_CENTER, "180°", type_face::semibold(px), ink);
    });
    if turn_res.clicked() && !is_interact_covered {
        let camera = app.cam_anim.as_ref().map_or(app.cam, |a| a.to);
        let _ = app.run("view.navigate", json!({ "camera": camera, "action": "turn_around", "fit": app.preferences.navigator_fit }));
    }

    let more_res = corner_button(ui, &painter, more_bounds, "vc_more", "View options", look, is_interact_covered, |painter, ink| {
        // A bar over a downward triangle, on an 18 × 16 grid.
        let g = 14.0 * k / 18.0;
        let origin = more_bounds.center() - vec2(9.0, 8.0) * g;
        let at = |x: f32, y: f32| origin + vec2(x, y) * g;
        painter.rect_filled(Rect::from_min_max(at(0.0, 0.0), at(18.0, 3.0)), CornerRadius::ZERO, ink);
        painter.add(Shape::convex_polygon(vec![at(0.0, 6.0), at(18.0, 6.0), at(9.0, 16.0)], ink, Stroke::NONE));
    });

    // Options menu
    let menu_id = ui.scope_id().with("vc_menu");
    let mut menu_open: bool = ui.data_mut(|d| d.get_temp(menu_id).unwrap_or(false));
    if more_res.clicked() && !is_interact_covered {
        menu_open = !menu_open;
        ui.data_mut(|d| d.insert_temp(menu_id, menu_open));
    }

    if menu_open {
        let popup_rect = Rect::from_min_size(pos2(box_rect.max.x - 190.0, more_bounds.bottom() + 6.0), vec2(190.0, 148.0));
        let response = ui.interact(popup_rect, menu_id, Sense::click());
        let p_painter = ui.painter_at(popup_rect.expand(2.0));
        p_painter.rect_filled(popup_rect, CornerRadius::same(10), t.dialog_body);
        p_painter.rect_stroke(popup_rect, CornerRadius::same(10), Stroke::new(1.0, t.border), StrokeKind::Inside);

        let mut item_rect = Rect::from_min_size(popup_rect.min + vec2(4.0, 4.0), vec2(182.0, 28.0));

        let render_item = |ui: &mut egui::Ui, item_rect: Rect, label: &str, is_checked: bool| -> bool {
            let res = ui.interact(item_rect, ui.scope_id().with(label), Sense::click());
            let painter = ui.painter();
            if res.hovered() {
                painter.rect_filled(item_rect, CornerRadius::same(6), t.panel);
            }
            let font = FontId::proportional(t.font_body);
            if is_checked {
                painter.text(item_rect.left_center() + vec2(9.0, 0.0), Align2::LEFT_CENTER, "✓", font.clone(), t.accent);
            }
            painter.text(item_rect.left_center() + vec2(26.0, 0.0), Align2::LEFT_CENTER, label, font, t.text);
            res.clicked()
        };

        if render_item(ui, item_rect, "Home view", false) {
            app.animate_view("home");
            ui.data_mut(|d| d.insert_temp(menu_id, false));
        }
        item_rect = item_rect.translate(vec2(0.0, 28.0));

        let is_persp = app.perspective_view();
        if render_item(ui, item_rect, "Orthographic", !is_persp) {
            let _ = app.run("view.perspective", json!({ "enabled": false }));
            ui.data_mut(|d| d.insert_temp(menu_id, false));
        }
        item_rect = item_rect.translate(vec2(0.0, 28.0));

        if render_item(ui, item_rect, "Perspective", is_persp) {
            let _ = app.run("view.perspective", json!({ "enabled": true }));
            ui.data_mut(|d| d.insert_temp(menu_id, false));
        }
        item_rect = item_rect.translate(vec2(0.0, 28.0));

        if render_item(ui, item_rect, "Set View as Home", false) {
            crate::view_gizmo::set_home(app);
            ui.data_mut(|d| d.insert_temp(menu_id, false));
        }
        item_rect = item_rect.translate(vec2(0.0, 28.0));

        if render_item(ui, item_rect, "Reset Home", false) {
            let _ = app.run("view.reset_home", json!({}));
            ui.data_mut(|d| d.insert_temp(menu_id, false));
        }

        if ui.input(|i| i.pointer.any_click()) && !response.clicked() && !more_res.clicked() {
            ui.data_mut(|d| d.insert_temp(menu_id, false));
        }
    }

    // Click on a cube region or a compass letter (not at the end of a drag).
    let primary_clicked = ui.input(|i| i.pointer.primary_clicked()) && !orbiting && !home_res.clicked() && !turn_res.clicked() && !more_res.clicked();

    if primary_clicked
        && pointer.is_some()
        && let Some(dir) = letter.or_else(|| hovered.map(region_dir))
    {
        navigator_controls::navigate(app, None, Some(dir), None, navigator_controls::custom_pivot(app));
    }
}
