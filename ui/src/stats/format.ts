// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

type StatFormat = "dec1" | "dec2" | "int" | "percent" | "ratio" | "signedDec1";

const MISSING = "—";
const LOCALE = "en-US";
const COMPACT_THOUSAND = 10_000;
const COMPACT_MILLION = 1_000_000;
const COMPACT_BILLION = 1_000_000_000;
const COMPACT_ROLLOVER = 1000;
const SAFE_ROUND_LIMIT = 1e14;

function normalizeZero(value: number): number {
  if (value === 0) {
    return 0;
  }
  return value;
}

function roundTo(value: number, digits: number): number {
  if (Math.abs(value) >= SAFE_ROUND_LIMIT) {
    return value;
  }
  const factor = 10 ** digits;
  const rounded = (Math.sign(value) * Math.round(Math.abs(value) * factor)) / factor;
  return normalizeZero(rounded);
}

function fixed(value: number, digits: number): string {
  return roundTo(value, digits).toLocaleString(LOCALE, {
    maximumFractionDigits: digits,
    minimumFractionDigits: digits,
  });
}

function signedFixed(value: number, digits: number): string {
  const rounded = roundTo(value, digits);
  const formatted = rounded.toLocaleString(LOCALE, {
    maximumFractionDigits: digits,
    minimumFractionDigits: digits,
  });
  if (rounded > 0) {
    return `+${formatted}`;
  }
  return formatted;
}

/** A `ratio` is a multiplier that the UI shows as a percentage. */
const FORMATTERS: Readonly<Record<StatFormat, (value: number) => string>> = {
  dec1: (value) => fixed(value, 1),
  dec2: (value) => fixed(value, 2),
  int: (value) => roundTo(value, 0).toLocaleString(LOCALE),
  percent: (value) => `${roundTo(value, 2).toLocaleString(LOCALE, { maximumFractionDigits: 2 })}%`,
  ratio: (value) => `${roundTo(value * 100, 0).toLocaleString(LOCALE)}%`,
  signedDec1: (value) => signedFixed(value, 1),
};

type CompactUnit = readonly [divisor: number, suffix: string];

function formatCompactUnit(value: number, current: CompactUnit, next: CompactUnit): string {
  const scaled = roundTo(value / current[0], 1);
  if (Math.abs(scaled) >= COMPACT_ROLLOVER) {
    return `${fixed(value / next[0], 1)}${next[1]}`;
  }
  return `${fixed(scaled, 1)}${current[1]}`;
}

/** Compact K / M / B suffix for large numeric values, matching upstream PoB thresholds. */
function compactNumber(value: number): string | undefined {
  const magnitude = Math.abs(value);
  if (magnitude < COMPACT_THOUSAND) {
    return undefined;
  }
  if (magnitude >= COMPACT_BILLION) {
    return `${fixed(value / COMPACT_BILLION, 1)}B`;
  }
  if (magnitude >= COMPACT_MILLION) {
    return formatCompactUnit(value, [COMPACT_MILLION, "M"], [COMPACT_BILLION, "B"]);
  }
  return formatCompactUnit(value, [1000, "K"], [COMPACT_MILLION, "M"]);
}

/** The text of a stat that is not finite. `null` is a stat of unknown kind. */
function nonFiniteText(value: number | null): string {
  if (value === Number.POSITIVE_INFINITY) {
    return "∞";
  }
  if (value === Number.NEGATIVE_INFINITY) {
    return "-∞";
  }
  return "NaN";
}

/** Formats a stat. A missing value shows as a dash, and a non-finite one as its own text. */
function formatStat(value: number | null | undefined, format: StatFormat, compact = false): string {
  if (typeof value !== "number") {
    return MISSING;
  }
  if (!Number.isFinite(value)) {
    return nonFiniteText(value);
  }
  if (compact) {
    const shortened = compactNumber(value);
    if (shortened !== undefined) {
      return shortened;
    }
  }
  return FORMATTERS[format](value);
}

export { formatStat, nonFiniteText };
export type { StatFormat };
