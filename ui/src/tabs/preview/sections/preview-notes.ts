import { coloredParts } from "../../notes/color-codes";

interface PreviewNotePart {
  readonly key: number;
  readonly style: { readonly color: string };
  readonly text: string;
}

/** Splits build notes into colored display spans without raw PoB color codes. */
function visibleNoteParts(notes: string): readonly PreviewNotePart[] {
  const parts = coloredParts(notes).filter((part) => !part.isCode);
  if (parts.every((part) => part.text.trim() === "")) {
    return [];
  }
  return parts.map((part) => ({
    key: part.start,
    style: { color: part.color },
    text: part.text,
  }));
}

export { visibleNoteParts };
