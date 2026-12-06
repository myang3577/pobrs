import { STAT } from "./stat-catalog";

const STAT_LABELS: ReadonlyMap<string, string> = new Map(
  Object.values(STAT).map((entry) => [entry.key, entry.label]),
);

/** Splits camelCase/PascalCase stat keys into spaced words while preserving acronyms. */
function splitStatKey(key: string): string {
  return key
    .replaceAll(/(?<left>[a-z0-9])(?<right>[A-Z])/gu, "$<left> $<right>")
    .replaceAll(/(?<acronym>[A-Z]+)(?<word>[A-Z][a-z])/gu, "$<acronym> $<word>")
    .trim();
}

/** Human-readable label for a calculated output stat key, falling back to spaced words. */
function statLabel(key: string): string {
  return STAT_LABELS.get(key) ?? splitStatKey(key);
}

export { statLabel };
