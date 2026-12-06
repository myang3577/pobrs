// Precision and threshold constants read clearer as numeric literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { BreakdownEntry, BreakdownModType } from "../../backend/types";
import { STAT } from "../../stats/stat-catalog";
import type { StatRow } from "../../stats/stat-row";
import { formatStat } from "../../stats/format";

const LOCALE = "en-US";

const EXTRA_LABELS: Readonly<Record<string, string>> = {
  Accuracy: "Accuracy",
  Ward: "Ward",
};

const STAT_BY_KEY: ReadonlyMap<string, StatRow> = new Map(
  Object.values(STAT).map((entry) => [entry.key, entry]),
);

const MOD_TYPE_LABEL: Readonly<Record<BreakdownModType, string>> = {
  BASE: "Base",
  FLAG: "Flag",
  INC: "Inc",
  LIST: "List",
  MAX: "Max",
  MIN: "Min",
  MORE: "More",
  OVERRIDE: "Override",
};

/** Human-readable label for a calculated output stat key. */
function breakdownStatLabel(statKey: string): string {
  const fromCatalog = STAT_BY_KEY.get(statKey);
  if (fromCatalog !== undefined) {
    return fromCatalog.label;
  }
  return EXTRA_LABELS[statKey] ?? statKey;
}

/** Formats a numeric value using the stat catalog format when known. */
function formatBreakdownFinal(statKey: string, value: number): string {
  const fromCatalog = STAT_BY_KEY.get(statKey);
  if (fromCatalog !== undefined) {
    return formatStat(value, fromCatalog.format);
  }
  return value.toLocaleString(LOCALE, { maximumFractionDigits: 4 });
}

function formatPlainNumber(value: number): string {
  return value.toLocaleString(LOCALE, { maximumFractionDigits: 4 });
}

function formatSigned(value: number): string {
  if (value > 0) {
    return `+${formatPlainNumber(value)}`;
  }
  return formatPlainNumber(value);
}

/** Formats a modifier entry's numeric contribution according to its modifier type. */
function formatEntryValue(modType: BreakdownModType, value: number): string {
  if (modType === "INC" || modType === "MORE") {
    return `${formatSigned(value)}%`;
  }
  if (modType === "BASE") {
    return formatSigned(value);
  }
  if (modType === "OVERRIDE") {
    return `= ${formatPlainNumber(value)}`;
  }
  return formatPlainNumber(value);
}

/** Formats the combined `more_mult` factor for the breakdown summary bar. */
function formatMoreMult(moreMult: number): string {
  return `×${moreMult.toLocaleString(LOCALE, { maximumFractionDigits: 3 })}`;
}

interface PartitionedEntries {
  readonly primary: readonly BreakdownEntry[];
  readonly secondary: readonly BreakdownEntry[];
}

/** Splits breakdown rows into primary formula contributors and supporting/secondary entries. */
function partitionEntries(entries: readonly BreakdownEntry[]): PartitionedEntries {
  const primary: BreakdownEntry[] = [];
  const secondary: BreakdownEntry[] = [];
  for (const entry of entries) {
    if (entry.primary) {
      primary.push(entry);
    } else {
      secondary.push(entry);
    }
  }
  return { primary, secondary };
}

export {
  MOD_TYPE_LABEL,
  breakdownStatLabel,
  formatBreakdownFinal,
  formatEntryValue,
  formatMoreMult,
  formatPlainNumber,
  formatSigned,
  partitionEntries,
};
