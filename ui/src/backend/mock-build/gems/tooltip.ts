// Demo fixtures mirror the JSON that the Rust commands return, including field order.
/* oxlint-disable eslint/no-ternary, eslint/sort-keys */

// Demo levels, requirements, and stat values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The set of loaded games is a mutable type that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, GemOption } from "../../types";
import type {
  GemTextColor,
  GemTextSpan,
  GemTooltip,
  GemTooltipLine,
  GemTooltipRequest,
} from "../../types/gems";
import { findMockGem } from ".";

const MAX_LEVEL = 20;
const SEPARATOR: GemTooltipLine = { style: "separator", spans: [] };

function span(color: GemTextColor, text: string): GemTextSpan {
  return { color, text };
}

function body(...spans: readonly GemTextSpan[]): GemTooltipLine {
  return { style: "body", spans };
}

function title(text: string): GemTooltipLine {
  return { style: "title", spans: [span("gem", text)] };
}

function labeled(label: string, value: string): GemTooltipLine {
  return body(span("label", label), span("normal", value));
}

/** `Spell, Fire`: the gem tags without the attribute and active skill tags. */
function tagString(gem: GemOption): string {
  const hidden = new Set(["dexterity", "grants_active_skill", "intelligence", "strength"]);
  return gem.tags
    .filter((tag) => !hidden.has(tag))
    .map((tag) => tag.charAt(0).toUpperCase() + tag.slice(1))
    .join(", ");
}

/** Sample lines of an active gem that is not a buff: an attack or a spell. */
function hitLines(game: Game, gem: GemOption, level: number): readonly GemTooltipLine[] {
  const cost = labeled("Cost: ", `${6 + level} Mana`);
  if (gem.tags.includes("attack")) {
    return [
      cost,
      labeled("Attack Speed: ", "100% of base"),
      labeled("Attack Damage: ", "150% of base"),
    ];
  }
  const crit = game === "poe1" ? "Critical Strike Chance: " : "Critical Hit Chance: ";
  return [cost, labeled("Cast Time: ", "0.75 sec"), labeled(crit, "6.00%")];
}

/** Sample effect lines by gem kind: support, aura or buff, attack, or spell. */
function effectLines(game: Game, gem: GemOption, level: number): readonly GemTooltipLine[] {
  if (gem.is_support) {
    return [labeled("Cost & Reservation Multiplier: ", "130%")];
  }
  if (gem.tags.includes("persistent")) {
    return [labeled("Reservation: ", "30 Spirit"), labeled("Cast Time: ", "Instant")];
  }
  if (gem.tags.includes("aura")) {
    return [labeled("Reservation: ", "50% Mana"), labeled("Cast Time: ", "1.20 sec")];
  }
  return hitLines(game, gem, level);
}

/** Sample requirements. A support needs half of the attribute, like `PoE` 1 upstream. */
function requirementLine(gem: GemOption, level: number): GemTooltipLine {
  const factor = Number(gem.color !== "none") * (gem.is_support ? 0.5 : 1);
  const attribute = Math.round(level * 7.75 * factor);
  const spans = [span("label", "Requires Level "), span("normal", String(Math.round(level * 3.5)))];
  const name = { dex: " Dex", int: " Int", none: "", str: " Str" }[gem.color];
  if (attribute > 14) {
    spans.push(span("label", ", "), span("normal", String(attribute)), span("label", name));
  }
  return body(...spans);
}

function statLines(gem: GemOption, level: number, quality: number): readonly GemTooltipLine[] {
  const area = Math.trunc(quality * 0.5);
  const areaLine = body(span("magic", `${area}% increased Area of Effect`));
  if (gem.is_support || gem.tags.includes("attack")) {
    return area === 0 ? [] : [areaLine];
  }
  const damage = body(span("magic", `Deals ${level * 6} to ${level * 9} Fire Damage`));
  return area === 0 ? [damage] : [damage, areaLine];
}

function tooltipLines(game: Game, gem: GemOption, request: GemTooltipRequest): GemTooltipLine[] {
  const { level, quality } = request;
  const max = level >= MAX_LEVEL ? " (Max)" : "";
  return [
    title(gem.name),
    SEPARATOR,
    body(span("label", tagString(gem))),
    labeled("Level: ", `${level}${max}`),
    ...effectLines(game, gem, level),
    ...(quality > 0 ? [body(span("label", "Quality: +"), span("magic", `${quality}%`))] : []),
    SEPARATOR,
    requirementLine(gem, level),
    SEPARATOR,
    ...statLines(gem, level, quality),
  ];
}

/** Sample tooltip of a sample gem. Errors like the Rust command without data or a match. */
function mockGemTooltip(loaded: ReadonlySet<Game>, request: GemTooltipRequest): GemTooltip {
  if (!loaded.has(request.game)) {
    throw new Error(`no game data loaded for ${request.game}`);
  }
  const gem = findMockGem(request.game, request);
  if (gem === undefined) {
    throw new Error(`not found: gem '${request.nameSpec}'`);
  }
  return {
    name: gem.name,
    gem_id: gem.gem_id,
    skill_id: gem.skill_id,
    color: gem.color,
    lines: tooltipLines(request.game, gem, request),
    quality_lines: [
      title(gem.name),
      body(span("normal", "At +20% Quality:")),
      body(span("magic", "10% increased Area of Effect")),
    ],
  };
}

export { mockGemTooltip };
