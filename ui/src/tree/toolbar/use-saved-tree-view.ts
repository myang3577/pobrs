import type { SavedTreeView, TreeNodeView, ViewStateChange } from "../../backend/types";
import type { Size, ViewTransform } from "../tree-geometry";
import { cameraView, isDefaultCamera, savedCamera } from "./saved-view";
import { useEffect, useRef } from "react";

/** Time after the last change of the view before the build keeps it. */
const SAVE_DELAY_MS = 400;

/** The tree view of the build, and the function that keeps a change of it. */
interface SavedTreeViewProps {
  readonly state: SavedTreeView;
  readonly onChange: (change: ViewStateChange) => unknown;
}

interface SavedTreeViewInput {
  readonly saved: SavedTreeViewProps | undefined;
  /** Grows when another build replaces the build. */
  readonly generation: number | undefined;
  readonly nodes: readonly TreeNodeView[];
  readonly size: Size;
  readonly view: ViewTransform;
  /** Sets the view. `undefined` fits the tree. */
  readonly setView: (view: ViewTransform | undefined) => void;
  readonly query: string;
  readonly setQuery: (query: string) => void;
}

/** Whether the canvas and the tree have a size, so that a camera can show. */
function hasSize({ nodes, size }: Pick<SavedTreeViewInput, "nodes" | "size">): boolean {
  return Math.min(size.width, size.height, nodes.length) > Number.EPSILON;
}

/** A value of the tree, and the build whose saved view the tree shows. */
interface Watched<TValue> {
  readonly value: TValue;
  readonly generation: number | undefined;
  /** The generation of the build whose saved view the tree shows. */
  readonly appliedRef: { readonly current: number | undefined };
}

/**
 * Calls `save` after the value stays the same for a moment, once the tree shows the saved view of
 * the build. The value that the build showed first is not saved.
 */
function useDelayedSave<TValue>(
  { value, generation, appliedRef }: Watched<TValue>,
  save: (value: TValue) => void,
): void {
  const saveRef = useRef(save);
  const firstRef = useRef<{ generation: number | undefined; value: TValue }>(undefined);
  useEffect(() => {
    saveRef.current = save;
  });
  useEffect(() => {
    const shown = appliedRef.current === generation;
    const first = firstRef.current?.generation === generation;
    if (shown && !first) {
      firstRef.current = { generation, value };
    }
    const changed = shown && first && firstRef.current?.value !== value;
    const timer = globalThis.setTimeout(() => {
      if (changed) {
        saveRef.current(value);
      }
    }, SAVE_DELAY_MS);
    return (): void => {
      globalThis.clearTimeout(timer);
    };
  }, [appliedRef, generation, value]);
}

/** The view of a saved camera: the fit of the tree for the camera of a new build. */
function savedViewOf(input: SavedTreeViewInput, state: SavedTreeView): ViewTransform | undefined {
  if (isDefaultCamera(state)) {
    return undefined;
  }
  return cameraView(state, input.size, input.nodes);
}

/**
 * Shows the saved camera and search of the build when the tree has its size, and keeps the camera
 * and the search of the user in the build, so that a save writes them (`PassiveTreeView:Load` and
 * `Save`). A new build of upstream has the default camera, which shows as the fit of the tree.
 */
function useSavedTreeView(input: SavedTreeViewInput): void {
  const { saved, generation, nodes, size, view, setView, query, setQuery } = input;
  // The generation of the build whose view the tree shows.
  const appliedRef = useRef<number>(undefined);
  const state = saved?.state;
  const ready = state !== undefined && hasSize({ nodes, size });
  useEffect(() => {
    if (!ready || appliedRef.current === generation) {
      return;
    }
    if (appliedRef.current !== undefined) {
      setQuery(state.search);
    }
    appliedRef.current = generation;
    setView(savedViewOf({ ...input, nodes, size }, state));
  });
  useDelayedSave({ appliedRef, generation, value: view }, (next) => {
    saved?.onChange({ kind: "tree_camera", ...savedCamera(next, size, nodes) });
  });
  useDelayedSave({ appliedRef, generation, value: query }, (search) => {
    saved?.onChange({ kind: "tree_search", search });
  });
}

export { useSavedTreeView };
export type { SavedTreeViewProps };
