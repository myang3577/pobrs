interface StatusBadge {
  readonly className: "ok" | "warn";
  readonly label: string;
}

/** Badge class and label for an on or off state. */
function statusBadge(on: boolean, onLabel: string, offLabel: string): StatusBadge {
  if (on) {
    return { className: "ok", label: onLabel };
  }
  return { className: "warn", label: offLabel };
}

export { statusBadge };
