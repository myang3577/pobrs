// Props are readonly at the interface level.

import type { ItemDiffPreview } from "../../../../backend/types";
import type { ItemRow } from "../item-rows";
import type { JSX } from "react";
import { StatDeltaList } from "../../../../stats/StatDeltaList";

interface EquipPreviewProps {
  readonly row: ItemRow;
  /** The stat changes. `undefined` while they load. */
  readonly preview: ItemDiffPreview | undefined;
  readonly error: string | undefined;
}

const NONE = 0;

/** The stat changes of "Equip" of a compared item, as upstream's tooltip of the button. */
function EquipPreview({ row, preview, error }: EquipPreviewProps): JSX.Element {
  const replaced = row.primary;
  return (
    <aside className="compare-item-preview item-diff-preview" aria-label="Equip preview">
      <div>Equipping this item in {row.label} will give you:</div>
      {replaced !== undefined && <div className="muted">(replacing {replaced.title})</div>}
      {error !== undefined && <p className="banner error">{error}</p>}
      {preview === undefined && error === undefined && <div className="muted">Calculating…</div>}
      {preview?.deltas.length === NONE && <div>No changes.</div>}
      {preview !== undefined && <StatDeltaList deltas={preview.deltas} />}
    </aside>
  );
}

export { EquipPreview };
