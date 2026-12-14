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

export { itemTitleFromRaw };
