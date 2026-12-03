// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { StatMap } from "../backend/types";
import { nonFiniteText } from "./format";

/** Stat values of a pinned baseline. A non-finite stat is `Infinity`, `-Infinity`, or `NaN`. */
type BaselineStats = Readonly<Record<string, number>>;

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

type StatValue = StatMap[string] | undefined;

function transitionDelta(from: string, to: string): StatDelta {
  return { direction: "neutral", text: `${from} → ${to}` };
}

function finiteText(value: number): string {
  return value.toLocaleString(LOCALE, { maximumFractionDigits: 2 });
}

function isFiniteNumber(value: StatValue): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

/** A stat that changed after a non-finite baseline. Two equal non-finite values show nothing. */
function fromNonFinite(current: StatValue, previous: number): StatDelta | undefined {
  if (isFiniteNumber(current)) {
    return transitionDelta(nonFiniteText(previous), finiteText(current));
  }
  if (current === undefined) {
    return undefined;
  }
  // A `null` stat is a non-finite value of unknown kind, as in the baseline.
  const next = current ?? Number.NaN;
  if (Object.is(next, previous)) {
    return undefined;
  }
  return transitionDelta(nonFiniteText(previous), nonFiniteText(next));
}

/** A stat that went non-finite. A stat that the baseline lacks has no value to show. */
function toNonFinite(current: StatValue, previous: number | undefined): StatDelta | undefined {
  if (current !== undefined && previous !== undefined) {
    return transitionDelta(finiteText(previous), nonFiniteText(current));
  }
  return undefined;
}

function changeOf(current: number, previous: number): StatDelta | undefined {
  const delta = formatStatDelta(current, previous);
  if (delta.direction === "neutral") {
    return undefined;
  }
  return delta;
}

/**
 * The change of a stat against the baseline, or `undefined` when there is nothing to show. A stat
 * that the baseline lacks counts as zero there. A move between a finite and a non-finite value has
 * no meaningful size, so it is a neutral `from → to` marker and not a signed badge.
 */
function statDelta(
  stats: StatMap,
  baseline: BaselineStats | undefined,
  key: string,
): StatDelta | undefined {
  if (baseline === undefined) {
    return undefined;
  }
  const current = stats[key];
  const previous = baseline[key];
  if (previous !== undefined && !Number.isFinite(previous)) {
    return fromNonFinite(current, previous);
  }
  if (!isFiniteNumber(current)) {
    return toNonFinite(current, previous);
  }
  return changeOf(current, previous ?? 0);
}

export { formatStatDelta, statDelta };
export type { BaselineStats, StatDelta };
