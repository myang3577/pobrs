//! The rows of the list of the best passives: building, filters, order, and tones.

use std::cmp::Ordering;

use pob_build::{ClusterNotablePower, NodePowerEntry, NodePowerResult};
use pob_data_gen::tree::NodeKind as DataNodeKind;
use pob_format::localize_number;
use pob_session::views::tree::nodes::{TreeNodeKind, TreeNodeView};
use rustc_hash::FxHashMap;

use super::ListOptions;

/// The passives that the list shows.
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
    /// All filters with their labels, in the order of the options.
    pub(crate) const ALL: [(Self, &str); 3] = [
        (Self::Unallocated, "Unallocated passives"),
        (
            Self::UnallocatedClusters,
            "Unallocated passives and cluster notables",
        ),
        (Self::Allocated, "Allocated passives"),
    ];
}

/// The order of the list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum PowerSort {
    /// The gain of the path to the passive for each of its points.
    #[default]
    PerPoint,
    /// The gain of the passive alone.
    Power,
    /// The points of the path to the passive.
    Points,
    /// The type of the passive.
    Type,
}

impl PowerSort {
    /// All orders with their labels, in the order of the options.
    pub(crate) const ALL: [(Self, &str); 4] = [
        (Self::PerPoint, "Sort by gain per point"),
        (Self::Power, "Sort by gain"),
        (Self::Points, "Sort by points"),
        (Self::Type, "Sort by type"),
    ];
}

/// A row, by its passive and its mastery effect. A mastery has a row for each effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct RowId {
    pub(crate) node_id: u32,
    pub(crate) mastery_effect: Option<u32>,
}

/// Visual tone for a numeric power delta cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PowerTone {
    Positive,
    Negative,
    Neutral,
}

/// One row of the list.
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
    /// `power` in percent of the stat of the build. `None` when the stat is 0 or a percentage.
    pub(crate) percent_text: Option<String>,
    /// Points needed (`None` for an anoint or a cluster jewel notable).
    pub(crate) points: Option<u32>,
    /// What the passive costs: its points, or how to get a passive that no path reaches.
    pub(crate) points_text: String,
    /// Numeric per-point value.
    pub(crate) per_point: f64,
    /// `per_point` as the row shows it: in percent as `percent_text`, or formatted. Empty for a
    /// cluster row.
    pub(crate) per_point_text: String,
    /// Tone for `power_text`.
    pub(crate) power_tone: PowerTone,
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

impl PowerReportRow {
    /// The identity of the row.
    #[must_use]
    pub(crate) const fn id(&self) -> RowId {
        RowId {
            node_id: self.node_id,
            mastery_effect: self.mastery_effect,
        }
    }
}

/// `count` points, as the rows and the buttons show them.
pub(crate) fn points_text(count: u32) -> String {
    match count {
        1 => "1 point".to_owned(),
        count => format!("{count} points"),
    }
}

/// `text` of `value` with a plus sign for a gain.
fn signed(value: f64, text: &str) -> String {
    if value > 0.0 && !text.starts_with('+') {
        format!("+{text}")
    } else {
        text.to_owned()
    }
}

/// `power` in percent of `base`, the stat of the build. `None` without a percentage: the stat is 0
/// or `text`, which shows `power`, is a percentage itself.
fn percent_text(power: f64, text: &str, base: Option<f64>) -> Option<String> {
    let base = base.filter(|base| base.is_finite() && *base != 0.0)?;
    if text.ends_with('%') || power == 0.0 {
        return None;
    }
    let percent = format!("{:.1}", power / base.abs() * 100.0);
    Some(match percent.as_str() {
        "0.0" => "under +0.1%".to_owned(),
        "-0.0" => "under -0.1%".to_owned(),
        _ => format!("{}%", signed(power, &localize_number(&percent))),
    })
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
    result: &NodePowerResult,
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
        .map_or_else(|| "Anoint only".to_owned(), points_text);
    Some(PowerReportRow {
        node_id: entry.node_id,
        mastery_effect: entry.mastery_effect,
        cluster: false,
        allocated: entry.allocated,
        node_type,
        name,
        stats,
        power: entry.power,
        power_text: signed(entry.power, &entry.power_text),
        percent_text: percent_text(entry.power, &entry.power_text, result.base),
        points: entry.points,
        points_text,
        per_point: entry.per_point,
        per_point_text: percent_text(entry.per_point, &entry.per_point_text, result.base)
            .unwrap_or_else(|| signed(entry.per_point, &entry.per_point_text)),
        power_tone: power_tone(entry.power, result.lower_is_better),
    })
}

fn cluster_row(cluster: &ClusterNotablePower, result: &NodePowerResult) -> PowerReportRow {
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
        power_text: signed(cluster.power, &cluster.power_text),
        percent_text: percent_text(cluster.power, &cluster.power_text, result.base),
        points: None,
        points_text: "Cluster jewel".to_owned(),
        per_point: 0.0,
        per_point_text: String::new(),
        power_tone: power_tone(cluster.power, result.lower_is_better),
    }
}

fn cmp_f64(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}

fn points_order(row: &PowerReportRow) -> u32 {
    row.points.unwrap_or(u32::MAX)
}

/// Builds, filters, and sorts rows of `result` for the list.
#[must_use]
pub(crate) fn power_report_rows(
    result: &NodePowerResult,
    nodes: &FxHashMap<u32, TreeNodeView>,
    cluster_nodes: &FxHashMap<u32, TreeNodeView>,
    options: ListOptions,
) -> Vec<PowerReportRow> {
    let ListOptions {
        filter,
        sort,
        show_masteries,
    } = options;
    let mut rows: Vec<PowerReportRow> = result
        .entries
        .iter()
        .filter_map(|entry| {
            let node = nodes
                .get(&entry.node_id)
                .or_else(|| cluster_nodes.get(&entry.node_id))?;
            entry_row(entry, node, result)
        })
        .collect();

    if filter == PowerReportFilter::UnallocatedClusters {
        rows.extend(result.clusters.iter().map(|c| cluster_row(c, result)));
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

    // The allocated passives have a loss, and the greatest loss is the best passive.
    let sign = if filter == PowerReportFilter::Allocated {
        1.0
    } else {
        -1.0
    };
    rows.sort_by(|left, right| {
        let by_power = cmp_f64(sign * left.power, sign * right.power);
        match sort {
            PowerSort::Type => left.node_type.cmp(right.node_type).then(by_power),
            PowerSort::Power => by_power,
            PowerSort::Points => points_order(left).cmp(&points_order(right)).then(by_power),
            PowerSort::PerPoint => cmp_f64(sign * left.per_point, sign * right.per_point)
                .then_with(|| points_order(left).cmp(&points_order(right)))
                .then(by_power),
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
    use pob_session::views::tree::nodes::{MasteryEffectView, TreeNodeKind, TreeNodeView};
    use rustc_hash::FxHashMap;

    use super::{ListOptions, PowerReportFilter, PowerSort, percent_text, power_report_rows};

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
            base: Some(4_000.0),
            entries: vec![
                NodePowerEntry {
                    node_id: 1,
                    mastery_effect: None,
                    allocated: false,
                    power: 100.0,
                    defense: None,
                    points: Some(2),
                    per_point: 50.0,
                    power_text: "100".to_owned(),
                    per_point_text: "50".to_owned(),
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
            ListOptions {
                filter: PowerReportFilter::Unallocated,
                show_masteries: true,
                sort: PowerSort::Power,
            },
        );
        assert_eq!(unalloc.len(), 2);
        assert_eq!(unalloc[0].name, "Alpha");
        assert_eq!(unalloc[0].power_text, "+100", "a gain has a sign");
        assert_eq!(unalloc[0].percent_text.as_deref(), Some("+2.5%"));
        assert_eq!(unalloc[0].points_text, "2 points");
        assert_eq!(unalloc[1].points_text, "1 point");
        assert_eq!(unalloc[1].name, "Life Mastery: +50 to maximum Life");

        let no_mastery = power_report_rows(
            &result,
            &nodes,
            &empty,
            ListOptions {
                filter: PowerReportFilter::Unallocated,
                show_masteries: false,
                sort: PowerSort::Power,
            },
        );
        assert_eq!(no_mastery.len(), 1);

        let with_clusters = power_report_rows(
            &result,
            &nodes,
            &empty,
            ListOptions {
                filter: PowerReportFilter::UnallocatedClusters,
                show_masteries: true,
                sort: PowerSort::Power,
            },
        );
        assert_eq!(with_clusters.len(), 3);
        assert_eq!(with_clusters[0].name, "Fettle");
        assert_eq!(with_clusters[0].points_text, "Cluster jewel");
        assert!(with_clusters[0].percent_text.is_some());

        let allocated = power_report_rows(
            &result,
            &nodes,
            &empty,
            ListOptions {
                filter: PowerReportFilter::Allocated,
                show_masteries: true,
                sort: PowerSort::Power,
            },
        );
        assert_eq!(allocated.len(), 1);
        assert_eq!(allocated[0].node_id, 3);
    }

    #[test]
    fn a_gain_shows_in_percent_of_a_stat_that_is_not_a_percentage() {
        assert_eq!(
            percent_text(-50.0, "-50", Some(200.0)).as_deref(),
            Some("-25.0%")
        );
        assert_eq!(percent_text(50.0, "50", Some(0.0)), None);
        assert_eq!(percent_text(50.0, "", None), None);
        assert_eq!(percent_text(2.0, "2.00%", Some(40.0)), None);
        assert_eq!(
            percent_text(1.0, "1", Some(1_000_000.0)).as_deref(),
            Some("under +0.1%")
        );
        assert_eq!(percent_text(0.0, "0", Some(200.0)), None);
    }

    #[test]
    fn sorts_power_report_rows_by_per_point() {
        let (nodes, result) = sample_nodes_and_result();
        let empty = FxHashMap::default();
        let by_per_point = power_report_rows(
            &result,
            &nodes,
            &empty,
            ListOptions {
                filter: PowerReportFilter::Unallocated,
                show_masteries: true,
                sort: PowerSort::PerPoint,
            },
        );
        assert_eq!(by_per_point[0].node_id, 2);
    }
}
