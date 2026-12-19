//! Pure row building, filtering, sorting, and tone calculation for the Power Report drawer.

use std::cmp::Ordering;

use pob_build::{ClusterNotablePower, NodePowerEntry, NodePowerResult};
use pob_data_gen::tree::NodeKind as DataNodeKind;
use pob_workbench::views::tree::nodes::{TreeNodeKind, TreeNodeView};
use rustc_hash::FxHashMap;

/// Filter dropdown selection for the Power Report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum PowerReportFilter {
    /// Unallocated passive tree nodes with positive power.
    #[default]
    Unallocated,
    /// Unallocated passive tree nodes plus cluster jewel notables with positive power.
    UnallocatedClusters,
    /// Currently allocated passive tree nodes.
    Allocated,
}

impl PowerReportFilter {
    #[cfg(test)]
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Unallocated => 0,
            Self::UnallocatedClusters => 1,
            Self::Allocated => 2,
        }
    }

    pub(crate) const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::UnallocatedClusters,
            2 => Self::Allocated,
            _ => Self::Unallocated,
        }
    }
}

/// Sortable column of the Power Report table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PowerSortColumn {
    Type,
    Power,
    Points,
    PerPoint,
}

/// Visual tone for a numeric power delta cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PowerTone {
    Positive,
    Negative,
    Neutral,
}

/// One row displayed in the Power Report table.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PowerReportRow {
    /// Passive node ID (or template node ID for cluster rows).
    pub(crate) node_id: u32,
    /// Optional mastery effect ID.
    pub(crate) mastery_effect: Option<u32>,
    /// True for cluster jewel notables that are not mounted on the tree.
    pub(crate) cluster: bool,
    /// Whether this row represents an allocated node.
    pub(crate) allocated: bool,
    /// Display type (`Keystone`, `Mastery`, `Normal`, `Notable`).
    pub(crate) node_type: &'static str,
    /// Display name (includes mastery effect text for masteries).
    pub(crate) name: String,
    /// Stat lines shown in the row tooltip.
    pub(crate) stats: Vec<String>,
    /// Numeric power value.
    pub(crate) power: f64,
    /// Formatted power text.
    pub(crate) power_text: String,
    /// Points needed (`None` for Anoint or Cluster).
    pub(crate) points: Option<u32>,
    /// Display text for the `Points` column (`Cluster`, `Anoint`, or number).
    pub(crate) points_text: String,
    /// Numeric per-point value.
    pub(crate) per_point: f64,
    /// Formatted per-point text (`"--"` for cluster rows).
    pub(crate) per_point_text: String,
    /// Tone for `power_text`.
    pub(crate) power_tone: PowerTone,
    /// Tone for `per_point_text`.
    pub(crate) per_point_tone: PowerTone,
}

/// Computes the tone of a power delta value given `lower_is_better`.
#[must_use]
pub(crate) fn power_tone(value: f64, lower_is_better: bool) -> PowerTone {
    let improvement = if lower_is_better { -value } else { value };
    if improvement > 0.0 {
        PowerTone::Positive
    } else if improvement < 0.0 {
        PowerTone::Negative
    } else {
        PowerTone::Neutral
    }
}

fn node_type_label(kind: TreeNodeKind) -> Option<&'static str> {
    match kind {
        TreeNodeKind::Keystone => Some("Keystone"),
        TreeNodeKind::Mastery => Some("Mastery"),
        TreeNodeKind::Normal => Some("Normal"),
        TreeNodeKind::Notable => Some("Notable"),
        TreeNodeKind::Socket | TreeNodeKind::Start => None,
    }
}

fn entry_row(
    entry: &NodePowerEntry,
    node: &TreeNodeView,
    lower_is_better: bool,
) -> Option<PowerReportRow> {
    if node.ascendancy {
        return None;
    }
    let node_type = node_type_label(node.kind)?;
    let (name, stats) = if let Some(effect_id) = entry.mastery_effect {
        let effect = node.mastery_effects.iter().find(|e| e.id == effect_id);
        let stats = effect.map_or_default(|e| e.stats.clone());
        let name = if stats.is_empty() {
            node.name.clone()
        } else {
            format!("{}: {}", node.name, stats.join(" / "))
        };
        (name, stats)
    } else {
        (node.name.clone(), node.stats.clone())
    };
    let points_text = entry
        .points
        .map_or_else(|| "Anoint".to_owned(), |pts| pts.to_string());
    Some(PowerReportRow {
        node_id: entry.node_id,
        mastery_effect: entry.mastery_effect,
        cluster: false,
        allocated: entry.allocated,
        node_type,
        name,
        stats,
        power: entry.power,
        power_text: entry.power_text.clone(),
        points: entry.points,
        points_text,
        per_point: entry.per_point,
        per_point_text: entry.per_point_text.clone(),
        power_tone: power_tone(entry.power, lower_is_better),
        per_point_tone: power_tone(entry.per_point, lower_is_better),
    })
}

fn cluster_row(cluster: &ClusterNotablePower, lower_is_better: bool) -> PowerReportRow {
    let node_type = match cluster.kind {
        DataNodeKind::Keystone => "Keystone",
        _ => "Notable",
    };
    PowerReportRow {
        node_id: cluster.node_id,
        mastery_effect: None,
        cluster: true,
        allocated: false,
        node_type,
        name: cluster.name.clone(),
        stats: cluster.stats.clone(),
        power: cluster.power,
        power_text: cluster.power_text.clone(),
        points: None,
        points_text: "Cluster".to_owned(),
        per_point: 0.0,
        per_point_text: "--".to_owned(),
        power_tone: power_tone(cluster.power, lower_is_better),
        per_point_tone: PowerTone::Neutral,
    }
}

fn cmp_f64(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}

fn points_order(row: &PowerReportRow) -> u32 {
    row.points.unwrap_or(u32::MAX)
}

/// Builds, filters, and sorts rows of `result` for display in the Power Report table.
#[must_use]
pub(crate) fn power_report_rows(
    result: &NodePowerResult,
    nodes: &FxHashMap<u32, TreeNodeView>,
    cluster_nodes: &FxHashMap<u32, TreeNodeView>,
    filter: PowerReportFilter,
    show_masteries: bool,
    sort: Option<PowerSortColumn>,
) -> Vec<PowerReportRow> {
    let lower_is_better = result.lower_is_better;
    let mut rows: Vec<PowerReportRow> = result
        .entries
        .iter()
        .filter_map(|entry| {
            let node = nodes
                .get(&entry.node_id)
                .or_else(|| cluster_nodes.get(&entry.node_id))?;
            entry_row(entry, node, lower_is_better)
        })
        .collect();

    if filter == PowerReportFilter::UnallocatedClusters {
        rows.extend(
            result
                .clusters
                .iter()
                .map(|c| cluster_row(c, lower_is_better)),
        );
    }

    rows.retain(|row| {
        if !show_masteries && row.node_type == "Mastery" {
            return false;
        }
        match filter {
            PowerReportFilter::Allocated => row.allocated,
            PowerReportFilter::Unallocated => !row.cluster && !row.allocated && row.power > 0.0,
            PowerReportFilter::UnallocatedClusters => !row.allocated && row.power > 0.0,
        }
    });

    let default_dir = if lower_is_better { 1.0 } else { -1.0 };
    let sign = if filter == PowerReportFilter::Allocated {
        1.0
    } else {
        -1.0
    };

    rows.sort_by(|left, right| {
        let by_default = cmp_f64(default_dir * left.power, default_dir * right.power);
        let by_power = cmp_f64(sign * left.power, sign * right.power);
        match sort {
            None => by_default,
            Some(PowerSortColumn::Type) => left.node_type.cmp(right.node_type).then(by_power),
            Some(PowerSortColumn::Power) => by_power,
            Some(PowerSortColumn::Points) => {
                points_order(left).cmp(&points_order(right)).then(by_power)
            }
            Some(PowerSortColumn::PerPoint) => {
                cmp_f64(sign * left.per_point, sign * right.per_point)
                    .then_with(|| points_order(left).cmp(&points_order(right)))
            }
        }
    });
    rows
}

#[cfg(test)]
mod tests {
    use pob_build::{
        ClusterNotablePower, NodePowerEntry, NodePowerRequest, NodePowerResult, PowerMetric,
    };
    use pob_data_gen::tree::NodeKind as DataNodeKind;
    use pob_workbench::views::tree::nodes::{MasteryEffectView, TreeNodeKind, TreeNodeView};
    use rustc_hash::FxHashMap;

    use super::{PowerReportFilter, PowerSortColumn, power_report_rows};

    fn node(id: u32, kind: TreeNodeKind, name: &str) -> TreeNodeView {
        let mut node = crate::tabs::tree::model::test_tree_node(id, kind, name);
        node.stats = vec![format!("{name} stat")];
        if kind == TreeNodeKind::Mastery {
            node.mastery_effects = vec![MasteryEffectView {
                id: 77,
                stats: vec!["+50 to maximum Life".to_owned()],
                unsupported_lines: Vec::new(),
            }];
        }
        node
    }

    fn sample_nodes_and_result() -> (FxHashMap<u32, TreeNodeView>, NodePowerResult) {
        let mut nodes = FxHashMap::default();
        nodes.insert(1, node(1, TreeNodeKind::Notable, "Alpha"));
        nodes.insert(2, node(2, TreeNodeKind::Mastery, "Life Mastery"));
        nodes.insert(3, node(3, TreeNodeKind::Keystone, "Allocated Key"));
        let result = NodePowerResult {
            request: NodePowerRequest {
                metric: PowerMetric::Stat("Life".to_owned()),
                max_depth: None,
                weapon_set: 0,
            },
            lower_is_better: false,
            entries: vec![
                NodePowerEntry {
                    node_id: 1,
                    mastery_effect: None,
                    allocated: false,
                    power: 100.0,
                    defense: None,
                    points: Some(2),
                    per_point: 50.0,
                    power_text: "+100".to_owned(),
                    per_point_text: "+50".to_owned(),
                },
                NodePowerEntry {
                    node_id: 2,
                    mastery_effect: Some(77),
                    allocated: false,
                    power: 80.0,
                    defense: None,
                    points: Some(1),
                    per_point: 80.0,
                    power_text: "+80".to_owned(),
                    per_point_text: "+80".to_owned(),
                },
                NodePowerEntry {
                    node_id: 3,
                    mastery_effect: None,
                    allocated: true,
                    power: -120.0,
                    defense: None,
                    points: Some(1),
                    per_point: -120.0,
                    power_text: "-120".to_owned(),
                    per_point_text: "-120".to_owned(),
                },
            ],
            clusters: vec![ClusterNotablePower {
                node_id: 900,
                name: "Fettle".to_owned(),
                kind: DataNodeKind::Notable,
                stats: vec!["+20 to maximum Life".to_owned()],
                power: 150.0,
                power_text: "+150".to_owned(),
            }],
        };
        (nodes, result)
    }

    #[test]
    fn filters_masteries_clusters_and_allocated_rows() {
        let (nodes, result) = sample_nodes_and_result();
        let empty = FxHashMap::default();
        let unalloc = power_report_rows(
            &result,
            &nodes,
            &empty,
            PowerReportFilter::Unallocated,
            true,
            None,
        );
        assert_eq!(unalloc.len(), 2);
        assert_eq!(unalloc[0].name, "Alpha");
        assert_eq!(unalloc[1].name, "Life Mastery: +50 to maximum Life");

        let no_mastery = power_report_rows(
            &result,
            &nodes,
            &empty,
            PowerReportFilter::Unallocated,
            false,
            None,
        );
        assert_eq!(no_mastery.len(), 1);

        let with_clusters = power_report_rows(
            &result,
            &nodes,
            &empty,
            PowerReportFilter::UnallocatedClusters,
            true,
            None,
        );
        assert_eq!(with_clusters.len(), 3);
        assert_eq!(with_clusters[0].name, "Fettle");
        assert_eq!(with_clusters[0].points_text, "Cluster");

        let allocated = power_report_rows(
            &result,
            &nodes,
            &empty,
            PowerReportFilter::Allocated,
            true,
            None,
        );
        assert_eq!(allocated.len(), 1);
        assert_eq!(allocated[0].node_id, 3);
    }

    #[test]
    fn sorts_power_report_rows_by_per_point() {
        let (nodes, result) = sample_nodes_and_result();
        let empty = FxHashMap::default();
        let by_per_point = power_report_rows(
            &result,
            &nodes,
            &empty,
            PowerReportFilter::Unallocated,
            true,
            Some(PowerSortColumn::PerPoint),
        );
        assert_eq!(by_per_point[0].node_id, 2);
    }
}
