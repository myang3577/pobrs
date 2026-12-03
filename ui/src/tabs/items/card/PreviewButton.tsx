import type { JSX } from "react";

interface PreviewButtonProps {
  readonly label: string;
  /** Called on click. */
  readonly onPick: () => void;
  /** Called on hover or keyboard focus. */
  readonly onPreview: () => void;
}

/** A picker entry. Hover or focus previews the item as an item card. */
function PreviewButton({ label, onPick, onPreview }: PreviewButtonProps): JSX.Element {
  return (
    <button type="button" onClick={onPick} onFocus={onPreview} onMouseEnter={onPreview}>
      {label}
    </button>
  );
}

export { PreviewButton };
