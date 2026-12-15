// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { BuildView, ComparedEdit } from "../../../backend/types";
import { BuildTree } from "../../../workspace/BuildTree";
import type { JSX } from "react";
import type { Workbench } from "../../../state/use-workbench";

interface ComparedTreeProps {
  readonly build: BuildView;
  readonly workbench: Workbench;
  readonly onEditCompared: (edit: ComparedEdit) => Promise<boolean>;
}

/** The tree of the compared build, to the right of the tree of the active build. */
function ComparedTree({ build, workbench, onEditCompared }: ComparedTreeProps): JSX.Element {
  return (
    <BuildTree
      build={build}
      workbench={workbench}
      onToggleNode={async (nodeId, weaponSet) =>
        onEditCompared({ kind: "toggle_node", node_id: nodeId, weapon_set: weaponSet })
      }
      onAllocatePath={async (nodeIds, weaponSet) =>
        onEditCompared({ kind: "allocate_nodes", node_ids: nodeIds, weapon_set: weaponSet })
      }
      onSetMasteryEffect={(nodeId, effectId) => {
        void onEditCompared({
          effect_id: effectId,
          kind: "set_mastery_effect",
          node_id: nodeId,
        });
      }}
    />
  );
}

export { ComparedTree };
