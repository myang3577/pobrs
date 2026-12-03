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

/** Formats a stat. A missing or non-finite value shows as a dash. */
function formatStat(value: number | null | undefined, format: StatFormat): string {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    return MISSING;
  }
  return FORMATTERS[format](value);
}

export { formatStat };
export type { StatFormat };
