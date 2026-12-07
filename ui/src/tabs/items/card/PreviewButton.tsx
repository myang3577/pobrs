// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import {
  clearHoveredItemText,
  setHoveredItemText,
  useHoveredItemCleanup,
} from "./clipboard/item-clipboard";
import type { JSX } from "react";

interface PreviewButtonProps {
  readonly label: string;
  /** Item text that Ctrl/Cmd+C copies while the entry is hovered or focused. */
  readonly copyText: string;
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
  copyText,
  onPick,
  onPreview,
  onPreviewEnd,
}: PreviewButtonProps): JSX.Element {
  useHoveredItemCleanup(copyText);
  function handlePreview(): void {
    setHoveredItemText(copyText);
    onPreview();
  }
  function handlePreviewEnd(): void {
    clearHoveredItemText(copyText);
    onPreviewEnd?.();
  }
  return (
    <button
      type="button"
      onClick={onPick}
      onFocus={handlePreview}
      onBlur={handlePreviewEnd}
      onMouseEnter={handlePreview}
      onMouseLeave={handlePreviewEnd}
    >
      {label}
    </button>
  );
}

export { PreviewButton };
