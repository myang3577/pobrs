// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useCallback, useState } from "react";
import type { Point } from "../../tree-geometry";
import type { SocketPopoverTarget } from "./SocketJewelPopover";
import type { TreeNodeView } from "../../../backend/types";

interface SocketPopoverOptions {
  readonly allocated: ReadonlySet<number>;
  readonly buildGeneration: number | undefined;
  readonly enabled: boolean;
}

interface SocketPopoverState {
  readonly generation: number | undefined;
  readonly target: SocketPopoverTarget;
}

interface SocketPopoverController {
  readonly target: SocketPopoverTarget | undefined;
  readonly handleClose: () => void;
  readonly handleNodeContextMenu: (node: TreeNodeView, point: Point) => boolean;
}

function resolveTarget(
  state: SocketPopoverState | undefined,
  options: SocketPopoverOptions,
): SocketPopoverTarget | undefined {
  if (
    options.enabled &&
    state !== undefined &&
    state.generation === options.buildGeneration &&
    options.allocated.has(state.target.node.id)
  ) {
    return state.target;
  }
  return undefined;
}

/** Manages the right-click jewel socket popover, clearing it when the build or socket changes. */
function useSocketPopover(options: SocketPopoverOptions): SocketPopoverController {
  const { allocated, buildGeneration, enabled } = options;
  const [state, setState] = useState<SocketPopoverState>();

  const handleClose = useCallback(() => {
    setState(undefined);
  }, []);

  const handleNodeContextMenu = useCallback(
    (node: TreeNodeView, point: Point): boolean => {
      if (enabled && node.kind === "socket" && allocated.has(node.id)) {
        setState({ generation: buildGeneration, target: { node, point } });
        return true;
      }
      setState(undefined);
      return false;
    },
    [allocated, buildGeneration, enabled],
  );

  return { handleClose, handleNodeContextMenu, target: resolveTarget(state, options) };
}

export { useSocketPopover };
