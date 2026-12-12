// The last index of a list reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AllocMode, Game, TreeGraphView } from "../../backend/types";
import { EMPTY_TRACE, stepTrace } from "./trace-path";
import { adjacencyOf, kindsOf } from "./path-graph";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { RefObject } from "react";
import type { Trace } from "./trace-path";

interface Modifiers {
  readonly ctrl: boolean;
  readonly shift: boolean;
}

const NO_MODIFIERS: Modifiers = { ctrl: false, shift: false };

/** Tracks the Shift and Ctrl keys, like upstream `IsKeyDown`. */
function useModifiers(): Modifiers {
  const [modifiers, setModifiers] = useState(NO_MODIFIERS);
  useEffect(() => {
    function onKey(event: KeyboardEvent): void {
      const next = { ctrl: event.ctrlKey || event.metaKey, shift: event.shiftKey };
      setModifiers((prev) => {
        if (prev.ctrl === next.ctrl && prev.shift === next.shift) {
          return prev;
        }
        return next;
      });
    }
    function onBlur(): void {
      setModifiers(NO_MODIFIERS);
    }
    globalThis.addEventListener("keydown", onKey);
    globalThis.addEventListener("keyup", onKey);
    globalThis.addEventListener("blur", onBlur);
    return (): void => {
      globalThis.removeEventListener("keydown", onKey);
      globalThis.removeEventListener("keyup", onKey);
      globalThis.removeEventListener("blur", onBlur);
    };
  }, []);
  return modifiers;
}

type PathTo = (nodeId: number) => readonly number[] | undefined;

interface TracePathOptions {
  readonly game: Game;
  readonly tree: TreeGraphView;
  readonly hoverId: number | undefined;
  readonly pathTo: PathTo;
}

interface TracePath {
  /** The traced nodes while Shift is down. `undefined` when the user does not trace. */
  readonly nodes: readonly number[] | undefined;
  /** Whether the hovered node is outside the trace, so it shows no tooltip. */
  readonly rejected: boolean;
}

/** Whether Shift starts a trace. `PoE` 2 uses Ctrl+Shift-click for weapon sets instead. */
function isTracing(game: Game, modifiers: Modifiers): boolean {
  return modifiers.shift && (game === "poe1" || !modifiers.ctrl);
}

/**
 * The path that the user traces with Shift held, like upstream `PassiveTreeView.lua`. A click on
 * the last traced node allocates the whole trace.
 */
function useTracePath(options: TracePathOptions): TracePath {
  const { game, hoverId, pathTo, tree } = options;
  const tracing = isTracing(game, useModifiers());
  const graph = useMemo(
    () => ({ adjacency: adjacencyOf(tree.edges), kinds: kindsOf(tree.nodes), pathTo }),
    [pathTo, tree],
  );
  const [trace, setTrace] = useState<Trace>(EMPTY_TRACE);
  // The trace follows the hover during the render, so the tooltip and the path agree.
  if (!tracing && trace !== EMPTY_TRACE) {
    setTrace(EMPTY_TRACE);
  } else if (tracing && (trace === EMPTY_TRACE || trace.hoverId !== hoverId)) {
    setTrace(stepTrace(trace, hoverId, graph));
  }
  if (!tracing) {
    return { nodes: undefined, rejected: false };
  }
  return { nodes: trace.nodes, rejected: trace.rejected };
}

interface TracedHover<Hover> {
  /** The hovered node, unless the trace rejects it. */
  readonly hover: Hover | undefined;
  /** The traced nodes. `undefined` when the user does not trace. */
  readonly nodes: readonly number[] | undefined;
  /** The path to a node: the trace when it ends at the node, else the shortest path. */
  readonly pathToHover: PathTo;
}

/** The hover and the paths of the canvas with the Shift trace applied. */
function useTracedHover<Hover extends { readonly node: { readonly id: number } }>(
  options: Omit<TracePathOptions, "hoverId"> & {
    readonly hover: Hover | undefined;
    readonly traceRef: RefObject<readonly number[] | undefined>;
  },
): TracedHover<Hover> {
  const { hover, pathTo, traceRef } = options;
  const trace = useTracePath({ ...options, hoverId: hover?.node.id });
  useEffect(() => {
    traceRef.current = trace.nodes;
  }, [trace.nodes, traceRef]);
  const pathToHover = useCallback(
    (nodeId: number): readonly number[] | undefined => {
      if (trace.nodes?.at(-1) === nodeId) {
        return trace.nodes;
      }
      return pathTo(nodeId);
    },
    [pathTo, trace.nodes],
  );
  if (trace.rejected) {
    return { hover: undefined, nodes: trace.nodes, pathToHover };
  }
  return { hover, nodes: trace.nodes, pathToHover };
}

/**
 * Allocates the trace when the click is on its last node, like upstream. Returns whether it did,
 * so the caller can run the normal click otherwise.
 */
function allocateTraceEnd(
  trace: readonly number[] | undefined,
  nodeId: number,
  allocation: {
    readonly allocate: ((nodeIds: readonly number[], weaponSet: AllocMode) => unknown) | undefined;
    readonly mode: AllocMode;
  },
): boolean {
  const { allocate, mode } = allocation;
  if (trace?.at(-1) !== nodeId || allocate === undefined) {
    return false;
  }
  allocate(trace, mode);
  return true;
}

/** The ref that the click handler of the canvas reads the trace from. */
function useTraceRef(): RefObject<readonly number[] | undefined> {
  return useRef<readonly number[] | undefined>(undefined);
}

export { allocateTraceEnd, useTracedHover, useTraceRef };
