// Text lines of the gem hover tooltip. The engine returns raw stat keys, not stat descriptions.

// Zero is "none" and one is the first letter, which read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  GemColor,
  GemCost,
  GemEffectTooltip,
  GemRequirements,
  GemReservation,
  GemStatValue,
} from "../../../backend/types/gems";

/** The most stat lines of one stat set. More lines collapse into one count line. */
const MAX_STAT_LINES = 8;
const MAX_FRACTION_DIGITS = 2;
const NO_REQUIREMENT = 0;
const PER_MINUTE = "PerMinute";

/** The CSS class of a gem name in its attribute color. A missing color is neutral. */
function gemColorClass(color: GemColor | undefined): string {
  return `gem-color-${color ?? "none"}`;
}

function formatNumber(value: number): string {
  return Number(value.toFixed(MAX_FRACTION_DIGITS)).toString();
}

function capitalize(word: string): string {
  return word.charAt(0).toUpperCase() + word.slice(1);
}

/** `spell_minimum_base_fire_damage` becomes `Spell Minimum Base Fire Damage`. */
function humanizeStat(key: string): string {
  return key
    .split("_")
    .filter((word) => word !== "")
    .map((word) => capitalize(word))
    .join(" ");
}

/** Gem tags as one line, for example `Spell, Projectile, Fire`. */
function tagsLine(tags: readonly string[]): string {
  return tags
    .map((tag) =>
      tag
        .split(" ")
        .map((word) => capitalize(word))
        .join(" "),
    )
    .join(", ");
}

/** For example `Requires Level 70, 155 Int`. `undefined` when the gem has no requirement. */
function requirementsLine(requirements: GemRequirements): string | undefined {
  const parts = [
    ["Level ", requirements.level, ""],
    ["", requirements.str, " Str"],
    ["", requirements.dex, " Dex"],
    ["", requirements.int, " Int"],
  ] as const;
  const shown = parts
    .filter(([, value]) => value > NO_REQUIREMENT)
    .map(([prefix, value, suffix]) => `${prefix}${value}${suffix}`);
  if (shown.length === 0) {
    return undefined;
  }
  return `Requires ${shown.join(", ")}`;
}

function costLine(cost: GemCost): string {
  if (cost.resource.endsWith(PER_MINUTE)) {
    const resource = cost.resource.slice(0, -PER_MINUTE.length);
    return `${resource} Cost: ${formatNumber(cost.amount)} per second`;
  }
  return `${cost.resource} Cost: ${formatNumber(cost.amount)}`;
}

function reservationLine(reservation: GemReservation): string {
  const amount = `${reservation.resource} Reservation: ${formatNumber(reservation.amount)}`;
  if (reservation.percent) {
    return `${amount}%`;
  }
  return amount;
}

function secondsText(seconds: number): string {
  if (seconds === 0) {
    return "Instant";
  }
  return `${formatNumber(seconds)} sec`;
}

type EffectField = (effect: GemEffectTooltip) => string | undefined;

function optionalLine(value: number | null, format: (value: number) => string): string | undefined {
  if (value === null) {
    return undefined;
  }
  return format(value);
}

/** The single-value lines of an effect in upstream tooltip order. */
const EFFECT_FIELDS: readonly EffectField[] = [
  (effect) =>
    optionalLine(effect.cost_multiplier, (value) => `Cost & Reservation Multiplier: ${value}%`),
  (effect) => optionalLine(effect.cast_time_secs, (value) => `Cast Time: ${secondsText(value)}`),
  (effect) =>
    optionalLine(effect.attack_speed_percent, (value) => `Attack Speed: ${value}% of base`),
  (effect) =>
    optionalLine(effect.attack_time_secs, (value) => `Attack Time: ${secondsText(value)}`),
  (effect) =>
    optionalLine(effect.attack_damage_percent, (value) => `Attack Damage: ${value}% of base`),
  (effect) => optionalLine(effect.cooldown_secs, (value) => `Cooldown Time: ${secondsText(value)}`),
  (effect) => optionalLine(effect.stored_uses, (value) => `Stored Uses: ${value}`),
  (effect) =>
    optionalLine(effect.crit_chance, (value) => `Critical Chance: ${formatNumber(value)}%`),
  (effect) =>
    optionalLine(
      effect.damage_effectiveness_percent,
      (value) => `Effectiveness of Added Damage: ${formatNumber(value)}%`,
    ),
];

/** Cost, reservation, timing, and damage lines of one effect. */
function effectLines(effect: GemEffectTooltip): readonly string[] {
  const fields = EFFECT_FIELDS.map((field) => field(effect)).filter(
    (line): line is string => line !== undefined,
  );
  return [
    ...effect.costs.map((cost) => costLine(cost)),
    ...effect.reservations.map((reservation) => reservationLine(reservation)),
    ...fields,
  ];
}

/** Humanized stat lines, at most `MAX_STAT_LINES` and a count line for the rest. */
function statLines(stats: readonly GemStatValue[]): readonly string[] {
  const lines = stats
    .slice(0, MAX_STAT_LINES)
    .map((entry) => `${humanizeStat(entry.stat)}: ${formatNumber(entry.value)}`);
  const hidden = stats.length - MAX_STAT_LINES;
  if (hidden > 0) {
    lines.push(`…and ${hidden} more`);
  }
  return lines;
}

export {
  MAX_STAT_LINES,
  effectLines,
  gemColorClass,
  humanizeStat,
  requirementsLine,
  statLines,
  tagsLine,
};
