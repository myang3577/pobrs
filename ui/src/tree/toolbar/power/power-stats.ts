// The stats that node power measures, in the order of upstream `data.powerStatList`.

import type { Game, PowerMetric } from "../../../backend/types";
import { POWER_STATS } from "../../../stats/power-stat-list";

/** One choice of the node power stat list. */
interface PowerStatOption {
  readonly label: string;
  readonly metric: PowerMetric;
}

/** Stats that the minion copies leave out: they do not exist on minions. */
const NOT_ON_MINIONS: ReadonlySet<string> = new Set([
  "AverageDamage",
  "TotalDot",
  "Str",
  "Dex",
  "Int",
  "Spirit",
  "EffectiveLootRarityMod",
  "LightRadiusMod",
]);

const OFFENCE_DEFENCE: PowerStatOption = {
  label: "Offence/Defence",
  metric: { kind: "offence_defence" },
};

/** A stat of the list and its output name in one game. */
interface GameStat {
  readonly label: string;
  readonly stat: string;
}

function hasMinionCopy(entry: GameStat): boolean {
  return !entry.stat.includes("DPS") && !NOT_ON_MINIONS.has(entry.stat);
}

function statOption(entry: GameStat): PowerStatOption {
  return { label: entry.label, metric: { kind: "stat", stat: entry.stat } };
}

function statOptions(game: Game): readonly PowerStatOption[] {
  const known = POWER_STATS.map(([label, poe1, poe2]): GameStat => ({
    label,
    stat: { poe1, poe2 }[game],
  })).filter((entry) => entry.stat !== "");
  // Upstream appends a minion copy of each stat that a minion has.
  const minion = known
    .filter((entry) => hasMinionCopy(entry))
    .map((entry): GameStat => ({ label: `Minion ${entry.label}`, stat: `Minion${entry.stat}` }));
  return [OFFENCE_DEFENCE, ...[...known, ...minion].map((entry) => statOption(entry))];
}

/** The node power stats of each game. The first one, Offence/Defence, is the default. */
const POWER_STAT_OPTIONS: Readonly<Record<Game, readonly PowerStatOption[]>> = {
  poe1: statOptions("poe1"),
  poe2: statOptions("poe2"),
};

/** The key of a metric in a select list. */
function metricKey(metric: PowerMetric): string {
  if (metric.kind === "stat") {
    return metric.stat;
  }
  return metric.kind;
}

/** The label of `metric` in the stat list of `game`. */
function metricLabel(game: Game, metric: PowerMetric): string {
  const key = metricKey(metric);
  return POWER_STAT_OPTIONS[game].find((option) => metricKey(option.metric) === key)?.label ?? key;
}

export { OFFENCE_DEFENCE, POWER_STAT_OPTIONS, metricKey, metricLabel };
