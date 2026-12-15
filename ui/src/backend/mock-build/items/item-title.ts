const MAX_TITLE_LINES = 2;

function itemTitleFromRaw(raw: string): string {
  const lines: string[] = [];
  for (const rawLine of raw.split("\n")) {
    const line = rawLine.trim();
    if (line === "--------") {
      break;
    }
    if (line !== "" && !line.startsWith("Item Class:") && !line.startsWith("Rarity:")) {
      lines.push(line);
      if (lines.length === MAX_TITLE_LINES) {
        break;
      }
    }
  }
  return lines.join(" — ") || "Custom Item";
}

const ONE_LINE_RARITIES = new Set(["NORMAL", "MAGIC"]);
const SEPARATOR = "--------";
const NOT_FOUND = -1;

/** Lua `gsub(" %(.+%)", "")` of `Item.lua`, for bases like `Two-Toned Boots (Armour/Evasion)`. */
const BASE_SUFFIX = / \(.+\)/u;

function headerValue(lines: readonly string[], prefix: string): string | undefined {
  return lines
    .find((line) => line.startsWith(prefix))
    ?.slice(prefix.length)
    .trim();
}

function isHeaderLine(line: string): boolean {
  return line.startsWith("Item Class:") || line.startsWith("Rarity:") || line === SEPARATOR;
}

/** The name line and the lines after it. */
function nameLines(lines: readonly string[]): readonly string[] {
  const start = lines.findIndex((line) => !isHeaderLine(line));
  if (start === NOT_FOUND) {
    return [];
  }
  return lines.slice(start);
}

/** Item name of upstream `Item.lua`, like the Rust `item_name`. */
function itemNameFromRaw(raw: string): string {
  const lines = raw
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "");
  const rarity = headerValue(lines, "Rarity:")?.toUpperCase();
  const oneLine =
    lines.includes("Unidentified") ||
    ONE_LINE_RARITIES.has(rarity ?? "") ||
    (rarity === undefined && headerValue(lines, "Item Class:") === "Viscera");
  const [name = "", base] = nameLines(lines);
  if (oneLine || base === undefined || base === SEPARATOR) {
    return name;
  }
  return `${name}, ${base.replace(BASE_SUFFIX, "")}`;
}

export { itemNameFromRaw, itemTitleFromRaw };
