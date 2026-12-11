const FIRST = 1;

/** The options of the 1-based choices `names`. */
function numberedOptions(
  names: readonly string[],
): readonly { readonly value: string; readonly label: string }[] {
  return names.map((label, index) => ({ label, value: String(index + FIRST) }));
}

export { numberedOptions };
