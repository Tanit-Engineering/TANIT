//! Pure layout planner for the Tanit UI puzzle ribbon.
//!
//! Packs tools on a 6-row grid per group:
//! - Hero (`xl`): 2 cols x 6 rows.
//! - Key Hero (`pz-key`): 3 cols x 6 rows.
//! - Icon (`s`): 1 col x span rows (3 tiles -> span 2, 2 tiles -> span 3, 1 tile -> span 6).
//! - Select button (`mode == S`): 2 cols x 6 rows.
//! - Hand-tuned layout for `Sketch/Constrain` (`PZ_CUSTOM`).
//! - Hero symmetry rules and alternating mirroring for single heroes with right icon columns.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// Promoted on ribbon and in group dropdown
    R,
    /// Dropdown only
    D,
    /// Ribbon only, never in group dropdown
    O,
    /// Select text button
    S,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariantSpec {
    pub name: String,
    pub icon: String,
    pub mode: Mode,
    pub shortcut: Option<String>,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemSpec {
    pub name: String,
    pub icon: String,
    pub mode: Mode,
    pub shortcut: Option<String>,
    pub label: String,
    pub sub_heading: Option<String>,
    pub is_toggle: bool,
    pub toggle_on: bool,
    pub variants: Vec<VariantSpec>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutHintBlock {
    pub block_type: String,
    pub names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupSpec {
    pub name: String,
    pub layout: Option<Vec<LayoutHintBlock>>,
    pub items: Vec<ItemSpec>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TileKind {
    #[serde(rename = "xl")]
    Xl,
    #[serde(rename = "s")]
    S,
    #[serde(rename = "S")]
    Select,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TilePlan {
    pub name: String,
    pub label: String,
    pub mode: Mode,
    pub shortcut: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vars: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnPlan {
    pub kind: TileKind,
    pub key: bool,
    pub span: usize,
    pub tiles: Vec<TilePlan>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupPlan {
    pub group: String,
    pub columns: Vec<ColumnPlan>,
    pub hidden: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabPlan {
    pub groups: Vec<GroupPlan>,
}

const PZ_LIKELY: &[&str] =
    &["Sweep", "Loft", "Box", "Cylinder", "Sphere", "Rib", "Thread", "Coil", "Combine", "Split Body", "Draft", "Offset Plane", "Offset Face"];

fn pz_span(count: usize) -> usize {
    match count {
        3 => 2,
        2 => 3,
        _ => 6,
    }
}

fn pz_chunk<T: Clone>(items: &[T], size: usize) -> Vec<Vec<T>> {
    items.chunks(size).map(|c| c.to_vec()).collect()
}

pub fn plan_group(tab_name: &str, group: &GroupSpec, pz_group_no: &mut usize) -> GroupPlan {
    let by = |n: &str| group.items.iter().find(|i| i.name == n).cloned();
    let mut shown: HashSet<String> = HashSet::new();

    let is_sketch_constrain = tab_name.eq_ignore_ascii_case("Sketch") && group.name.eq_ignore_ascii_case("Constrain");
    let is_model = tab_name.eq_ignore_ascii_case("Model");

    let (cols, sel_item) = if is_sketch_constrain {
        let xl_names = ["Coincident", "Sketch Dimension", "Equal"];
        let key_name = "Sketch Dimension";
        let l_names = ["Horizontal/Vertical", "Parallel", "Perpendicular", "Tangent", "Concentric"];
        let r_names = ["Collinear", "Symmetry", "MidPoint", "Fix/Unfix", "Normal/Construction"];

        let side = |names: &[&str]| -> Vec<(TileKind, bool, Vec<ItemSpec>)> {
            let items: Vec<ItemSpec> = names.iter().filter_map(|n| by(n)).collect();
            pz_chunk(&items, 3).into_iter().map(|t| (TileKind::S, false, t)).collect()
        };

        let mut side_r = side(&r_names);
        side_r.reverse();

        let mut columns = side(&l_names);
        for n in xl_names {
            if let Some(it) = by(n) {
                columns.push((TileKind::Xl, n == key_name, vec![it]));
            }
        }
        columns.extend(side_r);

        for n in xl_names.iter().chain(l_names.iter()).chain(r_names.iter()) {
            shown.insert((*n).to_string());
        }

        (columns, group.items.iter().find(|i| i.mode == Mode::S).cloned())
    } else if is_model {
        let find_item = |target: &str| -> ItemSpec {
            if let Some(it) = group.items.iter().find(|i| {
                i.name.eq_ignore_ascii_case(target)
                    || i.label.eq_ignore_ascii_case(target)
                    || i.shortcut.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(target))
                    || match target {
                        "New Sketch" => i.name == "Create Sketch" || i.label == "Create Sketch" || i.shortcut.as_deref() == Some("sketch.create"),
                        "3D Sketch" => i.name == "3D Sketch" || i.shortcut.as_deref() == Some("sketch.create3d"),
                        "Edit Sketch" => i.name == "Edit Sketch" || i.shortcut.as_deref() == Some("sketch.edit"),
                        "Project" => i.name.contains("Project") || i.label.contains("Project") || i.shortcut.as_deref() == Some("sketch.project"),
                        "3D Brush" => i.name.contains("Brush") || i.label.contains("Brush") || i.shortcut.as_deref() == Some("brush"),
                        "Move / Copy" => i.name.contains("Move") || i.label.contains("Move") || i.shortcut.as_deref() == Some("solid.move"),
                        "Pattern" => {
                            i.name == "Rectangular Pattern" || i.label == "Pattern" || i.shortcut.as_deref() == Some("solid.pattern.rectangular")
                        }
                        "Circular Pattern" => i.name == "Circular Pattern" || i.shortcut.as_deref() == Some("solid.pattern.circular"),
                        "Path Pattern" => i.name.contains("Path") || i.label.contains("Path") || i.shortcut.as_deref() == Some("solid.pattern.path"),
                        "Parameters" => {
                            i.name.contains("Parameter") || i.label.contains("Parameter") || i.shortcut.as_deref() == Some("parameters.change")
                        }
                        "Config Table" => i.name.contains("Config") || i.label.contains("Config") || i.shortcut.as_deref() == Some("config.table"),
                        "Plane" => i.name == "Plane" || i.shortcut.as_deref() == Some("construct.plane.offset"),
                        "Offset Plane" => i.name == "Offset Plane" || i.shortcut.as_deref() == Some("construct.plane.offset"),
                        "Midplane" => i.name == "Midplane" || i.shortcut.as_deref() == Some("construct.plane.midplane"),
                        "Plane Through Two Edges" => {
                            i.name.contains("Two Edges")
                                || i.label.contains("Two Edges")
                                || i.shortcut.as_deref() == Some("construct.plane.two_edges")
                        }
                        "Axis" => i.name == "Axis" || i.shortcut.as_deref() == Some("construct.axis.through_cylinder"),
                        "Axis Through Cylinder" => {
                            i.name.contains("Cylinder")
                                || i.label.contains("Cylinder")
                                || i.shortcut.as_deref() == Some("construct.axis.through_cylinder")
                        }
                        "Point" => i.name == "Point" || i.shortcut.as_deref() == Some("construct.point.vertex"),
                        "Point at Center" => {
                            i.name.contains("Center") || i.label.contains("Center") || i.shortcut.as_deref() == Some("construct.point.center")
                        }
                        "Point at Vertex" => {
                            i.name.contains("Vertex") || i.label.contains("Vertex") || i.shortcut.as_deref() == Some("construct.point.vertex")
                        }
                        _ => false,
                    }
            }) {
                it.clone()
            } else {
                ItemSpec {
                    name: target.to_string(),
                    icon: match target {
                        "New Sketch" => "sketch".to_string(),
                        "3D Sketch" => "sk3d".to_string(),
                        "Edit Sketch" => "editsk".to_string(),
                        "Project" => "project".to_string(),
                        "3D Brush" => "brush".to_string(),
                        "Sweep" => "sweep".to_string(),
                        "Loft" => "loft".to_string(),
                        "Coil" => "coil".to_string(),
                        "Extrude" => "extrude".to_string(),
                        "Revolve" => "revolve".to_string(),
                        "Hole" => "hole".to_string(),
                        "Box" => "box".to_string(),
                        "Cylinder" => "cyl".to_string(),
                        "Sphere" => "sphere".to_string(),
                        "Fillet" => "fillet".to_string(),
                        "Chamfer" => "chamfer".to_string(),
                        "Press Pull" => "pp".to_string(),
                        "Shell" => "shell".to_string(),
                        "Draft" => "draft".to_string(),
                        "Scale" => "scale".to_string(),
                        "Combine" => "combine".to_string(),
                        "Move / Copy" => "move".to_string(),
                        "Mirror" => "mirror".to_string(),
                        "Pattern" => "pat".to_string(),
                        "Circular Pattern" => "circ".to_string(),
                        "Path Pattern" => "pathp".to_string(),
                        "Align" => "align".to_string(),
                        "Parameters" => "fx".to_string(),
                        "Config Table" => "table".to_string(),
                        "Offset Plane" => "pOff".to_string(),
                        "Midplane" => "pMid".to_string(),
                        "Plane Through Two Edges" => "p2e".to_string(),
                        "Plane" => "plane".to_string(),
                        "Axis" => "axis".to_string(),
                        "Point" => "pt".to_string(),
                        "Axis Through Cylinder" => "axCyl".to_string(),
                        "Point at Center" => "ptC".to_string(),
                        "Point at Vertex" => "ptV".to_string(),
                        _ => "sketch".to_string(),
                    },
                    mode: Mode::R,
                    shortcut: match target {
                        "3D Brush" => Some("W".to_string()),
                        "Extrude" => Some("E".to_string()),
                        "Fillet" => Some("F".to_string()),
                        "Press Pull" => Some("Q".to_string()),
                        "Move / Copy" => Some("M".to_string()),
                        _ => None,
                    },
                    label: target.to_string(),
                    sub_heading: None,
                    is_toggle: false,
                    toggle_on: false,
                    variants: Vec::new(),
                }
            }
        };

        let raw_cols: Vec<(TileKind, bool, Vec<&str>)> = match group.name.as_str() {
            "Sketch" => vec![
                (TileKind::Xl, true, vec!["New Sketch"]),
                (TileKind::S, false, vec!["3D Sketch", "Edit Sketch", "Project"]),
                (TileKind::Xl, false, vec!["3D Brush"]),
            ],
            "Create" => vec![
                (TileKind::Xl, false, vec!["Sweep"]),
                (TileKind::Xl, false, vec!["Extrude"]),
                (TileKind::Xl, false, vec!["Revolve"]),
                (TileKind::S, false, vec!["Loft", "Coil"]),
                (TileKind::Xl, false, vec!["Hole"]),
                (TileKind::S, false, vec!["Box", "Cylinder", "Sphere"]),
            ],
            "Modify" => vec![
                (TileKind::Xl, false, vec!["Fillet"]),
                (TileKind::Xl, false, vec!["Chamfer"]),
                (TileKind::Xl, false, vec!["Press Pull"]),
                (TileKind::Xl, false, vec!["Shell"]),
                (TileKind::S, false, vec!["Draft", "Scale", "Combine"]),
            ],
            "Arrange" => vec![
                (TileKind::Xl, false, vec!["Move / Copy"]),
                (TileKind::Xl, false, vec!["Mirror"]),
                (TileKind::Xl, false, vec!["Pattern"]),
                (TileKind::S, false, vec!["Circular Pattern", "Path Pattern", "Align"]),
            ],
            "Configure" => vec![(TileKind::Xl, false, vec!["Parameters"]), (TileKind::Xl, false, vec!["Config Table"])],
            "Construct" => vec![
                (TileKind::S, false, vec!["Offset Plane", "Midplane", "Plane Through Two Edges"]),
                (TileKind::Xl, false, vec!["Plane"]),
                (TileKind::Xl, false, vec!["Axis"]),
                (TileKind::Xl, false, vec!["Point"]),
                (TileKind::S, false, vec!["Axis Through Cylinder", "Point at Center", "Point at Vertex"]),
            ],
            _ => vec![],
        };

        if !raw_cols.is_empty() {
            let mut model_cols = Vec::new();
            for (kind, is_key, targets) in raw_cols {
                let items: Vec<ItemSpec> = targets.into_iter().map(&find_item).collect();
                for item in &items {
                    shown.insert(item.name.clone());
                }
                model_cols.push((kind, is_key, items));
            }
            (model_cols, group.items.iter().find(|i| i.mode == Mode::S).cloned())
        } else {
            let mains: Vec<ItemSpec> = group.items.iter().filter(|i| i.mode != Mode::D && i.mode != Mode::S && !i.is_toggle).cloned().collect();

            let lay_names: Option<HashSet<String>> = group.layout.as_ref().map(|l| l.iter().flat_map(|b| b.names.iter().cloned()).collect());

            let (xl, pool) = if let Some(ref lay) = lay_names {
                let l_set: HashSet<String> =
                    group.layout.as_ref().unwrap().iter().filter(|b| b.block_type == "L").flat_map(|b| b.names.iter().cloned()).collect();

                let xl_items: Vec<ItemSpec> = group.items.iter().filter(|i| l_set.contains(&i.name)).cloned().collect();
                let pool_items: Vec<ItemSpec> = group.items.iter().filter(|i| lay.contains(&i.name) && !l_set.contains(&i.name)).cloned().collect();

                (xl_items, pool_items)
            } else {
                let pick: Vec<ItemSpec> = if mains.len() <= 4 || mains.iter().all(|i| !i.variants.is_empty()) {
                    mains.clone()
                } else {
                    let with_k: Vec<ItemSpec> = mains.iter().filter(|i| i.shortcut.is_some()).cloned().collect();
                    let without_k: Vec<ItemSpec> = mains.iter().filter(|i| i.shortcut.is_none()).cloned().collect();
                    with_k.into_iter().chain(without_k).take(3).collect()
                };

                let xl_items: Vec<ItemSpec> = mains.iter().filter(|i| pick.iter().any(|p| p.name == i.name)).cloned().collect();
                let pool_items: Vec<ItemSpec> = mains.iter().filter(|i| !pick.iter().any(|p| p.name == i.name)).cloned().collect();

                (xl_items, pool_items)
            };

            let rest: Vec<ItemSpec> = group
                .items
                .iter()
                .filter(|i| i.mode == Mode::D && !i.is_toggle && !xl.iter().any(|x| x.name == i.name) && !pool.iter().any(|p| p.name == i.name))
                .cloned()
                .collect();

            let likely_set: HashSet<&str> = PZ_LIKELY.iter().copied().collect();
            let mut cand = pool;
            cand.extend(rest.iter().filter(|i| likely_set.contains(i.name.as_str())).cloned());
            cand.extend(rest.iter().filter(|i| !likely_set.contains(i.name.as_str())).cloned());

            let k = cand.len();
            let h = xl.len();

            let mut lc: Vec<ItemSpec> = Vec::new();
            let mut rc: Vec<ItemSpec> = Vec::new();
            let mut mc: Vec<ItemSpec> = Vec::new();

            if h == 2 {
                if k >= 2 {
                    mc = cand.iter().take(k.min(3)).cloned().collect();
                }
            } else if h == 1 || h == 3 {
                if k >= 4 {
                    lc = cand[0..2].to_vec();
                    rc = cand[2..4].to_vec();
                } else if k >= 2 {
                    rc = cand[0..k].to_vec();
                }
            } else if h == 0 {
                rc = cand.iter().take(k.min(3)).cloned().collect();
            }

            for item in xl.iter().chain(lc.iter()).chain(rc.iter()).chain(mc.iter()) {
                shown.insert(item.name.clone());
            }

            let make_x = |item: ItemSpec| (TileKind::Xl, false, vec![item]);
            let make_c = |items: Vec<ItemSpec>| {
                if items.is_empty() { None } else { Some((TileKind::S, false, items)) }
            };

            let mut columns = Vec::new();
            if h == 2 && !mc.is_empty() {
                columns.push(make_x(xl[0].clone()));
                if let Some(c) = make_c(mc) {
                    columns.push(c);
                }
                columns.push(make_x(xl[1].clone()));
            } else {
                if let Some(c) = make_c(lc.clone()) {
                    columns.push(c);
                }
                for item in &xl {
                    columns.push(make_x(item.clone()));
                }
                if let Some(c) = make_c(rc.clone()) {
                    columns.push(c);
                }
            }

            if h == 1 && lc.is_empty() && !rc.is_empty() {
                if !(*pz_group_no).is_multiple_of(2) {
                    columns.reverse();
                }
                *pz_group_no += 1;
            }

            (columns, group.items.iter().find(|i| i.mode == Mode::S).cloned())
        }
    } else {
        let mains: Vec<ItemSpec> = group.items.iter().filter(|i| i.mode != Mode::D && i.mode != Mode::S && !i.is_toggle).cloned().collect();

        let lay_names: Option<HashSet<String>> = group.layout.as_ref().map(|l| l.iter().flat_map(|b| b.names.iter().cloned()).collect());

        let (xl, pool) = if let Some(ref lay) = lay_names {
            let l_set: HashSet<String> =
                group.layout.as_ref().unwrap().iter().filter(|b| b.block_type == "L").flat_map(|b| b.names.iter().cloned()).collect();

            let xl_items: Vec<ItemSpec> = group.items.iter().filter(|i| l_set.contains(&i.name)).cloned().collect();
            let pool_items: Vec<ItemSpec> = group.items.iter().filter(|i| lay.contains(&i.name) && !l_set.contains(&i.name)).cloned().collect();

            (xl_items, pool_items)
        } else {
            let pick: Vec<ItemSpec> = if mains.len() <= 4 || mains.iter().all(|i| !i.variants.is_empty()) {
                mains.clone()
            } else {
                let with_k: Vec<ItemSpec> = mains.iter().filter(|i| i.shortcut.is_some()).cloned().collect();
                let without_k: Vec<ItemSpec> = mains.iter().filter(|i| i.shortcut.is_none()).cloned().collect();
                with_k.into_iter().chain(without_k).take(3).collect()
            };

            let xl_items: Vec<ItemSpec> = mains.iter().filter(|i| pick.iter().any(|p| p.name == i.name)).cloned().collect();
            let pool_items: Vec<ItemSpec> = mains.iter().filter(|i| !pick.iter().any(|p| p.name == i.name)).cloned().collect();

            (xl_items, pool_items)
        };

        let rest: Vec<ItemSpec> = group
            .items
            .iter()
            .filter(|i| i.mode == Mode::D && !i.is_toggle && !xl.iter().any(|x| x.name == i.name) && !pool.iter().any(|p| p.name == i.name))
            .cloned()
            .collect();

        let likely_set: HashSet<&str> = PZ_LIKELY.iter().copied().collect();
        let mut cand = pool;
        cand.extend(rest.iter().filter(|i| likely_set.contains(i.name.as_str())).cloned());
        cand.extend(rest.iter().filter(|i| !likely_set.contains(i.name.as_str())).cloned());

        let k = cand.len();
        let h = xl.len();

        let mut lc: Vec<ItemSpec> = Vec::new();
        let mut rc: Vec<ItemSpec> = Vec::new();
        let mut mc: Vec<ItemSpec> = Vec::new();

        if h == 2 {
            if k >= 2 {
                mc = cand.iter().take(k.min(3)).cloned().collect();
            }
        } else if h == 1 || h == 3 {
            if k >= 4 {
                lc = cand[0..2].to_vec();
                rc = cand[2..4].to_vec();
            } else if k >= 2 {
                rc = cand[0..k].to_vec();
            }
        } else if h == 0 {
            rc = cand.iter().take(k.min(3)).cloned().collect();
        }

        for item in xl.iter().chain(lc.iter()).chain(rc.iter()).chain(mc.iter()) {
            shown.insert(item.name.clone());
        }

        let make_x = |item: ItemSpec| (TileKind::Xl, false, vec![item]);
        let make_c = |items: Vec<ItemSpec>| {
            if items.is_empty() { None } else { Some((TileKind::S, false, items)) }
        };

        let mut columns = Vec::new();
        if h == 2 && !mc.is_empty() {
            columns.push(make_x(xl[0].clone()));
            if let Some(c) = make_c(mc) {
                columns.push(c);
            }
            columns.push(make_x(xl[1].clone()));
        } else {
            if let Some(c) = make_c(lc.clone()) {
                columns.push(c);
            }
            for item in &xl {
                columns.push(make_x(item.clone()));
            }
            if let Some(c) = make_c(rc.clone()) {
                columns.push(c);
            }
        }

        if h == 1 && lc.is_empty() && !rc.is_empty() {
            if !(*pz_group_no).is_multiple_of(2) {
                columns.reverse();
            }
            *pz_group_no += 1;
        }

        (columns, group.items.iter().find(|i| i.mode == Mode::S).cloned())
    };

    let mut final_cols = Vec::new();
    for (kind, is_key, tiles) in cols {
        let span = if kind == TileKind::Xl { 6 } else { pz_span(tiles.len()) };
        let tile_plans = tiles
            .into_iter()
            .map(|t| TilePlan {
                name: t.name,
                label: t.label,
                mode: t.mode,
                shortcut: t.shortcut,
                vars: if t.variants.is_empty() { None } else { Some(t.variants.into_iter().map(|v| v.name).collect()) },
            })
            .collect();

        final_cols.push(ColumnPlan { kind, key: is_key, span, tiles: tile_plans });
    }

    if let Some(sel) = sel_item {
        final_cols.push(ColumnPlan {
            kind: TileKind::Select,
            key: false,
            span: 6,
            tiles: vec![TilePlan { name: sel.name, label: sel.label, mode: Mode::S, shortcut: None, vars: None }],
        });
    }

    let hidden =
        group.items.iter().filter(|it| it.mode != Mode::O && it.mode != Mode::S && !shown.contains(&it.name)).map(|it| it.name.clone()).collect();

    GroupPlan { group: group.name.clone(), columns: final_cols, hidden }
}

pub fn plan_tab(tab_name: &str, groups: &[GroupSpec]) -> TabPlan {
    let mut pz_group_no = 0;
    let group_plans = groups.iter().map(|g| plan_group(tab_name, g, &mut pz_group_no)).collect();

    TabPlan { groups: group_plans }
}
