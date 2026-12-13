import { useCallback, useId } from "react";
import { ItemCard } from "../../items/card/ItemCard";
import type { JSX } from "react";
import type { PreviewGearEntry } from "./preview-gear";

interface PreviewGearRowProps {
  readonly entry: PreviewGearEntry;
  readonly isPreviewed: boolean;
  readonly onHide: (key: string) => void;
  readonly onShow: (key: string) => void;
}

function rowClassName(inactive: boolean): string {
  if (inactive) {
    return "preview-gear-row preview-gear-row-inactive";
  }
  return "preview-gear-row";
}

function inactiveAttr(inactive: boolean): "true" | undefined {
  if (inactive) {
    return "true";
  }
  return undefined;
}

function describedBy(isPreviewed: boolean, tooltipId: string): string | undefined {
  if (isPreviewed) {
    return tooltipId;
  }
  return undefined;
}

/** One gear row: slot name, rarity-colored item button, and hover/focus ItemCard tooltip. */
function PreviewGearRow({ entry, isPreviewed, onHide, onShow }: PreviewGearRowProps): JSX.Element {
  const tooltipId = useId();

  const handleShow = useCallback(() => {
    onShow(entry.key);
  }, [entry.key, onShow]);

  const handleHide = useCallback(() => {
    onHide(entry.key);
  }, [entry.key, onHide]);

  return (
    <li
      className={rowClassName(entry.inactive)}
      data-inactive={inactiveAttr(entry.inactive)}
      data-slot={entry.slot}
    >
      <span className="preview-gear-slot">{entry.slot}</span>
      <button
        type="button"
        className={`preview-gear-item item-card-${entry.rarity}`}
        aria-describedby={describedBy(isPreviewed, tooltipId)}
        onMouseEnter={handleShow}
        onMouseLeave={handleHide}
        onFocus={handleShow}
        onBlur={handleHide}
      >
        {entry.title}
      </button>
      {isPreviewed && (
        <div id={tooltipId} className="preview-item-tooltip" role="tooltip">
          <ItemCard
            raw={entry.raw}
            base={entry.craftState}
            itemId={entry.itemId}
            label={entry.title}
          />
        </div>
      )}
    </li>
  );
}

export { PreviewGearRow };
