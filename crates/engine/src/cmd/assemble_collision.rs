//! Interactive collision detection for Assemble mode drags and rotations.
//!
//! Reuses the BVH-indexed triangle [`Surface`], ray-parity inside test, edge-crossing check and
//! box tests from [`super::motion`], the intended-contact / declared-overlap resolver from
//! [`super::interference::Declared`], and the workspace [`Bvh`] from `tanit_geom`. Everything
//! expensive (placed body meshes, per-body BVHs, sample points/edges, and the static broad-phase
//! BVH) is built once when a drag or rotation begins; per-frame checks only transform the moving
//! bodies' bounding boxes and sample points/edges into each nearby static body's cached local
//! frame without rebuilding any BVH.
//!
//! Intended contacts (`doc.assembly.intended_contacts`), session-declared overlaps, bodies in
//! the same moving group, and pairs already overlapping when the interaction began are skipped
//! so valid contacts and seated joints do not lock the user out. Fast translations and large
//! rotations are subdivided along `[0, 1]` and refined with binary search on the first hitting
//! interval so parts stop at the last collision-free pose without tunneling.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use cad_values::Vec3;
use tanit_doc::{Document, Mat, apply_point, mat_inverse, mat_mul, rigid};
use tanit_geom::prelude::*;
use tanit_geom::{Aabb3, Bvh};
use tanit_kernel::MeshTolerance;

use super::interference::Declared;
use super::motion::{Surface, boxes_apart, crossing, sample_cap, tris};
use crate::Session;

/// Maximum motion subdivisions along a single drag/rotation step to prevent tunneling.
const MAX_SUBDIV: usize = 8;

/// Binary search refinement steps inside the first colliding interval (runs only when blocked).
const REFINE_STEPS: usize = 10;

/// Minimum fraction of a requested move that counts as non-zero movement.
const MIN_SAFE_T: f64 = 1e-6;

/// Sample point cap per body for responsive interactive collision in large assemblies.
const INTERACTIVE_SAMPLE_CAP: usize = 1_500;

/// Edge cap per body for interactive face-crossing checks (avoids excessive segment queries).
const INTERACTIVE_EDGE_CAP: usize = 750;

/// Maximum contact samples collected once at the final blocked pose to classify Point/Line/Plane.
const MAX_CONTACT_SAMPLES: usize = 64;

/// Geometric shape of the detected contact region, classified from the colliding sample points.
#[derive(Clone, Debug, PartialEq)]
pub enum ContactShape {
    /// Single contact point or tight cluster.
    Point(Vec3),
    /// Linear contact (edge-to-face or collinear seam).
    Line([Vec3; 2]),
    /// Planar/area contact (face-to-face overlap), represented by its world-space corners.
    Plane(Vec<Vec3>),
}

/// Outcome of testing a requested translation or rotation against the static assembly.
#[derive(Clone, Debug, PartialEq)]
pub enum MotionCheck {
    /// The full requested move is collision-free.
    Clear,
    /// The move would enter a collision; `safe_t` in `[0.0, 1.0)` is the last collision-free
    /// fraction of the requested move, `body` is the name of the obstructing body, and `contact`
    /// describes the world-space contact point, line, or plane.
    Blocked { safe_t: f64, body: String, contact: Option<ContactShape> },
}

/// Cached geometry for one body in its drag-start world frame.
struct CachedBody {
    name: String,
    bounds: Aabb3,
    /// Tessellation chord tolerance used to build this body's contact mesh.
    chord: f64,
    surface: Surface,
    /// Sample points (vertices, triangle centres) in the drag-start world frame.
    pts: Vec<Vec3>,
    /// Mesh edges in the drag-start world frame for plate/face-crossing detection.
    edges: Vec<(Vec3, Vec3)>,
}

impl CachedBody {
    fn from_placed(name: String, body: &tanit_kernel::Body) -> Option<Self> {
        let size = body.size();
        if !size.is_finite() || size <= 0.0 {
            return None;
        }
        let chord = (size * 1e-3).max(1e-3);
        let mesh = body.mesh(&MeshTolerance::chord(chord)).ok()?;
        let bounds = mesh.bounds();
        if bounds.is_empty() || !bounds.min.is_finite() || !bounds.max.is_finite() {
            return None;
        }
        let triangles = tris(&mesh);
        if triangles.is_empty() {
            return None;
        }
        let cap = sample_cap().min(INTERACTIVE_SAMPLE_CAP);
        let edge_cap = sample_cap().min(INTERACTIVE_EDGE_CAP);
        let mut pts: Vec<Vec3> = mesh.positions.clone();
        let mut edges: Vec<(Vec3, Vec3)> = Vec::new();
        // Stride sampling if a high-poly body exceeds `cap` so coverage stays uniform.
        let tri_stride = (triangles.len() / cap.max(1)).max(1);
        for [p, q, r] in triangles.iter().step_by(tri_stride) {
            if pts.len() < cap {
                pts.push((*p + *q + *r) * (1.0 / 3.0));
            }
            if edges.len() < edge_cap {
                edges.push((*p, *q));
                edges.push((*q, *r));
                edges.push((*r, *p));
            }
        }
        pts.truncate(cap);
        edges.truncate(edge_cap);
        let surface = Surface::new(triangles);
        Some(Self { name, bounds, chord, surface, pts, edges })
    }

    fn min_extent(&self) -> f64 {
        let s = self.bounds.size();
        s.x.min(s.y).min(s.z).max(0.0)
    }
}

/// Local bounding regions of a body pair that were already overlapping when the drag began.
/// Keeping exclusion scoped to these small local zones lets a slightly overlapping hinge pin or
/// seated contact rotate smoothly without locking at `t = 0`, while any *new* part of the moving
/// body entering the other body (for example an arm swinging into its base wall) still blocks.
#[derive(Default)]
struct InitialOverlap {
    zone_a: Aabb3,
    zone_b: Aabb3,
}

impl InitialOverlap {
    fn capture(a: &CachedBody, b: &CachedBody, tol: f64) -> Option<Self> {
        let identity = tanit_doc::IDENTITY;
        let zone_a = penetrating_zone(&a.pts, &a.edges, &identity, &b.surface, b.bounds, tol);
        let zone_b = penetrating_zone(&b.pts, &b.edges, &identity, &a.surface, a.bounds, tol);
        if zone_a.is_empty() && zone_b.is_empty() {
            None
        } else {
            let pad_a = (zone_a.size().len() * 0.15).max(tol * 6.0);
            let pad_b = (zone_b.size().len() * 0.15).max(tol * 6.0);
            Some(Self {
                zone_a: if zone_a.is_empty() { Aabb3::EMPTY } else { zone_a.inflated(pad_a) },
                zone_b: if zone_b.is_empty() { Aabb3::EMPTY } else { zone_b.inflated(pad_b) },
            })
        }
    }
}

/// Reusable collision checker cached for the duration of one Assemble mode drag or rotation.
pub struct AssembleCollider {
    /// Bodies that move together during the interaction (in their drag-start world frame).
    moving: Vec<CachedBody>,
    /// Union bounding box of `moving` in the drag-start world frame.
    moving_bounds: Aabb3,
    /// Characteristic step size used to subdivide fast moves and prevent tunneling.
    step_size: f64,
    /// All other visible solid bodies (in their drag-start world frame).
    statics: Vec<CachedBody>,
    /// Broad-phase BVH over `statics`' bounding boxes.
    static_bvh: Bvh,
    /// Pairs `(moving_idx, static_idx)` to skip unconditionally (intended contacts / declared
    /// overlaps).
    ignored_pairs: HashSet<(usize, usize)>,
    /// Pre-existing overlapping samples for pairs that already touched/overlapped at drag start.
    initial_overlaps: HashMap<(usize, usize), InitialOverlap>,
}

impl std::fmt::Debug for AssembleCollider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AssembleCollider")
            .field("moving", &self.moving.len())
            .field("statics", &self.statics.len())
            .field("ignored_pairs", &self.ignored_pairs.len())
            .finish()
    }
}

impl AssembleCollider {
    /// Build a collider for an interactive drag/rotation of `path` (and the placements in `group`
    /// that move with it). Returns `None` if there is nothing to check against.
    pub fn new(s: &Session, path: &[u64], group: &[Vec<u64>]) -> Option<Arc<Self>> {
        let state = s.model.state();
        let mut moving = Vec::new();
        let mut statics = Vec::new();
        let mut moving_bounds = Aabb3::EMPTY;
        let mut min_thick = f64::INFINITY;

        for (comp, occ_path, m) in s.doc.placements() {
            for b in state.bodies.iter().filter(|b| s.doc.model_body_component(b) == comp) {
                if b.body.is_mesh() {
                    continue;
                }
                let frame = s.doc.model_body_offset(b).map(|offset| mat_mul(&m, offset)).unwrap_or(m);
                let Ok(placed) = tanit_kernel::transform_matrix(&b.body, frame) else { continue };
                let Some(cached) = CachedBody::from_placed(b.name.clone(), &placed) else { continue };
                let is_moving = occ_path.starts_with(path) || group.iter().any(|g| occ_path.starts_with(g));
                if is_moving {
                    moving_bounds = moving_bounds.union(&cached.bounds);
                    let thick = cached.min_extent();
                    if thick > 0.0 {
                        min_thick = min_thick.min(thick);
                    }
                    moving.push(cached);
                } else {
                    statics.push(cached);
                }
            }
        }

        if moving.is_empty() || statics.is_empty() {
            return None;
        }

        let static_boxes: Vec<Aabb3> = statics.iter().map(|b| b.bounds).collect();
        let static_bvh = Bvh::new(&static_boxes);

        let diag = moving_bounds.size().len();
        let step_size =
            if min_thick.is_finite() && min_thick > 0.0 { (min_thick * 0.25).max(diag * 0.02).max(1e-3) } else { (diag * 0.05).max(1e-3) };

        let declared = Declared::new(s);
        let mut ignored_pairs = HashSet::new();
        let mut initial_overlaps = HashMap::new();

        for (mi, mb) in moving.iter().enumerate() {
            for (si, sb) in statics.iter().enumerate() {
                if declared.reason(&mb.name, &sb.name).is_some() {
                    ignored_pairs.insert((mi, si));
                    continue;
                }
                let tol = pair_tol(mb.chord, sb.chord);
                if !boxes_apart(&mb.bounds, &sb.bounds, tol)
                    && let Some(ov) = InitialOverlap::capture(mb, sb, tol)
                {
                    // Keep checking this pair for *new* intersections (e.g. an arm swinging into
                    // its own base bracket), skipping only the samples already overlapping at t=0.
                    initial_overlaps.insert((mi, si), ov);
                }
            }
        }

        Some(Arc::new(Self { moving, moving_bounds, step_size, statics, static_bvh, ignored_pairs, initial_overlaps }))
    }

    /// Fast boolean hit test along `delta` (returns on the very first penetrating sample).
    fn first_hit_fast(&self, delta: &Mat) -> Option<(usize, usize)> {
        let inv = mat_inverse(delta)?;
        let mut candidates = Vec::new();
        for (mi, mb) in self.moving.iter().enumerate() {
            let moved_box = mb.bounds.image_bounds(|p| apply_point(delta, p));
            candidates.clear();
            self.static_bvh.visit(|bx| bx.meets(&moved_box), |idx| candidates.push(idx));
            for idx in &candidates {
                let si = *idx as usize;
                if self.ignored_pairs.contains(&(mi, si)) {
                    continue;
                }
                let Some(sb) = self.statics.get(si) else { continue };
                let tol = pair_tol(mb.chord, sb.chord);
                if boxes_apart(&moved_box, &sb.bounds, tol) {
                    continue;
                }
                if bodies_collide_fast(mb, sb, delta, &inv, tol, self.initial_overlaps.get(&(mi, si))) {
                    return Some((mi, si));
                }
            }
        }
        None
    }

    /// Classify the contact shape once for the final blocked pair `(mi, si)`.
    fn contact_for_pair(&self, delta: &Mat, mi: usize, si: usize) -> Option<(String, Option<ContactShape>)> {
        let mb = self.moving.get(mi)?;
        let sb = self.statics.get(si)?;
        let inv = mat_inverse(delta)?;
        let tol = pair_tol(mb.chord, sb.chord);
        let shape = bodies_collide_shape(mb, sb, delta, &inv, tol, self.initial_overlaps.get(&(mi, si)));
        Some((sb.name.clone(), shape))
    }

    /// Subdivide a parametric motion `delta_at(t)` for `t` in `[0, 1]` into `steps` intervals,
    /// finding the last collision-free fraction `safe_t` with binary search if a collision occurs.
    fn sweep(&self, steps: usize, delta_at: impl Fn(f64) -> Mat) -> MotionCheck {
        let steps = steps.clamp(1, MAX_SUBDIV);
        let mut prev_t = 0.0_f64;
        for k in 1..=steps {
            let t = k as f64 / steps as f64;
            let delta = delta_at(t);
            if let Some((mut hit_mi, mut hit_si)) = self.first_hit_fast(&delta) {
                let (mut lo, mut hi) = (prev_t, t);
                let mut hit_t = t;
                for _ in 0..REFINE_STEPS {
                    let mid = (lo + hi) * 0.5;
                    if let Some((mi, si)) = self.first_hit_fast(&delta_at(mid)) {
                        hi = mid;
                        hit_t = mid;
                        hit_mi = mi;
                        hit_si = si;
                    } else {
                        lo = mid;
                    }
                }
                let safe_t = if lo < MIN_SAFE_T { 0.0 } else { lo };
                let hit_delta = delta_at(hit_t);
                let (body, contact) = self
                    .contact_for_pair(&hit_delta, hit_mi, hit_si)
                    .unwrap_or_else(|| (self.statics.get(hit_si).map(|b| b.name.clone()).unwrap_or_default(), None));
                return MotionCheck::Blocked { safe_t, body, contact };
            }
            prev_t = t;
        }
        MotionCheck::Clear
    }

    /// Check a world-space translation `delta_vec` applied on top of the current accumulated
    /// `base_delta` (transform from the drag-start world frame to the current valid pose).
    pub fn check_translation(&self, base_delta: &Mat, delta_vec: Vec3) -> MotionCheck {
        let dist = delta_vec.len();
        if !dist.is_finite() || dist <= 0.0 {
            return MotionCheck::Clear;
        }
        // Swept broad-phase early-out: if the union of start and end boxes hits no static body,
        // return Clear immediately with zero per-sample work.
        let end_delta = mat_mul(&rigid(delta_vec, Vec3::ZERO, Vec3::Z, 0.0), base_delta);
        let swept =
            self.moving_bounds.image_bounds(|p| apply_point(base_delta, p)).union(&self.moving_bounds.image_bounds(|p| apply_point(&end_delta, p)));
        let any_near = std::cell::Cell::new(false);
        self.static_bvh.visit(|bx| !any_near.get() && bx.meets(&swept), |_| any_near.set(true));
        if !any_near.get() {
            return MotionCheck::Clear;
        }
        let steps = (dist / self.step_size).ceil().clamp(1.0, MAX_SUBDIV as f64) as usize;
        self.sweep(steps, |t| mat_mul(&rigid(delta_vec * t, Vec3::ZERO, Vec3::Z, 0.0), base_delta))
    }

    /// Check a world-space rotation about `(origin, axis)` by `angle` radians applied on top of
    /// the current accumulated `base_delta`.
    pub fn check_rotation(&self, base_delta: &Mat, origin: Vec3, axis: Vec3, angle: f64) -> MotionCheck {
        if !angle.is_finite() || angle.abs() <= 0.0 || !axis.is_finite() || axis.len() < 1e-12 {
            return MotionCheck::Clear;
        }
        let unit_axis = axis * (1.0 / axis.len());
        let max_radius = max_radius_from_axis(&self.moving_bounds, base_delta, origin, unit_axis);
        let arc_len = max_radius * angle.abs();
        let steps = (arc_len / self.step_size).ceil().clamp(1.0, MAX_SUBDIV as f64) as usize;
        self.sweep(steps, |t| mat_mul(&rigid(Vec3::ZERO, origin, unit_axis, angle * t), base_delta))
    }
}

/// Tight positive penetration tolerance: rejects flush contacts (`depth == 0`) and tiny
/// rounding noise while stopping right at the contact surface/edge without visible overshoot.
fn pair_tol(chord_a: f64, chord_b: f64) -> f64 {
    (chord_a.max(chord_b) * 0.35).max(0.005)
}

/// Maximum distance from any corner of `bounds` (transformed by `base_delta`) to the line
/// through `origin` along unit vector `unit_axis`.
fn max_radius_from_axis(bounds: &Aabb3, base_delta: &Mat, origin: Vec3, unit_axis: Vec3) -> f64 {
    let mut best = 0.0_f64;
    for sx in [bounds.min.x, bounds.max.x] {
        for sy in [bounds.min.y, bounds.max.y] {
            for sz in [bounds.min.z, bounds.max.z] {
                let p = apply_point(base_delta, Vec3::new(sx, sy, sz));
                let v = p - origin;
                let perp = v - unit_axis * v.dot(unit_axis);
                best = best.max(perp.len());
            }
        }
    }
    best
}

/// Fast boolean early-exit penetration test (no contact-shape allocation/classification).
fn bodies_collide_fast(mb: &CachedBody, sb: &CachedBody, delta: &Mat, inv: &Mat, tol: f64, initial: Option<&InitialOverlap>) -> bool {
    has_any_penetration(&mb.pts, &mb.edges, delta, &sb.surface, sb.bounds, tol, initial.map(|o| &o.zone_a))
        || has_any_penetration(&sb.pts, &sb.edges, inv, &mb.surface, mb.bounds, tol, initial.map(|o| &o.zone_b))
}

fn has_any_penetration(pts: &[Vec3], edges: &[(Vec3, Vec3)], xform: &Mat, target: &Surface, bx: Aabb3, tol: f64, skip_zone: Option<&Aabb3>) -> bool {
    let min_x = bx.min.x - tol;
    let max_x = bx.max.x + tol;
    let min_y = bx.min.y - tol;
    let max_y = bx.max.y + tol;
    let min_z = bx.min.z - tol;
    let max_z = bx.max.z + tol;
    for p in pts {
        if point_in_zone(skip_zone, *p) {
            continue;
        }
        let q = apply_point(xform, *p);
        if q.x < min_x || q.x > max_x || q.y < min_y || q.y > max_y || q.z < min_z || q.z > max_z {
            continue;
        }
        // Check `inside` first (single O(log T) BVH ray) so exterior points near the surface
        // are rejected without scanning nearby triangles for exact distance.
        if target.inside(q) && target.distance(q, tol) > tol {
            return true;
        }
    }
    for (a, b) in edges {
        if point_in_zone(skip_zone, *a) && point_in_zone(skip_zone, *b) {
            continue;
        }
        let qa = apply_point(xform, *a);
        let qb = apply_point(xform, *b);
        if qa.x.max(qb.x) < min_x
            || qa.x.min(qb.x) > max_x
            || qa.y.max(qb.y) < min_y
            || qa.y.min(qb.y) > max_y
            || qa.z.max(qb.z) < min_z
            || qa.z.min(qb.z) > max_z
        {
            continue;
        }
        if crossing(qa, qb, target, bx, tol) > tol {
            return true;
        }
    }
    false
}

/// Classify penetrating samples as Point / Line / Plane once a collision is confirmed.
fn classify_contact(pts: &[Vec3], tol: f64) -> Option<ContactShape> {
    if pts.is_empty() {
        return None;
    }
    let eps = (tol * 2.0).max(0.25);
    let p0 = pts[0];
    // Find point farthest from p0.
    let mut p1 = p0;
    let mut d1 = 0.0_f64;
    for &p in pts {
        let d = p.dist(p0);
        if d > d1 {
            d1 = d;
            p1 = p;
        }
    }
    if d1 <= eps {
        let mut sum = Vec3::ZERO;
        for &p in pts {
            sum += p;
        }
        return Some(ContactShape::Point(sum * (1.0 / pts.len() as f64)));
    }
    // Check max perpendicular distance from line (p0, p1).
    let dir = (p1 - p0) * (1.0 / d1);
    let mut p2 = p0;
    let mut d2 = 0.0_f64;
    for &p in pts {
        let v = p - p0;
        let perp = v - dir * v.dot(dir);
        let d = perp.len();
        if d > d2 {
            d2 = d;
            p2 = p;
        }
    }
    if d2 <= eps {
        // Project endpoints along `dir` to get the full span of the contact line.
        let (mut t_min, mut t_max) = (0.0_f64, 0.0_f64);
        for &p in pts {
            let t = (p - p0).dot(dir);
            t_min = t_min.min(t);
            t_max = t_max.max(t);
        }
        return Some(ContactShape::Line([p0 + dir * t_min, p0 + dir * t_max]));
    }
    // Planar / area contact: build the oriented 2D bounding quad in the plane (p0, p1, p2).
    let n = (p1 - p0).cross(p2 - p0);
    let n_len = n.len();
    if n_len < 1e-12 {
        return Some(ContactShape::Line([p0, p1]));
    }
    let normal = n * (1.0 / n_len);
    let u_axis = dir;
    let v_axis = normal.cross(u_axis);
    let (mut u_min, mut u_max) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut v_min, mut v_max) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut w_sum = 0.0_f64;
    for &p in pts {
        let rel = p - p0;
        let u = rel.dot(u_axis);
        let v = rel.dot(v_axis);
        u_min = u_min.min(u);
        u_max = u_max.max(u);
        v_min = v_min.min(v);
        v_max = v_max.max(v);
        w_sum += rel.dot(normal);
    }
    let w_avg = w_sum / pts.len() as f64;
    let base = p0 + normal * w_avg;
    Some(ContactShape::Plane(vec![
        base + u_axis * u_min + v_axis * v_min,
        base + u_axis * u_max + v_axis * v_min,
        base + u_axis * u_max + v_axis * v_max,
        base + u_axis * u_min + v_axis * v_max,
    ]))
}

/// Transform a [`ContactShape`] by affine matrix `m`.
fn transform_contact(shape: ContactShape, m: &Mat) -> ContactShape {
    match shape {
        ContactShape::Point(p) => ContactShape::Point(apply_point(m, p)),
        ContactShape::Line([a, b]) => ContactShape::Line([apply_point(m, a), apply_point(m, b)]),
        ContactShape::Plane(pts) => ContactShape::Plane(pts.into_iter().map(|p| apply_point(m, p)).collect()),
    }
}

/// Collision test between moving body `mb` (transformed by `delta`) and static body `sb`,
/// reusing their cached BVH [`Surface`]s without rebuilding either tree.
/// Returns the classified [`ContactShape`] in `sb`'s start frame when a *new* intersection exists.
fn bodies_collide_shape(
    mb: &CachedBody,
    sb: &CachedBody,
    delta: &Mat,
    inv: &Mat,
    tol: f64,
    initial: Option<&InitialOverlap>,
) -> Option<ContactShape> {
    let mut hits = Vec::new();
    collect_penetrations(&mb.pts, &mb.edges, delta, &sb.surface, sb.bounds, tol, initial.map(|o| &o.zone_a), &mut hits, None);
    if hits.len() < MAX_CONTACT_SAMPLES {
        collect_penetrations(&sb.pts, &sb.edges, inv, &mb.surface, mb.bounds, tol, initial.map(|o| &o.zone_b), &mut hits, Some(delta));
    }
    classify_contact(&hits, tol)
}

fn point_in_zone(zone: Option<&Aabb3>, p: Vec3) -> bool {
    let Some(z) = zone else { return false };
    !z.is_empty() && p.x >= z.min.x && p.x <= z.max.x && p.y >= z.min.y && p.y <= z.max.y && p.z >= z.min.z && p.z <= z.max.z
}

/// Bounding box of all sample points and edge midpoints penetrating `target` deeper than `tol`.
fn penetrating_zone(pts: &[Vec3], edges: &[(Vec3, Vec3)], xform: &Mat, target: &Surface, bx: Aabb3, tol: f64) -> Aabb3 {
    let mut zone = Aabb3::EMPTY;
    for p in pts {
        let q = apply_point(xform, *p);
        if q.x < bx.min.x - tol
            || q.x > bx.max.x + tol
            || q.y < bx.min.y - tol
            || q.y > bx.max.y + tol
            || q.z < bx.min.z - tol
            || q.z > bx.max.z + tol
        {
            continue;
        }
        if target.distance(q, tol) > tol && target.inside(q) {
            zone.add(*p);
        }
    }
    for (a, b) in edges {
        let qa = apply_point(xform, *a);
        let qb = apply_point(xform, *b);
        if crossing(qa, qb, target, bx, tol) > tol {
            zone.add(*a);
            zone.add(*b);
        }
    }
    zone
}

/// Append sample points and edge midpoints (optionally mapped by `out_xform`) penetrating `target`
/// deeper than `tol`, skipping source points inside `skip_zone`.
#[allow(clippy::too_many_arguments)]
fn collect_penetrations(
    pts: &[Vec3],
    edges: &[(Vec3, Vec3)],
    xform: &Mat,
    target: &Surface,
    bx: Aabb3,
    tol: f64,
    skip_zone: Option<&Aabb3>,
    out: &mut Vec<Vec3>,
    out_xform: Option<&Mat>,
) {
    for p in pts {
        if out.len() >= MAX_CONTACT_SAMPLES {
            return;
        }
        if point_in_zone(skip_zone, *p) {
            continue;
        }
        let q = apply_point(xform, *p);
        if q.x < bx.min.x - tol
            || q.x > bx.max.x + tol
            || q.y < bx.min.y - tol
            || q.y > bx.max.y + tol
            || q.z < bx.min.z - tol
            || q.z > bx.max.z + tol
        {
            continue;
        }
        if target.distance(q, tol) > tol && target.inside(q) {
            out.push(out_xform.map_or(q, |m| apply_point(m, q)));
        }
    }
    for (a, b) in edges {
        if out.len() >= MAX_CONTACT_SAMPLES {
            return;
        }
        if point_in_zone(skip_zone, *a) && point_in_zone(skip_zone, *b) {
            continue;
        }
        let qa = apply_point(xform, *a);
        let qb = apply_point(xform, *b);
        if crossing(qa, qb, target, bx, tol) > tol {
            let mid = (qa + qb) * 0.5;
            out.push(out_xform.map_or(mid, |m| apply_point(m, mid)));
        }
    }
}

/// Cached body entry for multi-occurrence / joint collision checking.
struct PosedBody {
    body: CachedBody,
    occ_path: Vec<u64>,
    start_world_inv: Mat,
    /// Placement path key for fast lookup against `doc.placements()`.
    comp: u64,
    offset: Option<Mat>,
}

/// Exact closed-form SE(3) screw motion from `d0` to `d1`.
///
/// Unlike separate quaternion-slerp + linear-translation interpolation (which drags a revolute
/// pin off-center along a chord during fast swings and causes false pin-in-hole collisions), a
/// screw motion rotates around the true fixed axis/pivot with **zero radial drift** at any angle.
#[derive(Clone, Copy)]
struct ScrewMotion {
    d0: Mat,
    /// Unit rotation axis in world coordinates.
    axis: Vec3,
    /// Total rotation angle in radians (`[0, pi]`).
    angle: f64,
    /// Fixed pivot point in the plane perpendicular to `axis` (when `angle > 1e-4`).
    pivot: Vec3,
    /// Translation component parallel to `axis` (or full translation when pure slide).
    t_par: Vec3,
}

impl ScrewMotion {
    fn between(d0: &Mat, d1: &Mat) -> Self {
        let Some(d0_inv) = mat_inverse(d0) else {
            return Self { d0: *d0, axis: Vec3::Z, angle: 0.0, pivot: Vec3::ZERO, t_par: Vec3::ZERO };
        };
        let rel = mat_mul(d1, &d0_inv);
        let t_rel = Vec3::new(rel[3][0], rel[3][1], rel[3][2]);
        // Column-major rotation block: R(row, col) = rel[col][row].
        let (r00, r11, r22) = (rel[0][0], rel[1][1], rel[2][2]);
        let trace = (r00 + r11 + r22 - 1.0) * 0.5;
        let cos_a = trace.clamp(-1.0, 1.0);
        let angle = cos_a.acos();
        if !angle.is_finite() || angle < 1e-4 {
            return Self { d0: *d0, axis: Vec3::Z, angle: 0.0, pivot: Vec3::ZERO, t_par: t_rel };
        }
        // Skew-symmetric part: [r21 - r12, r02 - r20, r10 - r01] = 2 sin(angle) * axis.
        let mut raw = Vec3::new(rel[1][2] - rel[2][1], rel[2][0] - rel[0][2], rel[0][1] - rel[1][0]);
        let mut raw_len = raw.len();
        if raw_len < 1e-6 {
            // Near 180°: extract axis from the largest diagonal entry of (R + I) / 2.
            let ax = ((r00 + 1.0) * 0.5).max(0.0).sqrt();
            let ay = ((r11 + 1.0) * 0.5).max(0.0).sqrt();
            let az = ((r22 + 1.0) * 0.5).max(0.0).sqrt();
            raw = if ax >= ay && ax >= az {
                Vec3::new(ax, (rel[0][1] + rel[1][0]) * 0.25 / ax.max(1e-12), (rel[0][2] + rel[2][0]) * 0.25 / ax.max(1e-12))
            } else if ay >= az {
                Vec3::new((rel[0][1] + rel[1][0]) * 0.25 / ay.max(1e-12), ay, (rel[1][2] + rel[2][1]) * 0.25 / ay.max(1e-12))
            } else {
                Vec3::new((rel[0][2] + rel[2][0]) * 0.25 / az.max(1e-12), (rel[1][2] + rel[2][1]) * 0.25 / az.max(1e-12), az)
            };
            raw_len = raw.len();
        }
        if raw_len < 1e-12 {
            return Self { d0: *d0, axis: Vec3::Z, angle: 0.0, pivot: Vec3::ZERO, t_par: t_rel };
        }
        let axis = raw * (1.0 / raw_len);
        let t_par = axis * t_rel.dot(axis);
        let t_perp = t_rel - t_par;
        let denom = (1.0 - cos_a).max(1e-12);
        let cot_half = angle.sin() / denom;
        let pivot = (t_perp + axis.cross(t_perp) * cot_half) * 0.5;
        Self { d0: *d0, axis, angle, pivot, t_par }
    }

    fn at(&self, u: f64) -> Mat {
        let step = rigid(self.t_par * u, self.pivot, self.axis, self.angle * u);
        mat_mul(&step, &self.d0)
    }
}

/// Multi-body collision checker for jointed drags in Assemble mode, where one or more linked
/// occurrences can move simultaneously in a single frame.
pub struct AssemblyCollider {
    bodies: Vec<PosedBody>,
    /// Broad-phase BVH over `bodies`' drag-start bounding boxes (used for static bodies in large
    /// assemblies so moving links only inspect nearby bodies instead of scanning all N*M pairs).
    start_bvh: Bvh,
    /// Pairs `(i, j)` with `i < j` to ignore unconditionally (same occurrence, intended contacts,
    /// declared overlaps).
    ignored_pairs: HashSet<(usize, usize)>,
    /// Pre-existing overlapping samples for pairs that already touched/overlapped at drag start.
    initial_overlaps: HashMap<(usize, usize), InitialOverlap>,
    step_size: f64,
}

impl std::fmt::Debug for AssemblyCollider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AssemblyCollider").field("bodies", &self.bodies.len()).field("ignored_pairs", &self.ignored_pairs.len()).finish()
    }
}

impl AssemblyCollider {
    /// Build a collider caching every placed solid body in the current design state.
    pub fn new(s: &Session) -> Option<Arc<Self>> {
        let state = s.model.state();
        let mut bodies = Vec::new();
        let mut min_thick = f64::INFINITY;
        let mut max_diag = 0.0_f64;

        for (comp, occ_path, m) in s.doc.placements() {
            for b in state.bodies.iter().filter(|b| s.doc.model_body_component(b) == comp) {
                if b.body.is_mesh() {
                    continue;
                }
                let offset = s.doc.model_body_offset(b).copied();
                let frame = offset.map(|o| mat_mul(&m, &o)).unwrap_or(m);
                let Some(start_world_inv) = mat_inverse(&frame) else { continue };
                let Ok(placed) = tanit_kernel::transform_matrix(&b.body, frame) else { continue };
                let Some(cached) = CachedBody::from_placed(b.name.clone(), &placed) else { continue };
                let thick = cached.min_extent();
                if thick > 0.0 {
                    min_thick = min_thick.min(thick);
                }
                max_diag = max_diag.max(cached.bounds.size().len());
                bodies.push(PosedBody { body: cached, occ_path: occ_path.clone(), start_world_inv, comp, offset });
            }
        }

        if bodies.len() < 2 {
            return None;
        }

        let step_size =
            if min_thick.is_finite() && min_thick > 0.0 { (min_thick * 0.5).max(max_diag * 0.04).max(1e-2) } else { (max_diag * 0.05).max(1e-2) };

        let declared = Declared::new(s);
        let mut ignored_pairs = HashSet::new();
        let mut initial_overlaps = HashMap::new();

        for i in 0..bodies.len() {
            for j in (i + 1)..bodies.len() {
                let (bi, bj) = (&bodies[i], &bodies[j]);
                if bi.occ_path == bj.occ_path || declared.reason(&bi.body.name, &bj.body.name).is_some() {
                    ignored_pairs.insert((i, j));
                    continue;
                }
                let tol = pair_tol(bi.body.chord, bj.body.chord);
                if !boxes_apart(&bi.body.bounds, &bj.body.bounds, tol)
                    && let Some(ov) = InitialOverlap::capture(&bi.body, &bj.body, tol)
                {
                    initial_overlaps.insert((i, j), ov);
                }
            }
        }

        let start_boxes: Vec<Aabb3> = bodies.iter().map(|pb| pb.body.bounds).collect();
        let start_bvh = Bvh::new(&start_boxes);

        Some(Arc::new(Self { bodies, start_bvh, ignored_pairs, initial_overlaps, step_size }))
    }

    fn deltas_for(&self, doc: &Document) -> Vec<Mat> {
        let placements = doc.placements();
        self.bodies
            .iter()
            .map(|pb| {
                let Some((_, _, m)) = placements.iter().find(|(c, p, _)| *c == pb.comp && p == &pb.occ_path) else {
                    return tanit_doc::IDENTITY;
                };
                let frame = pb.offset.map(|o| mat_mul(m, &o)).unwrap_or(*m);
                mat_mul(&frame, &pb.start_world_inv)
            })
            .collect()
    }

    /// Fast boolean hit check returning the first colliding pair `(i, j)`.
    /// Uses `start_bvh` to prune static bodies in O(log N) for huge assemblies.
    fn hit_at_fast(&self, deltas: &[Mat], moved: &[bool]) -> Option<(usize, usize)> {
        let boxes: Vec<Aabb3> = self.bodies.iter().zip(deltas.iter()).map(|(pb, d)| pb.body.bounds.image_bounds(|p| apply_point(d, p))).collect();
        let invs: Vec<Option<Mat>> = deltas.iter().map(mat_inverse).collect();
        let mut candidates = Vec::new();
        let moved_indices: Vec<usize> = moved.iter().enumerate().filter_map(|(idx, &m)| m.then_some(idx)).collect();

        for &i in &moved_indices {
            let bi_box = boxes[i];
            // 1. Check moving body `i` against nearby static bodies via the cached start BVH.
            candidates.clear();
            self.start_bvh.visit(|bx| bx.meets(&bi_box), |idx| candidates.push(idx));
            for idx in &candidates {
                let j = *idx as usize;
                if i == j || moved.get(j).copied().unwrap_or(false) {
                    continue;
                }
                let pair = if i < j { (i, j) } else { (j, i) };
                if self.ignored_pairs.contains(&pair) {
                    continue;
                }
                let tol = pair_tol(self.bodies[i].body.chord, self.bodies[j].body.chord);
                if boxes_apart(&bi_box, &boxes[j], tol) {
                    continue;
                }
                let Some(inv_j) = invs[j].as_ref() else { continue };
                let rel_ij = mat_mul(inv_j, &deltas[i]);
                let Some(rel_ji) = mat_inverse(&rel_ij) else { continue };
                let initial = self.initial_overlaps.get(&pair);
                let collides = if i < j {
                    bodies_collide_fast(&self.bodies[i].body, &self.bodies[j].body, &rel_ij, &rel_ji, tol, initial)
                } else {
                    bodies_collide_fast(&self.bodies[j].body, &self.bodies[i].body, &rel_ji, &rel_ij, tol, initial)
                };
                if collides {
                    return Some((i, j));
                }
            }
            // 2. Check moving body `i` against other moving bodies `j > i`.
            for &j in &moved_indices {
                if j <= i {
                    continue;
                }
                let pair = (i, j);
                if self.ignored_pairs.contains(&pair) {
                    continue;
                }
                let tol = pair_tol(self.bodies[i].body.chord, self.bodies[j].body.chord);
                if boxes_apart(&bi_box, &boxes[j], tol) {
                    continue;
                }
                let Some(inv_j) = invs[j].as_ref() else { continue };
                let rel_ij = mat_mul(inv_j, &deltas[i]);
                let Some(rel_ji) = mat_inverse(&rel_ij) else { continue };
                let initial = self.initial_overlaps.get(&pair);
                if bodies_collide_fast(&self.bodies[i].body, &self.bodies[j].body, &rel_ij, &rel_ji, tol, initial) {
                    return Some((i, j));
                }
            }
        }
        None
    }

    /// Classify the contact shape once for the final blocked pair `(i, j)`.
    fn contact_for_pair(&self, deltas: &[Mat], i: usize, j: usize) -> Option<(String, Option<ContactShape>)> {
        let pair = if i < j { (i, j) } else { (j, i) };
        let inv_j = mat_inverse(&deltas[j])?;
        let rel_ij = mat_mul(&inv_j, &deltas[i]);
        let rel_ji = mat_inverse(&rel_ij)?;
        let tol = pair_tol(self.bodies[i].body.chord, self.bodies[j].body.chord);
        let initial = self.initial_overlaps.get(&pair);
        let shape = if i < j {
            bodies_collide_shape(&self.bodies[i].body, &self.bodies[j].body, &rel_ij, &rel_ji, tol, initial).map(|s| transform_contact(s, &deltas[j]))
        } else {
            bodies_collide_shape(&self.bodies[j].body, &self.bodies[i].body, &rel_ji, &rel_ij, tol, initial).map(|s| transform_contact(s, &deltas[i]))
        };
        Some((self.bodies[j].body.name.clone(), shape))
    }

    /// Check whether `doc` contains any new collision relative to the drag-start baseline.
    pub fn check_pose(&self, doc: &Document) -> MotionCheck {
        let deltas = self.deltas_for(doc);
        let all_moved = vec![true; self.bodies.len()];
        match self.hit_at_fast(&deltas, &all_moved) {
            Some((i, j)) => {
                let (body, contact) = self.contact_for_pair(&deltas, i, j).unwrap_or_else(|| (self.bodies[j].body.name.clone(), None));
                MotionCheck::Blocked { safe_t: 0.0, body, contact }
            }
            None => MotionCheck::Clear,
        }
    }

    /// Check a transition from `from_doc` to `to_doc` with rigid SE(3) subdivision to prevent
    /// tunneling during fast joint drags.
    pub fn check_transition(&self, from_doc: &Document, to_doc: &Document) -> MotionCheck {
        let d0 = self.deltas_for(from_doc);
        let d1 = self.deltas_for(to_doc);

        let mut moved = vec![false; self.bodies.len()];
        let mut any_moved = false;
        let mut max_disp = 0.0_f64;

        for i in 0..self.bodies.len() {
            let (m0, m1) = (&d0[i], &d1[i]);
            let mut diff = 0.0_f64;
            for c in 0..4 {
                for r in 0..4 {
                    diff = diff.max((m1[c][r] - m0[c][r]).abs());
                }
            }
            if diff > 1e-9 {
                moved[i] = true;
                any_moved = true;
                let bb = &self.bodies[i].body.bounds;
                for sx in [bb.min.x, bb.max.x] {
                    for sy in [bb.min.y, bb.max.y] {
                        for sz in [bb.min.z, bb.max.z] {
                            let p = Vec3::new(sx, sy, sz);
                            max_disp = max_disp.max(apply_point(m0, p).dist(apply_point(m1, p)));
                        }
                    }
                }
            }
        }

        if !any_moved {
            return MotionCheck::Clear;
        }

        let screws: Vec<Option<ScrewMotion>> = (0..self.bodies.len()).map(|i| moved[i].then(|| ScrewMotion::between(&d0[i], &d1[i]))).collect();
        let steps = (max_disp / self.step_size).ceil().clamp(1.0, MAX_SUBDIV as f64) as usize;
        let interp = |t: f64| -> Vec<Mat> {
            (0..self.bodies.len())
                .map(|i| match &screws[i] {
                    Some(s) => s.at(t),
                    None => d0[i],
                })
                .collect()
        };

        let mut prev_t = 0.0_f64;
        for k in 1..=steps {
            let t = k as f64 / steps as f64;
            let hit_deltas = interp(t);
            if let Some((mut hit_i, mut hit_j)) = self.hit_at_fast(&hit_deltas, &moved) {
                let (mut lo, mut hi) = (prev_t, t);
                let mut hit_t = t;
                for _ in 0..REFINE_STEPS {
                    let mid = (lo + hi) * 0.5;
                    if let Some((i, j)) = self.hit_at_fast(&interp(mid), &moved) {
                        hi = mid;
                        hit_t = mid;
                        hit_i = i;
                        hit_j = j;
                    } else {
                        lo = mid;
                    }
                }
                let safe_t = if lo < MIN_SAFE_T { 0.0 } else { lo };
                let final_deltas = interp(hit_t);
                let (body, contact) =
                    self.contact_for_pair(&final_deltas, hit_i, hit_j).unwrap_or_else(|| (self.bodies[hit_j].body.name.clone(), None));
                return MotionCheck::Blocked { safe_t, body, contact };
            }
            prev_t = t;
        }
        MotionCheck::Clear
    }
}
