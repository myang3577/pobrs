import { useMemo, useState } from "react";
import { CompareTreeHeader } from "./CompareTreeHeader";
import type { CompareViewProps } from "../compare-view-props";
import { ComparedTree } from "./ComparedTree";
import type { JSX } from "react";
import { TreePanel } from "../../../tree/TreePanel";
import { compareTreeDiff } from "./compare-diff";

/**
 * The Tree view of the Compare tab. The overlay mode draws the compared build on the tree of the
 * active build; the other mode shows both trees side by side.
 */
function CompareTree(props: CompareViewProps): JSX.Element {
  const { compared, diff, primary, workbench } = props;
  const [overlay, setOverlay] = useState(true);
  const treeDiff = useMemo(() => compareTreeDiff(diff), [diff]);
  const jewels = useMemo(
    () => ({ items: compared.jewel_items, sockets: compared.jewel_sockets }),
    [compared],
  );
  return (
    <div className="compare-tree">
      <CompareTreeHeader
        compared={compared}
        comparedLabel={props.comparedLabel}
        index={props.index}
        primary={primary}
        primaryLabel={props.primaryLabel}
        workbench={workbench}
        overlay={overlay}
        onEditCompared={props.onEditCompared}
        onOverlayChange={setOverlay}
      />
      {overlay && (
        <TreePanel
          build={primary}
          workbench={workbench}
          compareDiff={treeDiff}
          comparedJewels={jewels}
        />
      )}
      {!overlay && (
        <div className="compare-tree-sides">
          <TreePanel build={primary} workbench={workbench} />
          <ComparedTree build={compared} workbench={workbench} />
        </div>
      )}
    </div>
  );
}

export { CompareTree };
