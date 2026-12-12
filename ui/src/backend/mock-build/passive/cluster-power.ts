import type { BuildView, ClusterNotablePower, PowerMetric, StatMap } from "../../types";

/** Decimals of the power text of the mock. */
const POWER_DECIMALS = 1;

/** Cluster notables of the mock `PoE` 1 data. The tree does not show them. */
const MOCK_CLUSTER_NOTABLES: readonly Omit<ClusterNotablePower, "power" | "power_text">[] = [
  { kind: "notable", name: "Fettle", node_id: 52_844, stats: ["+20 to maximum Life"] },
  {
    kind: "keystone",
    name: "Disciple of the Slaughter",
    node_id: 63_802,
    stats: ["Gain 1 Rage on Hit"],
  },
];

/** How the mock measures a stat after a change of the passives. */
interface ClusterMeasure {
  readonly build: BuildView;
  readonly metric: PowerMetric;
  readonly evaluate: (build: BuildView) => StatMap;
  readonly value: (stats: StatMap, key: string) => number;
}

/**
 * The power of each cluster notable, like the desktop backend. `PoE` 2 and `Offence/Defence` have
 * none.
 */
function mockClusterPower(measure: ClusterMeasure): readonly ClusterNotablePower[] {
  const { build, metric, evaluate, value } = measure;
  if (build.game !== "poe1" || metric.kind !== "stat") {
    return [];
  }
  const base = value(build.stats, metric.stat);
  return MOCK_CLUSTER_NOTABLES.map(({ kind, name, node_id: nodeId, stats }) => {
    const allocated = { ...build, allocated_nodes: [...build.allocated_nodes, nodeId] };
    const power = value(evaluate(allocated), metric.stat) - base;
    return { kind, name, node_id: nodeId, power, power_text: power.toFixed(POWER_DECIMALS), stats };
  });
}

export { mockClusterPower };
