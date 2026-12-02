// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { StatMap } from "../backend/types";

/** A finite baseline stat, or a marker when the pinned stat was non-finite (e.g. infinite). */
type BaselineValue = number | "non-finite";

/** Stat values of a pinned baseline. */
type BaselineStats = Readonly<Record<string, BaselineValue>>;

type DeltaDirection = "negative" | "neutral" | "positive";

interface StatDelta {
  /** Signed text, for example `+124 (+4.2%)`. Empty when the direction is neutral. */
  readonly text: string;
  /** The sign of the change. A lower value is not always worse, so this is not a judgement. */
  readonly direction: DeltaDirection;
}

const LOCALE = "en-US";
const NEUTRAL: StatDelta = { direction: "neutral", text: "" };
/** From this size a change shows as a whole number. */
const WHOLE_NUMBER_FROM = 100;

function groupedNumber(value: number, digits: number): string {
  return Math.abs(value).toLocaleString(LOCALE, { maximumFractionDigits: digits });
}

function signOf(value: number): "+" | "-" {
  if (value < 0) {
    return "-";
  }
  return "+";
}

function directionOf(value: number): "negative" | "positive" {
  if (value < 0) {
    return "negative";
  }
  return "positive";
}

function percentText(delta: number, baseline: number): string {
  if (baseline === 0) {
    return "";
  }
  const percent = (delta / Math.abs(baseline)) * 100;
  return ` (${signOf(percent)}${groupedNumber(percent, 1)}%)`;
}

function fractionDigits(delta: number): number {
  if (Math.abs(delta) >= WHOLE_NUMBER_FROM) {
    return 0;
  }
  return 2;
}

/** The signed change from a baseline value to a current value. A zero change is neutral. */
function formatStatDelta(current: number, baseline: number): StatDelta {
  const delta = current - baseline;
  if (!Number.isFinite(delta)) {
    return NEUTRAL;
  }
  const magnitude = groupedNumber(delta, fractionDigits(delta));
  // A change that rounds to zero is float noise.
  if (Number(magnitude.replaceAll(",", "")) === 0) {
    return NEUTRAL;
  }
  const text = `${signOf(delta)}${magnitude}${percentText(delta, baseline)}`;
  return { direction: directionOf(delta), text };
}

/**
 * The change of a stat against the baseline, or `undefined` when there is nothing to show. A stat
 * that the baseline lacks counts as zero there; a non-finite baseline stat suppresses the badge so
 * dropping from infinity does not show as a positive gain.
 */
function statDelta(
  stats: StatMap,
  baseline: BaselineStats | undefined,
  key: string,
): StatDelta | undefined {
  const current = stats[key];
  if (baseline === undefined || typeof current !== "number" || !Number.isFinite(current)) {
    return undefined;
  }
  const previous = baseline[key];
  if (previous === "non-finite") {
    return undefined;
  }
  const delta = formatStatDelta(current, previous ?? 0);
  if (delta.direction === "neutral") {
    return undefined;
  }
  return delta;
}

export { formatStatDelta, statDelta };
export type { BaselineStats, BaselineValue, StatDelta };
