import type { BuildView, Game, StatMap } from "../../backend/types";
import { POE1_BANDIT_CHOICES, POE1_MAJOR_GODS, POE1_MINOR_GODS } from "../../header/game-metadata";
import type {
  PreviewStatGroup,
  PreviewStatItem,
  PreviewStatPart,
  PreviewStatTone,
} from "./preview-types";
import { formatPercent, nonFiniteText } from "../../stats/format";
import { nonEmpty, readFinite, readFirstFinite, statItem } from "./preview-types";
import type { ChoiceOption } from "../../header/game-metadata";
import { buildOffenceItems } from "./preview-offence";
import { mergedStats } from "../../stats/merged-stats";

const ZERO = 0;
const POSITIVE_MIN = Number.MIN_VALUE;
const ES_MIN = 10;
const WARD_MIN = 100;
const EVADE_MIN = 20;
const BLOCK_MIN = 30;
const SPELL_BLOCK_MIN = 10;
const SUPPRESSION_MIN = 30;
const DEFENCE_RATING_MIN = 5000;

const INT_FORMAT = new Intl.NumberFormat("en-US", { maximumFractionDigits: ZERO });

interface NumericStatSpec {
  readonly format: "int" | "percent";
  readonly game?: Game;
  readonly key: string;
  readonly keys?: readonly string[];
  readonly label: string;
  readonly min: number;
  readonly title?: string;
  readonly tone?: PreviewStatTone;
}

const CORE_SPECS: readonly NumericStatSpec[] = [
  { format: "int", key: "Life", label: "Life", min: POSITIVE_MIN, tone: "life" },
  {
    format: "int",
    key: "EnergyShield",
    label: "ES",
    min: ES_MIN,
    title: "Energy Shield",
    tone: "es",
  },
  { format: "int", game: "poe1", key: "Ward", label: "Ward", min: WARD_MIN, tone: "ward" },
  { format: "int", key: "Mana", label: "Mana", min: POSITIVE_MIN, tone: "mana" },
  {
    format: "int",
    game: "poe2",
    key: "Spirit",
    label: "Spirit",
    min: POSITIVE_MIN,
    tone: "spirit",
  },
];

const DEFENCE_SPECS: readonly NumericStatSpec[] = [
  {
    format: "percent",
    key: "MeleeEvadeChance",
    keys: ["MeleeEvadeChance", "EvadeChance"],
    label: "Evade",
    min: EVADE_MIN,
  },
  { format: "percent", key: "BlockChance", label: "Block", min: BLOCK_MIN },
  { format: "percent", key: "SpellBlockChance", label: "Spell Block", min: SPELL_BLOCK_MIN },
  {
    format: "percent",
    game: "poe1",
    key: "SpellSuppressionChance",
    label: "Spell Suppression",
    min: SUPPRESSION_MIN,
  },
  { format: "int", key: "Armour", label: "Armour", min: DEFENCE_RATING_MIN },
  { format: "int", key: "Evasion", label: "Evasion", min: DEFENCE_RATING_MIN },
];

const RESISTANCES: readonly (readonly [key: string, label: string, tone: PreviewStatTone])[] = [
  ["FireResist", "Fire Resistance", "fire"],
  ["ColdResist", "Cold Resistance", "cold"],
  ["LightningResist", "Lightning Resistance", "lightning"],
  ["ChaosResist", "Chaos Resistance", "chaos"],
];

function formatInt(value: number): string {
  return INT_FORMAT.format(Math.round(value));
}

function formatSpecValue(value: number, format: NumericStatSpec["format"]): string {
  if (format === "percent") {
    return formatPercent(value);
  }
  return formatInt(value);
}

function collectSpecs(
  specs: readonly NumericStatSpec[],
  game: Game,
  stats: StatMap,
): PreviewStatItem[] {
  const items: PreviewStatItem[] = [];
  for (const spec of specs) {
    if (spec.game === undefined || spec.game === game) {
      const value = readFirstFinite(stats, spec.keys ?? [spec.key]);
      if (value !== undefined && value >= spec.min) {
        items.push(
          statItem({
            key: spec.key,
            label: spec.label,
            text: formatSpecValue(value, spec.format),
            title: spec.title,
            tone: spec.tone,
          }),
        );
      }
    }
  }
  return items;
}

function ehpItem(stats: StatMap): PreviewStatItem | undefined {
  const value = stats["TotalEHP"];
  if (typeof value !== "number") {
    return undefined;
  }
  if (Number.isFinite(value) && value > ZERO) {
    return statItem({
      key: "TotalEHP",
      label: "eHP",
      text: formatInt(value),
      title: "Effective Hit Pool",
    });
  }
  if (value === Number.POSITIVE_INFINITY) {
    return statItem({
      key: "TotalEHP",
      label: "eHP",
      text: nonFiniteText(value),
      title: "Effective Hit Pool",
    });
  }
  return undefined;
}

function buildCoreItems(game: Game, stats: StatMap): readonly PreviewStatItem[] {
  const items = collectSpecs(CORE_SPECS, game, stats);
  const ehp = ehpItem(stats);
  if (ehp !== undefined) {
    items.push(ehp);
  }
  return items;
}

function buildResistancesItem(stats: StatMap): PreviewStatItem | undefined {
  const parts: PreviewStatPart[] = [];
  for (const [key, label, tone] of RESISTANCES) {
    const value = readFinite(stats, key);
    if (value !== undefined) {
      parts.push({ label, text: formatPercent(value), tone });
    }
  }
  if (parts.length === ZERO) {
    return undefined;
  }
  return { key: "Resistances", label: "Resistances", parts };
}

function buildDefenceItems(game: Game, stats: StatMap): readonly PreviewStatItem[] {
  const items: PreviewStatItem[] = [];
  const resistances = buildResistancesItem(stats);
  if (resistances !== undefined) {
    items.push(resistances);
  }
  return [...items, ...collectSpecs(DEFENCE_SPECS, game, stats)];
}

function choiceLabel(
  value: string | undefined,
  options: readonly ChoiceOption[],
): string | undefined {
  return options.find((option) => option.value === value)?.label ?? value;
}

function pantheonLabel(value: string | null, options: readonly ChoiceOption[]): string | undefined {
  const clean = nonEmpty(value);
  if (clean === "None") {
    return undefined;
  }
  return choiceLabel(clean, options);
}

function buildChoiceItems(build: BuildView): readonly PreviewStatItem[] {
  if (build.game !== "poe1") {
    return [];
  }
  const items: PreviewStatItem[] = [];
  const bandit = choiceLabel(nonEmpty(build.bandit), POE1_BANDIT_CHOICES);
  if (bandit !== undefined) {
    items.push(statItem({ key: "Bandit", label: "Bandit", text: bandit }));
  }
  const pantheons = [
    pantheonLabel(build.pantheon_major, POE1_MAJOR_GODS),
    pantheonLabel(build.pantheon_minor, POE1_MINOR_GODS),
  ].filter((entry): entry is string => entry !== undefined);
  if (pantheons.length > ZERO) {
    items.push(statItem({ key: "Pantheon", label: "Pantheon", text: pantheons.join(", ") }));
  }
  return items;
}

/** Stat groups shown in the preview summary, omitting empty groups and sub-threshold stats. */
function buildPreviewStatGroups(build: BuildView): readonly PreviewStatGroup[] {
  const stats = mergedStats(build);
  const groups: readonly PreviewStatGroup[] = [
    { id: "core", items: buildCoreItems(build.game, stats), label: "Core" },
    { id: "defence", items: buildDefenceItems(build.game, stats), label: "Defence" },
    { id: "offence", items: buildOffenceItems(build, stats), label: "Offence" },
    { id: "choices", items: buildChoiceItems(build), label: "Choices" },
  ];
  return groups.filter((group) => group.items.length > ZERO);
}

export { buildPreviewStatGroups };
