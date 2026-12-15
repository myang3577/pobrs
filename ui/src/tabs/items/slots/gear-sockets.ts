// Sockets of gear reported by the backend.

const SOCKET_SLOT = /^(?<parent>.+) (?:Abyssal|Jewel) Socket (?<index>[1-9]\d*)$/u;

/** The parent slot and 1-based index of a gear socket slot name. */
function parseGearSocketSlot(
  slot: string,
): { readonly parent: string; readonly index: number } | undefined {
  const groups = SOCKET_SLOT.exec(slot)?.groups;
  if (groups?.["parent"] === undefined) {
    return undefined;
  }
  return { index: Number(groups["index"]), parent: groups["parent"] };
}

export { parseGearSocketSlot };
