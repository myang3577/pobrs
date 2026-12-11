// Precision and threshold constants read clearer as numeric literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { BreakdownEntry, BreakdownModType, BreakdownUnit } from "../../backend/types";

const LOCALE = "en-US";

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

/** Formats a stat formula component value in its display unit. */
function formatComponentValue(unit: BreakdownUnit, value: number): string {
  if (unit === "percent") {
    return `${formatPlainNumber(value)}%`;
  }
  if (unit === "multiplier") {
    return formatMoreMult(value);
  }
  if (unit === "per_second") {
    return `${formatPlainNumber(value)}/s`;
  }
  return formatPlainNumber(value);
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
  formatComponentValue,
  formatEntryValue,
  formatMoreMult,
  formatPlainNumber,
  formatSigned,
  partitionEntries,
};
