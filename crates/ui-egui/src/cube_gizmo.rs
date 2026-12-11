//! The View Cube 3D orientation widget matching TANIT view cube functionality.
//! Renders a 3D filleted orientation cube with 26 clickable view regions (faces, edges, corners),
//! cardinal compass ring (N, E, S, W), coordinate axes (X, Y, Z, O), overlay action buttons (Home, Turn 180°, Options),
//! and popup options menu (Perspective, Parallel, Set Home, Reset Home).

use std::collections::{HashMap, HashSet};

use super::*;
use cad_values::Vec3;
use egui::{Color32, CornerRadius, CursorIcon, Mesh, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, emath, epaint, pos2, vec2};
use solidcraft_engine::geom::Vec3Geom;
use solidcraft_theme::Tokens;

use crate::prefs::{CubePlate, CubeSkin};

const DIST: f64 = 9.0;
const LIGHT: Vec3 = Vec3::new(-0.35, -0.55, 0.76);
const ORIGIN_PT: Vec3 = Vec3::new(-0.94, -0.94, -0.94);

/// A single cell quad in the filleted cube mesh.
#[derive(Clone, Debug)]
struct Cell {
    v: [Vec3; 4],
    n: Vec3,
    m: Vec3,
    vn: [Vec3; 4],
    d: Vec3,
}

/// Filled quad as two raw triangles in an egui::Mesh. No feathering, so no miter spikes.
fn push_quad(mesh: &mut Mesh, pts: &[Pos2; 4], color: Color32) {
    let i = mesh.vertices.len() as u32;
    for p in pts {
        mesh.colored_vertex(*p, color);
    }
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
}

/// Quad with smooth per-corner vertex colors (gouraud shading across filleted edges).
fn push_quad_gradient(mesh: &mut Mesh, pts: &[Pos2; 4], colors: &[Color32; 4]) {
    let i = mesh.vertices.len() as u32;
    for (p, &c) in pts.iter().zip(colors) {
        mesh.colored_vertex(*p, c);
    }
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
}

/// Vertices of filleted cube built for corner-radius choice `fr`.
fn build_cube_mesh(fr: f32) -> Vec<Cell> {
    let fr = fr.clamp(0.01, 0.48) as f64;
    let in_val = 1.0 - fr;
    let t_val = 0.62;
    let k_subdiv = 4;

    let mut grid = Vec::new();
    for i in 0..=k_subdiv {
        grid.push(-1.0 + fr * (i as f64) / (k_subdiv as f64));
    }
    grid.push(-t_val);
    grid.push(t_val);
    for i in 0..=k_subdiv {
        grid.push(in_val + fr * (i as f64) / (k_subdiv as f64));
    }
    grid.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    grid.dedup_by(|a, b| (*a - *b).abs() < 1e-6);

    let faces: [(&str, Vec3, Vec3, Vec3); 6] = [
        ("FRONT", Vec3::new(0.0, -1.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
        ("BACK", Vec3::new(0.0, 1.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
        ("RIGHT", Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
        ("LEFT", Vec3::new(-1.0, 0.0, 0.0), Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
        ("TOP", Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)),
        ("BOTTOM", Vec3::new(0.0, 0.0, -1.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, -1.0, 0.0)),
    ];

    let vx = |n: Vec3, r: Vec3, u: Vec3, a: f64, b: f64| -> (Vec3, Vec3) {
        let p = n + r * a + u * b;
        let q = Vec3::new(p.x.clamp(-in_val, in_val), p.y.clamp(-in_val, in_val), p.z.clamp(-in_val, in_val));
        let o = p - q;
        let len = (o.x * o.x + o.y * o.y + o.z * o.z).sqrt();
        let nn = if len > 1e-9 { o * (1.0 / len) } else { n };
        (q + nn * fr, nn)
    };

    let sg = |v: f64| -> f64 {
        if v < -t_val {
            -1.0
        } else if v > t_val {
            1.0
        } else {
            0.0
        }
    };

    let mut cells = Vec::new();
    for (_, n, r, u) in faces {
        for i in 0..grid.len() - 1 {
            for j in 0..grid.len() - 1 {
                let a0 = grid[i];
                let a1 = grid[i + 1];
                let b0 = grid[j];
                let b1 = grid[j + 1];

                let corners_uv = [(a0, b0), (a1, b0), (a1, b1), (a0, b1)];
                let mut v_pts = [Vec3::ZERO; 4];
                let mut v_norms = [Vec3::ZERO; 4];
                let mut sn = Vec3::ZERO;

                for (idx, (a, b)) in corners_uv.into_iter().enumerate() {
                    let (pos, norm) = vx(n, r, u, a, b);
                    v_pts[idx] = pos;
                    v_norms[idx] = norm;
                    sn += norm;
                }
                let sn_len = (sn.x * sn.x + sn.y * sn.y + sn.z * sn.z).sqrt();
                let cell_norm = if sn_len > 1e-9 { sn * (1.0 / sn_len) } else { n };

                let mid_a = (a0 + a1) * 0.5;
                let mid_b = (b0 + b1) * 0.5;
                let region_d = n + r * sg(mid_a) + u * sg(mid_b);

                let center = (v_pts[0] + v_pts[1] + v_pts[2] + v_pts[3]) * 0.25;

                cells.push(Cell { v: v_pts, n: cell_norm, m: center, vn: v_norms, d: region_d });
            }
        }
    }
    // Deduplicate shared fillet cells across faces
    let mut seen = HashSet::new();
    cells.retain(|c| seen.insert(((c.m.x * 1e3).round() as i64, (c.m.y * 1e3).round() as i64, (c.m.z * 1e3).round() as i64)));
    cells
}

/// Project 3D point `p` onto 2D screen coordinates relative to view `center`.
fn project(p: Vec3, center: Pos2, size: f32, basis: (Vec3, Vec3, Vec3), perspective: bool) -> Pos2 {
    let (right, up, back) = basis;
    let s = (size * 0.15) as f64;
    let depth = p.dot(back);
    let k = if perspective { DIST / (DIST - depth).max(0.1) } else { 1.0 };
    let dx = (p.dot(right) * s * k) as f32;
    let dy = (p.dot(up) * s * k) as f32;
    Pos2::new(center.x + dx, center.y - dy)
}

/// Signed 2D area of quad `pts` to verify CCW winding.
fn signed_area(pts: &[Pos2; 4]) -> f32 {
    let mut area = 0.0;
    for i in 0..4 {
        let j = (i + 1) % 4;
        area += pts[i].x * pts[j].y - pts[j].x * pts[i].y;
    }
    area
}

/// Test if point `p` is inside 2D polygon `pts`.
fn in_poly(p: Pos2, pts: &[Pos2]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        if (pts[i].y > p.y) != (pts[j].y > p.y) && p.x < (pts[j].x - pts[i].x) * (p.y - pts[i].y) / (pts[j].y - pts[i].y) + pts[i].x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Drag origin check: returns true if pointer `p` is within the View Cube interactive area.
pub(super) fn drag_origin(app: &SolveApp, rect: Rect, p: Pos2) -> bool {
    let box_rect = axis_rect(app, rect);
    box_rect.contains(p)
}

/// Shading for a vertex normal: computes directional light factor.
fn shade(normal: Vec3, _back: Vec3, base_rgb: [u8; 3], opacity: f32, is_dark: bool) -> Color32 {
    let l = normal.dot(LIGHT).max(0.0);
    let f = 0.8 + 0.28 * l;
    let base = if is_dark {
        base_rgb
    } else {
        // Subtle warm/cool gradient boost across lit surfaces
        [base_rgb[0], base_rgb[1], base_rgb[2]]
    };
    Color32::from_rgba_unmultiplied(
        (base[0] as f64 * f).clamp(0.0, 255.0) as u8,
        (base[1] as f64 * f).clamp(0.0, 255.0) as u8,
        (base[2] as f64 * f).clamp(0.0, 255.0) as u8,
        (255.0 * opacity) as u8,
    )
}

/// Helper function to draw the compass ring.
#[allow(clippy::too_many_arguments)]
fn draw_compass_ring(
    app: &SolveApp,
    painter: &Painter,
    center: Pos2,
    size: f32,
    scale: f32,
    opacity: f32,
    is_dark: bool,
    basis: (Vec3, Vec3, Vec3),
    perspective: bool,
    pointer_pos: Option<Pos2>,
    text_color: Color32,
    t: Tokens,
) -> Option<char> {
    if !app.preferences.cube_show_ring {
        return None;
    }
    let rz = -1.1;
    let ro = 2.30;
    let ri = 1.60;

    let num_seg = 36;
    let mut outer_pts = Vec::new();
    let mut inner_pts = Vec::new();

    for i in 0..num_seg {
        let a = i as f64 * (2.0 * std::f64::consts::PI / num_seg as f64);
        let p_out = Vec3::new(ro * a.cos(), ro * a.sin(), rz);
        let p_in = Vec3::new(ri * a.cos(), ri * a.sin(), rz);
        outer_pts.push(project(p_out, center, size, basis, perspective));
        inner_pts.push(project(p_in, center, size, basis, perspective));
    }

    let ring_fill = if is_dark {
        Color32::from_rgba_unmultiplied(48, 54, 61, (180.0 * opacity) as u8)
    } else {
        Color32::from_rgba_unmultiplied(208, 215, 222, (180.0 * opacity) as u8)
    };

    let mut ring_mesh = Mesh::default();
    for i in 0..num_seg {
        let next = (i + 1) % num_seg;
        push_quad(&mut ring_mesh, &[outer_pts[i], outer_pts[next], inner_pts[next], inner_pts[i]], ring_fill);
    }
    painter.add(Shape::mesh(ring_mesh));

    let letters = [('N', Vec3::new(0.0, 1.0, rz)), ('E', Vec3::new(1.0, 0.0, rz)), ('S', Vec3::new(0.0, -1.0, rz)), ('W', Vec3::new(-1.0, 0.0, rz))];

    let mut letter_hover = None;
    for (ch, pos_dir) in letters {
        let lr_pos = pos_dir * (1.95 / 1.0);
        let p_let = project(lr_pos, center, size, basis, perspective);

        if let Some(p) = pointer_pos {
            if p.distance(p_let) < 12.0 * scale {
                letter_hover = Some(ch);
            }
        }

        let is_let_hov = letter_hover == Some(ch);

        if ch == 'N' {
            let disc_col = if is_let_hov { Color32::from_rgb(35, 134, 54) } else { t.accent };
            painter.circle_filled(p_let, 8.0 * scale, disc_col.gamma_multiply(opacity));
            painter.text(p_let, Align2::CENTER_CENTER, "N", FontId::proportional(10.0 * scale), Color32::WHITE.gamma_multiply(opacity));
        } else {
            let l_col = if is_let_hov { t.accent } else { text_color };
            painter.text(p_let, Align2::CENTER_CENTER, ch.to_string(), FontId::proportional(10.0 * scale), l_col);
        }
    }
    letter_hover
}

/// Render the View Cube 3D widget.
pub(super) fn show(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect, _focused_view: bool) {
    let box_rect = axis_rect(app, rect);
    if !box_rect.is_positive() || !box_rect.is_finite() {
        return;
    }

    // Enable Orbit Dragging interaction with the viewport camera!
    let orbiting = axis_view_orbit(app, ui, rect, true);

    let center = box_rect.center();
    let size = app.preferences.cube_size;
    let scale = size / 170.0;
    let opacity = app.preferences.cube_opacity.clamp(0.3, 1.0);
    let t = Tokens::get();

    let is_dark = match app.preferences.cube_skin {
        CubeSkin::Light => false,
        CubeSkin::Dark => true,
        CubeSkin::Auto => ui.visuals().dark_mode,
    };

    let painter = ui.painter_at(box_rect);

    // 1. Backplate
    match app.preferences.cube_plate {
        CubePlate::None => {}
        CubePlate::Circle => {
            let radius = size * 0.48;
            let bg_color = if is_dark {
                Color32::from_rgba_unmultiplied(22, 27, 34, (230.0 * opacity) as u8)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, (238.0 * opacity) as u8)
            };
            painter.circle_filled(center, radius, bg_color);
            painter.circle_stroke(center, radius, Stroke::new(1.0, t.border.gamma_multiply(opacity)));
        }
        CubePlate::Square => {
            let card_rect = box_rect.shrink(4.0 * scale);
            let bg_color = if is_dark {
                Color32::from_rgba_unmultiplied(22, 27, 34, (230.0 * opacity) as u8)
            } else {
                Color32::from_rgba_unmultiplied(246, 248, 250, (238.0 * opacity) as u8)
            };
            painter.rect_filled(card_rect, CornerRadius::same(12), bg_color);
            painter.rect_stroke(card_rect, CornerRadius::same(12), Stroke::new(1.0, t.border.gamma_multiply(opacity)), StrokeKind::Inside);
        }
    }

    let (right, up, back) = app.cam.basis();
    let perspective = app.cam.fov > 0.0;
    let pointer_pos = ui.input(|i| i.pointer.hover_pos()).filter(|p| box_rect.contains(*p));

    let text_color = if is_dark {
        Color32::from_rgba_unmultiplied(201, 209, 217, (240.0 * opacity) as u8)
    } else {
        Color32::from_rgba_unmultiplied(101, 109, 118, (240.0 * opacity) as u8)
    };

    // Draw compass ring BEHIND the cube when looking from above (pitch >= 0)
    let ring_hover_behind = if app.cam.pitch >= 0.0 {
        draw_compass_ring(app, &painter, center, size, scale, opacity, is_dark, (right, up, back), perspective, pointer_pos, text_color, t)
    } else {
        None
    };

    // XYZ Axes — drawn BEFORE the cube so front faces occlude the inner portion
    if app.preferences.cube_show_axes {
        let axes_def: [(&str, Vec3, Color32); 3] = [("X", Vec3::X, t.error), ("Y", Vec3::Y, t.accent), ("Z", Vec3::Z, t.warning)];

        let p_or = project(ORIGIN_PT, center, size, (right, up, back), perspective);

        for (lbl, dir_v, col) in axes_def {
            let p_end = project(ORIGIN_PT + dir_v * 1.95, center, size, (right, up, back), perspective);
            painter.line_segment([p_or, p_end], Stroke::new(1.6 * scale, col.gamma_multiply(opacity * 0.85)));

            // 2D Arrowhead at p_end pointing along axis direction
            let dx = p_end.x - p_or.x;
            let dy = p_end.y - p_or.y;
            let len = (dx * dx + dy * dy).sqrt();
            if len > 1.0 {
                let ux = dx / len;
                let uy = dy / len;
                let tip = p_end + vec2(ux * 8.0, uy * 8.0) * scale;
                let left = p_end - vec2(ux * 2.0 + uy * 4.0, uy * 2.0 - ux * 4.0) * scale;
                let right = p_end - vec2(ux * 2.0 - uy * 4.0, uy * 2.0 + ux * 4.0) * scale;
                painter.add(Shape::convex_polygon(vec![tip, left, right], col.gamma_multiply(opacity * 0.9), Stroke::NONE));
                painter.text(
                    p_end + vec2(ux * 20.0, uy * 20.0) * scale,
                    Align2::CENTER_CENTER,
                    lbl,
                    FontId::proportional(9.0 * scale),
                    col.gamma_multiply(opacity * 0.85),
                );
            } else {
                painter.text(
                    p_end + vec2(6.0 * scale, -6.0 * scale),
                    Align2::CENTER_CENTER,
                    lbl,
                    FontId::proportional(9.0 * scale),
                    col.gamma_multiply(opacity * 0.85),
                );
            }
        }

        // Origin marker — will be occluded by cube faces
        painter.circle_filled(p_or, 2.0 * scale, text_color.gamma_multiply(0.8));
    }

    // 2. Filleted Cube Mesh
    let cells = build_cube_mesh(app.preferences.cube_corners.radius());
    let base_rgb: [u8; 3] = if is_dark { [58, 66, 76] } else { [214, 219, 224] };

    struct VisCell<'a> {
        cell: &'a Cell,
        pts: [Pos2; 4],
        depth: f64,
        cols: [Color32; 4],
    }

    let mut vis_cells = Vec::new();
    for cell in &cells {
        let dot_back = cell.n.dot(back);
        let seen = if perspective { DIST * dot_back > 1.0 } else { dot_back > 0.002 };
        if !seen {
            continue;
        }

        let pts = [
            project(cell.v[0], center, size, (right, up, back), perspective),
            project(cell.v[1], center, size, (right, up, back), perspective),
            project(cell.v[2], center, size, (right, up, back), perspective),
            project(cell.v[3], center, size, (right, up, back), perspective),
        ];
        if signed_area(&pts).abs() < 0.05 {
            continue; // edge-on sliver, invisible anyway
        }

        let cols = [0usize, 1, 2, 3].map(|k| shade(cell.vn[k], back, base_rgb, opacity, is_dark));
        vis_cells.push(VisCell { cell, pts, depth: cell.m.dot(back), cols });
    }
    vis_cells.sort_by(|a, b| a.depth.partial_cmp(&b.depth).unwrap_or(std::cmp::Ordering::Equal));

    // Determine hovered region
    let mut hovered_d: Option<Vec3> = None;
    if let Some(p) = pointer_pos {
        for vc in vis_cells.iter().rev() {
            if in_poly(p, &vc.pts) {
                hovered_d = Some(vc.cell.d);
                break;
            }
        }
    }

    // Determine currently aligned view region
    let cur_d: Option<Vec3> = vis_cells.iter().find_map(|vc| {
        let norm_d = vc.cell.d * (1.0 / (vc.cell.d.x * vc.cell.d.x + vc.cell.d.y * vc.cell.d.y + vc.cell.d.z * vc.cell.d.z).sqrt());
        if norm_d.dot(back) > 0.9999 { Some(vc.cell.d) } else { None }
    });

    // Shaded cells: one mesh, already sorted back-to-front
    let mut fill_mesh = Mesh::default();
    for vc in &vis_cells {
        push_quad_gradient(&mut fill_mesh, &vc.pts, &vc.cols);
    }
    painter.add(Shape::mesh(fill_mesh));

    // Edges: silhouette (1 visible cell) + faint seams between view regions
    let stroke_color = if is_dark {
        Color32::from_rgba_unmultiplied(139, 148, 158, (200.0 * opacity) as u8)
    } else {
        Color32::from_rgba_unmultiplied(140, 149, 159, (200.0 * opacity) as u8)
    };
    let qkey = |p: Pos2| -> (i32, i32) { ((p.x * 2.0).round() as i32, (p.y * 2.0).round() as i32) };
    let region_id = |d: Vec3| -> i32 { (d.x.round() as i32 + 1) * 9 + (d.y.round() as i32 + 1) * 3 + (d.z.round() as i32 + 1) };

    // key -> (a, b, count, region of first cell, borders two regions)
    let mut edge_counts: HashMap<((i32, i32), (i32, i32)), (Pos2, Pos2, usize, i32, bool)> = HashMap::new();
    for vc in &vis_cells {
        let rid = region_id(vc.cell.d);
        for e in 0..4 {
            let a = vc.pts[e];
            let b = vc.pts[(e + 1) % 4];
            if (b - a).length_sq() < 0.25 {
                continue;
            }
            let (ka, kb) = (qkey(a), qkey(b));
            let key = if ka <= kb { (ka, kb) } else { (kb, ka) };
            edge_counts
                .entry(key)
                .and_modify(|en| {
                    en.2 += 1;
                    if en.3 != rid {
                        en.4 = true;
                    }
                })
                .or_insert((a, b, 1, rid, false));
        }
    }
    let outline_stroke = Stroke::new(1.5 * scale, stroke_color);
    let seam_stroke = Stroke::new(1.0, stroke_color.gamma_multiply(0.45));
    for (_, (a, b, count, _, is_seam)) in edge_counts {
        if count == 1 {
            painter.line_segment([a, b], outline_stroke);
        } else if is_seam {
            painter.line_segment([a, b], seam_stroke);
        }
    }

    // Hover / current-view highlight
    let accent = t.accent.gamma_multiply(opacity);
    let mut hl_mesh = Mesh::default();
    for vc in &vis_cells {
        let is_hov = hovered_d.is_some_and(|hd| (hd - vc.cell.d).length() < 1e-3);
        let is_cur = cur_d.is_some_and(|cd| (cd - vc.cell.d).length() < 1e-3);
        if is_hov {
            push_quad(&mut hl_mesh, &vc.pts, accent.gamma_multiply(0.34));
        } else if is_cur {
            push_quad(&mut hl_mesh, &vc.pts, accent.gamma_multiply(0.16));
        }
    }
    painter.add(Shape::mesh(hl_mesh));

    // 3. Face Text Stamping
    let faces: [(&str, Vec3, Vec3, Vec3); 6] = [
        ("FRONT", Vec3::new(0.0, -1.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
        ("BACK", Vec3::new(0.0, 1.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
        ("RIGHT", Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
        ("LEFT", Vec3::new(-1.0, 0.0, 0.0), Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
        ("TOP", Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)),
        ("BOTTOM", Vec3::new(0.0, 0.0, -1.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, -1.0, 0.0)),
    ];

    for (name, n, r, u) in faces {
        let facing = n.dot(back);
        if facing < 0.25 {
            continue; // too foreshortened to read
        }
        let fade = ((facing - 0.25) / 0.45).clamp(0.0, 1.0) as f32;
        let p_c = project(n, center, size, (right, up, back), perspective);

        // Follow the face's projected "right" axis, keeping the text upright.
        let dir = project(n + r * 0.5, center, size, (right, up, back), perspective) - p_c;
        let mut angle = dir.y.atan2(dir.x);
        if angle > std::f32::consts::FRAC_PI_2 {
            angle -= std::f32::consts::PI;
        } else if angle < -std::f32::consts::FRAC_PI_2 {
            angle += std::f32::consts::PI;
        }

        if name == "TOP" {
            // Tanit head stamp on TOP face
            let p_u = project(n + u * 0.3, center, size, (right, up, back), perspective);
            painter.circle_filled(p_u, 3.0 * scale, accent.gamma_multiply(0.4 * fade));
        }

        let col = text_color.gamma_multiply(fade);
        let font = 10.0 * scale * (0.65 + 0.35 * facing as f32);
        let galley = painter.layout_no_wrap(name.to_owned(), FontId::proportional(font), col);
        let rot = emath::Rot2::from_angle(angle);
        let pos = p_c - rot * (galley.size() * 0.5); // rotation pivots on the top-left corner
        painter.add(epaint::TextShape::new(pos, galley, col).with_angle(angle));
    }

    // Draw compass ring IN FRONT of the cube when looking from below (pitch < 0)
    let ring_hover_front = if app.cam.pitch < 0.0 {
        draw_compass_ring(app, &painter, center, size, scale, opacity, is_dark, (right, up, back), perspective, pointer_pos, text_color, t)
    } else {
        None
    };

    let letter_hover = ring_hover_behind.or(ring_hover_front);

    // Cursor feedback
    if orbiting {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if hovered_d.is_some() || letter_hover.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    // 6. Overlay Buttons (vc-home, vc-turn, vc-more)
    let (home_pos, turn_pos, more_pos) = if app.preferences.cube_show_ring {
        (
            box_rect.min + vec2(4.0, 4.0) * scale,
            pos2(box_rect.max.x - 26.0 * scale, box_rect.min.y + 4.0 * scale),
            box_rect.max - vec2(26.0, 26.0) * scale,
        )
    } else {
        // When compass ring is OFF, position buttons much closer to the cube!
        (center + vec2(-46.0, -46.0) * scale, center + vec2(24.0, -46.0) * scale, center + vec2(24.0, 24.0) * scale)
    };

    let home_bounds = Rect::from_min_size(home_pos, vec2(22.0, 22.0) * scale);
    let turn_bounds = Rect::from_min_size(turn_pos, vec2(22.0, 22.0) * scale);
    let more_bounds = Rect::from_min_size(more_pos, vec2(22.0, 22.0) * scale);

    // Home button
    let home_res = ui.interact(home_bounds, ui.scope_id().with("vc_home"), Sense::click()).backing_on_hover_text("Home view (H)");
    if home_res.hovered() {
        painter.rect_filled(home_bounds, CornerRadius::same(4), t.surface_fill);
    }
    icons::paint_icon(&painter, home_bounds.shrink(3.0 * scale), "home", 0.9);
    if home_res.clicked() {
        app.animate_view("home");
    }

    // Turn 180° button
    let turn_res = ui.interact(turn_bounds, ui.scope_id().with("vc_turn"), Sense::click()).backing_on_hover_text("Turn around 180° (T)");
    if turn_res.hovered() {
        painter.rect_filled(turn_bounds, CornerRadius::same(4), t.surface_fill);
    }
    icons::paint_icon(&painter, turn_bounds.shrink(3.0 * scale), "turn_around", 0.9);
    if turn_res.clicked() {
        let camera = app.cam_anim.as_ref().map_or(app.cam, |a| a.to);
        let _ = app.run("view.navigate", json!({ "camera": camera, "action": "turn_around", "fit": app.preferences.navigator_fit }));
    }

    // Options menu button (vc-more)
    let more_res = ui.interact(more_bounds, ui.scope_id().with("vc_more"), Sense::click()).backing_on_hover_text("View options");
    if more_res.hovered() {
        painter.rect_filled(more_bounds, CornerRadius::same(4), t.surface_fill);
    }
    icons::paint_icon(&painter, more_bounds.shrink(4.0 * scale), "chevron", 0.9);

    let menu_id = ui.scope_id().with("vc_menu");
    let mut menu_open: bool = ui.data_mut(|d| d.get_temp(menu_id).unwrap_or(false));
    if more_res.clicked() {
        menu_open = !menu_open;
        ui.data_mut(|d| d.insert_temp(menu_id, menu_open));
    }

    if menu_open {
        let popup_rect = Rect::from_min_size(more_bounds.left_bottom() + vec2(-120.0, 4.0), vec2(150.0, 160.0));
        let response = ui.interact(popup_rect, menu_id, Sense::click());
        let p_painter = ui.painter_at(popup_rect.expand(2.0));
        p_painter.rect_filled(popup_rect, CornerRadius::same(8), t.panel);
        p_painter.rect_stroke(popup_rect, CornerRadius::same(8), Stroke::new(1.0, t.border), StrokeKind::Inside);

        let mut item_rect = Rect::from_min_size(popup_rect.min + vec2(6.0, 6.0), vec2(138.0, 26.0));

        let render_item = |ui: &mut egui::Ui, item_rect: Rect, label: &str, is_checked: bool| -> bool {
            let res = ui.interact(item_rect, ui.scope_id().with(label), Sense::click());
            let painter = ui.painter();
            if res.hovered() {
                painter.rect_filled(item_rect, CornerRadius::same(4), t.surface_fill);
            }
            let check_mark = if is_checked { "✓ " } else { "  " };
            painter.text(item_rect.min + vec2(8.0, 13.0), Align2::LEFT_CENTER, format!("{check_mark}{label}"), FontId::proportional(12.0), t.text);
            res.clicked()
        };

        if render_item(ui, item_rect, "Home view", false) {
            app.animate_view("home");
            ui.data_mut(|d| d.insert_temp(menu_id, false));
        }
        item_rect = item_rect.translate(vec2(0.0, 28.0));

        let is_persp = app.cam.fov > 0.0;
        if render_item(ui, item_rect, "Perspective", is_persp) {
            let _ = app.run("view.projection", json!({ "projection": "perspective" }));
            ui.data_mut(|d| d.insert_temp(menu_id, false));
        }
        item_rect = item_rect.translate(vec2(0.0, 28.0));

        if render_item(ui, item_rect, "Parallel", !is_persp) {
            let _ = app.run("view.projection", json!({ "projection": "orthographic" }));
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

    // 7. Click on Cube Region / Cardinal Letter (when not orbiting/dragging)
    let primary_clicked = ui.input(|i| i.pointer.primary_clicked()) && !orbiting && !home_res.clicked() && !turn_res.clicked() && !more_res.clicked();

    if primary_clicked && pointer_pos.is_some() {
        if let Some(ch) = letter_hover {
            let card_dir = match ch {
                'N' => Vec3::new(0.0, 1.0, 0.0),
                'E' => Vec3::new(1.0, 0.0, 0.0),
                'S' => Vec3::new(0.0, -1.0, 0.0),
                'W' => Vec3::new(-1.0, 0.0, 0.0),
                _ => Vec3::Y,
            };
            navigator_controls::navigate(app, None, Some(card_dir), None, navigator_controls::custom_pivot(app));
        } else if let Some(hd) = hovered_d {
            navigator_controls::navigate(app, None, Some(hd), None, navigator_controls::custom_pivot(app));
        }
    }
}
