const NONE = 0;
const ONE = 1;

/**
 * The tooltip of `Tattoo Count`: one `(count) stats` line for each kind of tattoo on the tree.
 * Upstream leaves out the `Limited` and `Requires` lines of the legacy tattoos.
 */
function tattooCountTooltip(applied: readonly (readonly string[])[]): string {
  const counts = new Map<string, number>();
  for (const stats of applied) {
    const line = stats.filter((stat) => !/Limited|Requires/u.test(stat)).join(" ");
    counts.set(line, (counts.get(line) ?? NONE) + ONE);
  }
  const lines: string[] = [];
  for (const [line, count] of counts) {
    lines.push(`(${count}) ${line}`);
  }
  return lines.join("\n");
}

export { tattooCountTooltip };
