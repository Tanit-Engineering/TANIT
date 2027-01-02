//! Deterministic geometry maths for CAD animation: spline trajectories, arc-length
//! resampling, axis-angle pivot transforms, look-at camera angles, focal-length conversion,
//! and explosion separation vectors.
//!
//! All transcendentals route through [`crate::det`] so every platform produces identical bits.
//! No panics, no recursion, no allocations beyond caller-requested polyline buffers.

use cad_values::Vec3;

use crate::det;

/// Column-major 4×4 affine matrix (`m[col][row]`), matching `tanit_doc::Mat`.
pub type ColMat4 = [[f64; 4]; 4];

/// The identity column-major matrix.
pub const IDENTITY_COL_MAT4: ColMat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Evaluate a scalar easing curve at normalized parameter `t` in `[0, 1]`.
#[must_use]
pub fn ease_linear(t: f64) -> f64 {
    t.clamp(0.0, 1.0)
}

/// Quadratic ease-in.
#[must_use]
pub fn ease_in(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t
}

/// Quadratic ease-out.
#[must_use]
pub fn ease_out(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

/// Cubic Hermite ease-in-out (smoothstep).
#[must_use]
pub fn ease_in_out(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Quintic smootherstep for ultra-smooth cinematic transitions.
#[must_use]
pub fn ease_smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Linearly interpolate between two 3D points.
#[must_use]
pub fn lerp_vec3(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    Vec3::new(
        a.x + (b.x - a.x) * t,
        a.y + (b.y - a.y) * t,
        a.z + (b.z - a.z) * t,
    )
}

/// Safe Euclidean length of a vector.
#[must_use]
pub fn vec3_len(v: Vec3) -> f64 {
    det::sqrt(v.x * v.x + v.y * v.y + v.z * v.z)
}

/// Safe unit normalization; returns `None` if zero or non-finite.
#[must_use]
pub fn vec3_normalize(v: Vec3) -> Option<Vec3> {
    let len = vec3_len(v);
    if !len.is_finite() || len <= 1e-12 {
        return None;
    }
    Some(Vec3::new(v.x / len, v.y / len, v.z / len))
}

/// Distance between two 3D points.
#[must_use]
pub fn vec3_dist(a: Vec3, b: Vec3) -> f64 {
    vec3_len(Vec3::new(b.x - a.x, b.y - a.y, b.z - a.z))
}

/// Dot product of two 3D vectors.
#[must_use]
pub fn vec3_dot(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// Cross product of two 3D vectors.
#[must_use]
pub fn vec3_cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// Evaluate a cardinal/Catmull-Rom cubic spline segment between `p1` and `p2`.
///
/// `tension` controls curvature: `0.5` is standard Catmull-Rom, `0.0` approaches straight
/// segments, `1.0` produces fuller curves. Clamped to `[0.0, 1.5]`.
#[must_use]
pub fn catmull_rom_point(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f64, tension: f64) -> Vec3 {
    let t = t.clamp(0.0, 1.0);
    let s = tension.clamp(0.0, 1.5);
    let t2 = t * t;
    let t3 = t2 * t;
    let m1 = Vec3::new((p2.x - p0.x) * s, (p2.y - p0.y) * s, (p2.z - p0.z) * s);
    let m2 = Vec3::new((p3.x - p1.x) * s, (p3.y - p1.y) * s, (p3.z - p1.z) * s);
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    Vec3::new(
        h00 * p1.x + h10 * m1.x + h01 * p2.x + h11 * m2.x,
        h00 * p1.y + h10 * m1.y + h01 * p2.y + h11 * m2.y,
        h00 * p1.z + h10 * m1.z + h01 * p2.z + h11 * m2.z,
    )
}

/// Sample a smooth curve through `control_points`.
///
/// - Fewer than 2 points returns a copy of `control_points`.
/// - 2 points returns the straight segment sampled at `samples_per_seg + 1` points.
/// - 3+ points uses cardinal Catmull-Rom interpolation. When `closed` is `true`, the curve
///   loops cleanly from the last point back to the first.
#[must_use]
pub fn sample_spline(
    control_points: &[Vec3],
    closed: bool,
    tension: f64,
    samples_per_seg: usize,
) -> Vec<Vec3> {
    let n = control_points.len();
    if n < 2 {
        return control_points.to_vec();
    }
    let steps = samples_per_seg.clamp(2, 128);
    if n == 2 && !closed {
        let (a, b) = (control_points[0], control_points[1]);
        return (0..=steps)
            .map(|i| lerp_vec3(a, b, i as f64 / steps as f64))
            .collect();
    }
    let seg_count = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(seg_count.saturating_mul(steps).saturating_add(1));
    let get = |idx: isize| -> Vec3 {
        if closed {
            let m = n as isize;
            let wrapped = idx.rem_euclid(m) as usize;
            control_points.get(wrapped).copied().unwrap_or(Vec3::ZERO)
        } else {
            let clamped = idx.clamp(0, n as isize - 1) as usize;
            control_points.get(clamped).copied().unwrap_or(Vec3::ZERO)
        }
    };
    for seg in 0..seg_count {
        let i = seg as isize;
        let p0 = get(i - 1);
        let p1 = get(i);
        let p2 = get(i + 1);
        let p3 = get(i + 2);
        let first = usize::from(seg > 0);
        for s in first..=steps {
            let t = s as f64 / steps as f64;
            out.push(catmull_rom_point(p0, p1, p2, p3, t, tension));
        }
    }
    out
}

/// Total Euclidean arc length of a polyline.
#[must_use]
pub fn polyline_length(points: &[Vec3]) -> f64 {
    points.windows(2).map(|w| vec3_dist(w[0], w[1])).sum()
}

/// Evaluate position and unit tangent along a polyline at normalized arc-length fraction `u` in
/// `[0, 1]`. Returns `None` if `points` is empty.
#[must_use]
pub fn sample_polyline_at(points: &[Vec3], u: f64) -> Option<(Vec3, Vec3)> {
    let first = *points.first()?;
    let last = *points.last()?;
    if points.len() == 1 {
        return Some((first, Vec3::Y));
    }
    let total = polyline_length(points);
    if !total.is_finite() || total <= 1e-12 {
        return Some((first, Vec3::Y));
    }
    let target_s = u.clamp(0.0, 1.0) * total;
    let mut accum = 0.0;
    for w in points.windows(2) {
        let seg_len = vec3_dist(w[0], w[1]);
        if seg_len <= 1e-12 {
            continue;
        }
        if accum + seg_len >= target_s {
            let local_t = ((target_s - accum) / seg_len).clamp(0.0, 1.0);
            let pos = lerp_vec3(w[0], w[1], local_t);
            let dir = Vec3::new(
                (w[1].x - w[0].x) / seg_len,
                (w[1].y - w[0].y) / seg_len,
                (w[1].z - w[0].z) / seg_len,
            );
            return Some((pos, dir));
        }
        accum += seg_len;
    }
    let prev = points.get(points.len().saturating_sub(2)).copied().unwrap_or(first);
    let tangent = vec3_normalize(Vec3::new(last.x - prev.x, last.y - prev.y, last.z - prev.z))
        .unwrap_or(Vec3::Y);
    Some((last, tangent))
}

/// Generate a circular/helical orbit polyline around `center` at `radius` and elevation offsets.
#[must_use]
pub fn orbit_polyline(
    center: Vec3,
    radius: f64,
    start_angle_rad: f64,
    sweep_rad: f64,
    height_start: f64,
    height_end: f64,
    z_up: bool,
    segments: usize,
) -> Vec<Vec3> {
    let segs = segments.clamp(4, 256);
    let r = radius.max(1e-3);
    (0..=segs)
        .map(|i| {
            let u = i as f64 / segs as f64;
            let a = start_angle_rad + sweep_rad * u;
            let (sa, ca) = det::sin_cos(a);
            let h = height_start + (height_end - height_start) * u;
            if z_up {
                Vec3::new(center.x + r * sa, center.y - r * ca, center.z + h)
            } else {
                Vec3::new(center.x + r * sa, center.y + h, center.z + r * ca)
            }
        })
        .collect()
}

/// Column-major 4×4 product `a * b` (`m[col][row]`).
#[must_use]
pub fn mul_col_major(a: &ColMat4, b: &ColMat4) -> ColMat4 {
    let mut r = [[0.0; 4]; 4];
    for (c, col) in r.iter_mut().enumerate() {
        for (row, cell) in col.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[k][row] * b[c][k]).sum();
        }
    }
    r
}

/// Transform a point by a column-major 4×4 affine matrix.
#[must_use]
pub fn apply_col_major_point(m: &ColMat4, p: Vec3) -> Vec3 {
    Vec3::new(
        m[0][0] * p.x + m[1][0] * p.y + m[2][0] * p.z + m[3][0],
        m[0][1] * p.x + m[1][1] * p.y + m[2][1] * p.z + m[3][1],
        m[0][2] * p.x + m[1][2] * p.y + m[2][2] * p.z + m[3][2],
    )
}

/// Build a pure translation matrix in column-major order.
#[must_use]
pub const fn translation_col_major(t: Vec3) -> ColMat4 {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [t.x, t.y, t.z, 1.0],
    ]
}

/// Build a scale matrix in column-major order.
#[must_use]
pub const fn scale_col_major(s: Vec3) -> ColMat4 {
    [
        [s.x, 0.0, 0.0, 0.0],
        [0.0, s.y, 0.0, 0.0],
        [0.0, 0.0, s.z, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Rodrigues rotation matrix (column-major) about arbitrary unit/non-unit `axis` by `angle_rad`.
/// Returns identity if `axis` is zero/non-finite or `angle_rad` is not finite.
#[must_use]
pub fn rodrigues_col_major(axis: Vec3, angle_rad: f64) -> ColMat4 {
    if !angle_rad.is_finite() || angle_rad.abs() <= 1e-15 {
        return IDENTITY_COL_MAT4;
    }
    let Some(u) = vec3_normalize(axis) else {
        return IDENTITY_COL_MAT4;
    };
    let (s, c) = det::sin_cos(angle_rad);
    let t = 1.0 - c;
    let (x, y, z) = (u.x, u.y, u.z);
    // Column-major: m[col][row]
    [
        [t * x * x + c, t * x * y + s * z, t * x * z - s * y, 0.0],
        [t * x * y - s * z, t * y * y + c, t * y * z + s * x, 0.0],
        [t * x * z + s * y, t * y * z - s * x, t * z * z + c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Compose an animation delta matrix around world `pivot`:
/// `T(translation) * T(pivot) * R(axis, angle_rad) * S(scale) * T(-pivot)`.
#[must_use]
pub fn compose_pivot_transform(
    pivot: Vec3,
    translation: Vec3,
    axis: Vec3,
    angle_rad: f64,
    scale: Vec3,
) -> ColMat4 {
    let safe_scale = Vec3::new(
        if scale.x.is_finite() && scale.x.abs() > 1e-4 { scale.x } else { 1.0 },
        if scale.y.is_finite() && scale.y.abs() > 1e-4 { scale.y } else { 1.0 },
        if scale.z.is_finite() && scale.z.abs() > 1e-4 { scale.z } else { 1.0 },
    );
    let to_origin = translation_col_major(Vec3::new(-pivot.x, -pivot.y, -pivot.z));
    let sc = scale_col_major(safe_scale);
    let rot = rodrigues_col_major(axis, angle_rad);
    let back = translation_col_major(Vec3::new(
        pivot.x + translation.x,
        pivot.y + translation.y,
        pivot.z + translation.z,
    ));
    mul_col_major(&back, &mul_col_major(&rot, &mul_col_major(&sc, &to_origin)))
}

/// Unwrap `angle` by multiples of `2π` to be as close as possible to `reference`,
/// preventing sudden 360° flips during camera path playback.
#[must_use]
pub fn unwrap_angle_near(angle: f64, reference: f64) -> f64 {
    let tau = std::f64::consts::TAU;
    if !angle.is_finite() || !reference.is_finite() {
        return angle;
    }
    let delta = (angle - reference + std::f64::consts::PI).rem_euclid(tau) - std::f64::consts::PI;
    reference + delta
}

/// Convert a camera position (`eye`) and look-at target (`target`) into TANIT's spherical
/// `(yaw, pitch, distance)` coordinates matching `tanit_viewport::Camera::back`.
///
/// If `z_up` is true, Z is up and yaw=0 looks along +Y (eye on -Y side).
/// If `z_up` is false, Y is up and yaw=0 looks along -Z (eye on +Z side).
/// If `prev_yaw` is supplied, the returned yaw is unwrapped continuously near it.
#[must_use]
pub fn look_at_angles(
    eye: Vec3,
    target: Vec3,
    z_up: bool,
    prev_yaw: Option<f64>,
) -> Option<(f64, f64, f64)> {
    let diff = Vec3::new(eye.x - target.x, eye.y - target.y, eye.z - target.z);
    let distance = vec3_len(diff);
    if !distance.is_finite() || distance <= 1e-6 {
        return None;
    }
    let bx = diff.x / distance;
    let by = diff.y / distance;
    let bz = diff.z / distance;
    let (fx, fy, fz) = if z_up { (bx, by, bz) } else { (bx, -bz, by) };
    let lim = std::f64::consts::FRAC_PI_2 - 1e-5;
    let pitch = det::asin(fz.clamp(-1.0, 1.0)).clamp(-lim, lim);
    let raw_yaw = if fx * fx + fy * fy > 1e-12 {
        det::atan2(-fx, -fy)
    } else {
        prev_yaw.unwrap_or(0.0)
    };
    let yaw = match prev_yaw {
        Some(prev) => unwrap_angle_near(raw_yaw, prev),
        None => raw_yaw,
    };
    Some((yaw, pitch, distance))
}

/// Compute a clean unit outward explosion direction for a component centred at `part_center`
/// relative to `assembly_center`. When two centres coincide, distributes directions along
/// distinct deterministic axes based on `fallback_index`.
#[must_use]
pub fn auto_explode_direction(
    part_center: Vec3,
    assembly_center: Vec3,
    fallback_index: usize,
) -> Vec3 {
    let delta = Vec3::new(
        part_center.x - assembly_center.x,
        part_center.y - assembly_center.y,
        part_center.z - assembly_center.z,
    );
    if let Some(unit) = vec3_normalize(delta) {
        return unit;
    }
    const FALLBACK: [Vec3; 6] = [
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.0, 0.0, -1.0),
        Vec3::new(-1.0, 0.0, 0.0),
        Vec3::new(0.0, -1.0, 0.0),
    ];
    FALLBACK[fallback_index % FALLBACK.len()]
}

/// Convert a 35 mm full-frame equivalent focal length (mm, vertical sensor height 24 mm)
/// into vertical field of view (radians).
#[must_use]
pub fn fov_from_focal_length_mm(focal_mm: f64) -> f64 {
    let f = focal_mm.clamp(8.0, 400.0);
    (2.0 * det::atan(12.0 / f)).clamp(0.05, 2.8)
}

/// Convert vertical field of view (radians) into a 35 mm full-frame equivalent focal length (mm).
#[must_use]
pub fn focal_length_mm_from_fov(fov_rad: f64) -> f64 {
    let fov = fov_rad.clamp(0.05, 2.8);
    let t = det::tan(fov * 0.5);
    if !t.is_finite() || t <= 1e-6 {
        return 50.0;
    }
    (12.0 / t).clamp(8.0, 400.0)
}

/// Frame dimensions ensuring even values for H.264/YUV420p compatibility.
#[must_use]
pub fn even_video_dims(width: u32, height: u32) -> (u32, u32) {
    let w = (width.max(16) + 1) & !1;
    let h = (height.max(16) + 1) & !1;
    (w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_endpoints_and_monotonicity() {
        for f in [ease_linear, ease_in, ease_out, ease_in_out, ease_smooth] {
            assert!((f(0.0) - 0.0).abs() < 1e-12);
            assert!((f(1.0) - 1.0).abs() < 1e-12);
            assert!(f(0.25) <= f(0.5) && f(0.5) <= f(0.75));
        }
        assert!(ease_in(0.25) < 0.25);
        assert!(ease_out(0.25) > 0.25);
        assert!((ease_smooth(0.5) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn spline_sampling_and_arc_length() {
        let pts = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(20.0, 10.0, 0.0),
            Vec3::new(30.0, 10.0, 0.0),
        ];
        let poly = sample_spline(&pts, false, 0.5, 16);
        assert!(poly.len() > 20);
        assert!(vec3_dist(poly[0], pts[0]) < 1e-9);
        assert!(vec3_dist(*poly.last().unwrap(), pts[3]) < 1e-9);
        let len = polyline_length(&poly);
        assert!(len > 30.0);
        let (mid, tan) = sample_polyline_at(&poly, 0.5).unwrap();
        assert!(mid.x > 10.0 && mid.x < 20.0);
        assert!((vec3_len(tan) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn closed_spline_loops_to_start() {
        let pts = vec![
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(0.0, 10.0, 0.0),
            Vec3::new(-10.0, 0.0, 0.0),
            Vec3::new(0.0, -10.0, 0.0),
        ];
        let poly = sample_spline(&pts, true, 0.5, 12);
        assert!(vec3_dist(poly[0], *poly.last().unwrap()) < 1e-9);
    }

    #[test]
    fn rodrigues_pivot_rotation_90_deg_about_z() {
        let pivot = Vec3::new(10.0, 0.0, 0.0);
        let m = compose_pivot_transform(
            pivot,
            Vec3::new(0.0, 5.0, 0.0),
            Vec3::Z,
            std::f64::consts::FRAC_PI_2,
            Vec3::new(1.0, 1.0, 1.0),
        );
        // Point (11, 0, 0) is +1 X from pivot -> rotates to (10, 1, 0) -> translated to (10, 6, 0).
        let out = apply_col_major_point(&m, Vec3::new(11.0, 0.0, 0.0));
        assert!(vec3_dist(out, Vec3::new(10.0, 6.0, 0.0)) < 1e-9, "{out:?}");
    }

    #[test]
    fn look_at_roundtrip_and_unwrap() {
        let eye = Vec3::new(0.0, -100.0, 0.0);
        let target = Vec3::ZERO;
        let (yaw, pitch, dist) = look_at_angles(eye, target, true, None).unwrap();
        assert!(yaw.abs() < 1e-9, "yaw={yaw}");
        assert!(pitch.abs() < 1e-9, "pitch={pitch}");
        assert!((dist - 100.0).abs() < 1e-9);
        let unwrapped = unwrap_angle_near(0.1, std::f64::consts::TAU - 0.1);
        assert!((unwrapped - (std::f64::consts::TAU + 0.1)).abs() < 1e-9);
    }

    #[test]
    fn focal_length_fov_roundtrip() {
        let fov = fov_from_focal_length_mm(50.0);
        let back = focal_length_mm_from_fov(fov);
        assert!((back - 50.0).abs() < 1e-6);
    }

    #[test]
    fn auto_explode_handles_coincident_centres() {
        let d0 = auto_explode_direction(Vec3::ZERO, Vec3::ZERO, 0);
        let d1 = auto_explode_direction(Vec3::ZERO, Vec3::ZERO, 1);
        assert!((vec3_len(d0) - 1.0).abs() < 1e-9);
        assert!((vec3_len(d1) - 1.0).abs() < 1e-9);
        assert!(vec3_dist(d0, d1) > 1.0);
    }
}
