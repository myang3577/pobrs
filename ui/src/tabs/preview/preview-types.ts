import type { StatMap } from "../../backend/types";

type PreviewStatTone =
  | "chaos"
  | "cold"
  | "es"
  | "fire"
  | "life"
  | "lightning"
  | "mana"
  | "spirit"
  | "ward";

interface PreviewStatPart {
  readonly label?: string | undefined;
  readonly text: string;
  readonly tone?: PreviewStatTone | undefined;
}

interface PreviewStatItem {
  readonly key: string;
  readonly label: string;
  readonly parts: readonly PreviewStatPart[];
  readonly title?: string | undefined;
  readonly tone?: PreviewStatTone | undefined;
}

type PreviewStatGroupId = "choices" | "core" | "defence" | "offence";

interface PreviewStatGroup {
  readonly id: PreviewStatGroupId;
  readonly items: readonly PreviewStatItem[];
  readonly label: string;
}

interface PreviewHeaderData {
  readonly ascendClassName: string | undefined;
  readonly className: string | null;
  readonly gameLabel: string;
  readonly mainSkill: string | undefined;
  readonly title: string;
  readonly treeVersion: string | undefined;
}

function nonEmpty(value: string | null | undefined): string | undefined {
  if (typeof value !== "string") {
    return undefined;
  }
  const trimmed = value.trim();
  if (trimmed === "") {
    return undefined;
  }
  return trimmed;
}

function readFinite(stats: StatMap, key: string): number | undefined {
  const value = stats[key];
  if (typeof value === "number" && Number.isFinite(value)) {
    return value;
  }
  return undefined;
}

function readFirstFinite(stats: StatMap, keys: readonly string[]): number | undefined {
  for (const key of keys) {
    const value = readFinite(stats, key);
    if (value !== undefined) {
      return value;
    }
  }
  return undefined;
}

function statItem(item: {
  readonly key: string;
  readonly label: string;
  readonly text: string;
  readonly title?: string | undefined;
  readonly tone?: PreviewStatTone | undefined;
}): PreviewStatItem {
  return {
    key: item.key,
    label: item.label,
    parts: [{ text: item.text }],
    title: item.title,
    tone: item.tone,
  };
}

export { nonEmpty, readFinite, readFirstFinite, statItem };
export type {
  PreviewHeaderData,
  PreviewStatGroup,
  PreviewStatItem,
  PreviewStatPart,
  PreviewStatTone,
};
