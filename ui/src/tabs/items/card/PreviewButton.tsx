import type { JSX } from "react";

interface PreviewButtonProps {
  readonly label: string;
  /** Called on click. */
  readonly onPick: () => void;
  /** Called on hover or keyboard focus. */
  readonly onPreview: () => void;
  /** Called when hover or keyboard focus ends. */
  readonly onPreviewEnd?: (() => void) | undefined;
}

/** A picker entry. Hover or focus previews the item as an item card. */
function PreviewButton({
  label,
  onPick,
  onPreview,
  onPreviewEnd,
}: PreviewButtonProps): JSX.Element {
  return (
    <button
      type="button"
      onClick={onPick}
      onFocus={onPreview}
      onBlur={onPreviewEnd}
      onMouseEnter={onPreview}
      onMouseLeave={onPreviewEnd}
    >
      {label}
    </button>
  );
}

export { PreviewButton };
