import { useCallback, useEffect, useState } from "react";
import type { JSX } from "react";
import type { PreviewGearEntry } from "./preview-gear";
import { PreviewGearRow } from "./PreviewGearRow";

const EMPTY = 0;
const NO_PREVIEW = "";

interface PreviewGearProps {
  readonly items: readonly PreviewGearEntry[];
}

/** Read-only gear list of the active item set and tree jewels, with item cards on hover/focus. */
function PreviewGear({ items }: PreviewGearProps): JSX.Element {
  const [previewKey, setPreviewKey] = useState(NO_PREVIEW);

  const handleShow = useCallback((key: string) => {
    setPreviewKey(key);
  }, []);

  const handleHide = useCallback((key: string) => {
    setPreviewKey((current) => {
      if (current === key) {
        return NO_PREVIEW;
      }
      return current;
    });
  }, []);

  useEffect(() => {
    if (previewKey === NO_PREVIEW) {
      return (): void => {
        // No Escape listener while no item card is open.
      };
    }
    function handleKeyDown(event: { readonly key: string }): void {
      if (event.key === "Escape") {
        setPreviewKey(NO_PREVIEW);
      }
    }
    document.addEventListener("keydown", handleKeyDown);
    return (): void => {
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [previewKey]);

  if (items.length === EMPTY) {
    return (
      <section aria-label="Gear" className="preview-section preview-gear">
        <h2 className="preview-section-title">Gear</h2>
        <p className="muted">No equipped items.</p>
      </section>
    );
  }

  return (
    <section aria-label="Gear" className="preview-section preview-gear">
      <h2 className="preview-section-title">Gear</h2>
      <ul className="preview-gear-list" aria-label="Equipped gear">
        {items.map((entry) => (
          <PreviewGearRow
            key={entry.key}
            entry={entry}
            isPreviewed={previewKey === entry.key}
            onShow={handleShow}
            onHide={handleHide}
          />
        ))}
      </ul>
    </section>
  );
}

export { PreviewGear };
