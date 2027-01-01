//! Custom TANIT mouse pointer overlay.
//!
//! Uses OS-level hardware custom cursor (`ctx.set_cursor_image` -> `winit::window::CustomCursor`)
//! so the green TANIT pointer is managed by the OS hardware compositor plane with zero latency
//! even during heavy CAD model loading and rendering.
//!
//! Automatically inverts colors on light themes / white viewports (White fill with Green outline)
//! and maintains a compact, 25% scaled down cursor size for precision editing.

use crate::SolveApp;
use egui::{CustomCursorImage, Vec2, vec2};
use std::sync::Arc;
use std::sync::OnceLock;

/// Evaluate a cubic Bézier curve at parameter `t` in [0, 1].
fn cubic_bezier(p0: Vec2, c1: Vec2, c2: Vec2, p1: Vec2, t: f32) -> Vec2 {
    let mt = 1.0 - t;
    p0 * (mt * mt * mt) + c1 * (3.0 * mt * mt * t) + c2 * (3.0 * mt * t * t) + p1 * (t * t * t)
}

/// Push `steps` points along a cubic Bézier curve into `out`.
fn sample_cubic(p0: Vec2, c1: Vec2, c2: Vec2, p1: Vec2, steps: usize, out: &mut Vec<Vec2>) {
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        out.push(cubic_bezier(p0, c1, c2, p1, t));
    }
}

/// Generate and cache smooth high-resolution relative vertices offset from hotspot at (6.2, 4.3).
fn cursor_polygon_relative() -> &'static [Vec2] {
    static CACHED_POINTS: OnceLock<Vec<Vec2>> = OnceLock::new();
    CACHED_POINTS.get_or_init(|| {
        let mut points = Vec::with_capacity(70);

        // Tip: M6.2 4.3 -> (0.0, 0.0)
        let p0 = vec2(0.0, 0.0);
        points.push(p0);

        // Line to L19.8 9.6 -> (13.6, 5.3)
        let p1 = vec2(13.6, 5.3);
        points.push(p1);

        // Cubic C21.0 10.1 21.0 11.8 19.7 12.2 -> (13.5, 7.9)
        let c1_1 = vec2(14.8, 5.8);
        let c1_2 = vec2(14.8, 7.5);
        let p2 = vec2(13.5, 7.9);
        sample_cubic(p1, c1_1, c1_2, p2, 12, &mut points);

        // Line to L14.6 13.7 -> (8.4, 9.4)
        let p3 = vec2(8.4, 9.4);
        points.push(p3);

        // Cubic C13.8 13.9 13.2 14.5 13.0 15.3 -> (6.8, 11.0)
        let c2_1 = vec2(7.6, 9.6);
        let c2_2 = vec2(7.0, 10.2);
        let p4 = vec2(6.8, 11.0);
        sample_cubic(p3, c2_1, c2_2, p4, 12, &mut points);

        // Line to L11.5 20.4 -> (5.3, 16.1)
        let p5 = vec2(5.3, 16.1);
        points.push(p5);

        // Cubic C11.1 21.7 9.4 21.7 8.9 20.5 -> (2.7, 16.2)
        let c3_1 = vec2(4.9, 17.4);
        let c3_2 = vec2(3.2, 17.4);
        let p6 = vec2(2.7, 16.2);
        sample_cubic(p5, c3_1, c3_2, p6, 12, &mut points);

        // Line to L3.9 6.3 -> (-2.3, 2.0)
        let p7 = vec2(-2.3, 2.0);
        points.push(p7);

        // Cubic C3.4 4.9 4.7 3.7 6.2 4.3 -> (0.0, 0.0)
        let c4_1 = vec2(-2.8, 0.6);
        let c4_2 = vec2(-1.5, -0.6);
        sample_cubic(p7, c4_1, c4_2, p0, 12, &mut points);

        points
    })
}

/// Point in polygon test using ray casting.
fn point_in_polygon(pt: Vec2, poly: &[Vec2]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        if ((poly[i].y > pt.y) != (poly[j].y > pt.y)) && (pt.x < (poly[j].x - poly[i].x) * (pt.y - poly[i].y) / (poly[j].y - poly[i].y) + poly[i].x) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Minimum distance from point `pt` to segment `ab`.
fn dist_to_segment(pt: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq == 0.0 {
        return (pt - a).length();
    }
    let t = ((pt - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a + ab * t;
    (pt - proj).length()
}

/// Minimum distance from point `pt` to polygon boundary.
fn dist_to_polygon_border(pt: Vec2, poly: &[Vec2]) -> f32 {
    let mut min_d = f32::MAX;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        min_d = min_d.min(dist_to_segment(pt, poly[j], poly[i]));
        j = i;
    }
    min_d
}

/// Generate a 48x48 RGBA bitmap cursor image for dark or light themes (25% smaller cursor scale = 1.01).
fn generate_cursor_bitmap(is_dark: bool) -> CustomCursorImage {
    let width = 48u16;
    let height = 48u16;
    let hotspot = [8u16, 6u16];
    let h_x = hotspot[0] as f32;
    let h_y = hotspot[1] as f32;

    let poly = cursor_polygon_relative();
    // 25% smaller cursor scale (reduced from 1.35 to 1.01)
    let scale = 1.01f32;
    let outline_width = 1.1f32;

    let fill_rgb = if is_dark { (34.0, 197.0, 94.0) } else { (255.0, 255.0, 255.0) };
    let stroke_rgb = if is_dark { (255.0, 255.0, 255.0) } else { (34.0, 197.0, 94.0) };

    let mut rgba = vec![0u8; width as usize * height as usize * 4];

    for y in 0..height {
        for x in 0..width {
            let mut sum_r = 0.0f32;
            let mut sum_g = 0.0f32;
            let mut sum_b = 0.0f32;
            let mut sum_a = 0.0f32;

            // 4x4 sub-pixel super-sampling
            for sy_step in 0..4 {
                for sx_step in 0..4 {
                    let sub_x = x as f32 + (sx_step as f32 + 0.5) / 4.0;
                    let sub_y = y as f32 + (sy_step as f32 + 0.5) / 4.0;

                    let rel = vec2((sub_x - h_x) / scale, (sub_y - h_y) / scale);
                    let shadow_rel = vec2((sub_x - h_x) / scale, (sub_y - h_y - 1.8) / scale);

                    let border_dist = dist_to_polygon_border(rel, poly) * scale;
                    let in_poly = point_in_polygon(rel, poly);
                    let in_shadow = point_in_polygon(shadow_rel, poly);

                    let (r, g, b, a) = if border_dist <= outline_width {
                        // Stroke outline
                        (stroke_rgb.0, stroke_rgb.1, stroke_rgb.2, 255.0)
                    } else if in_poly {
                        // Fill
                        (fill_rgb.0, fill_rgb.1, fill_rgb.2, 255.0)
                    } else if in_shadow || dist_to_polygon_border(shadow_rel, poly) * scale <= 1.5 {
                        // Drop shadow
                        (0.0, 0.0, 0.0, 110.0)
                    } else {
                        (0.0, 0.0, 0.0, 0.0)
                    };

                    sum_r += r;
                    sum_g += g;
                    sum_b += b;
                    sum_a += a;
                }
            }

            let idx = (y as usize * width as usize + x as usize) * 4;
            rgba[idx] = (sum_r / 16.0) as u8;
            rgba[idx + 1] = (sum_g / 16.0) as u8;
            rgba[idx + 2] = (sum_b / 16.0) as u8;
            rgba[idx + 3] = (sum_a / 16.0) as u8;
        }
    }

    CustomCursorImage { rgba: Arc::from(rgba), size: [width, height], hotspot }
}

/// Fetch cached hardware cursor image for dark theme.
fn tanit_hardware_cursor_dark() -> &'static CustomCursorImage {
    static DARK_CURSOR: OnceLock<CustomCursorImage> = OnceLock::new();
    DARK_CURSOR.get_or_init(|| generate_cursor_bitmap(true))
}

/// Fetch cached hardware cursor image for light theme / white viewport.
fn tanit_hardware_cursor_light() -> &'static CustomCursorImage {
    static LIGHT_CURSOR: OnceLock<CustomCursorImage> = OnceLock::new();
    LIGHT_CURSOR.get_or_init(|| generate_cursor_bitmap(false))
}

/// Check if the viewport or UI theme has a white or light background.
fn is_white_background(app: &SolveApp) -> bool {
    if !app.viewport_dark() || !tanit_theme::is_dark() {
        return true;
    }
    let fill = app.preferences.grid_fill.trim().to_ascii_lowercase();
    if fill == "#ffffff" || fill == "#e6eaf0" || fill == "#f3e9d2" || fill == "white" {
        return true;
    }
    false
}

/// Paint/apply the custom TANIT green cursor via OS hardware cursor image if `app.preferences.tanit_cursor` is enabled.
pub fn paint(app: &SolveApp, ctx: &egui::Context) {
    if !app.preferences.tanit_cursor {
        // Revert to standard system cursor when custom cursor is disabled
        ctx.set_cursor_image(None);
        return;
    }

    let Some(p) = ctx.pointer_latest_pos().or_else(|| ctx.pointer_hover_pos()) else {
        ctx.set_cursor_image(None);
        return;
    };
    if let Some(rect) = ctx.input(|i| i.raw.screen_rect)
        && !rect.contains(p)
    {
        ctx.set_cursor_image(None);
        return;
    }

    // Determine if viewport or theme is dark vs white/light
    let is_dark = !is_white_background(app);
    let cursor_img = if is_dark { tanit_hardware_cursor_dark() } else { tanit_hardware_cursor_light() };

    // Set OS-level hardware custom cursor!
    ctx.set_cursor_image(Some(cursor_img.clone()));
}
