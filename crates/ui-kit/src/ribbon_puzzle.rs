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

    let is_sketch_constrain = tab_name == "Sketch" && group.name == "Constrain";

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
            if *pz_group_no % 2 != 0 {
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
