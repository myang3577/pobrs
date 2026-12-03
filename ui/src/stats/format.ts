// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

type StatFormat = "dec1" | "dec2" | "int" | "percent" | "ratio";

const MISSING = "—";
const LOCALE = "en-US";

function fixed(value: number, digits: number): string {
  return value.toLocaleString(LOCALE, {
    maximumFractionDigits: digits,
    minimumFractionDigits: digits,
  });
}

/** A `ratio` is a multiplier that the UI shows as a percentage. */
const FORMATTERS: Readonly<Record<StatFormat, (value: number) => string>> = {
  dec1: (value) => fixed(value, 1),
  dec2: (value) => fixed(value, 2),
  int: (value) => Math.round(value).toLocaleString(LOCALE),
  percent: (value) => `${value.toLocaleString(LOCALE, { maximumFractionDigits: 2 })}%`,
  ratio: (value) => `${Math.round(value * 100).toLocaleString(LOCALE)}%`,
};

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
function formatStat(value: number | null | undefined, format: StatFormat): string {
  if (typeof value !== "number") {
    return MISSING;
  }
  if (!Number.isFinite(value)) {
    return nonFiniteText(value);
  }
  return FORMATTERS[format](value);
}

export { formatStat, nonFiniteText };
export type { StatFormat };
