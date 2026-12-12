const LOCALE = "en-US";

const DPS_FORMAT = new Intl.NumberFormat(LOCALE, {
  maximumFractionDigits: 1,
  minimumFractionDigits: 1,
});
const PERCENT_FORMAT = new Intl.NumberFormat(LOCALE, { maximumFractionDigits: 2 });

function formatDps(value: number): string {
  return DPS_FORMAT.format(value);
}

function formatPercent(value: number): string {
  return `${PERCENT_FORMAT.format(value)}%`;
}

/**
 * The text of a stat that is not finite, as upstream's LuaJIT `string.format` writes it. `null` is
 * a stat of unknown kind.
 */
function nonFiniteText(value: number | null): string {
  if (value === Number.POSITIVE_INFINITY) {
    return "inf";
  }
  if (value === Number.NEGATIVE_INFINITY) {
    return "-inf";
  }
  return "nan";
}

export { formatDps, formatPercent, nonFiniteText };
