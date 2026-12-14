/**
 * The text of a stat that is not finite, as upstream's LuaJIT `string.format` writes it. `null` is
 * a stat of unknown kind.
 */
function nonFiniteText(value: number | null): string {
  if (value === Number.POSITIVE_INFINITY) {
    return "inf";
  }
  if (value === Number.NEGATIVE_INFINITY) {
    return "-inf";
  }
  return "nan";
}

export { nonFiniteText };
