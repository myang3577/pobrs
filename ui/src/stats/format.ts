// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

type StatFormat = "dec1" | "dec2" | "int" | "percent" | "ratio" | "signedDec1";

const MISSING = "—";
const LOCALE = "en-US";
const COMPACT_THOUSAND = 10_000;
const COMPACT_MILLION = 1_000_000;
const COMPACT_BILLION = 1_000_000_000;

function fixed(value: number, digits: number): string {
  return value.toLocaleString(LOCALE, {
    maximumFractionDigits: digits,
    minimumFractionDigits: digits,
  });
}

function signedFixed(value: number, digits: number): string {
  const formatted = fixed(value, digits);
  if (value > 0) {
    return `+${formatted}`;
  }
  return formatted;
}

/** A `ratio` is a multiplier that the UI shows as a percentage. */
const FORMATTERS: Readonly<Record<StatFormat, (value: number) => string>> = {
  dec1: (value) => fixed(value, 1),
  dec2: (value) => fixed(value, 2),
  int: (value) => Math.round(value).toLocaleString(LOCALE),
  percent: (value) => `${value.toLocaleString(LOCALE, { maximumFractionDigits: 2 })}%`,
  ratio: (value) => `${Math.round(value * 100).toLocaleString(LOCALE)}%`,
  signedDec1: (value) => signedFixed(value, 1),
};

/** Compact K / M / B suffix for large numeric values, matching upstream PoB thresholds. */
function compactNumber(value: number): string | undefined {
  const magnitude = Math.abs(value);
  if (magnitude >= COMPACT_BILLION) {
    return `${fixed(value / COMPACT_BILLION, 1)}B`;
  }
  if (magnitude >= COMPACT_MILLION) {
    return `${fixed(value / COMPACT_MILLION, 1)}M`;
  }
  if (magnitude >= COMPACT_THOUSAND) {
    return `${fixed(value / 1000, 1)}K`;
  }
  return undefined;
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
