//! The export mesh's values between kernel-api ([`tanit_kernel_api::mesh_export`]) and
//! tanitcore-tess: the spec asked converted in, the mesher's report converted out, field for
//! field. Every struct is taken apart whole and every enum matched in full, so a field or case
//! tanitcore-tess adds fails to build here instead of being dropped.

use tanit_kernel_api::mesh_export as api;

/// kernel-api's spec as tanitcore-tess takes it.
pub(crate) fn tess_spec(spec: &api::MeshSpec) -> tanitcore_tess::MeshSpec {
    let api::MeshSpec { chord, size, min_angle } = *spec;
    tanitcore_tess::MeshSpec { chord, size, min_angle }
}

/// kernel-api's planar-face choice as tanitcore-tess takes it.
pub(crate) fn tess_planar(planar: api::PlanarFaces) -> tanitcore_tess::PlanarFaces {
    match planar {
        api::PlanarFaces::Shaped => tanitcore_tess::PlanarFaces::Shaped,
        api::PlanarFaces::Compact => tanitcore_tess::PlanarFaces::Compact,
    }
}

/// kernel-api's face modes as tanitcore-tess takes them.
pub(crate) fn tess_faces(faces: api::FaceModes) -> tanitcore_tess::FaceModes {
    let curved = match faces.curved {
        api::CurvedFaces::Shaped => tanitcore_tess::CurvedFaces::Shaped,
        api::CurvedFaces::Chord => tanitcore_tess::CurvedFaces::Chord,
    };
    tanitcore_tess::FaceModes { planar: tess_planar(faces.planar), curved }
}

/// tanitcore-tess's report as kernel-api's.
pub(crate) fn plan_stats(stats: tanitcore_tess::PlanStats) -> api::PlanStats {
    let tanitcore_tess::PlanStats {
        planar,
        structured,
        delaunay,
        lenient,
        unmeshed,
        unsampled_edges,
        over_tolerance,
        kept_strict,
        edges_capped,
        averaged_poles,
        unshaped,
    } = stats;
    api::PlanStats {
        planar,
        structured,
        delaunay,
        lenient: lenient.into_iter().map(refused_face).collect(),
        unmeshed: unmeshed.into_iter().map(refused_face).collect(),
        unsampled_edges: unsampled_edges.into_iter().map(refused_edge).collect(),
        over_tolerance: over_tolerance.into_iter().map(over).collect(),
        kept_strict: kept_strict.into_iter().map(refused_edge).collect(),
        edges_capped: edges_capped.into_iter().map(capped).collect(),
        averaged_poles: averaged_poles.into_iter().map(pole).collect(),
        unshaped: unshaped.into_iter().map(short).collect(),
    }
}

fn refused_face(f: tanitcore_tess::RefusedFace) -> api::RefusedFace {
    let tanitcore_tess::RefusedFace { face, reason } = f;
    api::RefusedFace { face, reason }
}

fn refused_edge(e: tanitcore_tess::RefusedEdge) -> api::RefusedEdge {
    let tanitcore_tess::RefusedEdge { edge, reason } = e;
    api::RefusedEdge { edge, reason }
}

fn over(o: tanitcore_tess::OverTolerance) -> api::OverTolerance {
    let tanitcore_tess::OverTolerance { face, sag, unmeasured, tol, within, caps } = o;
    let caps = caps
        .into_iter()
        .map(|c| match c {
            tanitcore_tess::Cap::GridThinned { asked, kept } => api::Cap::GridThinned { asked, kept },
            tanitcore_tess::Cap::Refine => api::Cap::Refine,
        })
        .collect();
    api::OverTolerance { face, sag, unmeasured, tol, within, caps }
}

fn capped(e: tanitcore_tess::CappedEdge) -> api::CappedEdge {
    let tanitcore_tess::CappedEdge { edge, cap, sag, excess, tol, within } = e;
    let cap = match cap {
        tanitcore_tess::EdgeCap::Nodes => api::EdgeCap::Nodes,
        tanitcore_tess::EdgeCap::Depth => api::EdgeCap::Depth,
    };
    api::CappedEdge { edge, cap, sag, excess, tol, within }
}

fn pole(p: tanitcore_tess::AveragedPole) -> api::AveragedPole {
    let tanitcore_tess::AveragedPole { face, uv, point, reason } = p;
    api::AveragedPole { face, uv, point, reason }
}

fn short(u: tanitcore_tess::Unshaped) -> api::Unshaped {
    let tanitcore_tess::Unshaped { face, smallest_angle, limits } = u;
    let limits = limits
        .into_iter()
        .map(|l| match l {
            tanitcore_tess::ShapeLimit::Points => api::ShapeLimit::Points,
            tanitcore_tess::ShapeLimit::Seeds => api::ShapeLimit::Seeds,
            tanitcore_tess::ShapeLimit::Rounds => api::ShapeLimit::Rounds,
            tanitcore_tess::ShapeLimit::SidesOnNoEdge => api::ShapeLimit::SidesOnNoEdge,
            tanitcore_tess::ShapeLimit::EdgeNodes => api::ShapeLimit::EdgeNodes,
            tanitcore_tess::ShapeLimit::Crowded => api::ShapeLimit::Crowded,
            tanitcore_tess::ShapeLimit::Floor => api::ShapeLimit::Floor,
            tanitcore_tess::ShapeLimit::Corner => api::ShapeLimit::Corner,
            tanitcore_tess::ShapeLimit::Narrow => api::ShapeLimit::Narrow,
        })
        .collect();
    api::Unshaped { face, smallest_angle, limits }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// kernel-api's default smallest angle is tanitcore-tess's, so `MeshSpec::chord` asks the
    /// same mesh in both.
    #[test]
    fn the_default_spec_is_the_meshers() {
        assert_eq!(api::MESH_MIN_ANGLE.to_bits(), tanitcore_tess::MESH_MIN_ANGLE.to_bits());
        assert_eq!(tess_spec(&api::MeshSpec::chord(0.01)), tanitcore_tess::MeshSpec::chord(0.01));
        assert_eq!(tess_planar(api::PlanarFaces::default()), tanitcore_tess::PlanarFaces::default());
    }

    /// Every field of the mesher's report crosses unchanged.
    #[test]
    fn the_report_crosses_field_for_field() {
        let stats = tanitcore_tess::PlanStats {
            planar: 1,
            structured: 2,
            delaunay: 3,
            lenient: vec![tanitcore_tess::RefusedFace { face: 4, reason: "a".into() }],
            unmeshed: vec![tanitcore_tess::RefusedFace { face: 5, reason: "b".into() }],
            unsampled_edges: vec![tanitcore_tess::RefusedEdge { edge: 6, reason: "c".into() }],
            over_tolerance: vec![tanitcore_tess::OverTolerance {
                face: 7,
                sag: 0.5,
                unmeasured: 8,
                tol: 0.25,
                within: false,
                caps: vec![tanitcore_tess::Cap::GridThinned { asked: [9, 10], kept: [11, 12] }, tanitcore_tess::Cap::Refine],
            }],
            kept_strict: vec![tanitcore_tess::RefusedEdge { edge: 13, reason: "d".into() }],
            edges_capped: vec![tanitcore_tess::CappedEdge {
                edge: 14,
                cap: tanitcore_tess::EdgeCap::Depth,
                sag: 1.5,
                excess: 2.5,
                tol: 0.125,
                within: true,
            }],
            averaged_poles: vec![tanitcore_tess::AveragedPole {
                face: 15,
                uv: vec![[0.5, 1.0]],
                point: tanitcore_record::Vec3::new(1.0, 2.0, 3.0),
                reason: "e".into(),
            }],
            unshaped: vec![tanitcore_tess::Unshaped {
                face: 16,
                smallest_angle: 18.5,
                limits: vec![tanitcore_tess::ShapeLimit::Rounds, tanitcore_tess::ShapeLimit::Narrow],
            }],
        };
        let api = plan_stats(stats);
        assert_eq!(api.planar, 1);
        assert_eq!(api.structured, 2);
        assert_eq!(api.delaunay, 3);
        assert_eq!(api.lenient, vec![api::RefusedFace { face: 4, reason: "a".into() }]);
        assert_eq!(api.unmeshed, vec![api::RefusedFace { face: 5, reason: "b".into() }]);
        assert_eq!(api.unsampled_edges, vec![api::RefusedEdge { edge: 6, reason: "c".into() }]);
        assert_eq!(
            api.over_tolerance,
            vec![api::OverTolerance {
                face: 7,
                sag: 0.5,
                unmeasured: 8,
                tol: 0.25,
                within: false,
                caps: vec![api::Cap::GridThinned { asked: [9, 10], kept: [11, 12] }, api::Cap::Refine],
            }]
        );
        assert_eq!(api.kept_strict, vec![api::RefusedEdge { edge: 13, reason: "d".into() }]);
        assert_eq!(api.edges_capped, vec![api::CappedEdge { edge: 14, cap: api::EdgeCap::Depth, sag: 1.5, excess: 2.5, tol: 0.125, within: true }]);
        assert_eq!(
            api.averaged_poles,
            vec![api::AveragedPole { face: 15, uv: vec![[0.5, 1.0]], point: tanitcore_record::Vec3::new(1.0, 2.0, 3.0), reason: "e".into() }]
        );
        assert_eq!(
            api.unshaped,
            vec![api::Unshaped { face: 16, smallest_angle: 18.5, limits: vec![api::ShapeLimit::Rounds, api::ShapeLimit::Narrow] }]
        );
    }
}
