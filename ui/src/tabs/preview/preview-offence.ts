import type { BuildView, StatMap } from "../../backend/types";
import type { SidebarSection, SidebarView } from "../../backend/types/calcs";
import { formatDps, formatPercent } from "../../stats/format";
import { readFinite, readFirstFinite, statItem } from "./preview-types";
import type { PreviewStatItem } from "./preview-types";

const ZERO = 0;
const SPEED_MIN = 0.001;
const CRIT_CHANCE_MIN = 20;
const CRIT_MULTI_MIN = 1;
const CRIT_MULTI_SCALE = 100;
const SPEED_DIGITS = 2;

const SPEED_FORMAT = new Intl.NumberFormat("en-US", { maximumFractionDigits: SPEED_DIGITS });

function isPositive(stats: StatMap, key: string): boolean {
  const value = readFinite(stats, key);
  return value !== undefined && value > ZERO;
}

function hasMinionOffence(build: BuildView, stats: StatMap): boolean {
  return (
    build.sidebar.minion.length > ZERO ||
    isPositive(stats, "Minion.CombinedDPS") ||
    isPositive(stats, "Minion.TotalDPS")
  );
}

function actorStat(stats: StatMap, key: string, minion: boolean): number | undefined {
  if (minion) {
    return readFinite(stats, `Minion.${key}`);
  }
  return readFinite(stats, key);
}

function dpsEntry(
  stats: StatMap,
  keys: readonly string[],
  label: string,
): PreviewStatItem | undefined {
  const value = readFirstFinite(stats, keys);
  if (value === undefined || value <= ZERO) {
    return undefined;
  }
  return statItem({ key: keys[ZERO] ?? label, label, text: formatDps(value) });
}

function resolveDpsItem(stats: StatMap, minion: boolean): PreviewStatItem | undefined {
  const full = dpsEntry(stats, ["FullDPS"], "Full DPS");
  if (full !== undefined) {
    return full;
  }
  if (minion) {
    const minionDps = dpsEntry(stats, ["Minion.CombinedDPS", "Minion.TotalDPS"], "Minion DPS");
    if (minionDps !== undefined) {
      return minionDps;
    }
  }
  return dpsEntry(stats, ["CombinedDPS", "TotalDPS"], "Combined DPS");
}

function critItems(stats: StatMap, minion: boolean): PreviewStatItem[] {
  const chance = actorStat(stats, "CritChance", minion);
  if (chance === undefined || chance < CRIT_CHANCE_MIN) {
    return [];
  }
  const items = [
    statItem({ key: "CritChance", label: "Crit Chance", text: formatPercent(chance) }),
  ];
  const multi = actorStat(stats, "CritMultiplier", minion);
  if (multi !== undefined && multi >= CRIT_MULTI_MIN) {
    items.push(
      statItem({
        key: "CritMultiplier",
        label: "Crit Multiplier",
        text: formatPercent(multi * CRIT_MULTI_SCALE),
      }),
    );
  }
  return items;
}

function sidebarLabel(sections: readonly SidebarSection[], key: string): string | undefined {
  return sections.flatMap((section) => section.blocks.flat()).find((row) => row.key === key)?.label;
}

function speedLabel(sidebar: SidebarView, minion: boolean): string | undefined {
  if (minion) {
    return sidebarLabel(sidebar.minion, "Minion.Speed");
  }
  return sidebarLabel(sidebar.player, "Speed");
}

function speedItem(
  stats: StatMap,
  sidebar: SidebarView,
  minion: boolean,
): PreviewStatItem | undefined {
  const speed = actorStat(stats, "Speed", minion);
  if (speed === undefined || speed <= SPEED_MIN) {
    return undefined;
  }
  return statItem({
    key: "Speed",
    label: "Speed",
    text: SPEED_FORMAT.format(speed),
    title: speedLabel(sidebar, minion),
  });
}

function hitChanceItem(stats: StatMap, minion: boolean): PreviewStatItem | undefined {
  const hitChance = actorStat(stats, "HitChance", minion);
  if (hitChance === undefined || hitChance <= ZERO) {
    return undefined;
  }
  return statItem({ key: "HitChance", label: "Hit Chance", text: formatPercent(hitChance) });
}

/** Offence stats for the preview summary: DPS, speed, crit, and hit chance. */
function buildOffenceItems(build: BuildView, stats: StatMap): readonly PreviewStatItem[] {
  const minion = hasMinionOffence(build, stats);
  return [
    resolveDpsItem(stats, minion),
    speedItem(stats, build.sidebar, minion),
    ...critItems(stats, minion),
    hitChanceItem(stats, minion),
  ].filter((item): item is PreviewStatItem => item !== undefined);
}

export { buildOffenceItems };
