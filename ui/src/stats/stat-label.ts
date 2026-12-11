/** Label of a stat key: its words with spaces between them. Acronyms stay whole. */
function statLabel(key: string): string {
  return key
    .replaceAll(/(?<left>[a-z0-9])(?<right>[A-Z])/gu, "$<left> $<right>")
    .replaceAll(/(?<acronym>[A-Z]+)(?<word>[A-Z][a-z])/gu, "$<acronym> $<word>")
    .trim();
}

export { statLabel };
